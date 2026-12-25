<p align="center">
  <img src="https://raw.githubusercontent.com/smbcloudXYZ/smbcloud-ascapi/d0b9b2dbe3af35292cbfa80497a89cd9c631c916/docs/assets/smbcloud-mark.png" alt="smbCloud Logo" width="96">
</p>

<h1 align="center">smbCloud CLI</h1>

<p align="center"><strong>smbCloud for agents and the people who run them.</strong></p>

<p align="center">
  <a href="https://crates.io/crates/smbcloud-cli"><img alt="Crates.io" src="https://img.shields.io/crates/v/smbcloud-cli"></a>
  <a href="https://www.npmjs.com/package/@smbcloud/cli"><img alt="npm" src="https://img.shields.io/npm/v/@smbcloud/cli"></a>
  <a href="https://www.nuget.org/packages/SmbCloud.Cli"><img alt="NuGet" src="https://img.shields.io/nuget/v/SmbCloud.Cli"></a>
  <a href="https://github.com/smbcloudXYZ/homebrew-tap"><img alt="Homebrew" src="https://img.shields.io/badge/homebrew-tap-orange?logo=homebrew"></a>
  <a href="https://pypi.org/project/smbcloud-cli/"><img alt="PyPI" src="https://img.shields.io/pypi/v/smbcloud-cli"></a>
  <a href="https://registry.modelcontextprotocol.io/v0.1/servers?search=io.github.smbcloudXYZ/smbcloud-cli"><img alt="MCP server" src="https://badge.mcpx.dev?type=server&features=resources,tools" title="MCP server with features"></a>
  <a href="https://github.com/smbcloudXYZ/smbcloud-cli/actions/workflows/ci.yml"><img alt="CI" src="https://img.shields.io/github/actions/workflow/status/smbcloudXYZ/smbcloud-cli/ci.yml?label=ci"></a>
  <a href="https://github.com/smbcloudXYZ/smbcloud-cli/blob/main/LICENSE"><img alt="Apache-2.0 License" src="https://img.shields.io/badge/license-Apache%202.0-blue.svg"></a>
</p>

`smb` is one binary with three ways in: a headless CLI, an MCP server and a coding agent. Through any of them, smbCloud Deploy, Auth, Mail and GresIQ work without a browser. Each capability reaches you through the REST API first, then `smb`, then MCP, and all three cover the same operations. An agent, a CI job and a person at a terminal run the same commands against the same account.

## Install

```sh
brew tap smbcloudXYZ/tap && brew trust --tap smbcloudXYZ/tap && brew install cli
npm install -g @smbcloud/cli
cargo install smbcloud-cli
```

More ways, including .NET, pip, shell, PowerShell and pre-built binaries, are in [docs/install.md](docs/install.md).

## Three ways in

- **Headless.** `smb login && smb init && smb deploy` takes you from a fresh login to a first deploy. `smb --ci` turns prompts off, so a missing answer fails fast instead of hanging a pipeline. See [interfaces](docs/interfaces.md), [CI mode](docs/ci.md) and [multiple accounts](docs/accounts.md).
- **MCP tool.** `smb --mcp` serves 50 smbCloud tools over the [Model Context Protocol](https://modelcontextprotocol.io) to Claude, Cursor, Codex or any other MCP client. It is listed in the MCP Registry as `io.github.smbcloudXYZ/smbcloud-cli`, and the hosted server is also a [Claude plugin](docs/claude-plugin.md) and an [OpenAI plugin](docs/openai-plugin.md). See [MCP](docs/mcp.md).
- **smbCloud Agent.** `smb agent` opens a chat in your terminal that uses the same tools, and asks before it changes anything. `smb agent --acp` serves it to an editor that speaks the Agent Client Protocol, such as Zed. See [the agent](docs/agent.md).

For mobile and TV automation, `smb --mcp --scope automation` exposes Xcode, ControlKit, CoreDevice and adb tools. See [ControlKit](docs/controlkit.md).

## Docs

[Install](docs/install.md), [interfaces](docs/interfaces.md), [CI](docs/ci.md), [MCP](docs/mcp.md), [agent](docs/agent.md), [MCP Registry](docs/mcp-registry.md), [Claude plugin](docs/claude-plugin.md), [OpenAI plugin](docs/openai-plugin.md), [ControlKit](docs/controlkit.md), [AndroidKit](docs/androidkit.md), [development](docs/development.md). The index is [docs/README.md](docs/README.md).

## Contributing

Read [CONTRIBUTING.md](CONTRIBUTING.md) to get started. Contributions are welcome.

## License

[Apache-2.0](LICENSE)

## Copyright

© 2026 Seto Elkahfi ([smbCloud](https://smbcloud.xyz)). Distributed by [Splitfire AB](https://5mb.app).
