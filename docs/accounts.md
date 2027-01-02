# Multiple accounts

`smb` can stay logged in to several smbCloud accounts at once, the way `gh auth`
does, and switch between them without logging out.

```bash
smb login                      # logs in; run it again to add another account
smb account list               # every account, ✓ marks the active one
smb switch                     # with two accounts, toggles to the other one
smb switch me@example.com      # or name the account
smb logout --user me@example.com   # log out of one account; the rest stay
smb logout                     # log out of the active account
```

With more than two accounts, `smb switch` without an address asks which one.
`smb account switch` and `smb account logout` are the same commands under the
`account` group.

## Act as another account without switching

`smb switch` changes the account for every terminal and agent on the computer.
To use another logged-in account for one command, name it by email or by id:

```bash
smb --account me@example.com deploy
SMB_ACCOUNT=me@example.com smb project list   # or export it for one terminal
```

`--account` wins over `SMB_ACCOUNT`, and both win over the active account. The
command also uses that account's own tenant and project. If the account is not
logged in, the command stops; it never falls back to the active one. An empty
name is an error too.

`login`, `logout` and `switch` do not take `--account`. `smb --account
me@example.com agent` locks the agent's smbCloud tools to that account. An MCP
session has its own account, tenant and project: see [MCP Server](mcp.md).

## What is kept per account

Each account has its own token **and its own session**: the tenant and project
selected with `smb tenant use` and `smb project use`. Switching accounts brings
back the selection that account had, so one account is never sent a tenant id
that only another account can see.

Everything else that talks to the API (deploys, `smb mcp`, `smb agent`) uses the
active account, unless you name another one.

## Deploying a project of another account

When nobody named an account and the active one cannot open the project, `smb
deploy` and `smb migrate` look for a logged-in account that can, ask before using
it, and remember your answer for that project on this computer. The active
account does not change.

With `--ci`, or without a terminal, nothing is asked: a remembered choice is
used, and otherwise the command stops and names the `--account` flag to add.
`--account` and `SMB_ACCOUNT` win over a remembered choice, and then no other
account is tried. A network or server error stops the command; it is never read
as "this account has no access".

## Accounts remembered per project

`smb account projects` lists which account this computer uses to deploy each
project, and `smb account projects --forget <project id>` removes one. The list
is kept in `~/.smb/project-accounts.json` as project and account ids, without
emails or tokens, and nothing about it is written into a repository.

## Where it is stored

Accounts live in `~/.smb/accounts.json` (`~/.smb-dev/accounts.json` for
`--environment dev`), readable by you only. Accounts are keyed by user id, so
changing an email address does not orphan a stored token.

A login from before this feature (`~/.smb/token` and the global
`~/.smb/config.toml` selection) is moved into `accounts.json` the next time you
run `smb login`, `smb switch`, `smb logout` or `smb account list`. The token file
is still read until then, and it is still how CI supplies a token (see
[CI mode](ci.md)).

`SMB_TOKEN` is unaffected: where it is supported (`smb deploy` and `smb env`), it
overrides the active account. Setting it and naming an account is an error.
