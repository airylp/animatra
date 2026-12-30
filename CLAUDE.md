# Animatra

Read `docs/SPECIFICATION.md` for the architecture.

- Code, comments and documentation in English. Texts of the interface in English, Spanish and French (`l.t(en, es, fr)`).
- `core` must never depend on the engine. A new edit is a `Command` in `core`, a tool in `ai/src/tools.rs` and, if useful, a control in `app/src/ui.rs`.
- `evaluate` must stay deterministic: no clocks or random numbers.
- Check: `cargo clippy --workspace --all-targets -- -D warnings` and `cargo test --workspace`.
- See the result: `cargo run -p animatra -- call render_frame '{"shot":"shot-1"}'`, or set `ANIMATRA_WINDOW_PNG=file.png` to capture the window.
- Set `ANIMATRA_HOME` to a temporary folder in tests, so the user's library and settings are not touched.
- `windows/animatra.ico` is generated: `animatra --ico windows/animatra.ico`.
- The web page is `crates/app/web` (plain HTML, CSS and JavaScript, no framework; texts `t(en, es, fr)`). What only the page may ask for is in `Host::page`, out of reach of assistants.
- After changing `core`, `engine` or `web`, run `scripts/build-web.sh` before building `animatra`, which includes the result.
- Generated voices are worked out from the project (`core/src/voice.rs`, `app/src/voices.rs`): they are placed with `Editor::amend`, never as a step of the undo history.
- `crates/voice/src/ffi.rs` matches one exact version of sherpa-onnx. If it changes, check every structure and run `cargo test -p animatra-voice -- --ignored`.
