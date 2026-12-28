//! The one folder that holds secrets: the account ViaProxy saves. It's mounted into the
//! translator's container and nowhere else, and it goes at the end unless `--keep` was given.

use std::{
    fs, io,
    path::{Path, PathBuf},
    thread,
    time::Duration,
};

/// Beside the login it says that it was kept on purpose, and not left behind by a crash.
const KEPT: &str = "kept";
/// ViaProxy's own file (SaveManager.java).
const SAVES: &str = "saves.json";

pub struct Account {
    folder: PathBuf,
}

impl Account {
    pub fn new(out: &Path) -> Self {
        Self {
            folder: out.join("account"),
        }
    }

    pub fn folder(&self) -> &Path {
        &self.folder
    }

    /// Makes the folder ready: a login kept on purpose stays, anything else goes first. True if one
    /// is there.
    pub fn prepare(&self) -> io::Result<bool> {
        let kept = self.folder.join(KEPT).is_file()
            && self
                .folder
                .join(SAVES)
                .metadata()
                .is_ok_and(|saves| saves.len() > 2);
        if !kept {
            self.delete()?;
            fs::create_dir_all(&self.folder)?;
        }
        Ok(kept)
    }

    /// Marks the login as kept, if there is one.
    pub fn keep(&self) -> io::Result<bool> {
        let there = self
            .folder
            .join(SAVES)
            .metadata()
            .is_ok_and(|saves| saves.len() > 2);
        if there {
            fs::write(
                self.folder.join(KEPT),
                "kept with --keep; delete this folder to forget the login\n",
            )?;
        }
        Ok(there)
    }

    /// Deletes the folder and looks that it's gone. Windows holds a file back while another program
    /// reads it, so it's tried for a few seconds.
    pub fn delete(&self) -> io::Result<()> {
        let mut last = Ok(());
        for _ in 0..20 {
            last = match fs::remove_dir_all(&self.folder) {
                Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
                other => other,
            };
            if last.is_ok() && !self.folder.exists() {
                return Ok(());
            }
            thread::sleep(Duration::from_millis(250));
        }
        last.and(Err(io::Error::other("the folder is still there")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn account(name: &str) -> Account {
        let out = std::env::temp_dir().join(format!("s7-login-test-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&out);
        Account::new(&out)
    }

    fn save(account: &Account) {
        fs::write(account.folder.join(SAVES), "{\"accountsV4\":[]}").unwrap();
    }

    #[test]
    fn what_a_crash_left_behind_is_deleted_before_the_next_run() {
        let account = account("crash");
        assert!(!account.prepare().unwrap());
        save(&account);
        assert!(!account.prepare().unwrap());
        assert_eq!(fs::read_dir(&account.folder).unwrap().count(), 0);
        account.delete().unwrap();
    }

    #[test]
    fn a_login_kept_on_purpose_is_there_for_the_next_run_and_deletable() {
        let account = account("kept");
        account.prepare().unwrap();
        save(&account);
        assert!(account.keep().unwrap());
        assert!(account.prepare().unwrap());
        account.delete().unwrap();
        assert!(!account.folder.exists());
        account.delete().unwrap();
    }

    #[test]
    fn without_a_login_there_is_nothing_to_keep() {
        let account = account("nothing");
        account.prepare().unwrap();
        fs::write(account.folder.join(SAVES), "{}").unwrap();
        assert!(!account.keep().unwrap());
        assert!(!account.prepare().unwrap());
        account.delete().unwrap();
    }
}
