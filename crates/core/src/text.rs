//! Small text helpers shared by the script parser and the keyword rules.

/// Lowercase without Spanish/French accents, for keyword matching.
pub fn fold(s: &str) -> String {
    s.chars()
        .flat_map(char::to_lowercase)
        .map(|c| match c {
            'á' | 'à' | 'â' | 'ä' => 'a',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'í' | 'ì' | 'î' | 'ï' => 'i',
            'ó' | 'ò' | 'ô' | 'ö' => 'o',
            'ú' | 'ù' | 'û' | 'ü' => 'u',
            'ñ' => 'n',
            'ç' => 'c',
            c => c,
        })
        .collect()
}

/// Folded words of a text.
pub fn words(s: &str) -> Vec<String> {
    fold(s)
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(str::to_owned)
        .collect()
}

/// True if any word is one of `keys`. A key ending in `*` matches as a prefix.
pub fn has(words: &[String], keys: &str) -> bool {
    keys.split_whitespace().any(|k| match k.strip_suffix('*') {
        Some(p) => words.iter().any(|w| w.starts_with(p)),
        None => words.iter().any(|w| w == k),
    })
}

/// Identifier made from a name: `Doña Ana` → `dona-ana`.
pub fn slug(s: &str) -> String {
    let w = words(s);
    if w.is_empty() { "item".into() } else { w.join("-") }
}

/// `ANA MARÍA` → `Ana María`.
pub fn title_case(s: &str) -> String {
    s.split_whitespace()
        .map(|w| {
            let mut c = w.chars();
            c.next().map_or(String::new(), |f| f.to_uppercase().chain(c.flat_map(char::to_lowercase)).collect())
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// Stable hash (FNV-1a): the same name always gives the same proposal, on every platform.
pub fn hash(s: &str) -> u32 {
    s.bytes().fold(0x811c_9dc5, |h, b| (h ^ b as u32).wrapping_mul(0x0100_0193))
}
