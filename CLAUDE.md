# Animatra

Read `docs/SPECIFICATION.md` for the architecture.

- Code, comments and documentation in English. Texts of the interface in English, Spanish and French (`l.t(en, es, fr)`).
- `core` must never depend on the engine. A new edit is a `Command` in `core`, a tool in `ai/src/tools.rs` and, if useful, a control in `app/src/ui.rs`.
- `evaluate` must stay deterministic: no clocks or random numbers.
- Check: `cargo clippy --workspace --all-targets -- -D warnings` and `cargo test --workspace`.
- See the result: `cargo run -p animatra -- call render_frame '{"shot":"shot-1"}'`, or set `ANIMATRA_WINDOW_PNG=file.png` to capture the window.
- Set `ANIMATRA_HOME` to a temporary folder in tests, so the user's library and settings are not touched.
- `windows/animatra.ico` is generated: `animatra --ico windows/animatra.ico`.
