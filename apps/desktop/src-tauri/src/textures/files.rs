//! The two files the app keeps of the textures, in a folder of their own in
//! its local data: the person's answer, and what was unpacked from the jar
//! (`fleet_textures`' stored form). The jar itself is never written.
//!
//! Each is written beside itself and then renamed, so a crash leaves the old
//! one or the new one. What's stored is checked again when it's read
//! (ADR-0077, T6); whatever is wrong with it, the jar is read again.

use std::fs::{self, File};
use std::io::{self, Read as _};
use std::path::{Path, PathBuf};

use fleet_textures::{Assets, JarIdentity};
use serde::{Deserialize, Serialize};

use crate::profile::{beside, write_atomically};

/// The folder's name in the app's local data.
pub const TEXTURES_FOLDER: &str = "textures";

/// The file with the person's answer.
const ANSWER: &str = "answer.json";

/// The file with what was unpacked.
const PICTURES: &str = "pictures.bin";

/// The answer's format version.
const VERSION: u32 = 1;

/// The most bytes read of the answer's file, far more than it ever has.
const ANSWER_MAX_BYTES: u64 = 1024;

/// The answer's file.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Answer {
    version: u32,
    /// Whether the app may use the textures of the person's own jar.
    wanted: bool,
}

/// What an earlier run left.
pub(super) enum Stored {
    /// No answer, or none that can be read: the app asks (again).
    NotAsked,
    /// The person doesn't want the textures.
    Declined,
    /// The person wants them, and nothing usable is stored.
    Wanted,
    /// The textures.
    Ready(Assets),
}

/// The folder with the two files.
#[derive(Clone)]
pub(super) struct Files(PathBuf);

impl Files {
    pub(super) const fn new(folder: PathBuf) -> Self {
        Self(folder)
    }

    fn answer(&self) -> PathBuf {
        self.0.join(ANSWER)
    }

    fn pictures(&self) -> PathBuf {
        self.0.join(PICTURES)
    }

    /// What's stored of the jar `identity`. Without a yes, nothing but the
    /// answer is opened; behind a no, what a crash or a busy file kept from
    /// going goes now.
    pub(super) fn open(&self, identity: &JarIdentity) -> Stored {
        match read_answer(&self.answer()) {
            None => Stored::NotAsked,
            Some(false) => {
                let _ = self.forget();
                Stored::Declined
            }
            Some(true) => File::open(self.pictures())
                .ok()
                .and_then(|file| identity.open_cache(file).ok())
                .map_or(Stored::Wanted, Stored::Ready),
        }
    }

    /// Stores the person's answer.
    pub(super) fn say(&self, wanted: bool) -> io::Result<()> {
        let answer = Answer {
            version: VERSION,
            wanted,
        };
        write_atomically(&self.answer(), &serde_json::to_vec(&answer)?)
    }

    /// Stores `assets`.
    pub(super) fn keep(&self, assets: &Assets) -> io::Result<()> {
        write_atomically(&self.pictures(), &assets.to_cache())
    }

    /// Takes away what was unpacked, and what a crash left of it.
    pub(super) fn forget(&self) -> io::Result<()> {
        for file in [beside(&self.pictures()), self.pictures()] {
            match fs::remove_file(file) {
                Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
                _ => {}
            }
        }
        Ok(())
    }
}

/// The answer in the file at `path`, if there's one that can be read.
fn read_answer(path: &Path) -> Option<bool> {
    let mut text = Vec::new();
    let mut file = File::open(path).ok()?.take(ANSWER_MAX_BYTES + 1);
    file.read_to_end(&mut text).ok()?;
    if file.limit() == 0 {
        return None;
    }
    let answer: Answer = serde_json::from_slice(&text).ok()?;
    (answer.version == VERSION).then_some(answer.wanted)
}

#[cfg(test)]
mod tests {
    use fleet_textures::made_up::{STATES, blocks};
    use rstest::rstest;
    use tempfile::TempDir;

    use super::*;

