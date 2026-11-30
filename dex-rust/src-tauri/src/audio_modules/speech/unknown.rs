use std::collections::BTreeSet;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::PathBuf;
use std::sync::Mutex;

// Cap so a long session of odd words can't grow the file without limit.
const MAX_WORDS: usize = 1000;

// Words the speaker could not pronounce, kept in a plain text file (one per line) so they
// can be added to the curated lexicon instead of being skipped silently forever.
pub struct UnknownWords {
    path: PathBuf,
    seen: Mutex<BTreeSet<String>>,
}

impl UnknownWords {
    pub fn load(path: PathBuf) -> Self {
        let seen = fs::read_to_string(&path)
            .unwrap_or_default()
            .lines()
            .map(str::trim)
            .filter(|line| !line.is_empty())
            .map(str::to_string)
            .collect();

        UnknownWords {
            path,
            seen: Mutex::new(seen),
        }
    }

    pub fn record(&self, words: &[String]) {
        let mut seen = self.seen.lock().unwrap_or_else(|e| e.into_inner());

        let mut fresh = Vec::new();
        for word in words {
            if seen.len() < MAX_WORDS && seen.insert(word.clone()) {
                fresh.push(word.as_str());
            }
        }
        if fresh.is_empty() {
            return;
        }

        // Losing a note about a missing word must never affect speech.
        let result = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.path)
            .and_then(|mut file| writeln!(file, "{}", fresh.join("\n")));
        if let Err(e) = result {
            eprintln!("could not record unknown words: {e}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::UnknownWords;
    use std::fs;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn new_words_are_appended_once_and_survive_a_reload() {
        let nanos = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
        let dir = std::env::temp_dir().join(format!("dex_unknown_{nanos}"));
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("unknown-words.txt");

        let log = UnknownWords::load(path.clone());
        log.record(&["zorp".to_string(), "blarg".to_string(), "zorp".to_string()]);
        log.record(&["blarg".to_string(), "quux".to_string()]);
        assert_eq!(fs::read_to_string(&path).unwrap(), "zorp\nblarg\nquux\n");

        UnknownWords::load(path.clone()).record(&["zorp".to_string()]);
        assert_eq!(fs::read_to_string(&path).unwrap().lines().count(), 3);
        let _ = fs::remove_dir_all(dir);
    }
}
