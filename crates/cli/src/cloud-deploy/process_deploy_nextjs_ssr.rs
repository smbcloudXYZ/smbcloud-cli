use {
    crate::{
        cli::CommandResult,
        client,
        deploy::{env_file, known_hosts},
        ui::{fail_message, fail_symbol, succeed_message, succeed_symbol},
    },
    anyhow::{anyhow, Result},
    chrono::Utc,
    smbcloud_auth::me::me,
    smbcloud_model::project::{DeploymentPayload, DeploymentStatus},
    smbcloud_network::environment::Environment,
    smbcloud_networking_project::{
        crud_project_deployment_create::create_deployment, crud_project_deployment_update::update,
    },
    smbcloud_utils::config::Config,
    spinners::{Spinner, Spinners},
    std::{
        collections::HashMap,
        io::Write,
        process::{Command, Stdio},
    },
    tempfile::NamedTempFile,
};

/// Recursively delete symlinks under `root` whose target does not exist,
/// returning the number removed.
///
/// Next.js standalone output on pnpm can contain compat symlinks pointing at a
/// package version that was never traced into the bundle — e.g.
/// `node_modules/.pnpm/node_modules/semver -> ../semver@6.3.1/node_modules/semver`
/// while only `semver@7.x` is actually written. The link's target is missing,
/// so it dangles. We upload `.next/standalone/` with `rsync --copy-links`, which
/// follows every symlink; a dangling one is an IO error → rsync exits 23 and
/// aborts. The dangling package is not part of the traced runtime, so dropping
/// the link is safe. See the `smbcloud-deploy-nextjs` skill for the write-up.
///
/// Real (non-symlink) directories are traversed; a symlinked directory is
/// treated as a leaf and never followed, which also avoids symlink cycles. This
/// relies on pnpm's layout, where every package directory is a real directory
/// reachable directly in the walk (symlinks only ever point *into* it): a
/// dangling link nested under a real dir is always visited and pruned. A
/// dangling link reachable *only* through a valid directory symlink would be
/// skipped, but rsync would follow the same valid link and hit it — that shape
/// does not occur in standalone output.
fn prune_dangling_symlinks(root: &std::path::Path) -> std::io::Result<usize> {
    let meta = std::fs::symlink_metadata(root)?;

    if meta.file_type().is_symlink() {
        // A symlink at the walk root: drop it only if it dangles, never follow.
        // `try_exists` follows the link and reports Ok(false) only when the
        // target is genuinely absent; a real IO error propagates instead of
        // being misread as "dangling".
        if !root.try_exists()? {
            std::fs::remove_file(root)?;
            return Ok(1);
        }
        return Ok(0);
    }

    if !meta.is_dir() {
        return Ok(0);
    }

    let mut removed = 0;
    for entry in std::fs::read_dir(root)? {
        let entry = entry?;
        // `read_dir` file types do not follow symlinks: a link reports as a
        // symlink here, and only real directories report as directories.
        let file_type = entry.file_type()?;
        let path = entry.path();

        if file_type.is_symlink() {
            // `try_exists` follows the link; Ok(false) means the target is
            // missing (dangling). An IO error propagates rather than deleting a
            // link we merely failed to stat.
            if !path.try_exists()? {
                std::fs::remove_file(&path)?;
                removed += 1;
            }
        } else if file_type.is_dir() {
            removed += prune_dangling_symlinks(&path)?;
        }
    }

    Ok(removed)
}

/// Node program run on the host that points PM2 at the app's env file. It gets
/// variable names only (`SMB_ENV_KEYS`); the values stay in the file, so they
/// reach neither the ecosystem file nor `pm2 save`'s dump, which holds every
/// app's environment in clear text.
///
/// It adds `--env-file` to the node command of the app named `SMB_PM2_APP` (in
/// `{ apps: [...] }` or a bare array, both of which pm2 loads). A variable that
/// is already in the environment wins over `--env-file`, so the managed names
/// are removed from the ecosystem file, along with the ones an earlier deploy
/// put there (`.smbcloud-env-keys.json`). Keys nobody told smbCloud about stay.
/// The file is re-serialised, so its comments do not survive.
const ECOSYSTEM_ENV_FILE_JS: &str = r#"
var fs = require('fs');
var path = require('path');
var file = 'ecosystem.config.cjs';
var keysFile = '.smbcloud-env-keys.json';
var app = process.env.SMB_PM2_APP;
var keys = JSON.parse(process.env.SMB_ENV_KEYS);
var flag = '--env-file=' + process.env.SMB_ENV_FILE;
function fail(message) { console.error('smbCloud: ' + message); process.exit(1); }
function plain(v) {
  if (typeof v === 'function' || typeof v === 'symbol') return false;
  if (v && typeof v === 'object') return Object.keys(v).every(function (k) { return plain(v[k]); });
  return true;
}
function withFlag(value) {
  if (Array.isArray(value)) {
    var list = value.filter(function (a) { return a !== flag; });
    return keys.length ? [flag].concat(list) : list;
  }
  var text = String(value || '');
  if (text === flag || text.indexOf(flag + ' ') === 0) text = text.slice(flag.length).trim();
  return keys.length ? (text ? flag + ' ' + text : flag) : text;
}
function update(names) {
  var name = names.filter(function (n) { return entry[n] !== undefined; })[0] || names[0];
  var value = withFlag(entry[name]);
  if (value.length) entry[name] = value; else delete entry[name];
}
var cfg = require(path.resolve(file));
if (!plain(cfg)) fail(file + ' contains functions, so env vars cannot be merged into it safely. Edit it by hand or remove the functions.');
var apps = Array.isArray(cfg) ? cfg : (cfg.apps || []);
var entry = apps.filter(function (a) { return a.name === app; })[0];
if (!entry) fail('no app named ' + app + ' in ' + file + '.');
var script = String(entry.script || '');
var interpreter = entry.interpreter || entry.exec_interpreter;
var runsNode = /^node(\.exe)?$/.test(path.basename(script)) && (!interpreter || interpreter === 'none');
var runsScript = interpreter ? /^node(@.*)?$/.test(path.basename(interpreter)) : /\.[cm]?js$/.test(script);
if (runsNode) update(['args']);
else if (runsScript) update(['node_args', 'interpreter_args', 'interpreterArgs']);
else if (keys.length) fail(app + ' is not started with node in ' + file + ', so it cannot read its env vars. Set script to "server.js".');
var previous = [];
try { previous = JSON.parse(fs.readFileSync(keysFile, 'utf8')); } catch (e) { if (e.code !== 'ENOENT') throw e; }
previous.forEach(function (k) { if (entry.env_production) delete entry.env_production[k]; });
keys.forEach(function (k) { [entry.env, entry.env_production].forEach(function (e) { if (e) delete e[k]; }); });
fs.rmSync(file + '.smbcloud.bak', { force: true });
fs.chmodSync(file, 384);
fs.copyFileSync(file, file + '.smbcloud.bak');
fs.writeFileSync(keysFile + '.previous', JSON.stringify(previous) + '\n');
fs.writeFileSync(keysFile, JSON.stringify(keys) + '\n');
fs.writeFileSync(file + '.new', 'module.exports = ' + JSON.stringify(cfg, null, 2) + ';\n', { mode: 384 });
fs.renameSync(file + '.new', file);
"#;