    fn stored(files: &Files, identity: &JarIdentity) -> &'static str {
        match files.open(identity) {
            Stored::NotAsked => "not asked",
            Stored::Declined => "declined",
            Stored::Wanted => "wanted",
            Stored::Ready(_) => "ready",
        }
    }

    /// A folder that isn't there yet, a made-up jar's identity and its
    /// textures.
    fn setup() -> (TempDir, Files, JarIdentity, Assets) {
        let dir = TempDir::new().unwrap();
        let files = Files::new(dir.path().join("app").join(TEXTURES_FOLDER));
        let jar = blocks().build();
        let identity = JarIdentity::made_up(&jar);
        let assets = identity.check(&jar[..]).unwrap().unpack().unwrap();
        (dir, files, identity, assets)
    }

    #[test]
    fn an_answer_and_the_textures_are_read_back() {
        let (_dir, files, identity, assets) = setup();
        assert_eq!(stored(&files, &identity), "not asked");

        files.say(true).unwrap();
        assert_eq!(stored(&files, &identity), "wanted");

        files.keep(&assets).unwrap();
        let Stored::Ready(read) = files.open(&identity) else {
            panic!("the textures weren't read back");
        };
        assert_eq!(read.pack(&STATES).unwrap(), assets.pack(&STATES).unwrap());

        files.say(false).unwrap();
        assert_eq!(stored(&files, &identity), "declined");
    }

    #[test]
    fn textures_without_an_answer_arent_opened() {
        let (_dir, files, identity, assets) = setup();

        files.keep(&assets).unwrap();

        assert_eq!(stored(&files, &identity), "not asked");
    }

    #[test]
    fn damaged_textures_and_another_jars_are_wanted_again() {
        let (_dir, files, identity, assets) = setup();
        files.say(true).unwrap();
        files.keep(&assets).unwrap();

        assert_eq!(stored(&files, &fleet_textures::MINECRAFT), "wanted");
        let mut bytes = fs::read(files.pictures()).unwrap();
        bytes.pop();
        fs::write(files.pictures(), bytes).unwrap();

        assert_eq!(stored(&files, &identity), "wanted");
    }

    #[rstest]
    #[case::empty("")]
    #[case::no_json("yes")]
    #[case::another_version(r#"{"version":2,"wanted":true}"#)]
    #[case::something_else_in_it(r#"{"version":1,"wanted":true,"path":"x"}"#)]
    #[case::no_answer_in_it(r#"{"version":1}"#)]
    fn an_answer_that_cant_be_read_is_asked_again(#[case] text: &str) {
        let (_dir, files, identity, _) = setup();
        files.say(true).unwrap();

        fs::write(files.answer(), text).unwrap();

        assert_eq!(stored(&files, &identity), "not asked");
    }

    /// Spaces around a JSON value are JSON, so only the bound refuses these.
    #[test]
    fn an_answer_is_read_up_to_its_bound_and_no_further() {
        let (_dir, files, identity, _) = setup();
        files.say(true).unwrap();
        let answer = fs::read_to_string(files.answer()).unwrap();
        let most = usize::try_from(ANSWER_MAX_BYTES).unwrap();

        fs::write(files.answer(), format!("{answer:<most$}")).unwrap();
        assert_eq!(stored(&files, &identity), "wanted");

        fs::write(files.answer(), format!("{answer:<0$}", most + 1)).unwrap();
        assert_eq!(stored(&files, &identity), "not asked");
    }

    #[test]
    fn forgetting_takes_the_textures_and_a_crashs_leftover_and_nothing_else() {
        let (_dir, files, _, assets) = setup();
        files.forget().unwrap();
        files.say(false).unwrap();
        files.keep(&assets).unwrap();
        fs::write(beside(&files.pictures()), "half of them").unwrap();

        files.forget().unwrap();

        let left = fs::read_dir(&files.0).unwrap();
        let left: Vec<_> = left.map(|entry| entry.unwrap().file_name()).collect();
        assert_eq!(left, [ANSWER]);
    }
}
