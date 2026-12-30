//! Screenplay parser: a small subset of Fountain, in English, Spanish or French.
//!
//! ```text
//! EXT. PARK - DAY
//!
//! Ana (a tall girl with red hair) waves at Leo.
//!
//! LEO
//! (happy)
//! Hi, Ana!
//! ```

use crate::text::{fold, words};

#[derive(Clone, Debug, PartialEq)]
pub enum Element {
    Heading(String),
    Action(String),
    Dialogue { name: String, hint: String, text: String },
}

fn is_heading(line: &str) -> bool {
    let l = fold(line);
    ["int.", "ext.", "int/ext", "int./ext", "i/e", "est.", "int ", "ext "].iter().any(|p| l.starts_with(p))
        || (line.starts_with('.') && !line.starts_with(".."))
}

/// Name of a character cue: a short line in capitals, optionally with `(V.O.)`.
fn cue(line: &str) -> Option<String> {
    if let Some(n) = line.strip_prefix('@') {
        return Some(n.trim().to_owned());
    }
    let name = line.split('(').next()?.trim();
    let ok = name.chars().any(char::is_alphabetic)
        && !name.chars().any(char::is_lowercase)
        && name.split_whitespace().count() <= 4
        && !name.ends_with(['.', '!', '?', ':', ','])
        && !name.starts_with(['¡', '¿']);
    ok.then(|| name.to_owned())
}

pub fn parse(src: &str) -> Vec<Element> {
    let lines: Vec<&str> = src.lines().map(str::trim).collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < lines.len() {
        let line = lines[i];
        i += 1;
        if line.is_empty() || line.starts_with("//") {
            continue;
        }
        if is_heading(line) {
            out.push(Element::Heading(line.trim_start_matches('.').trim().to_owned()));
            continue;
        }
        // A cue needs a line of dialogue right below it.
        if let Some(name) = cue(line)
            && lines.get(i).is_some_and(|l| !l.is_empty() && !is_heading(l))
        {
            let (mut hint, mut text) = (String::new(), Vec::new());
            while let Some(l) = lines.get(i).filter(|l| !l.is_empty()) {
                match l.strip_prefix('(').and_then(|l| l.strip_suffix(')')) {
                    Some(h) => hint = h.to_owned(),
                    None => text.push(*l),
                }
                i += 1;
            }
            if !text.is_empty() {
                out.push(Element::Dialogue { name, hint, text: text.join(" ") });
            }
            continue;
        }
        let mut par = vec![line];
        while let Some(l) = lines.get(i).filter(|l| !l.is_empty() && !is_heading(l)) {
            par.push(l);
            i += 1;
        }
        out.push(Element::Action(par.join(" ")));
    }
    out
}

/// Splits a paragraph into sentences, keeping the punctuation.
pub fn sentences(text: &str) -> Vec<String> {
    let (mut out, mut cur, mut depth) = (Vec::new(), String::new(), 0i32);
    let mut it = text.chars().peekable();
    while let Some(c) = it.next() {
        cur.push(c);
        match c {
            '(' => depth += 1,
            ')' => depth -= 1,
            '.' | '!' | '?' | '…' if depth <= 0 && it.peek().is_none_or(|n| n.is_whitespace()) => {
                out.push(std::mem::take(&mut cur).trim().to_owned());
            }
            _ => {}
        }
    }
    if !cur.trim().is_empty() {
        out.push(cur.trim().to_owned());
    }
    out.retain(|s| !words(s).is_empty());
    out
}
