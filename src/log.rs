use std::fs::{self, File};
use std::io::Write;
use std::path::Path;
use std::sync::{Mutex, OnceLock};
use std::time::{SystemTime, UNIX_EPOCH};

static LOG_FILE: OnceLock<Mutex<File>> = OnceLock::new();

pub fn open(folder: &Path) {
    let _ = fs::create_dir_all(folder);
    let path = folder.join("latest.log");
    let _ = fs::rename(&path, folder.join("previous.log"));
    if let Ok(file) = File::create(path) {
        let _ = LOG_FILE.set(Mutex::new(file));
    }
}

fn clock() -> String {
    let seconds = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |time| time.as_secs());

    format!("{:02}:{:02}:{:02}", seconds / 3600 % 24, seconds / 60 % 60, seconds % 60)
}

fn write(level: &str, message: &str) {
    let line = format!("[{} {level}] {}", clock(), crate::text::strip(message));
    println!("{line}");
    if let Some(file) = LOG_FILE.get() {
        let _ = writeln!(file.lock().unwrap(), "{line}");
    }
}

pub fn info(message: &str) {
    write("INFO", message);
}

pub fn warn(message: &str) {
    write("WARN", message);
}

pub fn error(message: &str) {
    write("ERROR", message);
}
