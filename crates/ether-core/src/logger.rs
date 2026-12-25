use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

use chrono::Local;

use crate::paths::exe_dir;

static GLOBAL_LOGGER: OnceLock<Logger> = OnceLock::new();

pub struct Logger {
    log_dir: PathBuf,
    lock: Mutex<()>,
}

impl Logger {
    pub fn global() -> &'static Logger {
        GLOBAL_LOGGER.get_or_init(|| Self::new(&exe_dir()))
    }

    pub fn new(base_dir: &Path) -> Self {
        let log_dir = base_dir.join("logs");
        let _ = fs::create_dir_all(&log_dir);
        Self {
            log_dir,
            lock: Mutex::new(()),
        }
    }

    pub fn log_dir(&self) -> &Path {
        &self.log_dir
    }

    pub fn today_log_file_path(&self) -> PathBuf {
        let name = format!("ether_log_{}.txt", Local::now().format("%Y%m%d"));
        self.log_dir.join(name)
    }

    pub fn info(&self, category: &str, message: &str) {
        self.write_log("INFO", category, message);
    }

    pub fn warn(&self, category: &str, message: &str) {
        self.write_log("WARN", category, message);
    }

    pub fn debug(&self, category: &str, message: &str) {
        if cfg!(debug_assertions) {
            self.write_log("DEBUG", category, message);
        }
    }

    pub fn error(&self, category: &str, message: &str) {
        self.write_log("ERROR", category, message);
    }

    pub fn log_search(
        &self,
        source: &str,
        game_id: &str,
        query: &str,
        results_count: usize,
        elapsed_ms: u128,
    ) {
        let msg = format!(
            "[Game: {game_id}] Query: '{query}' -> Found: {results_count} item(s) (in {elapsed_ms}ms)"
        );
        self.write_log("SEARCH", source, &msg);
    }

    fn write_log(&self, level: &str, category: &str, message: &str) {
        let line = format!(
            "[{}] [{:<6}] [{}] {}\r\n",
            Local::now().format("%Y-%m-%d %H:%M:%S%.3f"),
            level,
            category,
            message
        );

        let Ok(_guard) = self.lock.lock() else {
            return;
        };
        let path = self.today_log_file_path();
        if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(path) {
            let _ = file.write_all(line.as_bytes());
        }
    }
}

pub fn info(category: &str, message: &str) {
    Logger::global().info(category, message);
}

pub fn warn(category: &str, message: &str) {
    Logger::global().warn(category, message);
}

pub fn error(category: &str, message: &str) {
    Logger::global().error(category, message);
}
