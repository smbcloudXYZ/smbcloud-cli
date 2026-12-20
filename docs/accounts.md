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

## What is kept per account

Each account has its own token **and its own session**: the tenant and project
selected with `smb tenant use` and `smb project use`. Switching accounts brings
back the selection that account had, so one account is never sent a tenant id
that only another account can see.

Everything else that talks to the API (deploys, `smb mcp`, `smb agent`) uses the
active account.

## Where it is stored

Accounts live in `~/.smb/accounts.json` (`~/.smb-dev/accounts.json` for
`--environment dev`), readable by you only. Accounts are keyed by user id, so
changing an email address does not orphan a stored token.

A login from before this feature (`~/.smb/token` and the global
`~/.smb/config.toml` selection) is moved into `accounts.json` the next time you
run `smb login`, `smb switch`, `smb logout` or `smb account list`. The token file
is still read until then, and it is still how CI supplies a token (see
[CI mode](ci.md)).

`SMB_TOKEN` is unaffected: where it is supported (deploys), it overrides the
active account.
