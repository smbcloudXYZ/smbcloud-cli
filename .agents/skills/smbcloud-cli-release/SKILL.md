---
name: smbcloud-cli-release
description: Use when building, packaging, or releasing smbCloud CLI binaries through npm, PyPI, or GitHub Actions CI/CD. Covers the Rust binary release source of truth, the npm wrapper and platform packages, the PyPI `maturin` package under `packaging/pypi/smbcloud-cli/`, local publishing with `uv tool install maturin`, and fixes to `.github/workflows/release-npm.yml` or `.github/workflows/release-pypi.yml`. Also use when asked whether a release is done, finished or complete, or what is left after tagging, including the manual OpenAI plugin upload.
---

# smbcloud CLI Release

Use this skill when work touches any part of the smbCloud CLI distribution flow:

- local npm release for `smbcloud-cli`
- local PyPI release for `smbcloud-cli`
- GitHub Actions npm release automation
- GitHub Actions PyPI release automation
- Rust binary packaging into npm platform packages or PyPI wheels
- release failures caused by macOS cross-compilation, missing package metadata, npm 2FA, or PyPI trusted publishing setup
- checking that a release is finished (see Definition of done)

## Source of truth

Use these files as the release source of truth:

- Rust crate version and binary name: `crates/cli/Cargo.toml`
- Workspace crate dependency versions: `Cargo.toml` under `[workspace.dependencies]`
- SDK WASM crate version: `crates/smbcloud-auth-sdk-wasm/Cargo.toml`
- SDK npm package version: `sdk/npm/smbcloud-auth/package.json`
- SDK npm build script: `sdk/npm/smbcloud-auth/prepare-package.mjs`
- npm release workflow: `.github/workflows/release-npm.yml`
- PyPI release workflow: `.github/workflows/release-pypi.yml`
- npm platform package generator: `packaging/npm/scripts/render-platform-package.cjs`
- npm wrapper package generator: `packaging/npm/scripts/render-main-package.cjs`
- npm wrapper launcher: `packaging/npm/smbcloud-cli/src/index.ts`
- npm wrapper committed package metadata: `packaging/npm/smbcloud-cli/package.json`
- npm wrapper committed lockfile: `packaging/npm/smbcloud-cli/package-lock.json`
- PyPI package metadata: `packaging/pypi/smbcloud-cli/pyproject.toml`
- PyPI package README: `packaging/pypi/smbcloud-cli/README.md`
- SDK PyPI package metadata: `sdk/python/pyproject.toml`
- SDK Ruby gem auth version: `sdk/gems/auth/lib/auth/version.rb`
- SDK Ruby gem auth native extension: `sdk/gems/auth/ext/auth/Cargo.toml`
- SDK Ruby gem model version: `sdk/gems/model/lib/model/version.rb`
- SDK Ruby gem model native extension: `sdk/gems/model/ext/model/Cargo.toml`
- SDK Ruby gem email version: `sdk/gems/email/lib/email/version.rb`
- SDK Ruby gem email native extension: `sdk/gems/email/ext/email/Cargo.toml`

## Version sync rules

The SDK npm package `@smbcloud/sdk-auth` must have its version in `sdk/npm/smbcloud-auth/package.json` match the version in `crates/smbcloud-auth-sdk-wasm/Cargo.toml` exactly. The `prepare-package.mjs` script enforces this at build time and will fail CI if they diverge.

When bumping workspace crate versions for a release, also update the version constraints in the root `Cargo.toml` under `[workspace.dependencies]` so every `smbcloud-*` path dependency points at the same release version.

When bumping workspace crate versions for a release, always update `sdk/npm/smbcloud-auth/package.json` in the same commit.

The Claude plugin manifest `packaging/claude/smbcloud/.claude-plugin/plugin.json` carries the release version too. `scripts/sync-release-version.mjs` updates it and `scripts/check-release-versions.mjs` checks it. The plugin directory tracks `main` and only publishes an update when that `version` goes up, so there is no release workflow for it. See `docs/claude-plugin.md`.

The OpenAI plugin manifest `packaging/openai/smbcloud/plugin.json` is synced the same way. OpenAI takes a ZIP upload rather than following a branch, and has no upload API. The release workflow attaches the ZIP to the GitHub release and, when the listing (not just the version) changed, opens an "Upload OpenAI plugin <tag>" issue; a person then uploads it at platform.openai.com/plugins. Hosted MCP server changes need no upload. See `docs/openai-plugin.md`.

