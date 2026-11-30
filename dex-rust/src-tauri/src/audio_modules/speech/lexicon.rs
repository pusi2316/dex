use std::collections::HashMap;
use std::fs;
use std::path::Path;

// Word -> phonemes, e.g. "note" -> "nˈOt". Every phoneme symbol is a single character,
// so the space-separated tokens of the lexicon files are stored joined together.
pub struct Lexicon {
    entries: HashMap<String, String>,
}

impl Lexicon {
    // Later files override earlier ones, so the curated extra lexicon wins over the stock one.
    pub fn load(paths: &[&Path]) -> Result<Self, String> {
        let mut lexicon = Lexicon { entries: HashMap::new() };
        for (index, path) in paths.iter().enumerate() {
            let text = fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
            lexicon.add_text(&text, index > 0);
        }
        Ok(lexicon)
    }

    #[cfg(test)]
    pub fn from_text(text: &str) -> Self {
        let mut lexicon = Lexicon { entries: HashMap::new() };
        lexicon.add_text(text, false);
        lexicon
    }

    fn add_text(&mut self, text: &str, overriding: bool) {
        for line in text.lines() {
            let mut parts = line.split(' ');
            let Some(word) = parts.next().filter(|w| !w.is_empty()) else {
                continue;
            };
            let phonemes: String = parts.collect();
            if phonemes.is_empty() {
                continue;
            }

            if overriding {
                self.entries.insert(word.to_string(), phonemes);
            } else {
                // The stock file lists a few words twice; the first reading is the primary one.
                self.entries.entry(word.to_string()).or_insert(phonemes);
            }
        }
    }

    pub fn get(&self, word: &str) -> Option<&str> {
        self.entries.get(word).map(String::as_str)
    }

    #[cfg(test)]
    pub fn entries(&self) -> impl Iterator<Item = (&String, &String)> {
        self.entries.iter()
    }
}

#[cfg(test)]
mod tests {
    use super::Lexicon;
    use std::fs;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn tokens_are_joined_and_the_first_duplicate_wins() {
        let lexicon = Lexicon::from_text("note n ˈ O t\nnote n ˈ ɑ t\n\nbad\n");
        assert_eq!(lexicon.get("note"), Some("nˈOt"));
        assert_eq!(lexicon.get("bad"), None);
    }

    #[test]
    fn later_files_override_earlier_ones() {
        let nanos = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
        let dir = std::env::temp_dir().join(format!("dex_lexicon_{nanos}"));
        fs::create_dir_all(&dir).unwrap();
        let (stock, extra) = (dir.join("stock.txt"), dir.join("extra.txt"));
        fs::write(&stock, "staten s ˈ æ t\nnote n ˈ O t\n").unwrap();
        fs::write(&extra, "staten s t ˈ æ t ᵊ n\n").unwrap();

        let lexicon = Lexicon::load(&[stock.as_path(), extra.as_path()]).unwrap();
        assert_eq!(lexicon.get("staten"), Some("stˈætᵊn"));
        assert_eq!(lexicon.get("note"), Some("nˈOt"));
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn a_missing_file_is_an_error_naming_the_path() {
        let error = Lexicon::load(&[std::path::Path::new("/no/such/lexicon.txt")]).err().unwrap();
        assert!(error.contains("/no/such/lexicon.txt"));
    }
}
