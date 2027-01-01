# MCP Server

The smbCloud CLI can run as a **Model Context Protocol (MCP) server**, so an AI
assistant or agent (Claude Desktop, Claude Code, Cursor, Codex, or any other
MCP-capable client) can deploy apps, send email and manage your smbCloud
projects, tenants, Mail apps and Auth apps without you leaving the chat to run
`smb` commands by hand. Start it with `smb --mcp`; it speaks standard MCP over
stdio and exposes tools covering the account, project, deploy, tenant, Flags,
Run, GresIQ, Mail, and Auth surfaces.

Don't have an assistant to connect? `smb agent` is the same tool set with an
agent attached; see [The smbCloud Agent](./agent.md).

Cross-platform mobile and TV app testing is exposed as a separate, focused MCP
profile through `xcrs --mcp` or `smb --mcp --scope automation`. Keeping cloud
and device tools in separate profiles makes tool selection more predictable for
agents.

This page is the setup guide and the full tool reference. For how `--mcp`
compares to the CLI's other two interfaces (headless and `--tui`), see
[Interfaces](./interfaces.md). The server is also listed in the official MCP
Registry as `io.github.smbcloudXYZ/smbcloud-cli`, so clients that browse the
registry can install it for you — see [MCP Registry](./mcp-registry.md).
For building and starting the native runners, see
[ControlKit runners](./controlkit.md).

## Prerequisites

1. [Install the CLI](./cli-install.md) (`smb --version` should print something).
2. Log in once, headlessly — the MCP server itself is non-interactive and can't
   run the login flow:

   ```sh
   smb login
   ```

   This stores the account in `~/.smb/accounts.json` (`~/.smb-dev/accounts.json` in the `dev`
   environment). Every MCP tool call reuses that token; there's nothing
   client-specific to configure for auth.

## Connect your client

Every MCP client ultimately does the same thing: run `smb --mcp` as a
subprocess and speak JSON-RPC over its stdin/stdout. The differences are in
where each client wants that command declared.

### Claude Desktop

Edit your Claude Desktop config —
`~/Library/Application Support/Claude/claude_desktop_config.json` on macOS,
`%APPDATA%\Claude\claude_desktop_config.json` on Windows — and add an entry
under `mcpServers`:

```json
{
  "mcpServers": {
    "smbcloud": {
      "command": "smb",
      "args": ["--mcp"]
    }
  }
}
```

Restart Claude Desktop. The tools listed below become available in any chat.

### Claude Code

```sh
claude mcp add smbcloud -- smb --mcp
```

Or add it directly to your project's `.mcp.json`:

```json
{
  "mcpServers": {
    "smbcloud": {
      "command": "smb",
      "args": ["--mcp"]
    }
  }
}
```

### Claude plugin

Claude's plugin directory lists a plugin that connects to the hosted server at
`https://api.smbcloud.xyz/v1/mcp` and signs you in with your smbCloud account. It
covers Mail and web search only. For projects, deployments, tenants and Auth
apps, use `smb --mcp` as above. See [Claude plugin](./claude-plugin.md).

### ChatGPT and Codex plugin

The same hosted server is packaged for OpenAI's plugin directory, which ChatGPT
and Codex share, with the same Mail and web search tools. See
[OpenAI plugin](./openai-plugin.md).

Codex can also run `smb --mcp` as a plugin from this repository:

```sh
codex plugin marketplace add smbcloudXYZ/smbcloud-cli
codex plugin add smbcloud-cli@smbcloud
```

It needs Node.js and a one-time `smb login`.

### Cursor

Add the same shape to `~/.cursor/mcp.json` (global) or `.cursor/mcp.json`
(project-scoped):

```json
{
  "mcpServers": {
    "smbcloud": {
      "command": "smb",
      "args": ["--mcp"]
    }
  }
}
```

### Without a global install

If `smb` is not on your `PATH`, run it through npm instead:

```json
{
  "mcpServers": {
    "smbcloud": {
      "command": "npx",
      "args": ["@smbcloud/cli", "--mcp"]
    }
  }
}
```

### Any other MCP client

If your client's config isn't listed above, it almost certainly still takes a
`command` + `args` pair for a stdio server — point it at `smb` with `--mcp`
exactly as shown above. That's the entire integration surface; there's no
separate server to run or port to expose.

### Targeting a local API during development

Add the global `-e`/`--environment` flag before `--mcp` to point the server at
a local dev API instead of production:

```json
{
  "mcpServers": {
    "smbcloud-dev": {
      "command": "smb",
      "args": ["-e", "dev", "--mcp"]
    }
  }
}
```

## Session state: account

The server acts as the account that was active when it started, and stays on it.
`smb switch` in a terminal does not move a running session. If you are logged in
to several accounts ([Multiple accounts](./accounts.md)):