The npm wrapper package is generated, but its checked-in files still need to match the release version before tagging:

- rerender `packaging/npm/smbcloud-cli/package.json` with `node ../scripts/render-main-package.cjs ./package.json <version>`
- refresh `packaging/npm/smbcloud-cli/package-lock.json` with `npm install`
- commit both files so CI and local packaging agree on the wrapper version and optional dependency versions

The same applies to the Ruby gems in `sdk/gems/`. For each gem (`auth`, `model`, `email`):

- `lib/<gem>/version.rb` — the gem version constant
- `ext/<gem>/Cargo.toml` — the native extension crate version AND the `smbcloud-*` dependency version constraints (e.g. `"0.3"` → `"0.4"`)
- Regenerate `Cargo.lock` with `cargo generate-lockfile` and `Gemfile.lock` with `bundle lock` inside the gem directory

## Branches and releases

Branch roles:

- `main` is the default branch. Every release tag lives on a `main` commit. It receives
  release merges (see below) and patch merges, never feature work directly.
- `development` is the integration branch. Feature and release branches start from it and
  their pull requests target it.
- `feature/<slug>` holds day-to-day feature work. `fix/<slug>` holds small fixes and
  patches, and branches off `main`.
- `release/v<version>` holds a single release. `make patch|minor|major|custom` only runs
  on these branches.

Never prepare a release directly on `development` or `main`, and never tag on a
`release/*` or feature branch. The release-prep commits (version bump, lockfiles,
generated metadata) are reviewed and run through CI on their own branch first, and
downstream workflows dispatch from the tag ref, so the tagged commit must contain every
intended change.

### Feature flow

1. `git checkout development && git pull && git checkout -b feature/<slug>`.
2. Open the pull request against `development`.

### Before any release

The Claude plugin directory tracks `main`, so every release sends it a new version.

- Never hold a CLI release for the directory's review or for an open appeal, even
  though a new version closes the appeal.
- The directory refuses a version whose images differ from the live one. Its listing
  then stays on the last approved version. Mention it and carry on. See "What the
  directory checks" in `docs/claude-plugin.md`.

### Minor or major release

1. Branch off an up-to-date `development`:
   `git checkout development && git pull && git checkout -b release/v<version>`.
2. Prepare the release: `make minor|major|custom VERSION=<version>` (see the version-sync
   rules above; `make` commits `Release <version>` on the branch). Run it through `rv`
   if the Ruby gem lockfiles are regenerated: `rv run make minor`.
3. Push the branch and open a pull request into `development`. Let CI run.
4. **Only when CI is green**, merge the pull request with the merge-commit method. Note
   the merge commit it creates on `development`.
5. Sync `main` locally, with no pull request, using that merge commit and not
   `development`'s tip:
   `git checkout main && git pull && git merge --no-ff <release-pr-merge-commit> && git push origin main`.
   There is no PR because the repo deletes head branches on merge, and a PR from
   `development` into `main` would delete `development` when it merged.
   Merging the release PR's merge commit matters: features that landed on `development`
   after it wait for the next release, so the tag only carries what the release
   branch's CI tested.
6. Tag the `main` merge commit with an annotated tag and push it:
   `git tag -a v<version> -m "v<version>" && git push origin v<version>`.
   The tag push triggers `release-crate.yml` and the full publish chain.
   For a minor or major CLI bump, also cut the next minor monorepo release. The monorepo
   is versioned independently (still 0.x): promote its `development` to `main`, tag the
   next `v0.<n>.0` and run `gh release create` with notes generated from the previous
   monorepo tag. Name the CLI version in the notes.
7. Delete the release branch (local and remote, if auto-delete has not already):
   `git branch -d release/v<version> && git push origin --delete release/v<version>`.
