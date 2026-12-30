# Animatra

Make animated 3D short films for YouTube, together with your AI assistant.

Write a script and Animatra proposes the characters, builds the scenes and places several virtual
cameras for every line. You choose the takes, adjust them and export an MP4. An AI assistant such as
Claude can do any of those steps in the same project while you watch, and you can undo whatever it does.

![Animatra](docs/screenshot.png)

> **Preview (v0.1).** It already makes complete short films with voices, but many things will change. See the
> [roadmap](docs/SPECIFICATION.md#roadmap).

## Install

**Linux and macOS**

```sh
curl -fsSL https://raw.githubusercontent.com/airylp/animatra/main/install.sh | sh
```

**Windows 10/11** (PowerShell), or download `setup.exe` from [Releases](https://github.com/airylp/animatra/releases)

```powershell
irm https://raw.githubusercontent.com/airylp/animatra/main/install.ps1 | iex
```

The installer needs no administrator rights, except to add [FFmpeg](https://ffmpeg.org) if you do not
have it (it writes the videos). Run it again to update or uninstall.

You need a graphics card with Vulkan, DirectX 12 or Metal. Without one, Animatra still works, but slowly.

## Connect your AI

The installer and the first start show a wizard that finds the assistants on your computer and connects
them. Later, use the **Connect AI** button or:

```sh
animatra connect            # choose from a list
animatra connect claude     # Claude Code
animatra connect all        # every assistant found
```

It works with Claude Code, Claude Desktop, Codex CLI, Gemini CLI, Cursor, Windsurf, VS Code, LM Studio
and any other client of the [Model Context Protocol](https://modelcontextprotocol.io).
See **[Connecting an AI assistant](docs/CONNECT.md)**.

Then ask for something:

> Write a 30-second story about a cat who finds a broken robot. Use low angles when the robot stands up.

With Claude Code installed you can also chat inside the application, in the **Assistant** tab.

## Work from the browser

```sh
animatra web
```

It prints a private link. Open it to write, edit, compare cameras, play the film and export, from this
computer or, with `--listen`, from another one or a phone. It shares the project with the window and with
your assistant. See **[Animatra in the browser](docs/WEB.md)**.

## Voices

Characters speak by themselves, with voices generated on your computer in English, Spanish and French, and
their mouths follow the sound. See **[Voices](docs/VOICES.md)**.

## Your first film

1. Open the **Script** tab and press **Example**, or [write your own](docs/SCRIPT.md).
2. Press **Update scenes**. Check the proposed characters, adjust them and approve them. Save the
   ones you like to your library to use them in other films.
3. Move along the timeline. In each shot, turn on **See all** to compare the cameras and click the best one.
4. Pick a style: cartoon, anime or stop motion.
5. Listen to the voices, add music, then **Export video**. You get an `.mp4` and an `.srt` with subtitles.

Space plays and pauses, the arrow keys move one frame, and Ctrl/⌘+Z undoes.

## Build from source

You need Rust 1.97.1 or later, and FFmpeg to export. On Linux no extra system headers are required.

```sh
scripts/build-web.sh                  # optional: includes the web page
cargo run --release -p animatra
cargo test --workspace
```

[Specification and architecture](docs/SPECIFICATION.md) · [MIT license](LICENSE)
