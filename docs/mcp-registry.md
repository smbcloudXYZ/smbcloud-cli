# MCP Registry

The repository publishes two MCP servers to the [official MCP Registry](https://registry.modelcontextprotocol.io):

- **`io.github.smbcloudXYZ/smbcloud-cli`** — the `smb --mcp` server for smbCloud projects, Mail, Auth, tenants, and deployments.
- **`io.github.smbcloudXYZ/xcrs`** — **XCRS Mobile & TV Automation**, available through `xcrs --mcp` or `smb --mcp --scope automation` for Xcode, ControlKit, CoreDevice, and adb workflows.

The registry is a metadata index — it doesn't host binaries. The smbCloud
listing offers the hosted Streamable HTTP server as well as packages published
to npm and NuGet, while the standalone XCRS listing points at the `xcrs` crate
on crates.io.

For running and configuring the server itself, see [MCP Server](./mcp.md).

## What makes up the listing

| Piece | Where |
| --- | --- |
| smbCloud server metadata | [`server.json`](../packaging/mcp/server.json) in `packaging/mcp/` |
| XCRS server metadata | [`server-xcrs.json`](../packaging/mcp/server-xcrs.json) in `packaging/mcp/` |
| npm ownership proof | `mcpName` in the generated `@smbcloud/cli` `package.json` (`packaging/npm/scripts/render-main-package.cjs`) |
| NuGet ownership proof | `<!-- mcp-name: ... -->` in `packaging/nuget/smbcloud-cli/README.md` |
| Cargo ownership proof | Visible `mcp-name: ...` text in `crates/xcrs/README.md` |
| Publishing | `.github/workflows/release-mcp-registry.yml` |

The registry checks each listed package for a marker naming the server. If the
marker is missing or doesn't match `name` in `server.json`, publishing fails
with "Registry validation failed for package".

The markers ship *inside* the published artifacts, so they have to be in place
before the npm and NuGet packages are built — a version published before the
marker landed can never be listed, since neither registry lets you overwrite a
version. The publish workflow checks the real published artifacts (not just the
sources in this repo) and stops early if a marker is missing.

### Why the name is `io.github.smbcloudXYZ/...`

The namespace has to match the authentication method. We authenticate with
GitHub OIDC from Actions, which grants the `io.github.smbcloudXYZ/*` namespace
(the reverse-DNS form of the `smbcloudXYZ` org).

**The casing matters.** The registry grants the namespace with the org's exact
GitHub casing, and compares case-sensitively — `io.github.smbcloudxyz/...` is
rejected with a 403 even though GitHub itself treats org names
case-insensitively. Every marker has to use the same `smbcloudXYZ` spelling.

Publishing under
`xyz.smbcloud/*` instead would mean domain-based auth: a `v=MCPv1` TXT record on
`smbcloud.xyz` plus an Ed25519 private key stored as a repo secret. OIDC needs
no secret at all, so that's what we use.

### Available connections

- **Hosted** — Streamable HTTP at `https://api.smbcloud.xyz/v1/mcp`.

- **npm** — `@smbcloud/cli`, launched as `npx @smbcloud/cli --mcp`. The package
  declares a single binary (`smb`), so `npx` resolves it despite the name
  difference.
- **NuGet** — `SmbCloud.Cli`, launched as `dnx SmbCloud.Cli --mcp`.

PyPI is deliberately not listed. The `smbcloud-cli` wheel installs its
executable as `smb` (maturin `bindings = "bin"`), and `uvx smbcloud-cli` looks
for an executable matching the distribution name, so the launch command the
registry hands to clients wouldn't work. Adding PyPI would mean shipping an
extra console script named `smbcloud-cli`. Homebrew and the direct GitHub
release binaries have no registry package type at all; those install paths stay
documented in [Install](./cli-install.md).

## Releasing a new version

Each server metadata file carries its version twice — once for the server, once
per package — and both are updated by `make patch | minor | major` along with
the rest of the release metadata (`scripts/sync-release-version.mjs`).

Publishing is chained off the release: pushing a `v*` tag runs the crates.io
workflow, which fans out to the distribution workflows, and **CLI Release NPM**
triggers **CLI Release MCP Registry** once the base package is published. It
hangs off npm rather than the fan-out because the listing requires the npm
package, and npm publishes its platform binaries first, so it can finish after
NuGet. NuGet is optional: the run drops it from the listing when nuget.org has
not indexed the version yet.

The registry fetches the package metadata during publish, so
`@smbcloud/cli@<version>` must already exist. The workflow polls npm for up to
ten minutes, which only matters for a manual dispatch made while npm is still
building. `SmbCloud.Cli <version>` is checked once: if nuget.org has indexed it,
the listing keeps NuGet, otherwise that version lists npm only.

To publish by hand — a re-run after a transient failure, say — dispatch it with
the tag:

```sh
gh workflow run release-mcp-registry.yml -f tag=v0.4.13
```

Confirm both listings afterwards:

```sh
curl "https://registry.modelcontextprotocol.io/v0.1/servers?search=io.github.smbcloudXYZ/smbcloud-cli"
curl "https://registry.modelcontextprotocol.io/v0.1/servers?search=io.github.smbcloudXYZ/xcrs"
```

## Publishing by hand

Rarely needed, but if Actions is unavailable:

```sh
brew install mcp-publisher
mcp-publisher login github        # device flow, needs push access to smbcloudXYZ
(cd packaging/mcp && mcp-publisher publish)   # reads ./server.json
```

The release workflow publishes `packaging/mcp/server.json`, then temporarily swaps in
`packaging/mcp/server-xcrs.json` and publishes the standalone entry as well. Versions are
immutable — republishing the same version is rejected. Fixing a bad listing
means shipping a new patch version.
