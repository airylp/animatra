//! `cargo run -p animatra-engine --example frames -- script.txt out-dir style t1 t2 …`
use animatra_core::{Command, Editor, Style};
use animatra_engine::offline::{Request, render};

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let mut e = Editor::default();
    println!("{}", e.run(Command::WriteScript { script: std::fs::read_to_string(&a[0]).unwrap() }).unwrap());
    let style = *Style::ALL.iter().find(|s| s.key() == a[2]).unwrap();
    e.run(Command::SetStyle { style }).unwrap();
    let mut t = 0.0;
    for (_, s) in e.project().shots() {
        println!("{t:5.1} {} {} {:?}", s.id, s.text, s.take().unwrap().reason);
        t += s.duration;
    }
    let times: Vec<Request> = a[3..].iter().map(|t| Request { time: t.parse().unwrap(), take: None }).collect();
    let dir = a[1].clone();
    let (w, h) = (960, 540);
    render(e.project().clone(), w, h, times, Box::new(move |i, data| {
        image::save_buffer(format!("{dir}/{style:?}-{i:02}.png"), data, w, h, image::ColorType::Rgba8).map_err(|e| e.to_string())
    })).unwrap();
}