8. Go through [Definition of done](#definition-of-done).

### Patch release

A patch uses the same order as a minor or major release: the release branch merges into
`development` first, then its merge commit goes into `main`, then the tag. Never merge
into `main` or tag before the pull request into `development` has merged.

1. Pick the base. If `development` holds nothing unreleased besides the fix, branch off an
   up-to-date `development`. If it holds other unreleased work, branch off `main` and
   `git cherry-pick -x <fix-commit>` (or commit the fix here), so the tag carries only
   the fix. Name the branch `release/v<version>` either way.
2. `make patch`, then amend the `Release <version>` commit to add the commit trailers.
3. Push the branch and open a pull request into `development`. Let CI run.
4. **Only when CI is green**, merge it with the merge-commit method and note the merge
   commit. If the branch started from `main`, the merge brings the cherry-picked fix and
   the version bump into `development` together.
5. Sync `main` and tag as in steps 5 and 6 of the minor or major flow: merge that merge
   commit into `main` with `--no-ff`, push `main`, then tag the `main` merge commit.
6. Delete the release branch.
7. Go through [Definition of done](#definition-of-done).

Do not open a pull request with `main` or `development` as its head. The repo deletes head
branches on merge, and a PR from a long-lived branch risks deleting it.

### Moving a misplaced tag

If a tag was placed on the wrong commit (for example before a last-minute fix):

1. Merge the fix into `main`.
2. Recreate the annotated tag on the correct commit: `git tag -fa v<version> -m "v<version>"`.
3. Force-push the tag: `git push origin v<version> --force`.

When verifying the remote tag, remember that annotated tags have two refs. `git ls-remote --tags origin refs/tags/v<version>*` should show:

- `refs/tags/v<version>` — the tag object
- `refs/tags/v<version>^{}` — the peeled commit

The peeled `^{}` ref is the one that must match the intended release commit, which is the
`main` merge commit.

The `release-crate.yml` orchestrator triggers on `push.tags: "v*.*.*"`, so the force-push will re-trigger the full release chain.

## Definition of done

Pushing the tag starts a release; it does not finish it. A release is done when all of
these hold:

1. The release workflows the tag triggered are green. One that failed only because
   GitHub had no runner free is rerun automatically, up to three times; after that,
   rerun it with `gh run rerun <run-id> --failed`.
2. The OpenAI plugin is handled, either because there is nothing to upload or because the
   upload issue is complete.
3. For a minor or major CLI bump, the monorepo release named in step 6 of that flow is
   published.
4. Once `@smbcloud/cli` at this version is on npm, the Codex CLI plugin pins it: raise the
   version in `packaging/codex/smbcloud-cli/mcp.json` through a pull request into
   `development`. No release script does this. See `docs/openai-plugin.md`.

### OpenAI plugin: the manual step

OpenAI has no upload API, so CI cannot do this part. When the listing changed,
`release-github.yml` opens an "Upload OpenAI plugin <tag>" issue with the ZIP link, the
changed files and a checklist
([#238](https://github.com/smbcloudXYZ/smbcloud-cli/issues/238) is an example). Look for
it after the GitHub release job finishes:

```sh
gh issue list --repo smbcloudXYZ/smbcloud-cli --state open \
  --search '"Upload OpenAI plugin" in:title'
```

There is nothing to upload when the release job succeeded, it opened no issue for this
tag, and no older upload issue is still open. A failed job can leave the issue unopened.

The upload needs a person signed in at <https://platform.openai.com/plugins>. Do not tick
a box or close the issue without their confirmation. The steps, from the issue's
checklist:

1. Upload the ZIP (**Upload plugin to make changes**).
2. Fix any Metadata & Skills findings.
3. Submit for review and answer the attestations.
4. After approval, press **Publish plugin**, install it and make one call.

Close the issue after step 4. Approval alone does not publish, and review takes days, so
until then report the release as published with the OpenAI upload pending, and link the
issue.

If a newer release opens another upload issue before an older one is finished, upload
only the newest ZIP and close the older issue as not planned, with a comment such as
"Superseded by #<newer>". See `docs/openai-plugin.md` for the portal details.

## Release model

There are two public distribution channels.

### 1. npm

npm has two package layers. Publish them in order.

Platform binary packages:

- `@smbcloud/cli-darwin-arm64`
- `@smbcloud/cli-darwin-x64`
- `@smbcloud/cli-linux-x64`
- `@smbcloud/cli-windows-arm64`
- `@smbcloud/cli-windows-x64`

Wrapper package:

- `@smbcloud/cli`

The wrapper package resolves the right platform package with `require.resolve(...)`.
Do not publish `@smbcloud/cli` before the required platform packages for that version exist.

### 2. PyPI

PyPI uses one package:

- `smbcloud-cli`

It is built from `packaging/pypi/smbcloud-cli/pyproject.toml` with `maturin` and `bindings = "bin"`, so the published wheel installs the native `smb` executable directly.

## Local npm release workflow

### Preflight

1. Confirm npm auth with `npm whoami`.
2. Confirm the crate version in `crates/cli/Cargo.toml`.
3. Use the same version string for every npm package in that release.
4. Rerender `packaging/npm/smbcloud-cli/package.json` and refresh `packaging/npm/smbcloud-cli/package-lock.json` before tagging if the wrapper version changed.

### Build platform binaries

Build each target first:

- `cargo build --release --locked --target aarch64-apple-darwin`
- `cargo build --release --locked --target x86_64-apple-darwin`
- or the matching Linux or Windows target in CI

### Generate platform package

From `packaging/npm/`:

- run `node ./scripts/render-platform-package.cjs <pkg> <version> <os> <arch>`
- create `<pkg>/bin`
- copy the built `smb` binary into `bin/`
- on Windows, use `smb.exe`

Example:

- `node ./scripts/render-platform-package.cjs cli-darwin-arm64 0.3.39 darwin arm64`

### Publish order

1. Publish each platform package with `npm publish --access public`
2. Generate `packaging/npm/smbcloud-cli/package.json` with `render-main-package.cjs`
3. Run `npm install`
4. Run `npm run build`
5. Publish `@smbcloud/cli`

## Local PyPI release workflow

### Tooling

Use `uv` for local `maturin` installation in this repo.

Install:

- `uv tool install maturin`

Upgrade later if needed:

- `uv tool upgrade maturin`

If the shell cannot find `maturin`, use:

- `uv tool run maturin --version`

### Preflight

1. Confirm the crate version in `crates/cli/Cargo.toml`.
2. `CLI_CLIENT_SECRET` is optional. If it is set, the Rust build compiles it in, so make sure it is the real value.
3. If publishing from a local machine, use a PyPI API token. Trusted publishing is for CI.

### Build and upload

From `packaging/pypi/smbcloud-cli/`:

- `maturin build --release --locked --compatibility pypi --out dist`
- `maturin upload dist/*`

Or publish in one step:

- `maturin publish --release --locked --compatibility pypi`

For local uploads, export `MATURIN_PYPI_TOKEN` before running `maturin upload` or `maturin publish`.

### Publishing the smb stub (one-time)

The stub lives in `pypi/smb-stub/` and is built with `hatchling`, not `maturin`. It only needs to be published once — it never changes.

```sh
cd pypi/smb-stub
pip install hatchling build twine
python -m build
twine upload dist/*
```

Or with uv:

```sh
cd pypi/smb-stub
uv run --with build python -m build
uv run --with twine twine upload dist/*
```

Use a PyPI API token with upload scope for `smb`. Trusted publishing is not required for a static stub.

Do not republish the stub on every CLI release. It permanently depends on the unpinned `smbcloud-cli`, so uv always resolves the latest version when the tool environment is created or upgraded.

### Local publishing constraint

A local publish normally builds only for the current platform.

Do not claim a full PyPI release is complete from one machine unless you intentionally published only one platform or separately produced all required wheels.

## npm 2FA

Publishing may fail with `EOTP`.

When that happens, retry the exact `npm publish` command with:

- `--otp=<code>`

Do not assume the first publish failed before the package upload step. Check the exit result or npm registry state before retrying repeatedly.

## Trusted publishing

### npm

Prefer npm trusted publishers for CI over `NPM_TOKEN`.

Official references:

- https://docs.npmjs.com/trusted-publishers/
- https://docs.npmjs.com/cli/v11/commands/npm-trust/

### npm-side constraints

Trusted publishing can only be configured for packages that already exist on npm.

That means:

- publish a package once manually if it does not exist yet
- then configure trust for that package
- each package can have only one trusted publisher configuration at a time

For `smbcloud-cli`, configure trust per package, not only for `@smbcloud/cli`.

Example packages:

- `@smbcloud/cli`
- `@smbcloud/cli-darwin-arm64`
- later, each additional published `@smbcloud/cli-*` package

### GitHub Actions setup

The workflow must include:

- `permissions:`
- `id-token: write`
- `contents: read`

Do not pass `NODE_AUTH_TOKEN` to `npm publish` when using trusted publishing.

The npm CLI detects the GitHub OIDC environment automatically and exchanges it for a short-lived publish credential.

### Trusted publisher command

For this repo, the trust relationship should point at:

- repository: `smbcloudXYZ/smbcloud-cli`
- workflow file: `release-npm.yml`

Example:

- `npm trust github @smbcloud/cli --repo smbcloudXYZ/smbcloud-cli --file release-npm.yml --yes`
- `npm trust github @smbcloud/cli-darwin-arm64 --repo smbcloudXYZ/smbcloud-cli --file release-npm.yml --yes`

These commands may require npm 2FA and support `--otp=<code>`.

### Migration guidance

Recommended order:

1. enable trusted publishing for existing packages
2. verify a CI publish works through OIDC
3. then remove or stop using `NPM_TOKEN`
4. after the migration is proven, tighten npm package publishing access if desired

Do not remove the manual publish path for brand-new package names, because npm trust cannot be configured before the first publish.

### PyPI

Use trusted publishing in GitHub Actions through `pypa/gh-action-pypi-publish@release/v1`.
Do not use trusted publishing as the default local-machine publish path.

### RubyGems

The gems publish from `release-sdk-gem.yml` over OIDC, with no API key. Each gem needs a trusted publisher on rubygems.org for repository `smbcloudXYZ/smbcloud-cli` and workflow `release-sdk-gem.yml`, environment blank. The filename must be the workflow that contains the push job: a publisher registered to `release-crate.yml`, which only dispatches it, fails with `No trusted publisher configured for this workflow`.

A new gem needs a pending publisher (12-hour expiry) created right before the release. If a push job fails, fix the publisher and run `gh run rerun <run-id> --failed`. See `docs/gems.md`.

### NuGet

Both NuGet workflows (`release-nuget.yml`, `release-xcrs-nuget.yml`) publish over OIDC with `NuGet/login@v1` and the `NUGET_USER` secret (the nuget.org profile name). There is no `NUGET_API_KEY` secret. nuget.org needs one trusted publishing policy per workflow file, naming the file that contains the push job. `403 The specified API key has expired` means a workflow is still using a stored key. A login failure with no matching policy means the policy is missing or names the wrong file. The MCP Registry release is dispatched by `release-npm.yml` after `publish-npm-base`, so a failed npm publish blocks it and a failed NuGet publish does not. It doesn't wait for nuget.org indexing: if the version isn't indexed yet, that registry version lists npm only. See the `ci-cd` skill.

## CI/CD workflow rules

### Shared rules

For both release workflows:

- `runs-on` must use `matrix.build.OS` when the matrix uses upper-case keys
- derive `RELEASE_VERSION` from the git tag when `GITHUB_REF_TYPE=tag`
- for `workflow_dispatch`, fall back to the version in `crates/cli/Cargo.toml`
- read the Rust toolchain from `rust-toolchain.toml`
- pass that exact toolchain into `dtolnay/rust-toolchain`
- run `rustup target add <target> --toolchain ${{ env.RUST_TOOLCHAIN }}` before cross-target builds

### npm workflow

The npm workflow lives in `.github/workflows/release-npm.yml`.

Important rules:

- avoid `envsubst` for package generation across runners
- use the Node generator scripts instead
- use `npm install` and `npm run build` for the wrapper package job

### PyPI workflow

The PyPI workflow lives in `.github/workflows/release-pypi.yml`.

Important rules:

- build wheels with `PyO3/maturin-action@v1`
- use `working-directory: pypi`
- pass `target: ${{ matrix.build.TARGET }}`
- use `manylinux: ${{ matrix.build.MANYLINUX || 'off' }}`
- build the sdist in a separate job
- publish only after wheel and sdist artifacts are downloaded into one directory

## Rust toolchain consistency

When cross-compiling in CI, the Rust toolchain used for `rustup target add` must match the toolchain used by `cargo build` or `maturin`.

For this repo, `rust-toolchain.toml` is the only Rust version source of truth.

If the workflow installs a target for one toolchain but builds with another, CI can fail with:

- `error[E0463]: can't find crate for core`

## macOS cross-build constraint

On an Apple Silicon host, `x86_64-apple-darwin` may fail due to `openssl-sys` if only arm64 Homebrew OpenSSL exists under `/opt/homebrew`.

If that happens:

- do not claim the x64 package is releasable from that machine
- either build on an Intel Mac
- or use a Rosetta or x86 Homebrew toolchain with Intel OpenSSL under `/usr/local/opt/openssl@3`
- or publish only the arm64 platform package and explicitly avoid calling the release complete

Do not publish `@smbcloud/cli` for a version unless you accept that missing platform packages for that version can break installs on those platforms.
