//! The state machine over real files in a fresh folder, a made-up jar, a
//! server on loopback in Mojang's place and a stand-in for the dialog.

use std::fs;
use std::io::Write as _;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc;

use fleet_api_types::app::{TEXTURE_STATE_MAX_BYTES, TEXTURE_STATES_MAX};
use fleet_textures::made_up::{STATES, blocks};
use rstest::rstest;
use tempfile::TempDir;

use super::download::tests::{Mojang, PATIENT, tls};
use super::*;

/// A picker that hands out `path`, and counts how often it was asked.
#[derive(Clone, Default)]
struct StandIn {
    path: Option<PathBuf>,
    asked: Arc<AtomicUsize>,
    /// Where given, the dialog stays open until this is told.
    closes: Option<Arc<Notify>>,
}

impl StandIn {
    fn picking(path: PathBuf) -> Self {
        Self {
            path: Some(path),
            ..Self::default()
        }
    }

    fn asked(&self) -> usize {
        self.asked.load(Ordering::SeqCst)
    }
}

impl JarPicker for StandIn {
    fn pick(&self) -> Picked<'_> {
        Box::pin(async {
            self.asked.fetch_add(1, Ordering::SeqCst);
            if let Some(closes) = &self.closes {
                closes.notified().await;
            }
            self.path.clone()
        })
    }
}

/// A person's PC: a folder for the app, one for a launcher, and a made-up jar
/// that is nowhere yet.
struct Pc {
    dir: TempDir,
    jar: Vec<u8>,
    picker: StandIn,
}

impl Pc {
    fn new() -> Self {
        Self {
            dir: TempDir::new().unwrap(),
            jar: blocks().build(),
            picker: StandIn::default(),
        }
    }

    fn folder(&self) -> PathBuf {
        self.dir.path().join("local").join(TEXTURES_FOLDER)
    }

    fn launchers(&self) -> PathBuf {
        self.dir.path().join("launcher.jar")
    }

    fn identity(&self) -> JarIdentity {
        JarIdentity::made_up(&self.jar)
    }

    /// The launcher has the jar.
    fn with_a_launcher(self) -> Self {
        fs::write(self.launchers(), &self.jar).unwrap();
        self
    }

    /// The app on this PC as it starts, with `source` in Mojang's place.
    fn started_with(&self, source: Source) -> Textures {
        tls();
        Textures::of(
            self.identity(),
            self.folder(),
            vec![self.launchers()],
            source,
            self.picker.clone(),
        )
    }

    /// The app, where any download fails at once: the address is no https.
    fn started(&self) -> Textures {
        self.started_with(Source {
            address: "http://127.0.0.1/".to_owned(),
            patience: PATIENT,
            https_only: true,
        })
    }

