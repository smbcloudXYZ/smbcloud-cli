# ACP registry entry

`agent.json` is the smbCloud Agent's entry in the
[ACP registry](https://agentclientprotocol.com/get-started/registry)
([agentclientprotocol/registry](https://github.com/agentclientprotocol/registry)). In the registry it
lives at `smbcloud-agent/agent.json`, with a copy of `icon.svg` from this directory next to it as
`smbcloud-agent/icon.svg`.

The agent is the `smb agent` subcommand, so there is nothing extra to build. The entry lists two ways
to run it, both as `smb agent --acp`:

- `binary`: the release assets for six platforms. macOS uses the `.tar.gz` archives, Linux and
  Windows the raw binaries.
- `npx`: `@smbcloud/cli@<version>`. The launcher package pulls in the platform binary.

The Linux binaries are built on Ubuntu 22.04, so they need glibc 2.35 or later and zlib.

Once the listing is merged, this folder is not part of the release process. The registry's
`update-versions` workflow runs every hour, finds new GitHub releases of this repo, and commits the
new version to the registry's `main` itself. It swaps the version in each download URL, takes the
`sha256` values from the digests GitHub records for the release assets, and bumps the npx package
version. That works as long as:

- releases are tagged `v<version>` and are not marked as prereleases,
- the asset names stay version-free (`smb-macos-arm64.tar.gz`, `smb-linux-amd64` and so on), which
  `.github/workflows/release-github.yml` takes care of,
- all six assets are attached to the release,
- the same version is published to npm by `release-npm.yml`.

The automation only touches the version, URLs, hashes and npx version. Changing anything else in the
listing (description, authors, icon) still takes a PR to the registry.

What the registry checks, and where this repo covers it:

- `initialize` returns the `onde` auth method ("Sign in with Onde"). The registry's CI starts the
  agent with an empty `HOME`, so that method is what it sees, and `--auth-check` accepts it.
- `session/new` returns `AUTH_REQUIRED` until a key is configured.
- `icon.svg` is a 16×16 monochrome icon drawn with `currentColor`.

## Submitting

1. Wait for the release's `CLI Release GitHub` and `CLI Release NPM` workflows to finish, then point
   `agent.json` at it:

   ```sh
   packaging/registry/update-agent.sh v<version>
   ```

   It needs `gh` and `jq`. It downloads the six assets, hashes them, and writes the version, the npx
   package version, the URLs and the `sha256` values. Commit the result.

2. In your fork of the registry, branch off `upstream/main`, copy the files and validate:

   ```sh
   git checkout -b add-smbcloud-agent upstream/main
   mkdir smbcloud-agent
   cp ../smbcloud-cli/packaging/registry/agent.json smbcloud-agent/agent.json
   cp ../smbcloud-cli/packaging/registry/icon.svg smbcloud-agent/icon.svg
   uv run --with jsonschema .github/workflows/build_registry.py --dry-run
   ./.github/workflows/scripts/run-registry-docker.sh \
     python3 .github/workflows/verify_agents.py --agent smbcloud-agent --auth-check
   ```

   The build script checks that every download URL answers, so run it after the release is
   published.

3. Push the branch to your fork and open the PR against `agentclientprotocol/registry`.
