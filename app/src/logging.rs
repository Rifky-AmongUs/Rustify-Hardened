//! File logging, ported from the pre-migration app.
//!
//! Appends elapsed-millisecond-stamped lines to `rustify.log` in the data
//! dir, rotating to `rustify.log.1` once the file exceeds 2 MB. In debug
//! builds lines also go to stderr.

use std::fs::{File, OpenOptions};
use std::io::Write;
use std::path::Path;
use std::sync::{Mutex, OnceLock};
use std::time::Instant;

static APP_START: OnceLock<Instant> = OnceLock::new();
static LOG: OnceLock<Mutex<File>> = OnceLock::new();

/// Initialise the log sink at `path` (creating parent dirs; rotating an
/// existing file larger than 2 MiB to `<stem>.log.1`). Safe to call once;
/// later calls are ignored, matching upstream (`OnceLock` set semantics).
pub fn init(path: &Path) {
    let _ = APP_START.set(Instant::now());
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if let Ok(metadata) = std::fs::metadata(path) {
        if metadata.len() > 2 * 1024 * 1024 {
            let old = path.with_extension("log.1");
            let _ = std::fs::remove_file(&old);
            let _ = std::fs::rename(path, old);
        }
    }
    if let Ok(file) = OpenOptions::new().create(true).append(true).open(path) {
        let _ = LOG.set(Mutex::new(file));
    }
}

pub fn log(message: impl AsRef<str>) {
    let elapsed = APP_START
        .get()
        .map(|start| start.elapsed().as_millis())
        .unwrap_or(0);
    if let Some(sink) = LOG.get() {
        if let Ok(mut file) = sink.lock() {
            let _ = writeln!(file, "[{elapsed:>7} ms] {}", message.as_ref());
        }
    }
    #[cfg(debug_assertions)]
    eprintln!("[{elapsed:>7} ms] {}", message.as_ref());
}