    /// The names of the files the app keeps.
    fn kept(&self) -> Vec<String> {
        let Ok(files) = fs::read_dir(self.folder()) else {
            return Vec::new();
        };
        let mut names: Vec<_> = files
            .map(|file| file.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        names
    }
}

const BOTH: [&str; 2] = ["answer.json", "pictures.bin"];

const fn failed(why: TexturesFailure) -> TexturesState {
    TexturesState::Failed { why }
}

fn request(states: &[&str]) -> TexturePackRequest {
    TexturePackRequest {
        states: states.iter().map(|&state| state.to_owned()).collect(),
    }
}

/// The pack of every made-up block.
async fn packed(textures: &Textures) -> Vec<u8> {
    textures.pack(request(&STATES)).await.unwrap()
}

/// The pack of every made-up block in plain colours.
fn plain() -> Vec<u8> {
    Pack::without_a_jar(&STATES).unwrap().into_bytes()
}

/// Asks again until the state is as `wanted`, as the page does.
async fn until(textures: &Textures, wanted: impl Fn(TexturesState) -> bool) {
    let asking = async {
        while !wanted(textures.status().await.now) {
            tokio::task::yield_now().await;
        }
    };
    tokio::time::timeout(PATIENT.whole, asking).await.unwrap();
}

#[tokio::test]
async fn before_a_yes_nothing_is_looked_at_downloaded_or_picked() {
    let mut pc = Pc::new().with_a_launcher();
    pc.picker = StandIn::picking(pc.launchers());
    let server = Mojang::answering("200 OK", &pc.jar);
    let textures = pc.started_with(server.source(PATIENT));

    for status in [
        textures.status().await,
        textures.download().await,
        textures.choose_file().await,
        textures.cancel_download().await,
    ] {
        assert_eq!(status.now, TexturesState::NotAsked);
    }

    assert_eq!(packed(&textures).await, plain());
    assert!(server.asked.try_recv().is_err());
    assert_eq!(pc.picker.asked(), 0);
    assert!(!pc.folder().exists());
}

#[tokio::test]
async fn the_status_names_the_one_version_and_the_downloads_size() {
    let pc = Pc::new();
    let of_a_made_up_jar = pc.started().status().await;
    let of_the_app = Textures::new(pc.folder(), Vec::new(), CLIENT_JAR, StandIn::default());

    let status = of_the_app.status().await;

    assert_eq!(status.minecraft.as_str(), "26.4.1");
    assert_eq!(status.download_bytes, 42_629_497);
    assert_eq!(
        usize::try_from(of_a_made_up_jar.download_bytes),
        Ok(pc.jar.len())
    );
}

#[tokio::test]
async fn a_yes_finds_the_launchers_jar_and_the_next_start_needs_it_no_more() {
    let pc = Pc::new().with_a_launcher();
    let textures = pc.started();

    assert_eq!(textures.say(true).await.now, TexturesState::Ready);

    let drawn = packed(&textures).await;
    assert_ne!(drawn, plain());
    assert_eq!(pc.kept(), BOTH);
    fs::remove_file(pc.launchers()).unwrap();
    let next = pc.started();
    assert_eq!(next.status().await.now, TexturesState::Ready);
    assert_eq!(packed(&next).await, drawn);
}

#[tokio::test]
async fn a_yes_without_a_jar_says_so_and_leaves_plain_colours() {
    let pc = Pc::new();
    let textures = pc.started();

    let status = textures.say(true).await;

    assert_eq!(status.now, failed(TexturesFailure::NotFound));
    assert_eq!(packed(&textures).await, plain());
    assert_eq!(pc.kept(), BOTH[..1]);
}

/// Someone started Minecraft meanwhile: another yes, or the next start, finds
/// the jar.
#[rstest]
#[case::asked_again(false)]
#[case::started_again(true)]
#[tokio::test]
async fn a_jar_that_comes_later_is_found(#[case] restart: bool) {
    let pc = Pc::new();
    let textures = pc.started();
    textures.say(true).await;
    fs::write(pc.launchers(), &pc.jar).unwrap();

    let now = if restart {
        pc.started().status().await.now
    } else {
        textures.say(true).await.now
    };

    assert_eq!(now, TexturesState::Ready);
}

#[tokio::test]
async fn stored_textures_that_are_damaged_are_made_again_from_the_jar() {
    let pc = Pc::new().with_a_launcher();
    pc.started().say(true).await;
    let stored = pc.folder().join(BOTH[1]);
    let good = fs::read(&stored).unwrap();
    fs::write(&stored, &good[..good.len() - 1]).unwrap();

    let next = pc.started();

    assert_eq!(next.status().await.now, TexturesState::Ready);
    assert_eq!(fs::read(&stored).unwrap(), good);
}

#[tokio::test]
async fn a_no_takes_everything_away_and_stays() {
    let pc = Pc::new().with_a_launcher();
    let textures = pc.started();
    textures.say(true).await;

    assert_eq!(textures.say(false).await.now, TexturesState::Declined);

    assert_eq!(packed(&textures).await, plain());
    assert_eq!(pc.kept(), BOTH[..1]);
    assert_eq!(pc.started().status().await.now, TexturesState::Declined);
    assert_eq!(pc.started().download().await.now, TexturesState::Declined);
    assert_eq!(textures.say(true).await.now, TexturesState::Ready);
}

/// The app ended between the no and the taking away.
#[tokio::test]
async fn what_a_crash_left_behind_a_no_goes_at_the_next_start() {
    let pc = Pc::new().with_a_launcher();
    pc.started().say(true).await;
    Files::new(pc.folder()).say(false).unwrap();
    assert_eq!(pc.kept(), BOTH);

    assert_eq!(pc.started().status().await.now, TexturesState::Declined);

    assert_eq!(pc.kept(), BOTH[..1]);
}

#[tokio::test]
async fn a_download_is_kept_unpacked_and_the_jar_itself_nowhere() {
    let pc = Pc::new();
    let server = Mojang::answering("200 OK", &pc.jar);
    let textures = pc.started_with(server.source(PATIENT));
    textures.say(true).await;

    assert_eq!(textures.download().await.now, TexturesState::Ready);

    assert_ne!(packed(&textures).await, plain());
    assert_eq!(pc.kept(), BOTH);
    let stored = fs::read(pc.folder().join(BOTH[1])).unwrap();
    assert!(!stored.windows(4).any(|four| four == b"PK\x05\x06"));
    assert_eq!(pc.started().status().await.now, TexturesState::Ready);
}

#[tokio::test]
async fn a_download_with_another_hash_is_told_and_nothing_of_it_kept() {
    let pc = Pc::new();
    let mut changed = pc.jar.clone();
    changed[40] ^= 1;
    let server = Mojang::answering("200 OK", &changed);
    let textures = pc.started_with(server.source(PATIENT));
    textures.say(true).await;

    let status = textures.download().await;

    assert_eq!(status.now, failed(TexturesFailure::WrongDownload));
    assert_eq!(pc.kept(), BOTH[..1]);
}

#[tokio::test]
async fn a_download_that_fails_says_why_and_may_be_tried_again() {
    let pc = Pc::new();
    let server = Mojang::answering("404 Not Found", b"");
    let textures = pc.started_with(server.source(PATIENT));
    textures.say(true).await;

    assert_eq!(
        textures.download().await.now,
        failed(TexturesFailure::Unreachable)
    );

    server.ends().await;
    // The server is gone now, which is found out only by asking again.
    assert_eq!(
        textures.download().await.now,
        failed(TexturesFailure::Unreachable)
    );
}

/// A server that sends half of `pc`'s jar and then waits until it's left.
fn halfway(pc: &Pc) -> (Mojang, usize) {
    let half = pc.jar.len() / 2;
    let head = format!(
        "HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n",
        pc.jar.len()
    );
    let first = [head.as_bytes(), &pc.jar[..half]].concat();
    let server = Mojang::new(move |socket| {
        socket.write_all(&first).unwrap();
        // Nothing more comes from the app, so this ends with the connection.
        let _ = std::io::Read::read(socket, &mut [0; 1]);
    });
    (server, half)
}

/// How a download under way is ended.
#[rstest]
#[case::cancelled(false)]
#[case::declined(true)]
#[tokio::test]
async fn a_download_shows_its_progress_and_ends_when_its_told(#[case] decline: bool) {
    let pc = Pc::new();
    let (server, half) = halfway(&pc);
    // It wouldn't end by itself while this test waits for it.
    let textures = pc.started_with(server.source(Patience {
        silence: PATIENT.whole,
        ..PATIENT
    }));
    textures.say(true).await;
    let done = TexturesState::Downloading {
        done_bytes: u32::try_from(half).unwrap(),
    };

    let (downloaded, ended) = tokio::join!(textures.download(), async {
        until(&textures, |now| now == done).await;
        // Nothing else starts beside it, and a pack doesn't wait for it.
        assert_eq!(textures.download().await.now, done);
        assert_eq!(textures.say(true).await.now, done);
        assert_eq!(textures.choose_file().await.now, done);
        assert_eq!(packed(&textures).await, plain());
        let told = async {
            if decline {
                textures.say(false).await
            } else {
                textures.cancel_download().await
            }
        };
        let ended = tokio::time::timeout(PATIENT.silence, told).await;
        ended.expect("the download goes on")
    });

    let after = if decline {
        TexturesState::Declined
    } else {
        failed(TexturesFailure::NotFound)
    };
    assert_eq!(ended.now, after);
    assert_eq!(textures.status().await.now, after);
    assert!(!matches!(downloaded.now, TexturesState::Ready));
    assert_eq!(pc.picker.asked(), 0);
    assert_eq!(pc.kept(), BOTH[..1]);
    server.ends().await;
}

/// Each of the page's words does its own thing and no other's.
#[tokio::test]
async fn every_change_the_page_asks_for_does_what_it_says() {
    let mut pc = Pc::new();
    let picked = pc.dir.path().join("picked.jar");
    fs::write(&picked, &pc.jar).unwrap();
    pc.picker = StandIn::picking(picked);
    let (server, half) = halfway(&pc);
    let textures = pc.started_with(server.source(PATIENT));

    let accepted = textures.change(TexturesChange::Accept).await;
    assert_eq!(accepted.now, failed(TexturesFailure::NotFound));
    let (_, cancelled) = tokio::join!(textures.change(TexturesChange::Download), async {
        let halfway = TexturesState::Downloading {
            done_bytes: u32::try_from(half).unwrap(),
        };
        until(&textures, |now| now == halfway).await;
        textures.change(TexturesChange::CancelDownload).await
    });
    assert_eq!(cancelled.now, failed(TexturesFailure::NotFound));
    assert_eq!(pc.picker.asked(), 0);
    let chosen = textures.change(TexturesChange::ChooseFile).await;
    assert_eq!(chosen.now, TexturesState::Ready);
    assert_eq!(pc.picker.asked(), 1);
    let declined = textures.change(TexturesChange::Decline).await;
    assert_eq!(declined.now, TexturesState::Declined);
}

#[tokio::test]
async fn a_cancel_without_a_download_changes_nothing_and_isnt_kept_for_the_next() {
    let pc = Pc::new();
    let server = Mojang::answering("200 OK", &pc.jar);
    let textures = pc.started_with(server.source(PATIENT));
    textures.say(true).await;

    assert_eq!(
        textures.cancel_download().await.now,
        failed(TexturesFailure::NotFound)
    );

    assert_eq!(textures.download().await.now, TexturesState::Ready);
}

#[tokio::test]
async fn a_file_the_person_picks_is_read_like_any_other() {
    let mut pc = Pc::new();
    let picked = pc.dir.path().join("picked.jar");
    fs::write(&picked, &pc.jar).unwrap();
    pc.picker = StandIn::picking(picked.clone());
    let textures = pc.started();
    textures.say(true).await;

    assert_eq!(textures.choose_file().await.now, TexturesState::Ready);

    assert_eq!(pc.picker.asked(), 1);
    assert_eq!(fs::read(picked).unwrap(), pc.jar, "the file isn't ours");
    // There's nothing to pick a file for any more, and nothing to download.
    assert_eq!(textures.choose_file().await.now, TexturesState::Ready);
    assert_eq!(textures.download().await.now, TexturesState::Ready);
    assert_eq!(textures.say(true).await.now, TexturesState::Ready);
    assert_eq!(pc.picker.asked(), 1);
}

#[rstest]
#[case::another_file(Some("other"), TexturesFailure::NotTheJar)]
#[case::gone_since(Some("gone"), TexturesFailure::Unreadable)]
#[case::closed(None, TexturesFailure::NotFound)]
#[tokio::test]
async fn a_pick_that_gives_no_jar_says_why(
    #[case] name: Option<&str>,
    #[case] why: TexturesFailure,
) {
    let mut pc = Pc::new();
    fs::write(pc.dir.path().join("other"), "another file").unwrap();
    pc.picker.path = name.map(|name| pc.dir.path().join(name));
    let textures = pc.started();
    textures.say(true).await;

    assert_eq!(textures.choose_file().await.now, failed(why));

    assert_eq!(pc.picker.asked(), 1);
}

#[tokio::test]
async fn one_dialog_is_open_at_a_time_and_a_no_meanwhile_wins() {
    let mut pc = Pc::new();
    let picked = pc.dir.path().join("picked.jar");
    fs::write(&picked, &pc.jar).unwrap();
    let closes = Arc::new(Notify::new());
    pc.picker = StandIn::picking(picked);
    pc.picker.closes = Some(Arc::clone(&closes));
    let textures = pc.started();
    textures.say(true).await;

    let meanwhile = async {
        // A second dialog would wait to be closed.
        let second = tokio::time::timeout(PATIENT.silence, textures.choose_file()).await;
        assert_eq!(
            second.map(|status| status.now),
            Ok(failed(TexturesFailure::NotFound))
        );
        textures.say(false).await;
        closes.notify_one();
    };
    let (chosen, ()) = tokio::join!(textures.choose_file(), meanwhile);

    assert_eq!(pc.picker.asked(), 1);
    assert_eq!(chosen.now, TexturesState::Declined);
    assert_eq!(pc.kept(), BOTH[..1]);
}

/// A file stands where the app's folder would be.
#[tokio::test]
async fn an_answer_that_cant_be_stored_says_so_and_nothing_is_read() {
    let pc = Pc::new().with_a_launcher();
    fs::write(pc.dir.path().join("local"), "no folder").unwrap();
    let textures = pc.started();

    for wanted in [true, false] {
        let status = textures.say(wanted).await;
        assert_eq!(status.now, failed(TexturesFailure::NotSaved));
    }
    assert_eq!(packed(&textures).await, plain());
}

/// A no that fails is told, and is still no yes: first where nothing can be
/// stored, then where what's kept can't be taken away.
#[rstest]
#[case::the_answer_isnt_stored(false)]
#[case::the_textures_stay(true)]
#[tokio::test]
async fn a_no_that_fails_allows_no_download_and_no_dialog(#[case] stored: bool) {
    let mut pc = Pc::new();
    let picked = pc.dir.path().join("picked.jar");
    fs::write(&picked, &pc.jar).unwrap();
    pc.picker = StandIn::picking(picked);
    if stored {
        fs::create_dir_all(pc.folder().join(BOTH[1]).join("in the way")).unwrap();
    } else {
        fs::write(pc.dir.path().join("local"), "no folder").unwrap();
    }
    let server = Mojang::answering("200 OK", &pc.jar);
    let textures = pc.started_with(server.source(PATIENT));

    for status in [
        textures.say(false).await,
        textures.download().await,
        textures.choose_file().await,
        textures.say(false).await,
    ] {
        assert_eq!(status.now, failed(TexturesFailure::NotSaved));
    }

    assert!(server.asked.try_recv().is_err());
    assert_eq!(pc.picker.asked(), 0);
}

/// What keeps an answer from being written over the one that's there.
#[derive(Debug, Clone, Copy)]
enum InTheWay {
    /// Nothing new can be written, as on a full disk: a folder stands where
    /// the new answer is written first.
    NoRoom,
    /// Another program has the answer open, and lets others write in it but
    /// not delete or replace it.
    Held,
    /// Another program lets nobody read or write the answer.
    Untouchable,
}

/// A folder in the place where a new answer is written first.
fn no_room(pc: &Pc) -> PathBuf {
    let folder = pc.folder().join("answer.json.tmp");
    fs::create_dir_all(&folder).unwrap();
    folder
}

/// The answer, opened by another program that lets others do what `share`
/// says, until it's dropped.
fn held(pc: &Pc, share: u32) -> fs::File {
    use std::os::windows::fs::OpenOptionsExt as _;
    let mut options = fs::OpenOptions::new();
    options.read(true).share_mode(share);
    options.open(pc.folder().join(BOTH[0])).unwrap()
}

/// Others may read and write.
const SHARED_BUT_TO_DELETE: u32 = 1 | 2;

impl InTheWay {
    /// Puts it in the way on `pc`, until what's returned is dropped.
    fn of(self, pc: &Pc) -> Option<fs::File> {
        match self {
            Self::NoRoom => {
                no_room(pc);
                None
            }
            Self::Held => Some(held(pc, SHARED_BUT_TO_DELETE)),
            Self::Untouchable => Some(held(pc, 0)),
        }
    }

