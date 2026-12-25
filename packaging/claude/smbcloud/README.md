# smbCloud for Claude

This plugin connects Claude to your [smbCloud](https://smbcloud.xyz) account. Claude can look up your teams, projects, Auth apps, deployments, domains and DNS records, all read-only. It can read and search the mail in your smbCloud Mail inboxes, send messages from an inbox you own, run a web search, and add the verification record Google, Bing, Apple or Meta ask for on a domain you bought through smbCloud, all from the conversation.

## What you can ask

- "What came in overnight on my support inbox?"
- "Which of my projects deployed this week, and did anything fail?"
- "Which social logins are on for my Auth app?"
- "Find the email from the accountant about the March invoice and summarize it."
- "Reply to the last message in my sales inbox saying we can meet on Thursday."
- "Add this Google Search Console verification value to the domain I bought through smbCloud."
- "Search the web for the current DMARC recommendations and check them against my domain's setup."

## Tools

The plugin adds two MCP servers. `smbcloud` is hosted by smbCloud and has these tools:

| Tool | What it does |
| --- | --- |
| `whoami` | Shows the account you are signed in as. |
| `tenant_list` | Lists your teams and your role in each. |
| `project_list` | Lists the projects in your teams. |
| `project_show` | Shows one project. |
| `auth_app_list` | Lists your Auth apps. |
| `auth_app_show` | Shows one Auth app: password rules, redirect URLs, social logins and user count. No secrets and no user records. |
| `frontend_app_list` | Lists your deployable apps. |
| `frontend_app_show` | Shows one app and its custom domains. No environment variables or deploy config. |
| `deployments` | Lists a project's deployments, newest first. |
| `deployment_show` | Shows one deployment. |
| `deploy_plan` | Shows a team's Deploy plan and how much of it is used. |
| `domains_list` | Lists the domains your teams bought through smbCloud. |
| `domains_dns_list` | Lists a domain's nameservers and DNS records. |
| `list_mailboxes` | Lists your inboxes. |
| `list_messages` | Lists received messages in an inbox. |
| `get_message` | Reads one message. |
| `search_messages` | Searches the messages in an inbox. |
| `list_sent_messages` | Lists messages sent from an inbox. |
| `send_message` | Sends an email from one of your inboxes. This sends real mail. |
| `web_search` | Searches the web. |
| `domains_site_verifications_list` | Lists the verification records (Google Search Console, Bing, Apple, Meta) a domain you bought through smbCloud already publishes. |
| `domains_site_verifications_add` | Adds one of those records to a domain you bought through smbCloud. It only adds and never replaces another record. |

Claude can only reach the teams, projects, inboxes and domains of the account you sign in with. Verification records can only be added to domains bought through smbCloud.

## The smbCloud CLI server (Claude Code)

`smbcloud-cli` runs on your computer. Claude Code starts it with `npx`, which downloads the `@smbcloud/cli` package from npm at a fixed version. It needs Node.js and a one-time `smb login` in a terminal.

It manages projects, teams, deployments, Auth apps, Mail apps and domains. To deploy, it reads the project folder you point it at and builds it on your machine. It uses the login that `smb login` stored in your home folder.

Some of its tools delete resources, change DNS or buy domains with your team's payment method. Claude asks before running them.

## Signing in

The first time you use the plugin, Claude opens a smbCloud page in your browser. Sign in, check the app and permissions it shows, and choose Allow. Claude then holds an access token for the `mcp` scope. You can sign out of the connection from Claude at any time.

## What data is sent where

The hosted server is `https://api.smbcloud.xyz/v1/mcp`, the smbCloud API. Claude sends it the arguments for each tool (an inbox, a project, a search query, the text of a message you ask it to send) and gets back the results (account details, message contents and metadata). The plugin folder itself has no scripts, executables, or hooks.

The `smbcloud-cli` server is the exception to "hosted only": it is a program that runs on your computer, downloaded from npm. It sends your commands and, when you deploy, your project's build to smbCloud. It reads the login and settings that the CLI keeps in your home folder and in the project's `.smb` folder.

`web_search` runs on a third-party search provider: smbCloud passes it the search query and the number of results requested, and nothing else. The [privacy policy](https://smbcloud.xyz/privacy-policy) names the provider and says what smbCloud keeps.

`send_message` sends email on your behalf, and the recipient sees it come from your inbox. Check what Claude proposes before you approve it.

## Privacy

smbCloud's privacy policy is at <https://smbcloud.xyz/privacy-policy>.

## Support and license

Issues and questions: <https://github.com/smbcloudXYZ/smbcloud-cli/issues>. Licensed under Apache-2.0.
