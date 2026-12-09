# The smbCloud Agent

`smb agent` is a coding and operations agent that ships inside the `smb` binary. It can read and edit
the files in your project, run commands, and use the same smbCloud tools that `smb --mcp` serves, so
it can deploy an app, check a deployment or send a test email in the same conversation.

```sh
smb login          # the smbCloud tools use this session
smb agent          # chat in your terminal
```

It asks before it edits files, runs a command or changes something in smbCloud. `--yolo` (or
`SMB_AGENT_YOLO=1`) skips the questions, so keep it for a throwaway directory or a CI job you trust.

## In an editor

`smb agent --acp` speaks the [Agent Client Protocol](https://agentclientprotocol.com) over stdio, so
an editor that supports ACP, such as Zed, can run it as an agent. Point the editor at the `smb`
binary with the arguments `agent --acp`.

To choose a provider and key from the editor, an ACP client adds `--setup` to the agent's own
arguments. `smb agent --login` signs in to Onde Inference in a browser.

## The model

The agent calls a hosted model; nothing is downloaded to your machine. Choose where it comes from:

```sh
smb agent --login        # sign in with Onde Inference in your browser
smb agent --setup        # pick a provider and paste its API key
smb agent --list-models  # list what the configured provider serves
```

Two providers are supported: Onde Inference, and any OpenAI API compatible endpoint. For scripts and
CI, set `SMB_AGENT_PROVIDER` to `onde` or `openai`, put the key in `ONDE_API_KEY` or `OPENAI_API_KEY`,
and pick a model with `SMB_AGENT_MODEL`.

## Tools

The smbCloud tools are the ones in [MCP](./mcp.md), started as a built-in MCP server of the same
binary and signed in with your `smb login` session. A tool server a client passes in under the name
`smbcloud` replaces it. Set `SMB_AGENT_MCP_SMBCLOUD=off` to run the agent without the smbCloud tools.

## Which interface should I use?

| You want to | Use |
|---|---|
| Run a command yourself, or from a script | `smb <command>`, with `--ci` in pipelines |
| Let your own assistant (Claude, Cursor, Codex) call smbCloud | `smb --mcp`, see [MCP](./mcp.md) |
| Talk to an agent that already has smbCloud wired in | `smb agent` or `smb agent --acp` |

See [Interfaces](./interfaces.md) for how they compare.
