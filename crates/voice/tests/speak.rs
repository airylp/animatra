use animatra_voice::*;

/// Downloads 135 MB: `cargo test -p animatra-voice -- --ignored`.
#[test]
#[ignore]
fn speaks_on_this_system() {
    let dir = std::env::var_os("ANIMATRA_VOICES").map_or_else(|| std::env::temp_dir().join(format!("animatra-voices-{}", std::process::id())), Into::into);
    install(&dir, |_, _| {}).unwrap();
    let line = |text: &str, lang: &str, speaker| Line { text: text.into(), lang: lang.into(), speaker, speed: 1.0, out: dir.join(format!("test-{lang}.wav")) };
    let lines = [line("¡Hola! ¿Estás bien, niño?", "es", 2), line("Hello, are you all right?", "en", 10)];
    speak(&dir, &lines).unwrap();
    for l in &lines {
        let wav = std::fs::read(&l.out).unwrap();
        let samples: Vec<i16> = wav[44..].as_chunks::<2>().0.iter().map(|b| i16::from_le_bytes(*b)).collect();
        let seconds = samples.len() as f32 / RATE as f32;
        assert!((0.8..6.0).contains(&seconds) && samples.iter().any(|s| s.unsigned_abs() > 3000), "{seconds} s");
    }
    if std::env::var_os("ANIMATRA_VOICES").is_none() {
        // Windows keeps the libraries of the engine locked until this process ends.
        let removed = std::fs::remove_dir_all(dir);
        assert!(cfg!(windows) || removed.is_ok(), "{removed:?}");
    }
}
