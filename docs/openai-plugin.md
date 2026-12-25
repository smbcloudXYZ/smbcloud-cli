# OpenAI plugin (ChatGPT and Codex)

smbCloud ships a plugin for OpenAI's plugin directory, which ChatGPT and Codex
share. It is listed as **smbCloud** in the Communication category and bundles
the hosted MCP server at `https://api.smbcloud.xyz/v1/mcp`, with OAuth sign-in.
Today the server covers the user's smbCloud Mail inboxes, web search, and
site-verification records on domains bought through smbCloud.

OpenAI approved the first version in November 2026. The listing is at
<https://chatgpt.com/plugins/plugin_asdk_app_6b076b5ce4508191b14716204db8a61b>.
Version 1.5.0 was submitted on 2026-12-19; until it is approved and published,
1.2.4 is the live package. No listing version between the two was uploaded. Version 1.7.0 was never
uploaded either: its only change was `mcp.json`, and 1.8.0 replaces it with the
site-verification tools and their review test cases.

It is the same plugin as the [Claude plugin](./claude-plugin.md), packaged a
second time because OpenAI uses its own manifest fields and takes an upload
instead of following a branch.

## One plugin, two directories

The Claude and OpenAI packages are one smbCloud plugin, not a Mail plugin. They
share:

- the name `smbcloud`, which is permanent in both directories
- the display name `smbCloud`
- one bundled MCP server, `smbcloud`, at `https://api.smbcloud.xyz/v1/mcp`. OpenAI
  cannot change the server URL through an update.
- the release version

`scripts/check-release-versions.mjs` fails when the two disagree on any of them.

The plugin grows on the server, not in the package. New smbCloud tools (projects,
deployments, tenants, Auth) are added to the hosted server, and both directories
pick them up without a new upload. OpenAI holds a new tool back until it has
approved it. When the set of capabilities changes, update the descriptions and
test cases in both manifests in the same release, so neither listing promises
something the server doesn't do, or leaves out something it does.

## Layout

```text
packaging/openai/smbcloud/
  plugin.json      portable Agent Plugins manifest, OpenAI fields under extensions["com.openai"]
  mcp.json         one server: streamable HTTP, OAuth with dynamic client registration
  assets/logo.png  square 866 px PNG, used as both logo and composerIcon
```

The listing must not tell users to add another MCP server, a connector, or the
local `smb --mcp` server. The Claude directory refused a plugin for exactly that,
and OpenAI's guidelines forbid steering the model or the user to other plugins.
Docs outside `packaging/openai/` can still describe `smb --mcp`.

