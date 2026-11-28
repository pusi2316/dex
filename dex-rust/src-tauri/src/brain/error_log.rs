use serde::{Deserialize, Serialize};
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};
use std::time::{SystemTime, UNIX_EPOCH};
use tauri::State;

const MAX_ENTRIES: usize = 500;
const RETENTION_SECS: u64 = 14 * 24 * 60 * 60;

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

        if retain_recent(&mut entries, now_secs()) {
            rewrite(&path, &entries);
        }

        ErrorLog {
            entries: Mutex::new(entries),
            path,
        }
    }

    pub fn push(&self, source: &str, message: &str) -> ErrorEntry {
        let entry = ErrorEntry {
            timestamp: now_secs(),
            source: source.to_string(),
            message: message.to_string(),
        };

        // Appending under the lock keeps file order identical to memory order.
        // It's one short blocking write with no .await, so holding the lock is safe.
        let mut entries = self.lock();
        entries.push(entry.clone());
        retain_recent(&mut entries, entry.timestamp);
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

pub fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

// Entries are appended in time order, so the cap can drop from the front.
// Returns whether anything was dropped so `load` knows the file needs rewriting.
fn retain_recent(entries: &mut Vec<ErrorEntry>, now: u64) -> bool {
    let before = entries.len();
    let cutoff = now.saturating_sub(RETENTION_SECS);
    entries.retain(|entry| entry.timestamp >= cutoff);
    if entries.len() > MAX_ENTRIES {
        entries.drain(..entries.len() - MAX_ENTRIES);
    }
    entries.len() != before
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
    use super::{now_secs, retain_recent, ErrorEntry, ErrorLog, MAX_ENTRIES, RETENTION_SECS};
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

    fn line_at(message: &str, timestamp: u64) -> String {
        let entry = ErrorEntry {
            timestamp,
            source: "test".to_string(),
            message: message.to_string(),
        };
        serde_json::to_string(&entry).unwrap()
    }

    fn line(message: &str) -> String {
        line_at(message, now_secs())
    }

    #[test]
    fn retain_recent_drops_entries_older_than_the_retention_window() {
        let now = 10 * RETENTION_SECS;
        let entry = |timestamp| ErrorEntry {
            timestamp,
            source: "test".to_string(),
            message: String::new(),
        };
        let mut entries = vec![entry(now - RETENTION_SECS - 1), entry(now - RETENTION_SECS), entry(now)];

        assert!(retain_recent(&mut entries, now));
        assert_eq!(entries.len(), 2);
        assert!(!retain_recent(&mut entries, now));
    }

    #[test]
    fn load_drops_expired_entries_and_rewrites_the_file() {
        let path = temp_log_path("expired");
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        let expired = now_secs() - RETENTION_SECS - 60;
        fs::write(&path, format!("{}\n{}\n", line_at("stale", expired), line("fresh"))).unwrap();

        let entries = ErrorLog::load(path.clone()).snapshot();
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].message, "fresh");
        assert!(!fs::read_to_string(&path).unwrap().contains("stale"));
        cleanup(&path);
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
