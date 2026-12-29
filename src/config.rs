//! Persistent state between runs: the day of Johnny's story.
//!
//! Stored in `~/.jc_reborn` as `currentDay=<n>` / `date=<day of year>`, the
//! same format (and file name) as the original engine.  Ported from
//! `config.c`.

use std::path::PathBuf;

const CFG_FILENAME: &str = ".jc_reborn";

pub struct Config {
    pub current_day: i32,
    pub date: i32,
}

fn full_path() -> PathBuf {
    // `HOME` on Unix, `USERPROFILE` on Windows; without either the file sits in
    // the working directory.
    for var in ["HOME", "USERPROFILE"] {
        if let Ok(home) = std::env::var(var) {
            if !home.is_empty() {
                return PathBuf::from(home).join(CFG_FILENAME);
            }
        }
    }

    PathBuf::from(CFG_FILENAME)
}

pub fn file_write(config: &Config) {
    let path = full_path();

    let contents = format!("currentDay={}\ndate={}\n", config.current_day, config.date);

    if let Err(error) = std::fs::write(&path, contents) {
        crate::utils::debug_msg!(
            "Warning: couldn't open {} for writing: {}",
            CFG_FILENAME,
            error
        );
    }
}

pub fn file_read() -> Config {
    let mut config = Config {
        current_day: 0,
        date: 0,
    };

    if let Ok(contents) = std::fs::read_to_string(cfg_path_string()) {
        for line in contents.lines() {
            if let Some(value) = line.strip_prefix("currentDay=") {
                config.current_day = value.trim().parse().unwrap_or(0);
            }
            if let Some(value) = line.strip_prefix("date=") {
                config.date = value.trim().parse().unwrap_or(0);
            }
        }
    }

    config
}

fn cfg_path_string() -> PathBuf {
    full_path()
}
