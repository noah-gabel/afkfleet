//! The raw log: what the tool did and what passed the filter, with the time of each. It never gets a
//! line of the translator's as it came.

use std::{
    fs::{self, File},
    io::{self, Write as _},
    path::{Path, PathBuf},
    sync::Mutex,
    time::Instant,
};

pub struct Log {
    file: Mutex<File>,
    pub path: PathBuf,
    start: Instant,
}

impl Log {
    pub fn new(out: &Path, stamp: &str) -> io::Result<Self> {
        fs::create_dir_all(out)?;
        let path = out.join(format!("raw-{stamp}.log"));
        Ok(Self {
            file: Mutex::new(File::create(&path)?),
            path,
            start: Instant::now(),
        })
    }

    /// Into the file alone.
    pub fn note(&self, words: &str) {
        if let Ok(mut file) = self.file.lock() {
            let _ = writeln!(
                file,
                "{:9.3} s  {words}",
                self.start.elapsed().as_secs_f64()
            );
        }
    }

    /// Into the file and onto the screen.
    pub fn say(&self, words: &str) {
        println!("{words}");
        self.note(words);
    }
}