/// Shell that delivers the app's env vars: the private env file, then whatever
/// makes the supervisor read it. When a later step of the script fails, the
/// previous variables come back. Needs `PM2_APP` set.
///
/// `None` means the server sent no env map, so a failed lookup changes nothing.
/// An empty map is authoritative and removes what an earlier deploy set.
fn env_delivery_snippet(
    process_manager: Option<&str>,
    pm2_app: &str,
    env: Option<&HashMap<String, serde_json::Value>>,
) -> Result<String> {
    if uses_systemd(process_manager)? {
        return Ok(format!(
            r#"{write}UNIT="$PM2_APP.service"
export XDG_RUNTIME_DIR="/run/user/$(id -u)"
{drop_in}trap '[ $? -eq 0 ] || restore_env' EXIT
"#,
            write = env_file::write_snippet(pm2_app, env)?,
            drop_in = env_file::systemd_drop_in_snippet(pm2_app),
        ));
    }

    let write = env_file::write_node_snippet(pm2_app, env)?;
    let restore = r#"SMB_ECOSYSTEM_CHANGED=
restore_variables() {
    restore_env
    if [ -n "$SMB_ECOSYSTEM_CHANGED" ]; then
        mv -f ecosystem.config.cjs.smbcloud.bak ecosystem.config.cjs
        mv -f .smbcloud-env-keys.json.previous .smbcloud-env-keys.json
        SMB_ECOSYSTEM_CHANGED=
    fi
}
trap '[ $? -eq 0 ] || restore_variables' EXIT
[ ! -f ecosystem.config.cjs ] || chmod 600 ecosystem.config.cjs
"#;
    let Some(env) = env else {
        return Ok(format!("{write}{restore}"));
    };
    let keys: std::collections::BTreeSet<&str> = env
        .keys()
        .map(String::as_str)
        .filter(|key| !env_file::RESERVED.contains(key))
        .collect();
    let guard = if keys.is_empty() {
        "[ -f ecosystem.config.cjs ] && [ -f .smbcloud-env-keys.json ]"
    } else {
        "[ -f ecosystem.config.cjs ]"
    };
    Ok(format!(
        r#"{write}{restore}if {guard}; then
    SMB_PM2_APP="$PM2_APP" SMB_ENV_FILE="$SMB_ENV_FILE" SMB_ENV_KEYS='{keys}' node --input-type=commonjs - << 'SMB_ENV_EOF'
{js}SMB_ENV_EOF
    SMB_ECOSYSTEM_CHANGED=1
fi
{unset}"#,
        // pm2 hands this shell's environment to the app, where a name the login's
        // profile exports would win over the file.
        unset = if keys.is_empty() {
            String::new()
        } else {
            format!(
                "unset {}\n",
                keys.iter().copied().collect::<Vec<_>>().join(" ")
            )
        },
        keys = serde_json::to_string(&keys)?,
        js = ECOSYSTEM_ENV_FILE_JS.trim_start_matches('\n'),
    ))
}

/// Which supervisor `process_manager` names (matched case-insensitively).
///
/// Any other value is a hard error rather than a silent fall back to pm2: on an
/// app already migrated to systemd, a typo like `system` would otherwise start
/// a second pm2 process that collides with the systemd-owned port — the exact
/// double-supervisor outage this option exists to prevent.
fn uses_systemd(process_manager: Option<&str>) -> Result<bool> {
    match process_manager.map(str::trim) {
        None | Some("") => Ok(false),
        Some(m) if m.eq_ignore_ascii_case("pm2") => Ok(false),
        Some(m) if m.eq_ignore_ascii_case("systemd") => Ok(true),
        Some(other) => Err(anyhow!(fail_message(&format!(
            "Unknown process_manager '{other}' in .smb/config.toml. \
             Expected \"pm2\" (default) or \"systemd\"."
        )))),
    }
}

/// Build the shell snippet that (re)starts the app after the standalone bundle
/// is on the server.
///
/// Two supervisors are supported, selected by `process_manager` (matched
/// case-insensitively):
/// - `None` / `"pm2"` → **pm2** (default): delete + start fresh, preferring an
///   operator-managed `ecosystem.config.cjs`/`.js`, else `pm2 start node --
///   server.js` with `PORT`/`HOSTNAME` inline.
/// - `"systemd"` → a **git-owned `systemctl --user` service** named
///   `<pm2_app>.service` (created out-of-band; see the smbcloud-deploy-nextjs
///   skill). Restarted with no sudo — the deploy SSHes as the git app-owner,
///   and `systemctl --user` (with `XDG_RUNTIME_DIR` set) drives that user's own
///   manager. Fails loudly if the unit does not exist.
///
/// The returned snippet references the shell var `$PM2_APP` (set earlier in the
/// deploy script). `port` is only used by the pm2 path.
pub(super) fn restart_stanza(process_manager: Option<&str>, port: u16) -> Result<String> {
    Ok(if uses_systemd(process_manager)? {
        r#"    echo "Restarting $PM2_APP via systemd --user…"
    export XDG_RUNTIME_DIR="/run/user/$(id -u)"
    UNIT="$PM2_APP.service"
    if ! systemctl --user cat "$UNIT" >/dev/null 2>&1; then
        echo "Error: systemd --user unit $UNIT not found on the server."
        echo "Create ~/.config/systemd/user/$UNIT and enable it (see the"
        echo "smbcloud-deploy-nextjs skill, 'Process manager: systemd --user'),"
        echo "or unset process_manager to stay on pm2. Then re-deploy."
        exit 1
    fi
    systemctl --user restart "$UNIT"
    sleep 3
    if ! systemctl --user is-active "$UNIT" >/dev/null 2>&1; then
        echo "Error: $UNIT failed to become active after restart."
        systemctl --user status "$UNIT" --no-pager 2>&1 | head -20 || true
        exit 1
    fi
    echo "Done."
"#
        .to_string()
    } else {
        format!(
            r#"    start_fresh() {{
        if pm2 describe "$PM2_APP" > /dev/null 2>&1; then
            pm2 delete "$PM2_APP"
        fi
        if [ -f ecosystem.config.cjs ]; then
            pm2 start ecosystem.config.cjs --only "$PM2_APP" --env production
        elif [ -f ecosystem.config.js ]; then
            pm2 start ecosystem.config.js --only "$PM2_APP" --env production
        else
            NODE_ENV=production PORT={port} HOSTNAME=127.0.0.1 pm2 start node --name "$PM2_APP" -- server.js
        fi
    }}
    # The same process has to survive three seconds. pm2 reports a crash loop as
    # online between crashes, so its status alone says nothing.
    stays_up() {{
        for attempt in 1 2 3 4; do
            pid_before=$(pm2 pid "$PM2_APP" | tail -n 1)
            sleep 3
            pid_after=$(pm2 pid "$PM2_APP" | tail -n 1)
            case "$pid_before" in
                ''|0) ;;
                "$pid_after") return 0 ;;
            esac
        done
        return 1
    }}
    # The dump holds each app's environment, and pm2 creates it readable by all.
    save_processes() {{
        pm2 save
        for dump in "${{PM2_HOME:-$HOME/.pm2}}/dump.pm2" "${{PM2_HOME:-$HOME/.pm2}}/dump.pm2.bak"; do
            [ ! -f "$dump" ] || chmod 600 "$dump"
        done
    }}

    echo "Starting $PM2_APP with pm2..."
    if ! start_fresh || ! stays_up; then
        echo "Error: $PM2_APP did not stay up. Its last log lines:" >&2
        pm2 logs "$PM2_APP" --lines 20 --nostream >&2 || true
        restore_variables
        start_fresh || true
        save_processes
        echo "The previous environment variables are back. The new build stays in place." >&2
        exit 1
    fi
    save_processes
    if [ -n "$SMB_ECOSYSTEM_CHANGED" ]; then
        rm -f ecosystem.config.cjs.smbcloud.bak .smbcloud-env-keys.json.previous
    fi
    echo "Done."