- **`account_list`** shows them and which one the session acts as.
- **`account_use`** changes it for this session only.

`deploy` and `migrate` use the account remembered for the project, unless you
chose one with `account_use` or locked the server. If nothing is remembered and
the session's account cannot open the project, they stop and name the account to
pass to `account_use`. The tools never ask and never remember a choice
themselves.

To lock a server to one account, name it where the client starts the server.
`account_use` is then refused, and `account_list` shows only that account:

```json
{
  "mcpServers": {
    "smbcloud-work": {
      "command": "smb",
      "args": ["--mcp", "--account", "me@example.com"]
    }
  }
}
```

The lock covers the smbCloud tools. An agent that can also run shell commands can
still start `smb` as any account logged in on the computer.

## Session state: tenant and project selection

Several tools take an optional `project_id`, and project creation targets
whichever tenant is currently selected. Two tools manage that selection:

- **`tenant_use`** — selects a tenant (workspace) for the session. While
  selected, `project_create` targets it instead of your personal tenant.
- **`project_use`** — selects a project for the session. Tools with an
  optional `project_id` (Mail apps, Auth apps) default to it when omitted.
  Pass `frontend_app_id` to select one of the project's frontend apps too.

The session starts from what `smb tenant use` and `smb project use` saved for its
account. A selection made in the chat lasts until the server stops, and changes
neither the terminal nor other sessions. Selecting a tenant that the
current project doesn't belong to clears the project selection, so a stale
cross-tenant `project_id` can never linger silently.

## Tools reference

Every tool returns structured JSON — a single object for `_show`/`_new`/
`_update`/`_use`, an array for `_list`. Fields are the CLI's own JSON models,
not a separate MCP-specific shape.

### Account

| Tool | Arguments | Returns |
| --- | --- | --- |
| `me` | _(none)_ | The authenticated user. |
| `account_list` | _(none)_ | The logged-in accounts (`id`, `email`, `in_use`) and whether the session is `locked`. Never a token. |
| `account_use` | `account` (email or id) | The account now in use, for this session only. |

### Onboarding

A few questions about the signed-in person, and what to do next. The same
operations are available as `smb onboarding show|update|skip`.

| Tool | Arguments | Returns |
| --- | --- | --- |
| `onboarding_show` | _(none)_ | The answers so far, the open questions and the next steps. Each step says whether it is done, the tool and command that do it, its console page, and whether only the person can do it. |
| `onboarding_update` | `full_name`, `purpose`, `company_name`, `website`, `team_size`, `current_provider`, `building`, `first_product`, `skipped`, `getting_started_hidden` (all optional) | The same, after saving. Save only what the person said. |

A phone number, permission to email, passwords and connected logins are set by
the person in the console. The tools do not accept them, and say only whether a
phone number was given.

### Projects

| Tool | Arguments | Returns |
| --- | --- | --- |
| `project_list` | _(none)_ | The user's projects. |
| `project_show` | `id` | A single project by ID. |
| `project_use` | `id`, `frontend_app_id` (optional, must belong to the project) | The selected project, for this session only. |
| `project_create` | `name`, `description` (optional) | The created project. Targets the selected tenant, if any. |
| `project_update` | `id`, `description`, `runner` (optional) | The updated project. The runner is kept when omitted. |
| `project_transfer` | `id`, `tenant_id` | The project after moving it to that tenant. Members of the old tenant lose access. |
| `project_delete` | `id` | Confirmation. **Destructive and irreversible.** |
| `deployments` | `project_id` | A project's deployments. On MCP Apps hosts it also renders a dashboard (see below). |
| `deployment_show` | `project_id`, `id` | A single deployment. |

### Frontend apps, deploy repos, and deploy config

A project holds a deploy repo (the git repository or monorepo root) and the
frontend apps that ship from it. `runner` is one of `node_js`, `static`, `ruby`,
`swift`, `rust`.

| Tool | Arguments | Returns |
| --- | --- | --- |
| `frontend_app_list` | `project_id` | The project's frontend apps. |
| `frontend_app_show` | `id` | A single frontend app. |
| `frontend_app_new` | `project_id`, `name`, `source_path` (optional), `runner` (optional, default `node_js`) | The created frontend app. |
| `deploy_repo_new` | `project_id`, `repository`, `repo_kind` (`single_app` or `monorepo`), `runner` (optional) | The created repo. A single-app repo embeds the app it creates. |
| `deploy_config_show` | `frontend_app_id` | The app's server-side deploy config. `env_var_names` lists its environment variables; their values are never returned. |
| `deploy_config_update` | `frontend_app_id`, plus any of `runner`, `deployment_method` (`git` or `rsync`), `kind`, `source_path`, `remote_path`, `package_manager`, `pm2_app`, `port`, `output_path`, `build_command`, `install_command`, `binary_name`, `build_target`, `shared_lib_path` | The updated config. Only the fields passed change. |

