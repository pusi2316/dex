use serde::{Deserialize, Serialize};
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};
use std::time::{SystemTime, UNIX_EPOCH};
use tauri::State;

const MAX_ENTRIES: usize = 500;

#[derive(Serialize, Deserialize, Clone)]
pub struct ErrorEntry {
    pub timestamp: u64,
    pub source: String,
    pub message: String,
}

pub struct ErrorLog {
    entries: Mutex<Vec<ErrorEntry>>,
    path: PathBuf,
}

impl ErrorLog {
    pub fn load(path: PathBuf) -> Self {
        if let Some(dir) = path.parent() {
            let _ = fs::create_dir_all(dir);
        }

        let mut entries: Vec<ErrorEntry> = fs::read_to_string(&path)
            .unwrap_or_default()
            .lines()
            .filter_map(|line| serde_json::from_str(line).ok())
            .collect();

        if entries.len() > MAX_ENTRIES {
            entries.drain(..entries.len() - MAX_ENTRIES);
            rewrite(&path, &entries);
        }

        ErrorLog {
            entries: Mutex::new(entries),
            path,
        }
    }

    pub fn push(&self, source: &str, message: &str) -> ErrorEntry {
        let entry = ErrorEntry {
            timestamp: SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_secs())
                .unwrap_or(0),
            source: source.to_string(),
            message: message.to_string(),
        };

        // Appending under the lock keeps file order identical to memory order.
        // It's one short blocking write with no .await, so holding the lock is safe.
        let mut entries = self.lock();
        entries.push(entry.clone());
        if entries.len() > MAX_ENTRIES {
            entries.remove(0);
        }
        self.append(&entry);

        entry
    }

    pub fn snapshot(&self) -> Vec<ErrorEntry> {
        self.lock().clone()
    }

    // A poisoned lock only means another thread panicked mid-push or mid-clone,
    // which can't leave the Vec half-written, so recover instead of failing the turn.
    fn lock(&self) -> MutexGuard<'_, Vec<ErrorEntry>> {
        self.entries.lock().unwrap_or_else(|e| e.into_inner())
    }

    // The log must never break the chat, so a failed write only goes to stderr;
    // the in-memory copy still has the entry.
    fn append(&self, entry: &ErrorEntry) {
        let result = serde_json::to_string(entry)
            .map_err(|e| e.to_string())
            .and_then(|line| {
                let mut file = OpenOptions::new()
                    .create(true)
                    .append(true)
                    .open(&self.path)
                    .map_err(|e| e.to_string())?;
                writeln!(file, "{line}").map_err(|e| e.to_string())
            });

        if let Err(e) = result {
            eprintln!("error log write failed: {e}");
        }
    }
}

fn rewrite(path: &Path, entries: &[ErrorEntry]) {
    let body: String = entries
        .iter()
        .filter_map(|entry| serde_json::to_string(entry).ok())
        .map(|line| line + "\n")
        .collect();
    let _ = fs::write(path, body);
}

#[tauri::command]
pub fn get_error_log(log: State<ErrorLog>) -> Vec<ErrorEntry> {
    log.snapshot()
}

#[cfg(test)]
mod tests {
    use super::{ErrorEntry, ErrorLog, MAX_ENTRIES};
    use std::fs;
    use std::path::PathBuf;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_log_path(label: &str) -> PathBuf {
        let nanos = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
        std::env::temp_dir()
            .join(format!("dex_error_log_{label}_{nanos}"))
            .join("error_log.jsonl")
    }

    fn cleanup(path: &PathBuf) {
        let _ = fs::remove_dir_all(path.parent().unwrap());
    }

    fn line(message: &str) -> String {
        let entry = ErrorEntry {
            timestamp: 1,
            source: "test".to_string(),
            message: message.to_string(),
        };
        serde_json::to_string(&entry).unwrap()
    }

    #[test]
    fn entries_survive_a_reload_including_multiline_messages() {
        let path = temp_log_path("reload");
        let log = ErrorLog::load(path.clone());
        log.push("router", "first");
        log.push("chat", "second\nline");

        let reloaded = ErrorLog::load(path.clone()).snapshot();
        assert_eq!(reloaded.len(), 2);
        assert_eq!(reloaded[0].message, "first");
        assert_eq!(reloaded[1].source, "chat");
        assert_eq!(reloaded[1].message, "second\nline");
        cleanup(&path);
    }

    #[test]
    fn malformed_lines_are_skipped() {
        let path = temp_log_path("malformed");
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, format!("{}\nnot json\n{}\n", line("a"), line("b"))).unwrap();

        let entries = ErrorLog::load(path.clone()).snapshot();
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[1].message, "b");
        cleanup(&path);
    }

    #[test]
    fn load_keeps_only_the_newest_entries() {
        let path = temp_log_path("trim");
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        let body: String = (0..MAX_ENTRIES + 5).map(|i| line(&format!("e{i}")) + "\n").collect();
        fs::write(&path, body).unwrap();

        let entries = ErrorLog::load(path.clone()).snapshot();
        assert_eq!(entries.len(), MAX_ENTRIES);
        assert_eq!(entries[0].message, "e5");
        assert_eq!(ErrorLog::load(path.clone()).snapshot().len(), MAX_ENTRIES);
        cleanup(&path);
    }

    #[test]
    fn snapshot_is_an_independent_copy() {
        let path = temp_log_path("snapshot");
        let log = ErrorLog::load(path.clone());
        log.push("router", "one");

        let before = log.snapshot();
        log.push("router", "two");

        assert_eq!(before.len(), 1);
        assert_eq!(log.snapshot().len(), 2);
        cleanup(&path);
    }
}
