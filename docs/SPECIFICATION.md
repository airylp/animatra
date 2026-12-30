# Specification

Animatra creates animated 3D short films for YouTube, edited by a person and an AI in the same project.

## Decisions

| Topic | Decision |
|---|---|
| Engine | Starts on an existing one (Bevy), replaced piece by piece with our own |
| Styles | Cartoon, anime and stop motion, aiming at advanced features |
| Desktop | The complete application |
| Web | An ordinary HTML page, served by the application, that edits the same project |
| AI | Any assistant with MCP; Claude is the first one tested. Everything also works without AI |
| Cameras | Virtual, several per shot, from a reference catalog; the AI's recommendation is the default |
| Characters | Proposed from the script, kept in a local library; a shared public library later |
| Voices | Synthetic by default, also recorded |
| License | MIT. FFmpeg is a separate program, not linked |

## Architecture

**The project does not know the engine.** This is what makes replacing the engine possible.

| Crate | Contents | Uses the engine |
|---|---|---|
| `core` | Project, script, characters, shots, commands, undo, and the state of the film at any second | No |
| `engine` | Draws that state: shading, outlines, characters, sets, offline frames | Yes |
| `media` | Sound mix, MP4 and subtitles through FFmpeg | No |
| `ai` | Tools, MCP server, local link and connection of assistants | No |
| `app` | Window, command line, chat, and the server and page for the browser | Yes |
| `voice` | Generated voices: downloads the engine once and speaks in a process of its own | No |
| `web` | The engine compiled to WebAssembly: draws the film in the page | Yes |

- **Every change is a `Command`.** The window and the assistants use the same ones, so all work can be
  reviewed and undone in the same way.
- **`evaluate(project, second)` returns the whole picture** (poses, faces, camera) and always gives the
  same result. Preview, export and images for the assistant share it.
- The assistant's images and the export are drawn by another process, so the window never stops.
- The web page keeps no copy of the project: it sends the same tools as an assistant and shows the result.
- A project is one readable `.animatra` file (JSON), with its sounds in `audio/`.

## Shot catalog

- **Framing:** from extreme wide shot to detail.
- **Angle:** eye level, high, low, overhead, from below, Dutch.
- **Relation:** single, over the shoulder, two-shot, point of view.
- **Movement:** static, pan, tilt, tracking, push in, pull out, orbit, crane, handheld.

Fixed rules propose the first cameras with a reason for each; the assistant can improve them. Cuts that
cross the 180° line are reported as warnings.

## Roadmap

1. **v0.1 (this one):** script to MP4, proposed characters, local library, virtual cameras, three
   styles, any MCP assistant, installers, work from the browser.
2. **v0.2:** built-in chat with more providers, finer control of performances and timing, updater.
3. **v0.3:** voice recording in the application and mouth shapes for each sound. Generated voices and a mouth that
   follows the volume are already in v0.1.
4. **v0.4:** advanced styles: speed lines, felt and clay materials, depth of field.
5. **v0.5:** advanced character creator, imported models, more sets and props.
6. **v0.6:** web version that needs no computer running Animatra.
7. **Later:** our own engine by parts (shading, cameras, animation, renderer), hair and cloth, public library.