### Environment variables

| Tool | Arguments | Returns |
| --- | --- | --- |
| `env_vars_list` | `app_id` | The names of the app's variables and when each last changed. |
| `env_vars_import` | `app_id`, `path` (absolute path of an env file) | The names that were set. Variables not in the file are kept. `NODE_ENV`, `PORT` and `HOSTNAME` are ignored, because the deploy sets them. |
| `env_vars_unset` | `app_id`, `key` | The remaining names. **Destructive**: the value cannot be brought back. |

No tool returns a value or takes one. `env_vars_import` reads the file itself, so
a secret does not have to pass through the chat. Changes take effect on the next
deploy.

### Local tools (`project_init`, `deploy`, `migrate`)

These act on a directory on the machine running `smb --mcp`, so each takes an
explicit absolute `cwd`. They never prompt: anything the interactive CLI would
ask is an argument, or the call fails with a message saying what is missing.

| Tool | Arguments | Returns |
| --- | --- | --- |
| `project_init` | `cwd`, `name`, `description` (optional), `repository`, `repo_kind`, `runner`, `apps` (`name`, `source_path`, `runner`), `overwrite` (all optional) | The project, its first app, and the written config path. Writes `<cwd>/.smb/config.toml`. Refuses to replace an existing config unless `overwrite` is true. |
| `deploy` | `cwd`, `project` (optional monorepo sub-project) | `{ success, exit_code, output_tail }`. |
| `migrate` | `cwd` | `{ success, exit_code, output_tail }`. |

`deploy` and `migrate` need an existing `.smb/config.toml` in `cwd` (run
`project_init` first). `deploy` builds locally, pushes to the server, and
restarts the app, so it can take minutes; the call returns when it finishes.

Both run the `smb` binary itself as a child process in `cwd` with `--ci`,
rather than in the MCP process. The deploy paths use paths relative to the
working directory and print progress to stdout, which in an MCP session is the
JSON-RPC channel. `output_tail` is the last 200 lines of combined output with
colors and spinner frames removed. The call is flagged as an error when the
command exits non-zero.

#### Interactive views (MCP Apps)

