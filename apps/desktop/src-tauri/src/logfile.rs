//! App data folder and a small status log. File contents are never logged.
use std::io::Write;
use std::path::PathBuf;
use std::sync::mpsc::{channel, Sender};
use std::sync::OnceLock;

pub fn data_dir() -> PathBuf {
    std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(std::env::temp_dir).join("DropArc")
}

pub fn log_path() -> PathBuf {
    data_dir().join("droparc.log")
}

/// Queues a line. The mouse hook calls this, so it must never wait for the disk.
pub fn log(msg: impl Into<String>) {
    static TX: OnceLock<Sender<String>> = OnceLock::new();
    let tx = TX.get_or_init(|| {
        let (tx, rx) = channel::<String>();
        std::thread::spawn(move || {
            let p = log_path();
            let _ = std::fs::create_dir_all(data_dir());
            for m in rx {
                if std::fs::metadata(&p).map(|m| m.len() > 256 * 1024).unwrap_or(false) {
                    let _ = std::fs::remove_file(&p);
                }
                let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
                if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&p) {
                    let _ = writeln!(f, "[{secs}] {m}");
                }
            }
        });
        tx
    });
    let _ = tx.send(msg.into());
}
