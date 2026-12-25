# Claude plugin

smbCloud ships a plugin for Claude's plugin directory. It adds the hosted
smbCloud MCP server to Claude (claude.ai chat, Cowork, and Claude Code) so a
user can work with their smbCloud account in a conversation. Today that means
looking up their teams, projects, Auth apps, deployments, domains and DNS
records (read-only), reading and sending mail from their smbCloud Mail inboxes,
running web searches, and adding site-verification records on domains bought
through smbCloud. The same plugin is listed in OpenAI's directory; see
[One plugin, two directories](./openai-plugin.md#one-plugin-two-directories).

Claude approved the first version in December 2026. It is listed in
[Claude's plugin directory](https://claude.ai/customize/plugins/id/bd0515d8-8890-41d2-a683-9f4eebbd6834%40anthropic-plugin-directory?via=directory).

The plugin bundles two servers. The hosted one exposes mail, web search, site
verification and read-only account tools (teams, projects, Auth apps, deployable
apps, deployments, the Deploy plan, domains and DNS records), signs users in with
OAuth, and works in claude.ai chat, Cowork and Claude Code. `smbcloud-cli` runs
`npx -y @smbcloud/cli@<version> --mcp`, the full tool set including deploying and
changing those things, and only works in Claude Code. See [MCP Server](./mcp.md).

The directory allows npm packages only for organizations with Verified status,
and holds every version with a pinned `npx` server for a reviewer. Do not merge
a change that adds or moves this server to `main` without that status.

Raise the pin by hand, to a version already on npm: the directory scans `main`
on push, before that release's packages are published.

## Layout

```text
packaging/claude/smbcloud/
  .claude-plugin/
    plugin.json    manifest: name, version, license, icon, privacy policy URL
    icon.png       square PNG, 512 to 2048 px
  .mcp.json        the hosted server (http) and the CLI server (stdio, via npx)
  README.md        the listing text
```

The plugin folder has no scripts, hooks, or `bin/` directory. A `bin/` directory
would stop claude.ai and Cowork from installing the plugin. `.mcp.json` holds no
credentials: the hosted server signs the user in through OAuth, and the CLI
server uses the login from `smb login`.

`plugin.json` carries `"name": "smbcloud"`. The name is permanent after the first
release, so do not change it. The display name (`displayName`) can change.

## Versions

`plugin.json` `version` follows the release version. `scripts/sync-release-version.mjs`
updates it with the other manifests and `scripts/check-release-versions.mjs`
fails CI when it drifts, so `make patch|minor|major` needs no extra step.

The directory raises an update only when `version` goes up, so every release
that changes the plugin must go through the Makefile.

## How the directory picks up a release

There is no release workflow. The directory tracks a branch of this repository
(`main`) and scans the newest commit on it. Merging a release into `main`
publishes the new plugin version, after the directory's own scan and review.

The portal keeps some listing values it saved earlier, so check them after a release:
keywords edited in `plugin.json` may need editing in the portal too. Categories are not a
`plugin.json` field.

## First submission

Submission happens in the developer portal at <https://claude.ai/directory/manage>
(**Submit new**, then **Plugin bundle**). An owner of the organization needs to do it.

1. Run `claude plugin validate packaging/claude/smbcloud` from a clean checkout of
   the branch you will submit. It must print `Validation passed`.
2. In the portal, enter the repository (`smbcloudXYZ/smbcloud-cli`), the plugin
   path (`packaging/claude/smbcloud`), and the branch to track (`main`).
3. Run the portal's own **Validate** step and fix anything marked Blocks.
4. Fill in the listing details, data handling, and compliance steps. The data
   handling answers match the README: tool arguments and results go to
   `api.smbcloud.xyz` only, nothing is stored on the user's machine.
5. Choose the update method (GitHub push webhook) and submit for review.

A submission is per plugin folder, and the limit is 10 submissions per
organization per 24 hours.

## The MCP connector

A hosted server bundled in a plugin shows as unregistered until the server is
also submitted as an **MCP connector** (**Submit new**, then **MCP connector**,
with `https://api.smbcloud.xyz/v1/mcp`). It is a separate submission from the
plugin bundle. Its "Connect and authorize" step signs in the way claude.ai does,
so it exercises the confidential registration above.

## What the directory checks

These rules caused real validation findings or are easy to break later:

- The name cannot be a reserved word (`claude`, `anthropic`, `official`, `plugin`,
  `mcp`, `test`) and cannot imply the plugin is official.
- Nothing in the plugin may tell Claude or the user to add an MCP server the plugin
  does not declare, or a second connector "for more features". This includes
  pointing at the local `smb --mcp` server from the plugin README. The first
  submission was refused for exactly that (`DP_TAG_BOUNCE`) after validation and the
  security scan had passed. Only a Verified organization's plugin may ship a local
  server. The repository docs outside `packaging/claude/` can still describe
  `smb --mcp`.
- The README needs at least 40 words outside code blocks and a statement of what
  data the plugin sends.
- `plugin.json` needs a license (or a `LICENSE` file), a privacy policy URL for
  plugins that talk to a remote server, and an icon that is a square PNG or JPEG
  between 512 and 2048 px and under 2 MB. The directory can take the icon only
  once, the first time the plugin is saved or submitted, so check it before then.
- An update must keep every image and font exactly as it is in the live version,
  icon included. Any change is refused (`AUTO_REFUSED`, "Images or fonts that
  can't be checked"), as v1.10.0 was for a new icon. The directory also accepts
  removing them all, but this plugin needs its icon, so either keep the live file
  or appeal in the portal. A new version closes the appeal. CLI releases do not
  wait for that: a refused version leaves the listing on the last approved one and
  everything else ships. The OpenAI plugin has its own copy of the logo and is not
  affected.
- Only text, SVG, PNG, JPEG, GIF, WebP, and fonts are allowed in the plugin folder.
  Symlinks are not allowed for loaded files.
- No real credentials in any file.
- A package launcher such as `npx` has to pin an exact version, and the plugin
  then goes to a reviewer.

## Requirements on the hosted server

Claude can only sign users in if `https://api.smbcloud.xyz/v1/mcp` implements the
MCP authorization flow:

- A `401` with `WWW-Authenticate: Bearer resource_metadata="..."`.
- Protected-resource metadata whose `resource` equals the MCP URL exactly.
- Authorization server metadata with PKCE `S256`, `none` among the token endpoint
  auth methods, and a registration endpoint (dynamic client registration).
- Registration for both kinds of Claude client. Claude Code registers as a public
  client (`none`) with a loopback callback. claude.ai registers as a confidential
  web client (`client_secret_post` or `client_secret_basic`) and needs a secret
  back. A server that accepts only `none` works in Claude Code and fails in
  claude.ai. PKCE stays required for both.
- Callbacks for `https://claude.ai/api/mcp/auth_callback` and loopback
  redirects with any port for Claude Code.
- Refresh token rotation for public clients.

These live in the API repository. Test them against production before submitting:

```sh
curl -si -X POST https://api.smbcloud.xyz/v1/mcp -H 'content-type: application/json' -d '{}' | grep -i www-authenticate
curl -s https://api.smbcloud.xyz/.well-known/oauth-protected-resource/v1/mcp
curl -s https://api.smbcloud.xyz/.well-known/oauth-authorization-server
```

Then run `claude --plugin-dir packaging/claude/smbcloud`, open `/mcp`, authenticate,
and call `whoami`.

## Later

The skills in `.agents/skills/` are written for people working on this repository
and cite source files, so they do not belong in the plugin. A later version could
add user-facing skills adapted from the deploy skills (Next.js, Rust, monorepo).
