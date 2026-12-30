use animatra_core::{Command, Editor};
use animatra_media as media;
use std::process::Command as Run;

fn film() -> Editor {
    let mut e = Editor::default();
    e.run(Command::WriteScript { script: "Ana waves.\n\nANA\nHello there!".into() }).unwrap();
    e.run(Command::SetFormat { width: 320, height: 180, fps: 12 }).unwrap();
    e
}

#[test]
fn subtitles_follow_the_shots() {
    let s = media::srt(film().project());
    assert!(s.starts_with("1\n00:00:02,400 --> "), "{s}");
    assert!(s.contains("Hello there!"));
}

#[test]
fn encodes_a_video_with_sound_in_its_place() {
    if !media::has_ffmpeg() {
        eprintln!("FFmpeg is not installed: test skipped");
        return;
    }
    let dir = std::env::temp_dir().join(format!("animatra-media-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let ok = Run::new(media::ffmpeg()).args(["-y", "-loglevel", "error", "-f", "lavfi", "-i", "sine=440:duration=0.5"]).arg(dir.join("beep.wav")).status().unwrap();
    assert!(ok.success());
    let mut e = film();
    let shot = e.project().scenes[0].shots[1].id.clone();
    e.run(Command::AddAudio { path: "beep.wav".into(), shot: Some(shot), start: 0.0, gain: None, voice: false, mouth: String::new() }).unwrap();
    let p = e.project();
    let out = dir.join("film.mp4");
    let mut enc = media::Encoder::start(p, &dir, &out, 320, 180).unwrap();
    let frames = (p.duration() * 12.0).round() as usize;
    for i in 0..frames {
        enc.frame(&vec![(i * 3 % 255) as u8; 320 * 180 * 4]).unwrap();
    }
    enc.finish().unwrap();
    let info = Run::new(media::ffmpeg()).arg("-i").arg(&out).args(["-af", "silencedetect=n=-40dB:d=0.5", "-f", "null", "-"]).output().unwrap();
    let info = String::from_utf8_lossy(&info.stderr).into_owned();
    assert!(info.contains("h264") && info.contains("aac"), "{info}");
    // Silence until the second shot, at 2.4 s.
    let end: f32 = info.split("silence_end: ").nth(1).unwrap().split_whitespace().next().unwrap().parse().unwrap();
    assert!((end - 2.4).abs() < 0.1, "{end}");
    e.run(Command::AddAudio { path: "lost.wav".into(), shot: None, start: 0.0, gain: None, voice: false, mouth: String::new() }).unwrap();
    assert!(media::Encoder::start(e.project(), &dir, &out, 320, 180).is_err());
    std::fs::remove_dir_all(dir).unwrap();
}