    /// What a no becomes, now and for the next start.
    const fn leaves(self) -> (TexturesState, TexturesState) {
        match self {
            Self::NoRoom => (failed(TexturesFailure::NotSaved), TexturesState::NotAsked),
            Self::Held | Self::Untouchable => (TexturesState::Declined, TexturesState::Declined),
        }
    }
}

/// The old yes would draw with the pictures, and without them look for the
/// jar and let the page download one.
#[rstest]
#[tokio::test]
async fn a_no_leaves_no_yes_for_the_next_start(
    #[values(InTheWay::NoRoom, InTheWay::Held, InTheWay::Untouchable)] in_the_way: InTheWay,
    #[values(false, true)] damaged: bool,
    #[values(false, true)] still_there: bool,
) {
    let mut pc = Pc::new().with_a_launcher();
    pc.picker = StandIn::picking(pc.launchers());
    assert_eq!(pc.started().say(true).await.now, TexturesState::Ready);
    if damaged {
        fs::write(pc.folder().join(BOTH[1]), "no pictures").unwrap();
    }
    let textures = pc.started();
    textures.status().await;
    let mut in_its_way = in_the_way.of(&pc);

    let declined = textures.say(false).await;

    let (now, then) = in_the_way.leaves();
    assert_eq!(declined.now, now);
    if !still_there {
        in_its_way.take();
    }
    let server = Mojang::answering("200 OK", &pc.jar);
    let next = pc.started_with(server.source(PATIENT));
    for status in [
        next.status().await,
        next.download().await,
        next.choose_file().await,
    ] {
        assert_eq!(status.now, then);
    }
    assert_eq!(packed(&next).await, plain());
    assert!(server.asked.try_recv().is_err());
    assert_eq!(pc.picker.asked(), 0);
    assert!(!pc.folder().join(BOTH[1]).exists());
}

/// The one way a yes outlives its no (ADR-0079): nobody may touch it, and
/// there's no room beside it. The no counts for as long as the app runs, and
/// the pictures go.
#[tokio::test]
async fn a_yes_nobody_may_touch_outlives_a_no_without_room() {
    let pc = Pc::new().with_a_launcher();
    let textures = pc.started();
    textures.say(true).await;
    let untouchable = held(&pc, 0);
    let no_room = no_room(&pc);

    let declined = textures.say(false).await;

    assert_eq!(declined.now, failed(TexturesFailure::NotSaved));
    assert_eq!(textures.download().await.now, declined.now);
    assert!(!pc.folder().join(BOTH[1]).exists());
    assert_eq!(pc.started().status().await.now, TexturesState::NotAsked);
    drop(untouchable);
    assert_eq!(pc.started().status().await.now, TexturesState::Ready);
    // Said again once there's room, it's a no for good.
    fs::remove_dir(no_room).unwrap();
    assert_eq!(textures.say(false).await.now, TexturesState::Declined);
    assert_eq!(pc.started().status().await.now, TexturesState::Declined);
}

/// What was there before it counts after a restart: nothing, or a no.
#[rstest]
#[case::never_answered(None, TexturesState::NotAsked)]
#[case::declined_before(Some(false), TexturesState::Declined)]
#[tokio::test]
async fn a_yes_that_cant_be_written_is_none_after_a_restart(
    #[case] before: Option<bool>,
    #[case] after: TexturesState,
) {
    let pc = Pc::new().with_a_launcher();
    let textures = pc.started();
    if let Some(before) = before {
        textures.say(before).await;
    }
    no_room(&pc);

    let accepted = textures.say(true).await;

    assert_eq!(accepted.now, failed(TexturesFailure::NotSaved));
    assert_eq!(pc.started().status().await.now, after);
}

/// Pictures are kept with the yes beside them, also where the yes couldn't be
/// written when it was said.
#[tokio::test]
async fn whatever_is_kept_has_its_yes_beside_it() {
    let pc = Pc::new();
    let server = Mojang::answering("200 OK", &pc.jar);
    let textures = pc.started_with(server.source(PATIENT));
    let no_room = no_room(&pc);
    textures.say(true).await;
    fs::remove_dir(no_room).unwrap();

    assert_eq!(textures.download().await.now, TexturesState::Ready);

    assert_eq!(pc.kept(), BOTH);
    assert_eq!(pc.started().status().await.now, TexturesState::Ready);
}

/// Paused: a no that waited for the work before it would move the clock, and
/// end as one that failed.
#[tokio::test(start_paused = true)]
async fn a_no_waits_for_no_other_work() {
    let pc = Pc::new().with_a_launcher();
    let textures = pc.started();
    textures.say(true).await;
    let _held = Arc::clone(&textures.turn).acquire_owned().await.unwrap();

    assert_eq!(textures.say(false).await.now, TexturesState::Declined);

    assert_eq!(pc.kept(), BOTH[..1]);
}

/// A folder stands where the textures would be stored.
#[tokio::test]
async fn textures_that_cant_be_stored_say_so() {
    let pc = Pc::new().with_a_launcher();
    fs::create_dir_all(pc.folder().join(BOTH[1]).join("in the way")).unwrap();

    let status = pc.started().say(true).await;

    assert_eq!(status.now, failed(TexturesFailure::NotSaved));
}

/// The first call of a start reads the files; the others wait for it.
#[tokio::test]
async fn whoever_comes_while_the_files_are_read_waits_for_them() {
    let pc = Pc::new().with_a_launcher();
    let textures = pc.started();
    textures.say(true).await;
    let next = pc.started();

    let (first, second, third) = tokio::join!(next.status(), next.status(), packed(&next));

    assert_eq!(first.now, TexturesState::Ready);
    assert_eq!(second.now, TexturesState::Ready);
    assert_eq!(third, packed(&textures).await);
}

#[tokio::test]
async fn a_request_over_its_bounds_is_refused_by_its_field() {
    let pc = Pc::new();
    let textures = pc.started();
    let long = "x".repeat(TEXTURE_STATE_MAX_BYTES + 1);

    let too_long = textures.pack(request(&["stone", &long])).await.unwrap_err();
    let too_many = request(&vec!["x"; TEXTURE_STATES_MAX + 1]);
    let too_many = textures.pack(too_many).await.unwrap_err();

    for (refused, path) in [(too_long, "states[1]"), (too_many, "states")] {
        assert_eq!(refused.code, CommandErrorCode::InvalidInput);
        assert_eq!(refused.fields.unwrap()[0].path.as_str(), path);
    }
}

/// As many names as a picture can have, and the longest: the crate takes what
/// the command lets through.
#[tokio::test]
async fn the_largest_request_is_packed() {
    let pc = Pc::new().with_a_launcher();
    let textures = pc.started();
    textures.say(true).await;
    let long = "x".repeat(TEXTURE_STATE_MAX_BYTES);
    let mut names = vec!["minecraft:stone"; TEXTURE_STATES_MAX];
    names[7] = &long;

    let pack = textures.pack(request(&names)).await.unwrap();

    let states = pack[12..16].try_into().unwrap();
    assert_eq!(
        usize::try_from(u32::from_le_bytes(states)),
        Ok(TEXTURE_STATES_MAX)
    );
}

#[tokio::test]
async fn work_that_panics_ends_alone_and_gives_its_turn_back() {
    let pc = Pc::new();
    let textures = pc.started();

    let lost: Option<()> = textures.off_the_runtime(|| panic!("a jar broke it")).await;

    assert_eq!(lost, None);
    assert_eq!(textures.off_the_runtime(|| 7).await, Some(7));
    textures.say(true).await;
    textures.try_for_a_jar(|| panic!("a jar broke it")).await;
    assert_eq!(
        textures.status().await.now,
        failed(TexturesFailure::Unreadable)
    );
}

#[tokio::test]
async fn work_runs_off_the_callers_thread_and_one_piece_at_a_time() {
    let pc = Pc::new();
    let textures = pc.started();
    let caller = std::thread::current().id();
    let (starts, has_started) = tokio::sync::oneshot::channel();
    let (go_on, may_go_on) = mpsc::channel::<()>();

    let work = textures.off_the_runtime(move || {
        starts.send(()).unwrap();
        let told = may_go_on.recv_timeout(PATIENT.whole).is_ok();
        (told, std::thread::current().id() != caller)
    });
    let (worked, ()) = tokio::join!(work, async {
        has_started.await.unwrap();
        // It's at work, and nothing else gets a turn.
        assert_eq!(textures.turn.available_permits(), 0);
        go_on.send(()).unwrap();
    });

    assert_eq!(worked, Some((true, true)));
    assert_eq!(textures.turn.available_permits(), 1);
}

/// Paused: the wait is the one thing that can move the clock.
#[tokio::test(start_paused = true)]
async fn a_pack_that_waits_too_long_for_its_turn_is_interrupted() {
    let pc = Pc::new();
    let textures = pc.started();
    textures.phase.send_replace(Phase::NotAsked);
    let _held = Arc::clone(&textures.turn).acquire_owned().await.unwrap();

    let refused = textures.pack(request(&["stone"])).await.unwrap_err();

    assert_eq!(refused, CommandError::new(CommandErrorCode::Interrupted));
}

/// What a log line or a panic's text could hold of it.
#[tokio::test]
async fn no_debug_output_says_where_anything_is() {
    let pc = Pc::new().with_a_launcher();
    let textures = pc.started();
    textures.say(true).await;

    let shown = format!("{textures:?}");

    assert_eq!(shown, "Textures { now: Ready, .. }");
}
