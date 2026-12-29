//! The paintings Umber knows. The list is a part of the program, the pictures are not.
use serde::{Deserialize, Serialize};
use std::sync::OnceLock;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Painting {
    pub id: String,
    pub title: String,
    pub artist: String,
    #[serde(default)]
    pub year: String,
    #[serde(default)]
    pub museum: String,
    /// "land", "sea", "people", "city" or "things".
    pub kind: String,
    /// How bright it is on average, 0 to 100.
    pub light: u8,
    pub bytes: u64,
    pub sha256: String,
    /// The page of the scan on Wikimedia Commons.
    pub source: String,
}

#[derive(Deserialize)]
struct File {
    release: String,
    thumbs: Thumbs,
    paintings: Vec<Painting>,
}

#[derive(Deserialize)]
struct Thumbs {
    bytes: u64,
    sha256: String,
}

fn file() -> &'static File {
    static FILE: OnceLock<File> = OnceLock::new();
    FILE.get_or_init(|| serde_json::from_str(include_str!("../assets/paintings.json")).expect("assets/paintings.json is checked by a test"))
}

pub fn all() -> &'static [Painting] {
    &file().paintings
}

pub fn get(id: &str) -> Option<&'static Painting> {
    all().iter().find(|p| p.id == id)
}

/// The release on GitHub that has the pictures, for example "paintings-1".
pub fn release() -> &'static str {
    &file().release
}

pub fn thumbs() -> (u64, &'static str) {
    (file().thumbs.bytes, &file().thumbs.sha256)
}

/// Lowercase without accents, so that "Bocklin" finds Böcklin.
pub fn fold(text: &str) -> String {
    text.chars()
        .flat_map(char::to_lowercase)
        .map(|c| match c {
            'à'..='å' | 'ā' | 'ă' | 'ą' => 'a',
            'ç' | 'ć' | 'č' => 'c',
            'è'..='ë' | 'ē' | 'ę' | 'ě' => 'e',
            'ì'..='ï' | 'ī' => 'i',
            'ñ' | 'ń' => 'n',
            'ò'..='ö' | 'ø' | 'ō' | 'ő' => 'o',
            'ù'..='ü' | 'ū' | 'ű' => 'u',
            'ý' | 'ÿ' => 'y',
            'ł' => 'l',
            'ś' | 'š' => 's',
            'ź' | 'ż' | 'ž' => 'z',
            '’' => '\'',
            c => c,
        })
        .collect()
}

impl Painting {
    /// Every word has to be in the title, the painter, the year or the museum.
    pub fn matches(&self, search: &str) -> bool {
        let text = fold(&format!("{} {} {} {} {}", self.title, self.artist, self.year, self.museum, self.id));
        fold(search).split_whitespace().all(|w| text.contains(w))
    }

    /// "Claude Monet, 1872"
    pub fn by(&self) -> String {
        if self.year.is_empty() { self.artist.clone() } else { format!("{}, {}", self.artist, self.year) }
    }

    pub fn is_dark(&self) -> bool {
        self.light < 34
    }
}

/// Finds one painting from what somebody typed: its id, its exact title, or words from it.
pub fn find(text: &str) -> Option<&'static Painting> {
    let want = fold(text.trim());
    if want.is_empty() {
        return None;
    }
    get(&want)
        .or_else(|| all().iter().find(|p| fold(&p.title) == want))
        .or_else(|| all().iter().find(|p| fold(&p.title).contains(&want)))
        .or_else(|| all().iter().find(|p| p.matches(&want)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_list_is_whole() {
        let mut ids = std::collections::HashSet::new();
        assert!(all().len() >= 100);
        for p in all() {
            assert!(ids.insert(&p.id), "{} is there twice", p.id);
            assert!(p.id.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-'), "{}", p.id);
            assert!(!p.title.is_empty() && !p.artist.is_empty() && p.sha256.len() == 64, "{}", p.id);
            assert!(p.bytes > 50_000 && p.bytes < 9_000_000, "{} has {} bytes", p.id, p.bytes);
            assert!(crate::settings::KINDS.iter().any(|k| k.0 == p.kind), "{}: {}", p.id, p.kind);
        }
    }

    #[test]
    fn finds_without_accents() {
        assert_eq!(fold("Böcklin, Købke"), "bocklin, kobke");
        let p = &all()[0];
        assert_eq!(find(&p.id).unwrap().id, p.id);
        assert!(find("no such painting at all").is_none());
    }
}
