//! The two files the app keeps of the textures, in a folder of their own in
//! its local data: the person's answer, and what was unpacked from the jar
//! (`fleet_textures`' stored form). The jar itself is never written.
//!
//! Each is written beside itself and then renamed, so a crash leaves the old
//! one or the new one. What's stored is checked again when it's read
//! (ADR-0077, T6); whatever is wrong with it, the jar is read again.
//!
//! **A no outlives whatever interrupts it** (ADR-0079, P1), step by step:
//! 1. The stored yes is emptied where it stands, which needs no free space:
//!    from here on the app asks again.
//! 2. The no is written beside the answer, and counts from there already,
//!    since another program may keep the answer from being replaced.
//! 3. It takes the answer's place.
//! 4. The textures go, whatever became of the steps before.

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
        match self.answered() {
            None => Stored::NotAsked,
            Some(false) => {
                if read_answer(&self.answer()) != Some(false) {
                    let _ = self.say(false);
                }
                let _ = self.forget();
                Stored::Declined
            }
            Some(true) => File::open(self.pictures())
                .ok()
                .and_then(|file| identity.open_cache(file).ok())
                .map_or(Stored::Wanted, Stored::Ready),
        }
    }

    /// The person's answer, if there's one that can be read: a no also from
    /// beside its place, a yes only from there.
    fn answered(&self) -> Option<bool> {
        let answer = self.answer();
        match read_answer(&beside(&answer)) {
            Some(false) => Some(false),
            _ => read_answer(&answer),
        }
    }

    /// Stores the person's answer: what comes back is whether the next start
    /// will read it. Behind a no that failed it reads no yes either, unless
    /// another program lets nobody touch the answer, and there's no room for
    /// another file.
    pub(super) fn say(&self, wanted: bool) -> io::Result<()> {
        let path = self.answer();
        let answer = serde_json::to_vec(&Answer {
            version: VERSION,
            wanted,
        })?;
        if !wanted && read_answer(&path) == Some(true) {
            // Where this fails, the no beside it has to do.
            let _ = emptied(&path);
        }
        let written = write_atomically(&path, &answer);
        if self.answered() == Some(wanted) {
            return Ok(());
        }
        written.and(Err(io::ErrorKind::InvalidData.into()))
    }

    /// Stores `assets`.
    pub(super) fn keep(&self, assets: &Assets) -> io::Result<()> {
        write_atomically(&self.pictures(), &assets.to_cache())
    }

    /// Takes away what was unpacked, and what a crash left of it: each,
    /// whatever became of the other.
    pub(super) fn forget(&self) -> io::Result<()> {
        let removed = |file: PathBuf| match fs::remove_file(file) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
            _ => Ok(()),
        };
        let pictures = removed(self.pictures());
        let leftover = removed(beside(&self.pictures()));
        pictures.and(leftover)
    }
}

/// Empties the file at `path`, which is so on the disk once this returns.
fn emptied(path: &Path) -> io::Result<()> {
    let file = File::options().write(true).truncate(true).open(path)?;
    file.sync_all()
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

    const YES: &str = r#"{"version":1,"wanted":true}"#;
    const NO: &str = r#"{"version":1,"wanted":false}"#;
    const HALF: &str = r#"{"version":1,"wan"#;

    /// Where the app or the PC may stop: what's in the answer's place, what's
    /// beside it, and what the next start reads of the two. The textures are
    /// there each time.
    #[rstest]
    #[case::the_yes_is_emptied("", None, "not asked")]
    #[case::the_no_is_half_written("", Some(HALF), "not asked")]
    #[case::the_no_is_written("", Some(NO), "declined")]
    #[case::the_no_has_its_place(NO, None, "declined")]
    #[case::the_yes_cant_be_touched(YES, Some(NO), "declined")]
    #[case::a_yes_is_half_written(NO, Some(HALF), "declined")]
    #[case::a_yes_without_its_place("", Some(YES), "not asked")]
    #[case::a_yes_that_cant_replace_the_no(NO, Some(YES), "declined")]
    fn an_answer_thats_cut_off_is_never_an_old_or_a_new_yes(
        #[case] answer: &str,
        #[case] written_beside: Option<&str>,
        #[case] read: &str,
    ) {
        let (_dir, files, identity, assets) = setup();
        files.keep(&assets).unwrap();
        fs::write(files.answer(), answer).unwrap();
        if let Some(written) = written_beside {
            fs::write(beside(&files.answer()), written).unwrap();
        }

        assert_eq!(stored(&files, &identity), read);

        // A no is brought to its place, and its textures go.
        if read == "declined" {
            assert_eq!(read_answer(&files.answer()), Some(false));
            assert!(!files.pictures().exists());
        }
    }

    /// Each step of a no, as the code takes them.
    #[test]
    fn the_yes_goes_before_anything_else_of_a_no() {
        let (_dir, files, identity, assets) = setup();
        files.say(true).unwrap();
        files.keep(&assets).unwrap();
        // No room for the no.
        fs::create_dir(beside(&files.answer())).unwrap();

        assert!(files.say(false).is_err());

        assert_eq!(fs::read(files.answer()).unwrap(), b"");
        assert_eq!(stored(&files, &identity), "not asked");
        assert!(files.pictures().exists());
    }

    /// A no that's stored isn't given up for one that can't be written.
    #[test]
    fn a_no_said_again_without_room_stays_one() {
        let (_dir, files, identity, _) = setup();
        files.say(false).unwrap();
        fs::create_dir(beside(&files.answer())).unwrap();

        files.say(false).unwrap();

        assert_eq!(stored(&files, &identity), "declined");
    }

    #[test]
    fn a_leftover_that_cant_go_keeps_no_textures() {
        let (_dir, files, _, assets) = setup();
        files.keep(&assets).unwrap();
        fs::create_dir(beside(&files.pictures())).unwrap();

        assert!(files.forget().is_err());

        assert!(!files.pictures().exists());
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