"#
        )
    })
}

/// Deploys a Next.js SSR app using standalone output mode.
///
/// Requires `output: 'standalone'` in next.config.js. This produces a
/// self-contained `.next/standalone/` directory that includes only the
/// production Node.js dependencies needed to run the server — no
/// project-level `node_modules` upload required.
///
/// Steps:
///   1. `pnpm install --ignore-scripts`
///   2. `pnpm build`
///   3. POST deployment record as Started
///   4. rsync .next/standalone/  → server:path/          (server + bundled deps)
///   5. rsync .next/static/      → server:path/.next/static/  (static chunks)
///   6. rsync public/            → server:path/public/   (public assets)
///   7. SSH: restart the app — pm2 (default) or a git-owned systemd --user
///      service when `process_manager = "systemd"` (see `restart_stanza`)
///   8. PATCH deployment record as Done
pub async fn process_deploy_nextjs_ssr(env: Environment, config: Config) -> Result<CommandResult> {
    let source = config.project.source.as_deref().unwrap_or(".");
    let package_manager = config.project.package_manager.as_deref().unwrap_or("pnpm");

    let remote_path = config.project.path.as_deref().ok_or_else(|| {
        anyhow!(fail_message(
            "path not set in .smb/config.toml (e.g. path = \"apps/web/myapp\")"
        ))
    })?;

    let pm2_app = config.project.pm2_app.as_deref().ok_or_else(|| {
        anyhow!(fail_message(
            "pm2_app not set in .smb/config.toml (e.g. pm2_app = \"my-app\")"
        ))
    })?;

    // Built before anything is uploaded, so an unusable value stops the deploy early.
    let env_delivery = env_delivery_snippet(
        config.project.process_manager.as_deref(),
        pm2_app,
        config.project.pm2_env.as_ref(),
    )?;

    let access_token = crate::token::get_smb_token::get_smb_token(env)?;
    let user = me(env, client(), &access_token).await?;

    // Resolved before the build so an unsupported `rsync_host` fails fast.
    let rsync_host = crate::deploy::project_rsync_host(&config)?;

    // ── Step 1: pnpm install --ignore-scripts ────────────────────────────────

    let source_dir = std::path::Path::new(source);
    if !source_dir.exists() {
        return Err(anyhow!(fail_message(&format!(
            "Source path '{}' does not exist. Check the 'source' field in .smb/config.toml.",
            source
        ))));
    }

    let mut install_spinner = Spinner::new(
        Spinners::SimpleDotsScrolling,
        succeed_message(&format!("Installing dependencies in {}…", source)),
    );

    // Capture stdout/stderr so pnpm's output does not interleave with the
    // spinner animation. On failure the captured output is printed for the user.
    let mut install_command = Command::new(package_manager);
    install_command.args(["install", "--ignore-scripts"]);
    // With stdio captured pnpm has no TTY, so when it needs to recreate
    // node_modules (store or linker change) it aborts with
    // ERR_PNPM_ABORTED_REMOVE_MODULES_DIR_NO_TTY instead of prompting.
    // CI=true would also skip the prompt, but it turns on --frozen-lockfile.
    // Matching on the file stem also catches full paths and Windows `pnpm.cmd`.
    let is_pnpm = std::path::Path::new(package_manager)
        .file_stem()
        .is_some_and(|stem| stem.eq_ignore_ascii_case("pnpm"));
    if is_pnpm {
        install_command.arg("--config.confirm-modules-purge=false");
    }
    let install_output = install_command.current_dir(source).output().map_err(|e| {
        anyhow!(fail_message(&format!(
            "Failed to spawn '{} install': {}",
            package_manager, e
        )))
    })?;

    if !install_output.status.success() {
        install_spinner.stop_and_persist(&fail_symbol(), fail_message("Install failed."));
        let stderr = String::from_utf8_lossy(&install_output.stderr);
        let stdout = String::from_utf8_lossy(&install_output.stdout);
        let details = if !stderr.trim().is_empty() {
            stderr
        } else {
            stdout
        };
        if !details.trim().is_empty() {
            eprintln!("{}", details.trim());
        }
        return Err(anyhow!(fail_message(&format!(
            "'{} install --ignore-scripts' exited with status {}",
            package_manager, install_output.status
        ))));
    }

    install_spinner.stop_and_persist(
        &succeed_symbol(),
        succeed_message("Dependencies installed."),
    );

    // ── Step 2: pnpm build ───────────────────────────────────────────────────
    // No spinner — Next.js writes its own rich progress output to the terminal.
    // Blank lines before and after keep it visually separated from our log lines.

    println!();

    let build_status = Command::new(package_manager)
        .arg("build")
        .current_dir(source)
        .status()
        .map_err(|e| {
            anyhow!(fail_message(&format!(
                "Failed to spawn '{} build': {}",
                package_manager, e
            )))
        })?;

    println!();

    if !build_status.success() {
        return Err(anyhow!(fail_message(&format!(
            "'{} build' exited with status {}",
            package_manager, build_status
        ))));
    }

    println!(
        "{} {}",
        succeed_symbol(),
        succeed_message("Build complete.")
    );

    // ── Step 3: verify standalone output exists ──────────────────────────────
    //
    // If output: 'standalone' is missing from next.config.js the build
    // succeeds but .next/standalone/ is never created.

    let standalone_dir = format!("{}/.next/standalone", source);
    let standalone_path = std::path::Path::new(&standalone_dir);
    if !standalone_path.exists() {
        return Err(anyhow!(fail_message(
            ".next/standalone not found. Add `output: 'standalone'` to next.config.js and rebuild."
        )));
    }

    let runtime_subdir = if source != "." && standalone_path.join(source).join("server.js").exists()
    {
        Some(source.trim_end_matches('/').to_owned())
    } else {
        None
    };

    // ── Step 3b: prune dangling symlinks from the standalone tree ─────────────
    //
    // The standalone upload uses `rsync --copy-links` (see the Transfer for
    // `.next/standalone/`), which follows every symlink. pnpm can leave compat
    // symlinks whose target was never traced into the bundle; following one is
    // an IO error that makes rsync exit 23 and abort the whole deploy. Drop them
    // now — after the build, before upload — since they are not runtime files.
    match prune_dangling_symlinks(standalone_path) {
        Ok(0) => {}
        Ok(n) => println!(
            "{} {}",
            succeed_symbol(),
            succeed_message(&format!(
                "Pruned {} dangling symlink{} from .next/standalone before upload.",
                n,
                if n == 1 { "" } else { "s" }
            ))
        ),
        Err(e) => {
            return Err(anyhow!(fail_message(&format!(
                "Failed to prune dangling symlinks from .next/standalone: {}",
                e
            ))));
        }
    }

    // ── Step 4: record deployment as Started ─────────────────────────────────

    let deploy_ref = Utc::now().format("%Y%m%dT%H%M%SZ").to_string();

    let created_deployment = create_deployment(
        env,
        client(),
        &access_token,
        config.project.id,
        DeploymentPayload {
            commit_hash: deploy_ref.clone(),
            status: DeploymentStatus::Started,
            frontend_app_id: config.project.frontend_app_id.clone(),
        },
    )
    .await
    .ok();

    // ── Steps 5–7: rsync three items to the server ───────────────────────────
    //
    // Standalone mode produces everything needed to run the server:
    //
    //   .next/standalone/  — server.js + bundled production deps (no project node_modules upload)
    //   .next/static/      — client-side chunks (must be copied into standalone manually)
    //   public/            — static assets served directly by Next.js
    //
    // The static and public dirs must sit inside the standalone tree so
    // `node server.js` can find them at runtime.

    let home = dirs::home_dir().ok_or_else(|| anyhow!("Could not determine home directory"))?;
    let identity_file = home.join(".ssh").join(format!("id_{}@smbcloud", user.id));
    let identity_file_str = identity_file.to_string_lossy().into_owned();

    // Write pinned known_hosts once for all rsync calls.
    let mut known_hosts_file = NamedTempFile::new()
        .map_err(|e| anyhow!("Failed to create temp known_hosts file: {}", e))?;
    writeln!(known_hosts_file, "{}", known_hosts::for_host(&rsync_host))
        .map_err(|e| anyhow!("Failed to write known_hosts: {}", e))?;

    let ssh_command = format!(
        "ssh -i {identity} \
         -o StrictHostKeyChecking=yes \
         -o UserKnownHostsFile={known_hosts} \
         -o IdentitiesOnly=yes \
         -o PasswordAuthentication=no \
         -o BatchMode=yes",
        identity = identity_file_str,
        known_hosts = known_hosts_file.path().display(),
    );

    let remote_base = format!(
        "git@{}:{}",
        rsync_host,
        if remote_path.ends_with('/') {
            remote_path.to_owned()
        } else {
            format!("{}/", remote_path)
        }
    );

    struct Transfer {
        local_rel: &'static str,
        remote_rel: String,
        protect_runtime_files: bool,
        copy_links: bool,
    }

    let runtime_prefix = runtime_subdir
        .as_ref()
        .map(|path| format!("{}/", path))
        .unwrap_or_default();

    // Next.js copies the project's .env* files into .next/standalone/, so an
    // unfiltered upload would ship the developer's local (often development)
    // env straight into the production runtime directory — and `--delete`
    // would remove any operator-managed .env on the server. Env files are
    // excluded on both sides: local ones never upload, server ones survive
    // (rsync does not delete excluded destination files without
    // --delete-excluded). Runtime env is server-managed — ecosystem config or
    // a server-side .env. Anchored to the app roots so bundled node_modules
    // content is not affected.
    let env_file_excludes: Vec<String> = {
        let mut patterns = vec!["/.env*".to_string()];
        if !runtime_prefix.is_empty() {
            patterns.push(format!("/{}.env*", runtime_prefix));
        }
        patterns
    };

    let local_env_file = [
        format!("{}/.env", standalone_dir),
        format!("{}/{}.env", standalone_dir, runtime_prefix),
    ]
    .iter()
    .any(|path| std::path::Path::new(path).exists());
    if local_env_file {
        println!(
            "{} {}",
            succeed_symbol(),
            succeed_message(
                "Local .env* files found in the standalone build — not uploaded. \
                 Runtime env comes from the server (ecosystem config or server-side .env).",
            )
        );
    }

    // (local_source, remote_destination)
    // .next/standalone contents go to the root of remote_path.
    // .next/static and public go into the runtime directory that contains
    // server.js. When outputFileTracingRoot points above the app directory,
    // Next preserves the source path inside `.next/standalone/`.
    let transfers = vec![
        // standalone contents → remote root
        Transfer {
            local_rel: ".next/standalone/",
            remote_rel: String::new(),
            // pnpm leaves symlinked package entries in standalone output. The
            // server only receives this tree, so those symlinks must be
            // dereferenced during upload. Dangling links (targets never traced
            // into the bundle) are pruned in step 3b so this does not exit 23.
            copy_links: true,
            // The server copy of ecosystem.config.cjs (or .js) is operator-managed
            // runtime config and must survive deploys. Without this protection,
            // rsync `--delete` removes it because it does not exist in
            // .next/standalone/.
            protect_runtime_files: true,
        },
        // static chunks → runtime/.next/static/
        Transfer {
            local_rel: ".next/static/",
            remote_rel: format!("{}.next/static/", runtime_prefix),
            protect_runtime_files: false,
            copy_links: false,
        },
        // public assets → runtime/public/
        Transfer {
            local_rel: "public/",
            remote_rel: format!("{}public/", runtime_prefix),
            protect_runtime_files: false,
            copy_links: false,
        },
    ];

    let mut upload_spinner = Spinner::new(
        Spinners::Hamburger,
        succeed_message(&format!("Uploading to {}…", remote_path)),
    );

    for transfer in transfers {
        let local_path = format!("{}/{}", source, transfer.local_rel);
        let destination = format!("{}{}", remote_base, transfer.remote_rel);

        if !std::path::Path::new(&local_path).exists() {
            continue;
        }

        let mut rsync_args = vec!["-az".to_string(), "--delete".to_string()];

        if transfer.copy_links {
            rsync_args.push("--copy-links".to_string());
        }

        if transfer.protect_runtime_files {
            rsync_args.extend([
                "--exclude".to_string(),
                "ecosystem.config.js".to_string(),
                "--exclude".to_string(),
                "ecosystem.config.cjs".to_string(),
                "--exclude".to_string(),
                "logs/".to_string(),
            ]);
            for pattern in &env_file_excludes {
                rsync_args.extend(["--exclude".to_string(), pattern.clone()]);
            }
        }

        rsync_args.extend([
            "-e".to_string(),
            ssh_command.clone(),
            local_path.clone(),
            destination,
        ]);

        let output = Command::new("rsync")
            .args(&rsync_args)
            .output()
            .map_err(|e| anyhow!(fail_message(&format!("Failed to launch rsync: {}", e))))?;

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            upload_spinner.stop_and_persist(&fail_symbol(), fail_message("Upload failed."));
            mark_failed(
                &deploy_ref,
                &created_deployment,
                &config,
                env,
                &access_token,
            )
            .await;
            return Err(anyhow!(fail_message(&format!(
                "rsync of '{}' failed (status {}): {}",
                transfer.local_rel,
                output.status.code().unwrap_or(-1),
                stderr.trim()
            ))));
        }
    }

    // known_hosts_file must stay alive until all rsync calls complete.
    drop(known_hosts_file);

    upload_spinner.stop_and_persist(&succeed_symbol(), succeed_message("Upload complete."));

    // ── Step 8: SSH remote restart ───────────────────────────────────────────
    //
    // Runs the deployed app via pm2 inside the standalone directory.
    //
    // We always delete the existing pm2 process (if any) and start fresh. A
    // bare `pm2 restart` would re-execute the old command (e.g. `next start
    // --port XXXX` from a previous git-push deploy), which fails when the
    // working directory now contains standalone output instead of the full
    // Next.js build tree.
    //
    // If the server has an operator-managed ecosystem config (.cjs or .js),
    // prefer it as the source of truth for runtime env and pm2 settings. Otherwise fall back
    // to `node server.js` with the minimal inline env needed to bind the app.
    //
    // The port defaults to 3000 and can be overridden with `port = XXXX` in
    // .smb/config.toml — it must match the nginx upstream configuration.

    let port = config.project.port.unwrap_or(3000);
    let runtime_subdir_for_shell = runtime_subdir.clone().unwrap_or_default();

    // Written only when the host has no config file yet. The app's env vars are
    // not in it: `env_delivery` below adds the path of their file.
    let ecosystem_config_content = format!(
        r#"module.exports = {{
  apps: [
    {{
      name: "{pm2_app}",
      script: "server.js",
      cwd: "",  // filled at runtime via $APP_PATH
      env_production: {{
        NODE_ENV: "production",
        PORT: {port},
        HOSTNAME: "127.0.0.1",
      }},
    }},
  ],
}};
"#
    );

    // Runtime supervisor: pm2 (default) or a git-owned systemd --user service.
    let restart_stanza = restart_stanza(config.project.process_manager.as_deref(), port)?;

    let deploy_script = format!(
        r#"set -e
    APP_PATH="{remote_path}"
    PM2_APP="{pm2_app}"
    RUNTIME_SUBDIR="{runtime_subdir}"

    case "$APP_PATH" in
        /*) ;;
        *) APP_PATH="$HOME/$APP_PATH" ;;
    esac

    if [ ! -d "$APP_PATH" ]; then
        echo "Error: $APP_PATH is not a directory."
        exit 1
    fi

    cd "$APP_PATH"
    mkdir -p logs

    # Migrate legacy ecosystem.config.js to .cjs so it works when
    # package.json has "type": "module".
    if [ -f ecosystem.config.js ] && [ ! -f ecosystem.config.cjs ]; then
        mv ecosystem.config.js ecosystem.config.cjs
    fi

    # Write ecosystem.config.cjs from smbCloud server config if none exists yet.
    if [ ! -f ecosystem.config.cjs ] && [ ! -f ecosystem.config.js ]; then
        cat > ecosystem.config.cjs << 'ECOSYSTEM_EOF'
{ecosystem_config}
ECOSYSTEM_EOF
        # Patch the cwd field to the actual runtime path
        node --input-type=commonjs -e "
          var fs = require('fs');
          var src = fs.readFileSync('ecosystem.config.cjs', 'utf8');
          src = src.replace('cwd: \"\"', 'cwd: \"' + process.argv[1] + '\"');
          fs.writeFileSync('ecosystem.config.cjs', src);
        " "$APP_PATH" 2>/dev/null || true
    fi

    {env_delivery}
    # The monorepo root package.json may declare "type": "module", which
    # Next.js copies into .next/standalone/. Standalone server.js and our
    # shims use require() (CJS). Strip the field so Node treats .js as CJS.
    if [ -f package.json ] && grep -q '"type"' package.json; then
        node --input-type=commonjs -e "
          var fs = require('fs');
          var p = JSON.parse(fs.readFileSync('package.json','utf8'));
          delete p.type;
          fs.writeFileSync('package.json', JSON.stringify(p,null,2)+'\\n');
        " 2>/dev/null || sed -i '"'"'"type".*"module"'"'d' package.json
    fi

    # pnpm standalone output buries peer deps inside node_modules/.pnpm/
    # without the top-level symlinks Node needs for require.resolve().
    # First mirror pnpm's own virtual node_modules directory when it exists —
    # this preserves the exact version selection pnpm already resolved, which is
    # especially important for scoped packages like @swc/helpers.
    # Then fall back to scanning individual .pnpm store entries for anything the
    # virtual directory did not expose.
    if [ -d "node_modules/.pnpm/node_modules" ]; then
        for pkg_path in node_modules/.pnpm/node_modules/*; do
            [ -e "$pkg_path" ] || continue
            pkg_name=$(basename "$pkg_path")
            if [ "${{pkg_name:0:1}}" = "@" ] && [ -d "$pkg_path" ]; then
                mkdir -p "node_modules/$pkg_name"
                for sub_path in "$pkg_path"/*; do
                    [ -e "$sub_path" ] || continue
                    sub_name=$(basename "$sub_path")
                    rm -rf "node_modules/$pkg_name/$sub_name"
                    ln -sfn "$APP_PATH/$sub_path" "node_modules/$pkg_name/$sub_name"
                done
            else
                rm -rf "node_modules/$pkg_name"
                ln -sfn "$APP_PATH/$pkg_path" "node_modules/$pkg_name"
            fi
        done
    fi

    if [ -d "node_modules/.pnpm" ]; then
        find node_modules/.pnpm -mindepth 2 -maxdepth 2 -type d -name "node_modules" 2>/dev/null | while read pnpm_nm; do
            for pkg_path in "$pnpm_nm"/*; do
                [ -e "$pkg_path" ] || continue
                pkg_name=$(basename "$pkg_path")
                if [ "${{pkg_name:0:1}}" = "@" ] && [ -d "$pkg_path" ]; then
                    mkdir -p "node_modules/$pkg_name"
                    for sub_path in "$pkg_path"/*; do
                        [ -e "$sub_path" ] || continue
                        sub_name=$(basename "$sub_path")
                        # Count files in this .pnpm store entry.
                        entry_files=$(find "$sub_path" -maxdepth 2 -type f 2>/dev/null | wc -l | tr -d ' ')
                        existing="node_modules/$pkg_name/$sub_name"
                        if [ -e "$existing" ]; then
                            # Only replace if existing has fewer files than the .pnpm store entry.
                            existing_files=$(find "$existing" -maxdepth 2 -type f 2>/dev/null | wc -l | tr -d ' ')
                            if [ "$entry_files" -gt "$existing_files" ]; then
                                rm -rf "$existing"
                                ln -sfn "$APP_PATH/$sub_path" "$existing"
                            fi
                        else
                            ln -sfn "$APP_PATH/$sub_path" "$existing"
                        fi
                    done
                else
                    if [ -e "node_modules/$pkg_name" ]; then
                        continue
                    fi
                    ln -sfn "$APP_PATH/$pkg_path" "node_modules/$pkg_name"
                fi
            done
        done
    fi

    if [ -n "$RUNTIME_SUBDIR" ]; then
        cat > server.js <<EOF
import("./$RUNTIME_SUBDIR/server.js").catch(function(e){{console.error(e);process.exit(1)}})
EOF
    fi

    # Backward compatibility: older operator-managed ecosystem config files
    # may still point PM2 at `server.js` or `.next/standalone/server.js` in the
    # app root even when standalone preserves the source path inside `web/`.
    mkdir -p .next/standalone
    rm -rf .next/standalone/node_modules
    ln -sfn ../../node_modules .next/standalone/node_modules

    if [ -n "$RUNTIME_SUBDIR" ]; then
        cat > .next/standalone/server.js <<EOF
import("../../$RUNTIME_SUBDIR/server.js").catch(function(e){{console.error(e);process.exit(1)}})
EOF
    else
        ln -sfn ../../server.js .next/standalone/server.js
    fi

{restart}    "#,
        remote_path = remote_path,
        pm2_app = pm2_app,
        runtime_subdir = runtime_subdir_for_shell,
        restart = restart_stanza,
        ecosystem_config = ecosystem_config_content,
        env_delivery = env_delivery,
    );

    let mut restart_spinner = Spinner::new(
        Spinners::SimpleDotsScrolling,
        succeed_message(&format!("Restarting {} on server…", pm2_app)),
    );

    // Fresh known_hosts file for the SSH exec (previous one was dropped).
    let mut ssh_known_hosts_file = NamedTempFile::new()
        .map_err(|e| anyhow!("Failed to create temp known_hosts file: {}", e))?;
    writeln!(
        ssh_known_hosts_file,
        "{}",
        known_hosts::for_host(&rsync_host)
    )
    .map_err(|e| anyhow!("Failed to write known_hosts: {}", e))?;

    let mut child = Command::new("ssh")
        .args([
            "-i",
            &identity_file_str,
            "-o",
            "StrictHostKeyChecking=yes",
            "-o",
            &format!(
                "UserKnownHostsFile={}",
                ssh_known_hosts_file.path().display()
            ),
            "-o",
            "IdentitiesOnly=yes",
            "-o",
            "PasswordAuthentication=no",
            "-o",
            "BatchMode=yes",
            &format!("git@{}", rsync_host),
            "bash -s",
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| anyhow!(fail_message(&format!("Failed to spawn SSH: {}", e))))?;

    if let Some(mut stdin) = child.stdin.take() {
        stdin
            .write_all(deploy_script.as_bytes())
            .map_err(|e| anyhow!("Failed to write deploy script to SSH stdin: {}", e))?;
    }

    // stdin was dropped at the end of the if-let block above, sending EOF to
    // remote bash. wait_with_output() reads stdout/stderr then waits for exit.
    let ssh_output = child
        .wait_with_output()
        .map_err(|e| anyhow!("Failed to wait for SSH process: {}", e))?;

    drop(ssh_known_hosts_file);

    if !ssh_output.status.success() {
        restart_spinner.stop_and_persist(&fail_symbol(), fail_message("Remote restart failed."));
        let stderr = String::from_utf8_lossy(&ssh_output.stderr);
        let stdout = String::from_utf8_lossy(&ssh_output.stdout);
        let details = if !stderr.trim().is_empty() {
            stderr
        } else {
            stdout
        };
        if !details.trim().is_empty() {
            eprintln!("{}", details.trim());
        }
        mark_failed(
            &deploy_ref,
            &created_deployment,
            &config,
            env,
            &access_token,
        )
        .await;
        return Err(anyhow!(fail_message(&format!(
            "SSH deploy script exited with status {}",
            ssh_output.status
        ))));
    }

    restart_spinner.stop_and_persist(
        &succeed_symbol(),
        succeed_message(&format!("{} restarted.", pm2_app)),
    );

    // ── Step 9: mark deployment as Done ──────────────────────────────────────

    if let Some(ref deployment) = created_deployment {
        match update(
            env,
            client(),
            access_token,
            config.project.id,
            deployment.id,
            DeploymentPayload {
                commit_hash: deploy_ref,
                status: DeploymentStatus::Done,
                frontend_app_id: config.project.frontend_app_id.clone(),
            },
        )
        .await
        {
            Ok(_) => println!("App is running {}", succeed_symbol()),
            Err(e) => eprintln!("Error updating deployment status to Done: {}", e),
        }
    }

    Ok(CommandResult {
        spinner: Spinner::new(Spinners::Hamburger, String::new()),
        symbol: succeed_symbol(),
        msg: succeed_message("Deployment complete."),
    })
}

/// Mark the in-flight deployment record as Failed.
/// Called on any early-return error path so the dashboard reflects reality.
pub(super) async fn mark_failed(
    deploy_ref: &str,
    created_deployment: &Option<smbcloud_model::project::Deployment>,
    config: &Config,
    env: Environment,
    access_token: &str,
) {
    if let Some(ref deployment) = created_deployment {
        let _ = update(
            env,
            client(),
            access_token.to_owned(),
            config.project.id,
            deployment.id,
            DeploymentPayload {
                commit_hash: deploy_ref.to_owned(),
                status: DeploymentStatus::Failed,
                frontend_app_id: config.project.frontend_app_id.clone(),
            },
        )
        .await;
    }
}

#[cfg(all(test, unix))]
mod tests {
    use {
        super::{env_delivery_snippet, prune_dangling_symlinks, restart_stanza},
        serde_json::{json, Value},
        std::{collections::HashMap, os::unix::fs::symlink, path::Path, process::Command},
        tempfile::tempdir,
    };

    /// Mirrors the real failure: a pnpm compat link points at a version dir that
    /// was never traced into the bundle, so it dangles and must be pruned, while
    /// a valid link and real files are left untouched.
    #[test]
    fn prunes_dangling_but_keeps_valid_links_and_files() {
        let root = tempdir().unwrap();
        let base = root.path();

        // Nested real dir mirroring node_modules/.pnpm/node_modules/
        let nm = base.join("node_modules/.pnpm/node_modules");
        std::fs::create_dir_all(&nm).unwrap();

        // A traced package dir + a valid symlink to it.
        let real_pkg = base.join("node_modules/.pnpm/semver@7.7.3/node_modules/semver");
        std::fs::create_dir_all(&real_pkg).unwrap();
        std::fs::write(real_pkg.join("index.js"), "module.exports = {}").unwrap();
        let valid_link = nm.join("valid");
        symlink("../semver@7.7.3/node_modules/semver", &valid_link).unwrap();

        // The dangling compat link: target version was never written.
        let dangling = nm.join("semver");
        symlink("../semver@6.3.1/node_modules/semver", &dangling).unwrap();

        // A plain file that must survive.
        let keeper = base.join("server.js");
        std::fs::write(&keeper, "// server").unwrap();

        let removed = prune_dangling_symlinks(base).unwrap();

        assert_eq!(removed, 1, "exactly the dangling link should be removed");
        assert!(!dangling.exists(), "dangling link is gone");
        assert!(
            std::fs::symlink_metadata(&valid_link).is_ok(),
            "valid link is preserved"
        );
        assert!(keeper.exists(), "real files are untouched");
    }

    #[test]
    fn clean_tree_removes_nothing() {
        let root = tempdir().unwrap();
        std::fs::create_dir_all(root.path().join("a/b")).unwrap();
        std::fs::write(root.path().join("a/b/f.txt"), "x").unwrap();
        assert_eq!(prune_dangling_symlinks(root.path()).unwrap(), 0);
    }

    /// A valid symlink *to a directory* is treated as a leaf and never followed.
    /// The link here points back at the walk root, so following it would recurse
    /// forever; terminating (and leaving the link in place) proves it is not
    /// followed — the same property that keeps pnpm's symlink graph cycle-free.
    #[test]
    fn does_not_follow_valid_directory_symlink() {
        let root = tempdir().unwrap();
        let base = root.path();

        std::fs::write(base.join("server.js"), "// server").unwrap();
        // A valid directory symlink that points back at the root: following it
        // would loop. `read_dir` reports it as a symlink, so the leaf branch
        // keeps it without descending.
        let dir_link = base.join("cycle");
        symlink(".", &dir_link).unwrap();

        let removed = prune_dangling_symlinks(base).unwrap();

        assert_eq!(removed, 0, "no dangling links, nothing removed");
        assert!(
            std::fs::symlink_metadata(&dir_link).is_ok(),
            "the valid directory symlink itself is preserved"
        );
    }

    /// The walk root being a dangling symlink is handled by the top-level branch:
    /// it is removed and counted.
    #[test]
    fn dangling_symlink_at_root_is_removed() {
        let root = tempdir().unwrap();
        let link = root.path().join("root_link");
        symlink("./missing_target", &link).unwrap();

        assert_eq!(prune_dangling_symlinks(&link).unwrap(), 1);
        assert!(
            std::fs::symlink_metadata(&link).is_err(),
            "the dangling root symlink is gone"
        );
    }

    #[test]
    fn restart_stanza_defaults_to_pm2() {
        for pm in [None, Some(""), Some("pm2"), Some("PM2"), Some(" pm2 ")] {
            let s = restart_stanza(pm, 3025).expect("pm2 selector is valid");
            assert!(s.contains("pm2 start"), "pm={pm:?} should use pm2");
            assert!(s.contains("PORT=3025"), "pm={pm:?} injects the port");
            assert!(!s.contains("systemctl"), "pm={pm:?} must not touch systemd");
        }
    }

    /// An unrecognized supervisor must abort the deploy, not quietly run pm2
    /// alongside a systemd-owned process and fight over the port.
    #[test]
    fn restart_stanza_rejects_unknown_process_manager() {
        for pm in ["system", "systemctl", "supervisord", "PM3"] {
            let err = restart_stanza(Some(pm), 3025)
                .expect_err("unknown process_manager must be rejected");
            let msg = err.to_string();
            assert!(msg.contains(pm), "error names the offending value: {msg}");
            assert!(msg.contains("systemd"), "error lists valid options: {msg}");
        }
    }

    #[test]
    fn restart_stanza_systemd_uses_user_unit_no_sudo() {
        let s = restart_stanza(Some("systemd"), 3025).expect("systemd selector is valid");
        assert!(s.contains("systemctl --user restart \"$UNIT\""));
        assert!(s.contains("UNIT=\"$PM2_APP.service\""));
        assert!(s.contains("XDG_RUNTIME_DIR=\"/run/user/$(id -u)\""));
        // No sudo (git drives its own user manager) and no pm2 fallback.
        assert!(!s.contains("sudo"), "must not require sudo");
        assert!(!s.contains("pm2 "), "systemd path must not call pm2");
        // Case-insensitive selector.
        assert_eq!(s, restart_stanza(Some("SystemD"), 3025).unwrap());
    }

    // ── Env var delivery ─────────────────────────────────────────────────────
    //
    // These run the generated shell under real bash and node, since the point
    // is what lands on the host and what the app then sees.

    const HAND_FILE: &str = r#"module.exports = {
  apps: [
    { name: "web", script: "server.js", cwd: "/srv/web",
      env_production: { NODE_ENV: "production", PORT: 3026, HAND_KEPT: "mine", OLD: "x" } },
    { name: "other", script: "o.js", env_production: { UNTOUCHED: "1" } },
  ],
};
"#;

    fn have_bash_and_node() -> bool {
        ["bash", "node"].iter().all(|bin| {
            Command::new(bin)
                .arg("--version")
                .output()
                .map(|o| o.status.success())
                .unwrap_or(false)
        })
    }

    fn vars(pairs: &[(&str, Value)]) -> HashMap<String, Value> {
        pairs
            .iter()
            .map(|(k, v)| (k.to_string(), v.clone()))
            .collect()
    }

    /// A home with an app folder in it, and the script of one deploy run there.
    struct Host {
        home: tempfile::TempDir,
    }

    impl Host {
        fn new(ecosystem: &str) -> Self {
            let host = Self {
                home: tempdir().unwrap(),
            };
            std::fs::create_dir(host.app()).unwrap();
            std::fs::write(host.config(), ecosystem).unwrap();
            host
        }

        fn app(&self) -> std::path::PathBuf {
            self.home.path().join("app")
        }

        fn config(&self) -> std::path::PathBuf {
            self.app().join("ecosystem.config.cjs")
        }

        fn env_file(&self) -> std::path::PathBuf {
            self.home.path().join(".smbcloud/env/web.env")
        }

        fn deliver(
            &self,
            env: Option<&HashMap<String, Value>>,
            rest: &str,
        ) -> std::process::Output {
            let delivery = env_delivery_snippet(None, "web", env).unwrap();
            Command::new("bash")
                .arg("-c")
                .arg(format!("set -e\nPM2_APP=\"web\"\n{delivery}\n{rest}"))
                .current_dir(self.app())
                .env("HOME", self.home.path())
                .output()
                .unwrap()
        }

        fn deliver_ok(&self, env: &HashMap<String, Value>) {
            let out = self.deliver(Some(env), "");
            assert!(
                out.status.success(),
                "{}",
                String::from_utf8_lossy(&out.stderr)
            );
        }

        /// The app's entry, as the host's pm2 would load it.
        fn entry(&self, app: &str) -> Value {
            let out = Command::new("node")
                .arg("-e")
                .arg(format!(
                    "var c=require('./ecosystem.config.cjs');\
                     console.log(JSON.stringify((c.apps||c).find(a=>a.name==='{app}')))"
                ))
                .current_dir(self.app())
                .output()
                .unwrap();
            serde_json::from_slice(&out.stdout)
                .unwrap_or_else(|_| panic!("{}", String::from_utf8_lossy(&out.stderr)))
        }

        /// What the app sees when started with the flags pm2 would pass.
        fn seen_by_the_app(&self, name: &str) -> Value {
            let entry = self.entry("web");
            let flags = ["node_args", "interpreter_args", "args"]
                .iter()
                .filter_map(|field| match entry.get(*field) {
                    Some(Value::Array(list)) => Some(
                        list.iter()
                            .filter_map(Value::as_str)
                            .map(str::to_owned)
                            .collect::<Vec<_>>(),
                    ),
                    Some(Value::String(text)) => {
                        Some(text.split(' ').map(str::to_owned).collect::<Vec<_>>())
                    }
                    _ => None,
                })
                .flatten()
                .filter(|flag| flag.starts_with("--env-file="));
            let mut command = Command::new("node");
            command
                .args(flags)
                .args(["-p", &format!("JSON.stringify(process.env.{name} ?? null)")]);
            for block in ["env", "env_production"] {
                if let Some(Value::Object(block)) = entry.get(block) {
                    for (key, value) in block {
                        command.env(key, value.as_str().map_or(value.to_string(), str::to_owned));
                    }
                }
            }
            let out = command.output().unwrap();
            serde_json::from_slice(&out.stdout)
                .unwrap_or_else(|_| panic!("{}", String::from_utf8_lossy(&out.stderr)))
        }
    }

    #[cfg(unix)]
    fn mode(path: &Path) -> u32 {
        use std::os::unix::fs::PermissionsExt;
        std::fs::metadata(path).unwrap().permissions().mode() & 0o777
    }

    #[test]
    fn values_reach_the_app_and_never_the_ecosystem_file() {
        if !have_bash_and_node() {
            return;
        }
        let host = Host::new(HAND_FILE);
        let pem = "-----BEGIN-----\nabc\n-----END-----";
        host.deliver_ok(&vars(&[
            ("SECRET", json!("hunter2 $HOME `id`")),
            ("N", json!(5)),
            ("PEM", json!(pem)),
        ]));

        assert_eq!(host.seen_by_the_app("SECRET"), "hunter2 $HOME `id`");
        assert_eq!(host.seen_by_the_app("N"), "5");
        assert_eq!(host.seen_by_the_app("PEM"), pem);
        assert_eq!(host.seen_by_the_app("HAND_KEPT"), "mine");
        assert_eq!(
            host.entry("other")["env_production"],
            json!({"UNTOUCHED": "1"})
        );
        for entry in std::fs::read_dir(host.app()).unwrap() {
            let text = std::fs::read_to_string(entry.unwrap().path()).unwrap();
            assert!(!text.contains("hunter2"));
        }
        #[cfg(unix)]
        for path in [host.config(), host.env_file()] {
            assert_eq!(mode(&path), 0o600, "{}", path.display());
        }
    }

    /// An earlier version wrote the values into the ecosystem file. They have to
    /// leave it, or they would win over the env file.
    #[test]
    fn values_an_earlier_deploy_left_in_the_file_are_replaced() {
        if !have_bash_and_node() {
            return;
        }
        let host = Host::new(HAND_FILE);
        std::fs::write(
            host.app().join(".smbcloud-env-keys.json"),
            r#"["OLD","constructor"]"#,
        )
        .unwrap();
        host.deliver_ok(&vars(&[("HAND_KEPT", json!("from the console"))]));
        assert_eq!(host.seen_by_the_app("HAND_KEPT"), "from the console");
        assert_eq!(host.seen_by_the_app("OLD"), Value::Null);
        let sidecar = std::fs::read_to_string(host.app().join(".smbcloud-env-keys.json")).unwrap();
        assert_eq!(sidecar.trim(), r#"["HAND_KEPT"]"#);
    }

    #[test]
    fn deleting_the_last_variable_takes_the_flag_away() {
        if !have_bash_and_node() {
            return;
        }
        let host = Host::new(HAND_FILE);
        host.deliver_ok(&vars(&[("A", json!("1"))]));
        host.deliver_ok(&vars(&[("A", json!("2"))]));
        assert_eq!(
            host.entry("web")["node_args"]
                .as_str()
                .unwrap()
                .matches("--env-file")
                .count(),
            1
        );
        assert_eq!(host.seen_by_the_app("A"), "2");
        host.deliver_ok(&vars(&[]));
        assert!(host.entry("web").get("node_args").is_none());
        assert_eq!(host.seen_by_the_app("A"), Value::Null);
        assert_eq!(host.seen_by_the_app("HAND_KEPT"), "mine");
    }

    #[test]
    fn no_map_and_an_empty_first_map_leave_the_config_alone() {
        if !have_bash_and_node() {
            return;
        }
        let host = Host::new(HAND_FILE);
        assert!(host.deliver(None, "").status.success());
        host.deliver_ok(&vars(&[]));
        assert_eq!(std::fs::read_to_string(host.config()).unwrap(), HAND_FILE);
        assert!(!host.env_file().exists());
        assert!(!host.app().join(".smbcloud-env-keys.json").exists());
    }

    #[test]
    fn a_later_failure_puts_everything_back() {
        if !have_bash_and_node() {
            return;
        }
        let host = Host::new(HAND_FILE);
        host.deliver_ok(&vars(&[("A", json!("1"))]));
        let before = std::fs::read_to_string(host.config()).unwrap();
        let out = host.deliver(Some(&vars(&[("B", json!("2"))])), "false");
        assert!(!out.status.success());
        assert_eq!(std::fs::read_to_string(host.config()).unwrap(), before);
        assert_eq!(host.seen_by_the_app("A"), "1");
        assert_eq!(host.seen_by_the_app("B"), Value::Null);
        assert!(
            std::fs::read_to_string(host.app().join(".smbcloud-env-keys.json"))
                .unwrap()
                .contains("\"A\"")
        );
    }

    /// pm2 ignores `node_args` when the script is the node binary itself, so
    /// there the flag goes in front of the other arguments.
    #[test]
    fn the_flag_goes_where_pm2_passes_it_to_node() {
        if !have_bash_and_node() {
            return;
        }
        let shapes = [
            (r#"script: "/opt/node/bin/node", args: "server.js""#, "args"),
            (
                r#"script: "node", interpreter: "none", args: ["server.js"]"#,
                "args",
            ),
            (
                r#"script: "server.js", node_args: "--max-old-space-size=512""#,
                "node_args",
            ),
            (
                r#"script: "server.js", interpreter_args: ["--trace-warnings"]"#,
                "interpreter_args",
            ),
            (
                r#"script: "./dist/server.mjs", interpreter: "/opt/bin/node""#,
                "node_args",
            ),
        ];
        for (shape, field) in shapes {
            let host = Host::new(&format!("module.exports = [{{ name: 'web', {shape} }}];\n"));
            host.deliver_ok(&vars(&[("A", json!("1"))]));
            let entry = host.entry("web");
            let first = match &entry[field] {
                Value::Array(list) => list[0].clone(),
                Value::String(text) => json!(text.split(' ').next().unwrap()),
                other => panic!("{shape}: {other}"),
            };
            assert_eq!(
                first,
                json!(format!("--env-file={}", host.env_file().display())),
                "{shape}"
            );
            assert_eq!(host.seen_by_the_app("A"), "1", "{shape}");
        }
    }

    #[test]
    fn a_config_it_cannot_use_stops_the_deploy_and_changes_nothing() {
        if !have_bash_and_node() {
            return;
        }
        for (ecosystem, expected) in [
            (
                "module.exports = { apps: [{ name: 'else' }] };\n",
                "no app named web",
            ),
            (
                "module.exports = [{ name: 'web', script: 'npm', args: 'start' }];\n",
                "not started with node",
            ),
            (
                "module.exports = [{ name: 'web', script: 'server.js', f: () => 1 }];\n",
                "contains functions",
            ),
        ] {
            let host = Host::new(ecosystem);
            let out = host.deliver(Some(&vars(&[("K", json!("v"))])), "");
            assert!(!out.status.success());
            let message = String::from_utf8_lossy(&out.stderr).into_owned();
            assert!(message.contains(expected), "{message}");
            assert_eq!(std::fs::read_to_string(host.config()).unwrap(), ecosystem);
        }
    }

    #[test]
    fn the_deploy_owned_keys_are_never_delivered() {
        if !have_bash_and_node() {
            return;
        }
        let host = Host::new(HAND_FILE);
        host.deliver_ok(&vars(&[("PORT", json!("1")), ("K", json!("v"))]));
        assert_eq!(host.seen_by_the_app("PORT"), "3026");
        assert_eq!(host.seen_by_the_app("K"), "v");
    }

    /// pm2 passes the deploy shell's environment on to the app.
    #[test]
    fn a_name_the_login_profile_exports_does_not_win() {
        if !have_bash_and_node() {
            return;
        }
        let host = Host::new(HAND_FILE);
        let env = vars(&[("SECRET", json!("ours"))]);
        let delivery = env_delivery_snippet(None, "web", Some(&env)).unwrap();
        let out = Command::new("bash")
            .arg("-c")
            .arg(format!(
                "set -e\nPM2_APP=web\n{delivery}\nnode \"--env-file=$SMB_ENV_FILE\" \
                 -p 'process.env.SECRET + process.env.KEPT'"
            ))
            .current_dir(host.app())
            .env("HOME", host.home.path())
            .env("SECRET", "from the profile")
            .env("KEPT", " kept")
            .output()
            .unwrap();
        assert_eq!(String::from_utf8_lossy(&out.stdout).trim(), "ours kept");
    }

    #[test]
    fn systemd_gets_a_drop_in_and_no_pm2_config() {
        let env = vars(&[("SECRET", json!("hunter2"))]);
        let script = env_delivery_snippet(Some("systemd"), "web", Some(&env)).unwrap();
        assert!(script.contains("smbcloud-env.conf"));
        assert!(script.contains("|| restore_env' EXIT"));
        assert!(!script.contains("ecosystem"));
        assert!(!script.contains("hunter2"));
    }

    #[test]
    fn a_failed_start_brings_the_previous_variables_back_before_it_exits() {
        let script = restart_stanza(None, 3000).unwrap();
        let failure = script.split("did not stay up").nth(1).unwrap();
        let restored = failure.find("restore_variables").unwrap();
        let started = failure.find("start_fresh").unwrap();
        let exited = failure.find("exit 1").unwrap();
        assert!(restored < started && started < exited);
        assert!(script.contains(r#"chmod 600 "$dump""#));
    }
}