Three tools declare an [MCP Apps](https://modelcontextprotocol.io/extensions/apps) view.
Hosts that support the extension, such as Claude and ChatGPT, render it in a sandboxed frame
next to the result:

- `deployments` → `ui://smbcloud/deployments.html`: a table of deployments with status, app,
  commit, and created/updated times, newest first, plus a **Refresh** button.
- `mail_message_list` → `ui://smbcloud/inbox.html`: the inbox as a table (from, subject,
  preview, received, forward status). Click a row to open the message, which calls
  `mail_message_show`; **Back** returns to the list and **Refresh** reloads it. Only the
  plain-text body is shown, never `html_body`.

- `auth_app_show` and `auth_app_new` → `ui://smbcloud/auth-app.html`: a setup card with the
  client ID (copy), the support email, and a Sign in with Apple checklist. No tool returns
  the app secret; print it in a terminal with `smb auth show --id <id> --show-secret`.

List views show the newest 50 rows. Other clients see the same JSON result as before. Each
view is a single self-contained HTML document that makes no network requests; Refresh and
drill-in go back through the host with a `tools/call`. Tool `_meta` carries the view URI
under both `ui.resourceUri` and the legacy `ui/resourceUri` key, since older hosts read only
the flat one.

### Tenants

A tenant is a workspace — your personal one, or an organization you belong to.
`tenant_new`/`tenant_delete` only apply to organization tenants; the personal
tenant is bootstrapped on signup and isn't user-managed.

| Tool | Arguments | Returns |
| --- | --- | --- |
| `tenant_list` | _(none)_ | The user's tenants, with role and project count. |
| `tenant_show` | `id` | A single tenant by ID. |
| `tenant_use` | `id` | The selected tenant, for this session only. |
| `tenant_new` | `name` | The created organization tenant. |
| `tenant_update` | `id`, `name` | The renamed tenant. |
| `tenant_member_list` | `id` | Who is in the tenant: user ID, email and role (0 owner, 1 admin, 2 member). |
| `tenant_member_set_role` | `id`, `user`, `role` (`owner`, `admin` or `member`) | The member with the new role. Only an owner can change or make an owner. |
| `tenant_member_removal` | `id`, `user` | What removal would change: projects that move to another owner, tokens they created, mailboxes. Changes nothing. |
| `tenant_member_remove` | `id`, `user` | Confirmation. **Destructive**: their access ends. With your own user ID you leave the tenant. |
| `tenant_transfer_list` | _(none)_ | Tenants offered to you for transfer. |
| `tenant_transfer_show` | `id` | The tenant's open transfer: from, to, status (0 pending, 1 accepted) and what the current owner is afterwards (0 member, 1 removed). |
| `tenant_transfer_start` | `id`, `email`, `old_owner` (`member` or `removed`, optional) | The offer. Emails the new owner. Owners only. |
| `tenant_transfer_accept` | `id` | The accepted transfer. You join as an owner. |
| `tenant_transfer_complete` | `id` | The completed transfer. **Destructive**: billing moves to you and the old owner steps down. Add a payment method in the web console first if the tenant is billed. |
| `tenant_transfer_cancel` | `id` | The cancelled transfer. |
| `payment_method_list` | `id` | The tenant's saved payment methods (card, Link, PayPal), default marked. Adding one is web-console only. |
| `payment_method_set_default` | `id`, `method` | Confirmation. Changes which method new charges use. |
| `payment_method_remove` | `id`, `method` | Confirmation. **Destructive**: the method can only be re-added in the web console. |
| `deploy_plan` | `id` | The tenant's Deploy plan as JSON: tier (0 hobby, 1 pro, 2 team, 3 enterprise, 4 first party), app limit (`null` is unlimited), apps used, whether managed sites and custom domains are included, and whether a payment method is saved (on the free plan that turns managed sites on). |
| `deploy_upgrade` | `id`, `plan` (`pro` or `team`) | `{url}` of a checkout to open in a browser, with a 14-day trial. Nothing is charged until the page is finished. Owners and admins only. |
| `billing_portal` | `id` | `{url}` of the billing portal, where the person changes plans, reads invoices or cancels. Owners and admins only. |
| `tenant_delete` | `id` | Confirmation. **Destructive and irreversible** — cascades to every project, Mail app, and Auth app the tenant owns. |

### Analytics

GresIQ Analytics counts page views, daily visitors, UTM campaigns and clicks on
a project's websites, without cookies. `project_id` defaults to the project
selected with `project_use`. The same operations are available as
`smb analytics sites list|create|update|delete` and `smb analytics report`.

| Tool | Arguments | Returns |
| --- | --- | --- |
| `analytics_sites_list` | `project_id` (optional) | The project's sites. |
| `analytics_site_create` | `name`, `hostnames`, `project_id` (optional) | The site and the script tag its pages need. |
| `analytics_site_update` | `id`, `name`, `hostnames`, `project_id` (all but `id` optional) | The changed site. `hostnames` replaces the list. |
| `analytics_site_delete` | `id`, `project_id` (optional) | Confirmation. **Destructive**: the site's numbers go with it. |
| `analytics_report` | `site`, `from`, `to`, `utm_source`, `utm_medium`, `utm_campaign`, `project_id` (all but `site` optional) | Totals, a row per day and the top values. Visitors are counted per day and added up. |

### Flags

smbCloud Flags are boolean feature flags a project keeps in its GresIQ app, so
the project needs a GresIQ app first. A flag is on for the emails and domains it
lists and for a stable percentage of everyone else. `project_id` defaults to the
project selected with `project_use`. The same operations are available as
`smb flags list|get|create|update|delete`.

| Tool | Arguments | Returns |
| --- | --- | --- |
| `flags_list` | `project_id` (optional) | The project's flags. |
| `flags_get` | `key`, `project_id` (optional) | A single flag. |
| `flags_upsert` | `key`, `project_id`, `name`, `description`, `on`, `overridable`, `emails`, `domains`, `percent` (all optional) | The created or changed flag. Only the fields you pass change, and `emails` and `domains` replace the existing list. |
| `flags_delete` | `key`, `project_id` (optional) | Confirmation. **Destructive**: apps that read the flag stop seeing it. |

### CRM

smbCloud CRM follows up on the users of a project's Auth app. It is a paid
product, one per team. These are for the team's owners and admins, and its
members can read. The same operations are available as
`smb crm list|show|projects|create|rename|delete|settings|sync`.

Two things are left out on purpose. A person approves each email on the CRM
site. An agent reads leads through the CRM's own MCP address, shown in its
settings, which masks email addresses.

| Tool | Arguments | Returns |
| --- | --- | --- |
| `crm_list` | _(none)_ | The CRMs of your teams. |
| `crm_show` | `id` | One CRM. |
| `crm_projects` | _(none)_ | Projects you manage, each with what stops it from having a CRM. |
| `crm_create` | `project_id`, `name`, `confirm_contact` | The new CRM. |
| `crm_rename` | `id`, `name` | The renamed CRM. |
| `crm_delete` | `id`, `name` | Confirmation. **Destructive and irreversible**: leads, drafts and history go with it. |
| `crm_settings_list` | `id` | The CRM's settings. |
| `crm_setting_set` | `id`, `key`, `value`, `confirm` (optional) | The changed setting. Some settings need `confirm`. |
| `crm_leads_sync` | `id` | Counts of leads added, verified, closed and reopened. |

### Run runners

Run executes jobs on registered runners, and a runner's tags decide which jobs
it claims. These tools are for an admin user: the API refuses anyone else. The
same operations are available as `smb run runners list` and
`smb run runners tags <id> <tag>...`.

| Tool | Arguments | Returns |
| --- | --- | --- |
| `run_runners_list` | _(none)_ | Every runner with status, tags, flags, heartbeat, host, and active job count. |
| `run_runner_tags_set` | `id`, `tags` | The updated runner. **Replaces the whole tag list**, so read the current tags first. Tags are lower-cased and must use letters, digits, and hyphens, up to 16. An executor tag the runner reports is kept. |

### Platform settings

For an admin user: the API refuses anyone else. The same operations are
available as `smb admin settings list`, `get`, `set` and `changes`.

| Tool | Arguments | Returns |
| --- | --- | --- |
| `admin_settings_list` | `namespace` (optional) | Every setting with its type, default, value and whether it is dangerous. |
| `admin_settings_get` | `key` | One setting. |
| `admin_settings_changes` | `namespace` (optional) | The latest changes, newest first. |
| `admin_settings_set` | `key`, `value`, `confirm` (optional) | The changed setting. **Changes the whole platform.** A dangerous setting needs `confirm: true`. |

### Domains

The same operations are available as `smb domains`. Buying needs an owner or
admin of the team and a default payment method.

| Tool | Arguments | Returns |
| --- | --- | --- |
| `domains_search` | `query`, `tenant_id` (optional) | Names with availability and prices in cents. |
| `domains_quote` | `name`, `years`, `project_id`, `tenant_id` (all but `name` optional) | A price held for a few minutes. Charges nothing. |
| `domains_buy` | `quote_id`, `accept_price_cents`, `accept_terms` | The purchase. **Charges money.** |
| `domains_list` | `tenant_id` (optional) | The team's purchases. |
| `domains_show` | `id` | One purchase. |
| `domains_site_verifications_list` | `name`, `project_id` (optional) | The verification records (Google Search Console, Bing, Apple, Meta) the domain publishes, each `present` or `propagating`. |
| `domains_site_verifications_add` | `name`, `service`, `value`, `record_name` (only for `txt`), `project_id` (optional) | The published record. Only adds: an existing SPF or verification record stays. Refused for names not bought through smbCloud. |
| `domain_add` | `name`, `project_id` (optional) | Adds a domain you own elsewhere, with the proof record to publish. |
| `domain_verify` | `name`, `project_id` (optional), `cloudflare` or `namecheap` (optional) | Proves ownership. With a provider it publishes the proof record first, using `CLOUDFLARE_API_TOKEN`, or `NAMECHEAP_API_USER` and `NAMECHEAP_API_KEY` (else the team's saved Namecheap login). |
| `domains_dns_list` | `domain` and `project_id` (optional), or `id` of a purchase | The records. `domain` is any verified domain of the project. |
| `domains_dns_set` | the same, plus `records` and `dry_run` (optional, with `domain` only) | What changed. Creates and updates, never deletes. **Changes live traffic.** |
| `cloudflare_connection_show` | `tenant_id` (optional) | Whether the team is connected to Cloudflare. Connect in the console, on the Integrations page. |
| `namecheap_connection_show` | `tenant_id` (optional) | Whether the team saved a Namecheap API login, and the address to whitelist there. Save one in the console, on the Integrations page. |
| `godaddy_connection_show` | `tenant_id` (optional) | Whether the team saved a GoDaddy API key. Save one in the console, on the Integrations page. |
| `app_domain_add` | `frontend_app_id`, `name`, `with_www_redirect` and `publish_dns` (optional) | The app's domains. With `publish_dns` it also writes the record in the connected Cloudflare zone, DNS only, where the domain's `dns_writable` is true. |
| `app_domain_verify` | `frontend_app_id`, `domain_id`, `publish_dns` (optional) | The app's domains, after rechecking. `publish_dns` writes the record first. |
| `domains_contact_get` | `tenant_id` (optional) | The registrant contact, which holds personal data. |
| `domains_contact_set` | the contact fields, `tenant_id` (optional) | The saved contact. Replaces the whole of it. |

`smbcloud` can write DNS for a name bought through smbCloud Domains, and for a
verified domain on Cloudflare, Namecheap or GoDaddy once the team is connected.
Only Cloudflare has a proxy. A Namecheap zone is refused if it holds record types that cannot be
written back safely. The CLI equivalents:

```
smb domains cloudflare connect
smb domains namecheap connect
smb domains godaddy connect
smb domains dns list example.com
smb domains dns set example.com --type A --content 192.0.2.1 --dry-run
smb domains dns set example.com --file records.json
```

`records.json` is an array such as
`[{"type": "CNAME", "name": "www", "content": "host.example.net"}]`.

### Mail apps

A Mail app owns one domain's mail routing; it belongs to a project.

| Tool | Arguments | Returns |
| --- | --- | --- |
| `mail_list` | `project_id` (optional, defaults to the selected project) | The user's Mail apps. |
| `mail_show` | `id` | A single Mail app by ID. |
| `mail_new` | `name`, `domain`, `project_id` (optional), `aws_region` (optional) | The created Mail app. |
| `mail_update` | `id`, `name`/`domain`/`aws_region`/`sender_legal_name`/`sender_postal_address` (at least one) | The updated Mail app. |
| `mail_delete` | `id` | Confirmation. **Destructive and irreversible.** |

### Mail lists, broadcasts and sequences

Marketing broadcasts reach only contacts who said yes. A service notice, made by
passing `service_reason`, is for the person's own account and must not promote
anything.

| Tool | Arguments | Returns |
| --- | --- | --- |
| `mail_audience_list` | `app_id` | The app's contact lists. |
| `mail_audience_new` | `app_id`, `name`, `description` (optional) | The created list. |
| `mail_audience_delete` | `id` | Confirmation. **Destructive and irreversible.** |
| `mail_contact_list` | `audience_id` | The contacts and their consent. |
| `mail_contact_add` | `audience_id`, `email`, `first_name`/`last_name` (optional) | The created contact. |
| `mail_contact_import` | `audience_id`, `text` (`email,first_name,last_name` lines) | Counts of created, skipped and invalid. |
| `mail_contact_delete` | `id` | Confirmation. **Destructive.** |
| `mail_broadcast_list` | `app_id` | The app's broadcasts. |
| `mail_broadcast_show` | `id` | The broadcast and, once sent, delivery numbers. |
| `mail_broadcast_new` | `app_id`, `audience_id`, `from_email`, `subject`, `body_html`/`body_text`, `from_name`/`service_reason` (optional) | The saved draft. Nothing is sent. |
| `mail_broadcast_update` | `id`, any draft field, `marketing` (optional) | The updated broadcast. |
| `mail_broadcast_check` | `id` | Recipient and skipped counts, and the rendered email. |
| `mail_broadcast_test` | `id` | Sends to the signed-in user only. |
| `mail_broadcast_send` | `id`, `expected_recipients`, `scheduled_at` (optional) | The queued or scheduled broadcast. **Cannot be taken back.** |
| `mail_broadcast_cancel` | `id` | The canceled broadcast. |
| `mail_broadcast_delete` | `id` | Confirmation. |
| `mail_sequence_list` | `app_id` | The sequences with their emails. |
| `mail_sequence_new` | `app_id`, `name`, `from_email`, `service_reason`, `steps` (one or two), `from_name` (optional) | The created sequence. |
| `mail_sequence_update` | `id`, any of the above, `status` (`active` or `paused`) | The updated sequence. |
| `mail_sequence_delete` | `id` | Confirmation. **Destructive and irreversible.** |

Consent cannot be claimed through MCP. Import it with
`smb mail contact import --consent-source … --consented-at …`.

### Sending email

| Tool | Arguments | Returns |
| --- | --- | --- |
| `mail_send` | `from`, `to`, `subject`/`html`/`text`/`cc`/`bcc`/`reply_to`/`idempotency_key` (optional; one of `html` or `text` required) | The sent message with its delivery status. |

`mail_send` has two routes.

**With your login** (no setup): plain text, from the sender address of one of your
inboxes, for example `hello@example.com`. It accepts `from`, `to`, `subject` and
`text`; the other fields are refused. This route has no retry protection, so check
your sent mail before repeating a call that timed out.

**With a Mail app API key**: every field, from any address on the app's verified
domain. The key has to reach the server through its environment:

```json
{
  "mcpServers": {
    "smbcloud": {
      "command": "smb",
      "args": ["--mcp"],
      "env": { "SMB_MAIL_API_KEY": "smb_mail_your_key" }
    }
  }
}
```

Mint the key for your Mail app in the smbCloud console.

Reuse an `idempotency_key` and the original message comes back instead of a second
send, which is what you want when an agent retries after a timeout.

### Mail inboxes

An inbox route forwards mail arriving at one address under a Mail app's domain.

| Tool | Arguments | Returns |
| --- | --- | --- |
| `mail_inbox_new` | `app_id`, `local_part`, `forward_to_email`, `sender_email` (optional) | The created inbox route. |
| `mail_inbox_update` | `app_id`, `id`, `local_part`/`forward_to_email`/`sender_email` (at least one) | The updated inbox route. |
| `mail_inbox_delete` | `app_id`, `id` | Confirmation. **Destructive and irreversible.** |
| `mail_inbox_test` | `app_id`, `id`, `recipient_email`/`subject`/`body` (all optional) | The test delivery result. |

### Mail messages

Read-only access to an inbox's stored inbound message history.

| Tool | Arguments | Returns |
| --- | --- | --- |
| `mail_message_list` | `app_id`, `inbox_id`, `limit` (optional, default 10) | Recent inbound messages, newest first. |
| `mail_message_show` | `app_id`, `inbox_id`, `id` | A single inbound message. |

### Auth apps

An Auth app is a hosted identity/sign-in service for your own product's end
users; it belongs to a project.

| Tool | Arguments | Returns |
| --- | --- | --- |
| `auth_app_list` | `project_id` (optional, defaults to the selected project) | The user's Auth apps. |
| `auth_app_show` | `id` | A single Auth app by ID. |
| `auth_app_new` | `name`, `project_id` (optional), `support_email` (optional) | The created Auth app. |
| `auth_app_update` | `id`, `name`/`support_email` (at least one) | The updated Auth app. |
| `auth_app_delete` | `id` | Confirmation. **Destructive and irreversible.** |
| `auth_branding_show` | `id` | The name, logo URL and accent colour of the sign-in pages and emails, and each OAuth client's own values, which replace them. |
| `auth_branding_set` | `id`, `client` (optional), `name`/`logo_url`/`accent_color` (at least one; `""` restores the default) | The saved values. Live at once. |
| `auth_clients_list` | `id` | The app's OAuth clients: client ID, redirect URIs and branding. |
| `auth_sending_show` | `id` | The sending domain (the support email's): its DNS records, and whether it is verified and allowed. |
| `auth_sending_setup` | `id` | Registers the domain and returns the records to publish. The team must have verified the domain or its parent. |
| `auth_sending_publish` | `id` | Writes the records into the team's Namecheap zone, leaving MX and SPF alone. Login from `NAMECHEAP_API_USER` and `NAMECHEAP_API_KEY` in the server's environment, else the team's saved one. |
| `auth_sending_enable` | `id` | Lets the app send from the domain once verified. |
| `auth_sending_disable` | `id` | Stops it sending from the domain. **Its account mail stops.** |

### Mobile and TV app automation

Start a dedicated automation server instead of mixing device tools into the
cloud profile:

```sh
smb --mcp --scope automation
# or install the smaller standalone crate:
xcrs --mcp
```

> **Installing `xcrs`:** the standalone binary is published to
> [crates.io](https://crates.io/crates/xcrs) — install it with
> `cargo install xcrs`. It is **not** distributed through Homebrew; `brew
> install smbcloud-cli` only provides the `smb` binary (use `smb --mcp --scope
> automation` for the same tools without a separate install).

Both commands expose the same target-aware tools with the same names. Tool
names do not repeat the server brand because MCP clients already namespace
them by server.

**Recommended flow:**

1. Call `device_list` to discover Apple simulators and adb-connected Android
   phones, tablets, emulators, and TV devices.
2. Call `device_select` with the Apple simulator/runner details or Android adb
   serial. Later actions use that target by default.
3. Call `device_capabilities` before choosing an input or inspection action.
4. Use `screen_capture` or `ui_describe`/`ui_element_list` to
   inspect the app, then use semantic `ui_tap` or the raw `input_*` tools.

| Tool | Purpose |
| --- | --- |
| `device_list` | Discover available Apple simulators and Android adb devices. |
| `device_select` | Remember the Apple or Android target used by later actions. |
| `device_capabilities` | Report the selected target's supported automation operations. |
| `app_install_launch` | Boot, install, and launch an iOS simulator app bundle. |
| `app_launch` / `app_terminate` | Start or stop an installed app on the selected target. |
| `screen_capture` | Capture the selected target as a PNG image (on a ControlKit host, optionally just one app's window). |
| `url_open` | Open an HTTP(S) URL or custom scheme where the target supports it. |
| `ui_describe` / `ui_element_list` / `ui_tap` | Inspect or activate accessible elements through ControlKit (Apple) or AndroidKit (Android). |
| `input_tap` / `input_text` / `input_swipe` / `input_button` | Drive shared touch, text, gesture, and button actions. |
| `input_click` | Click a macOS target with pointer coordinates. |
| `input_key` / `input_drag` / `input_scroll` | Press keys and shortcuts, drag, and scroll in a macOS app. |
| `window_resize` | Move and resize a macOS app's main window, e.g. to a 16:9 size for store screenshots. |
| `input_spatial_tap` | Perform a visionOS spatial tap. |
| `orientation_get` / `orientation_set` | Read or update orientation where supported. |

See [ControlKit runners](./controlkit.md) for Apple runner setup and
[XCRS AndroidKit](./androidkit.md) for Android semantic UI automation. Android
tools require adb and an authorized device; Android TV app launches resolve the
device's Leanback launcher activity.

#### Automation migration in 0.5.0

The automation profile is a clean breaking replacement. Old Apple-default and
Android-prefixed names are not exposed as aliases because duplicate tools make
agent selection less reliable.

| Previous tools | Replacement |
| --- | --- |
| `smb_list_simulators`, `smb_android_device_list` | `device_list` |
| `smb_use_target` | `device_select` |
| `smb_capabilities` | `device_capabilities` |
| `smb_boot_and_install` | `app_install_launch` |
| `smb_launch_app`, `smb_android_app_launch` | `app_launch` |
| `smb_terminate_app`, `smb_android_app_terminate` | `app_terminate` |
| `smb_screenshot`, `smb_android_screenshot` | `screen_capture` |
| `smb_open_url`, `smb_android_open_url` | `url_open` |
| `smb_describe_ui` | `ui_describe` |
| `smb_list_elements` | `ui_element_list` |
| `smb_tap`, `smb_android_tap` | `input_tap` |
| `smb_type_text`, `smb_android_type_text` | `input_text` |
| `smb_swipe`, `smb_android_swipe` | `input_swipe` |
| `smb_button`, `smb_android_press_button` | `input_button` |
| `smb_click` | `input_click` |
| `smb_gesture` | `input_spatial_tap` |
| `smb_orientation_get` | `orientation_get` |
| `smb_orientation_set` | `orientation_set` |

The standalone server makes the same replacement without the former `xcrs_`
prefix.

## Safety: tools run without confirmation

The CLI's own `project delete`, `tenant delete`, and similar commands ask for
confirmation on a terminal — some require typing the resource's name back.
**MCP tools skip that entirely.** Destructive tools carry the `destructiveHint` annotation so clients can prompt you, but the server itself does not ask. MCP is a non-interactive protocol, so a
`*_delete` tool call executes immediately the moment the client sends it. The
calling agent — and the person directing it — is responsible for confirming
intent before invoking a destructive tool, exactly as with any other
irreversible action an assistant can take on your behalf.

If you want a harder guardrail, keep destructive operations out of an agent's
reach at the client level (most MCP clients let you allow/deny individual
tools per server) rather than relying on the server to ask twice.

## Not exposed as tools

These stay in the terminal on purpose:

- **`login`, `signup`, `logout`, `account forgot`.** They take credentials or
  end the session, and a password should not pass through a chat. Tools that
  need a session tell you to run `smb login`.
- **`env set`.** It takes a secret value. Use `env_vars_import` with a file.
- **`control-kit`.** Device automation lives in its own profile
  (`--scope automation`, above).

## Talking to it directly

You don't need an MCP client to try this — the server reads newline-delimited
JSON-RPC on stdin and writes responses on stdout. Diagnostics go to stderr and
logging goes to the on-disk log file, so stdout stays a clean protocol channel
end to end. A minimal handshake plus a tool listing:

```sh
printf '%s\n' \
  '{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2024-11-05","capabilities":{},"clientInfo":{"name":"probe","version":"0"}}}' \
  '{"jsonrpc":"2.0","method":"notifications/initialized"}' \
  '{"jsonrpc":"2.0","id":2,"method":"tools/list","params":{}}' \
  | smb --mcp
```

A tool call names the tool and its arguments:

```json
{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"project_show","arguments":{"id":"<id>"}}}
```

## FAQ

**Does the MCP server need a different install than the regular CLI?**
No — `smb --mcp` is the same binary you already use for `smb deploy`, `smb
project list`, and so on. There's nothing extra to install.

**Do I need to log in separately for MCP?**
No. Log in once with `smb login` on a terminal; every interface (headless,
`--tui`, `--mcp`) reads the same logins from `~/.smb/accounts.json`. `mail_send` uses it too, unless `SMB_MAIL_API_KEY` is set.

**Can I run multiple smbCloud MCP servers for different environments?**
Yes — register two entries with different `args` (e.g. one with `-e dev`, one
without) under different names, as shown above.

**Does selecting a tenant or project in an agent chat affect my terminal?**
No. `account_use`, `tenant_use` and `project_use` change that session only.

**Is the MCP server safe to point an autonomous agent at?**
Every write tool, including every `*_delete` tool and `deploy`, executes immediately with
no confirmation prompt, since MCP is non-interactive by design. Treat tool
access the way you'd treat handing someone your terminal with `smb` already
logged in: fine for a trusted agent you're directing, not something to expose
unsupervised.
