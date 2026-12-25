<!-- LOGO -->
<h1>
<p align="center">
  <img src="https://raw.githubusercontent.com/smbcloudXYZ/smbcloud-ascapi/d0b9b2dbe3af35292cbfa80497a89cd9c631c916/docs/assets/smbcloud-mark.png" alt="smbCloud Logo" width="128">
  <br>smbCloud CLI
</h1>
  <p align="center">
    smbCloud for agents and the people who run them.
    <br />
    <br />
    <a href="https://smbcloud.xyz/">Website</a>
    ·
    <a href="https://smbcloud.xyz/posts">Documentation</a>
    ·
    <a href="https://github.com/smbcloudXYZ/smbcloud-cli/releases">Releases</a>
  </p>
  <p align="center">
    <a href="https://crates.io/crates/smbcloud-cli"><img alt="Crates.io" src="https://img.shields.io/crates/v/smbcloud-cli"></a>
    <a href="https://github.com/smbcloudXYZ/smbcloud-cli/blob/main/LICENSE"><img alt="License" src="https://img.shields.io/github/license/smbcloudXYZ/smbcloud-cli"></a>
  </p>
</p>

## Installation

You can install the CLI a few different ways.

### With Cargo

```bash
cargo install smbcloud-cli
```

### Homebrew (MacOS/Linux)

```bash
brew tap smbcloudXYZ/tap && brew trust --tap smbcloudXYZ/tap
brew install cli
```

### With NPM

```bash
npm install -g @smbcloud/cli
```

### With PyPI

```bash
pip install smbcloud-cli
```

## Update

To update the CLI, run the same install command again.

## Uninstall

```bash
# With cargo
cargo uninstall smbcloud-cli

# With npm
npm uninstall -g @smbcloud/cli

# With Homebrew
brew uninstall cli
brew untap smbcloudXYZ/tap

# With pip
pip uninstall smbcloud-cli
```

## Usage

```bash
smb --help
```

## smb as an agent

`smb` is also an [Agent Client Protocol](https://agentclientprotocol.com) agent, built on
[Ed](https://github.com/ondeinference/ed). Ask it to deploy an app, look into a failed
deployment or list your Mail inboxes. The model is hosted by Onde Inference, or by an OpenAI API
compatible endpoint you choose.

```sh
smb login            # your smbCloud account, for the smbCloud tools
smb agent --login    # sign in with Onde Inference in your browser
smb agent            # chat in the terminal
```

In an editor you don't need `--login`: the editor offers **Sign in with Onde**, which opens the
same page. To paste a key or use another endpoint instead, run `smb agent --setup`.

To use it from an editor, point the editor at `smb agent --acp`. In Zed's settings:

```json
{
  "agent_servers": {
    "smb": { "type": "custom", "command": "smb", "args": ["agent", "--acp"] }
  }
}
```

The agent can read and edit files in your project, run commands and use the same smbCloud tools
as `smb --mcp`. What it reads, files included, is sent to the model provider. It asks before it
edits a file, runs a command or uses an smbCloud tool that changes something or can return a
secret. `smb agent --yolo` turns those prompts off.

When the agent commits its own work, it is told to credit itself:

```
Co-Authored-By: smbCloud Agent v<version> <noreply@smbcloud.xyz>
```

The model writes the commit message, so it can miss the line. Ask it to leave the line out if you
don't want it.

| Variable | Effect |
|---|---|
| `SMB_AGENT_PROVIDER` | `onde` or `openai` uses the key from the environment and offers terminal setup instead of the browser sign-in |
| `ONDE_API_KEY` | An Onde Inference key (`app-id:app-secret`) |
| `OPENAI_BASE_URL`, `OPENAI_API_KEY`, `OPENAI_MODEL` | An OpenAI API compatible endpoint |
| `SMB_AGENT_MODEL` | The model to use |
| `SMB_AGENT_YOLO` | `1` approves every action |
| `SMB_AGENT_MCP_SMBCLOUD` | `off` runs without the smbCloud tools |
| `SMB_AGENT_DATA_DIR` | Where the key and sessions are stored |

## Contributing

To work on the CLI locally:

- Set up your Rust tooling.
- Clone the repo.
- Add the required environment variables to `.env.local`.
- Run `cargo run`.

## Credits

This repo draws inspiration from [Sugar](https://github.com/metaplex-foundation/sugar).

It also borrows ideas from [the 12 factor CLI app](https://medium.com/@jdxcode/12-factor-cli-apps-dd3c227a0e46).

More CLI and deployment guides live in the [smbCloud docs](https://smbcloud.xyz/posts).

## License

[Apache-2.0](https://github.com/smbcloudXYZ/smbcloud-cli/blob/main/LICENSE)

## Copyright

© 2026 Seto Elkahfi ([smbCloud](https://smbcloud.xyz)). Distributed by [Splitfire AB](https://5mb.app).