`mcp.json` puts the OAuth settings at `mcpServers.smbcloud.extensions["com.openai"].auth`,
as OpenAI's build docs show. The block needs `authorizationUrl`, `tokenUrl` and
`registrationUrl` next to `client.mode: "dcr"`, copied from
`https://api.smbcloud.xyz/.well-known/oauth-authorization-server`. Declaring only
`client.mode` was refused on upload on 2026-12-19 ("Declare both authorizationUrl
and tokenUrl for OAuth"), so `scripts/package-openai-plugin.sh` refuses to build
without all three. If the server's OAuth endpoints move, update them here too.
The generic Agent Plugins schema 1.0.0 does not allow `extensions` on a server
entry, but the portal accepts it and needs it.

## Versions and packaging

`plugin.json` `version` follows the release version through
`scripts/sync-release-version.mjs`, and `scripts/check-release-versions.mjs`
fails on drift.

Build the upload with:

```sh
scripts/package-openai-plugin.sh
```

It writes `dist/smbcloud-openai-plugin-<version>.zip` with `plugin.json`,
`mcp.json` and `assets/` at the archive root, and refuses to build when the
package contains a client secret, reviewer credentials, server headers, or an
instruction to add another MCP server.

## What CI does, and what stays manual

OpenAI has no API, token or CLI for uploading a new package version to the public
directory. Updates happen only in the dashboard (**Upload plugin to make changes**),
and each ZIP is reviewed. So the upload itself cannot be automated. What CI does
around it:

- **Pull requests** that touch `packaging/openai/**` build the ZIP in the
  `check-openai-plugin` job of `ci.yml`, so a manifest the packager refuses fails in
  review, not on release day.
- **Every release** (`release-github.yml`) builds the ZIP and attaches it to the GitHub
  release as `smbcloud-openai-plugin-<version>.zip`.
- **Only when the listing changed** the release opens an issue, "Upload OpenAI plugin
  <tag>", with the ZIP link, the changed files and the upload checklist.
  `scripts/openai-plugin-changed.sh <previous-ref> <ref>` decides this by comparing
  `packaging/openai/smbcloud/` with `.version` removed from `plugin.json`, because the
  version moves on every CLI release and a version-only bump is not worth a review.
  It prints the changed files, and nothing when only the version moved.

When that issue appears, upload the ZIP, fix findings, submit, and after approval press
**Publish plugin**.

### Codex without a review

`.agents/plugins/marketplace.json` makes this repository a Codex plugin marketplace
that points at `packaging/openai/smbcloud`:

```sh
codex plugin marketplace add smbcloudXYZ/smbcloud-cli
codex plugin marketplace upgrade smbcloud
```

This follows git, so merged changes reach Codex users with no upload and no review. It
does not reach ChatGPT and it is not the public directory listing. Adding the
marketplace was checked; installing the plugin from it in Codex has not been.

## How updates reach users

- Changes to `plugin.json`, the icon, or the listing need a new ZIP upload, which
  becomes a new package version with its own review.
- Changes to the hosted MCP server need no upload. OpenAI scans the server daily
  and applies eligible changes after its automated checks; a rescan can be
  requested from the portal after a deploy (MCPs, the server, then **Rescan**
  under Issues; the dashboard is the only way to do it). New tools stay
  unavailable until they are approved.
- The MCP server URL cannot be changed through the update flow.

## Keeping the listing healthy

Approval does not publish the plugin: press **Publish plugin** in the portal,
then install it and make one call.

After that, these have to stay true:

- The reviewer demo account keeps working, with a mailbox and sample mail. Its
  credentials live in the portal, never in this repository.
- The domain challenge URL keeps serving the token, and the privacy and terms URLs
  keep loading.
- Tool names, descriptions and annotations count as reviewed surface. A renamed
  tool is a new tool, and a new tool stays unavailable until OpenAI approves it.

## Requirements on the hosted server

- Every tool sets `readOnlyHint`, `destructiveHint` and `openWorldHint`, and has a
  `title`. Without them the submission is blocked (`annotations_required`).
- OAuth discovery: protected resource metadata, authorization server metadata
  with PKCE `S256`, and a registration endpoint. ChatGPT registers itself through
  dynamic client registration.
- Scopes: ChatGPT requests every scope the metadata lists, so only `mcp` is
  advertised. It also keeps asking for scopes it read earlier, so the server
  grants a self-registered client the ones it may have and drops the rest instead
  of failing with `invalid_scope`.
- Domain verification: `https://api.smbcloud.xyz/.well-known/openai-apps-challenge`
  returns the token from the portal as plain text. The token is public by design
  and is checked into the API repository, so changing it is a commit and a deploy.

## Submitting

At https://platform.openai.com/plugins, as an organization owner or a member
with Apps Management Write, after the organization's identity is verified:

1. Upload the ZIP and fix any Metadata & Skills findings.
2. Connect the MCP server: URL `https://api.smbcloud.xyz/v1/mcp`, authentication
   OAuth. The portal shows a domain challenge token. Commit it in the API
   repository, deploy, then Verify Domain. Connect, sign in on the smbCloud consent
   page, and wait for the tool scan.
3. Review details: reviewer credentials for an smbCloud account that has a
   mailbox with sample mail and no MFA, the demo video URL, the test cases
   (prefilled from `plugin.json`), and a justification for each tool annotation.
4. Submit for review and complete the attestations. Answer any non-blocking
   finding in the submission context; the first submission had one about the
   category, which was Productivity then. It is Communication now because most
   tools are Mail. Feedback arrives by
   email.
5. After approval, publish from the portal.

### Annotation justifications

Paste these into the portal, one per tool.

| Tool | Hints | Justification |
|---|---|---|
| `whoami` | read-only, not destructive, closed world | Returns the signed-in user's email, mailbox count and mail plan. It changes nothing and reads only the user's own account. |
| `list_mailboxes` | read-only, not destructive, closed world | Lists the user's own mailboxes. No writes, and no data outside the account. |
| `list_messages` | read-only, not destructive, closed world | Lists received messages in one of the user's mailboxes. No writes, and only the user's own mail. |
| `get_message` | read-only, not destructive, closed world | Reads one message from the user's own mailbox. No writes. |
| `search_messages` | read-only, not destructive, closed world | Searches the user's own mailbox by subject, sender or text. No writes. |
| `list_sent_messages` | read-only, not destructive, closed world | Lists messages the user sent from their own mailbox. No writes. |
| `send_message` | writes, destructive, open world | Sends an email from the user's mailbox. A sent email cannot be recalled, and the recipients can be any address outside smbCloud. Sends are rate limited per user. |
| `web_search` | read-only, not destructive, open world | Searches the public web through a third-party search provider and returns titles, URLs and snippets. It writes nothing. |
