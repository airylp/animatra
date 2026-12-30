# Connecting an AI assistant

Animatra includes an MCP server. The assistant starts `animatra mcp`, which talks to the open
application; if it is closed, it opens it. You see each change as it happens.

```
AI assistant ──stdio──▶ animatra mcp ──local link──▶ Animatra window ◀── you
```

## Automatic

Press **Connect AI** in the application, or use the terminal:

| Command | Does |
|---|---|
| `animatra connect` | Shows a list to choose from |
| `animatra connect --list` | Shows which assistants were found |
| `animatra connect claude` | Connects one; see the names below |
| `animatra connect all` | Connects all the ones found |
| `animatra disconnect claude` | Undoes it |

Restart the assistant afterwards. Other servers in its configuration are kept, and a `.json.bak` copy
of the file is saved.

## By hand

Write the full path of the program if it is not in your `PATH`:

| System | Path |
|---|---|
| Linux | `~/.local/bin/animatra` |
| macOS | `/Applications/Animatra.app/Contents/MacOS/animatra` |
| Windows | `%LOCALAPPDATA%\Programs\animatra\animatra.exe` |

### Claude Code (`claude`)

```sh
claude mcp add --scope user animatra -- ~/.local/bin/animatra mcp
claude mcp list
```

### Codex CLI (`codex`)

```sh
codex mcp add animatra -- ~/.local/bin/animatra mcp
```

### Gemini CLI (`gemini`)

```sh
gemini mcp add --scope user animatra ~/.local/bin/animatra mcp
```

### Claude Desktop, Cursor, Windsurf, LM Studio and others

Add this to the configuration file of the client:

```json
{
  "mcpServers": {
    "animatra": {
      "command": "/home/you/.local/bin/animatra",
      "args": ["mcp"]
    }
  }
}
```

| Client | Name | File |
|---|---|---|
| Claude Desktop | `claude-desktop` | `claude_desktop_config.json` (Settings → Developer → Edit Config) |
| Cursor | `cursor` | `~/.cursor/mcp.json` |
| Windsurf | `windsurf` | `~/.codeium/windsurf/mcp_config.json` |
| LM Studio | `lmstudio` | `~/.lmstudio/mcp.json` (Program → Edit mcp.json) |

### VS Code (`vscode`)

In the user `mcp.json` (command **MCP: Open User Configuration**) the key is `servers`:

```json
{
  "servers": {
    "animatra": { "type": "stdio", "command": "/home/you/.local/bin/animatra", "args": ["mcp"] }
  }
}
```

## Chat inside the application

The **Assistant** tab uses Claude Code with your own account. In that chat Claude can only use the tools
of Animatra: it cannot run commands or read other files. Messages count towards your Claude plan.

## What the assistant can do

`animatra tools` prints the full list. In short: read the project, write the script, design characters,
place actors, add and choose cameras, add sounds, look at a storyboard, undo, save and export.

You can call the same tools from scripts:

```sh
animatra call get_project
animatra call update_shot '{"shot": "shot-2", "duration": 4}'
animatra call export_video '{"path": "film.mp4"}'
```

## Safety

- The link listens only on this computer, on a random port, and requires a key that is stored in a
  file only your user can read.
- An assistant cannot discard unsaved work: it has to save before opening another project.
- It can add audio files from your computer and write projects and videos where you tell it to.
- Animatra sends nothing to the Internet. What your assistant reads goes to its provider, under the
  terms you have with them.

## Problems

- **It does not appear in the assistant:** restart it and check `animatra connect --list`.
- **“Animatra did not start”:** open the application yourself and try again.
- **Server without a screen:** run `animatra serve`.
