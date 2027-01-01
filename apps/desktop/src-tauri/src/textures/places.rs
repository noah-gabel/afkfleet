//! Where the official launcher and Prism keep the client's jar, and a jar read
//! from one of these places or from a file the person chose.
//!
//! Only these files are ever asked for, each by its whole name: no folder is
//! listed, and nothing else in one is opened (the user's decision of
//! 2026-12-23).

use std::fs::{self, File};
use std::io;
use std::path::{Path, PathBuf};

use fleet_api_types::app::TexturesFailure;
use fleet_textures::{Assets, JarError, JarIdentity, MINECRAFT};

/// The known places of the jar the app reads (`fleet_textures::MINECRAFT`),
/// the official launcher's first, below `data`, the person's roaming data
/// folder.
#[must_use]
pub fn known_places(data: &Path) -> Vec<PathBuf> {
    let version = MINECRAFT.version();
    let official = data.join(".minecraft").join("versions").join(version);
    let prism = data
        .join("PrismLauncher")
        .join("libraries")
        .join("com")
        .join("mojang")
        .join("minecraft")
        .join(version);
    vec![
        official.join(format!("{version}.jar")),
        prism.join(format!("minecraft-{version}-client.jar")),
    ]
}

/// The first of `places` that holds the jar, read. Of the places that hold
/// something else, the first says why it's no jar.
///
/// # Errors
/// [`TexturesFailure::NotFound`] when there's nothing at any of them.
pub(super) fn look(places: &[PathBuf], identity: &JarIdentity) -> Result<Assets, TexturesFailure> {
    let mut found = TexturesFailure::NotFound;
    for place in places {
        match read(place, identity) {
            Ok(assets) => return Ok(assets),
            Err(why) if found == TexturesFailure::NotFound => found = why,
            Err(_) => {}
        }
    }
    Err(found)
}

/// The textures of the jar at `path`, if the jar is there and is the one.
///
/// Its size is compared before the file is opened, so nothing of any other
/// file is read. What stands at the very name must be a file: a link there
/// isn't followed (a folder on the way may be one: some people keep their
/// `.minecraft` on another drive). Between that look and the opening someone
/// could still put another file there; the jar's hash judges what was read.
///
/// # Errors
/// [`TexturesFailure::NotFound`], [`TexturesFailure::NotTheJar`] or
/// [`TexturesFailure::Unreadable`]; none says where.
pub(super) fn read(path: &Path, identity: &JarIdentity) -> Result<Assets, TexturesFailure> {
    let is_the_jars_size = |about: &fs::Metadata| about.is_file() && about.len() == identity.size();
    if !is_the_jars_size(&fs::symlink_metadata(path).map_err(|error| not_read(&error))?) {
        return Err(TexturesFailure::NotTheJar);
    }
    let file = File::open(path).map_err(|error| not_read(&error))?;
    unpacked(identity, file)
}

/// The textures of the jar that `bytes` are, if they are the one.
///
/// # Errors
/// [`TexturesFailure::NotTheJar`] or [`TexturesFailure::Unreadable`].
pub(super) fn unpacked(
    identity: &JarIdentity,
    bytes: impl io::Read,
) -> Result<Assets, TexturesFailure> {
    let jar = identity.check(bytes).map_err(|error| match error {
        JarError::Read(_) => TexturesFailure::Unreadable,
        JarError::Size | JarError::Content => TexturesFailure::NotTheJar,
    })?;
    // The very jar, and still not read: our reader's fault, not the file's.
    jar.unpack().map_err(|_| TexturesFailure::Unreadable)
}

/// Why a file couldn't be opened, without its name.
fn not_read(error: &io::Error) -> TexturesFailure {
    match error.kind() {
        io::ErrorKind::NotFound | io::ErrorKind::NotADirectory => TexturesFailure::NotFound,
        _ => TexturesFailure::Unreadable,
    }
}

#[cfg(test)]
mod tests {
    use fleet_textures::made_up::{STATES, Zip, blocks};
    use tempfile::TempDir;

    use super::*;

    /// A made-up jar written to `path`, and its identity.
    fn jar_at(path: &Path) -> JarIdentity {
        let jar = blocks().build();
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, &jar).unwrap();
        JarIdentity::made_up(&jar)
    }

    fn why(read: Result<Assets, TexturesFailure>) -> TexturesFailure {
        read.map(|_| ()).unwrap_err()
    }

    /// The launchers' own names, which a change of ours must not move.
    #[test]
    fn the_known_places_are_the_official_launchers_and_prisms() {
        let data = Path::new("data");

        let places = known_places(data);

        assert_eq!(
            places,
            [
                data.join(".minecraft/versions/26.4.1/26.4.1.jar"),
                data.join("PrismLauncher/libraries/com/mojang/minecraft/26.4.1")
                    .join("minecraft-26.4.1-client.jar"),
            ]
        );
    }

    #[test]
    fn the_jar_is_read_from_the_second_place_when_the_first_has_none() {
        let dir = TempDir::new().unwrap();
        let places = known_places(dir.path());
        let identity = jar_at(&places[1]);

        let assets = look(&places, &identity).unwrap();

        assert!(assets.pack(&STATES).unwrap().counts().faces > 0);
    }

    #[test]
    fn nothing_at_any_place_is_not_found() {
        let dir = TempDir::new().unwrap();

        let read = look(&known_places(dir.path()), &MINECRAFT);

        assert_eq!(why(read), TexturesFailure::NotFound);
    }

    /// A file that stands on the way is no fault of the person's disk.
    #[test]
    fn a_file_in_a_folders_place_is_not_found() {
        let dir = TempDir::new().unwrap();
        fs::write(dir.path().join(".minecraft"), "no folder").unwrap();

        let read = look(&known_places(dir.path()), &MINECRAFT);

        assert_eq!(why(read), TexturesFailure::NotFound);
    }

    /// The first place's word stands: it's the launcher most people have.
    #[test]
    fn a_changed_jar_is_told_even_when_the_other_place_has_none() {
        let dir = TempDir::new().unwrap();
        let places = known_places(dir.path());
        let identity = jar_at(&places[0]);
        let mut changed = fs::read(&places[0]).unwrap();
        changed[40] ^= 1;
        fs::write(&places[0], changed).unwrap();

        assert_eq!(why(look(&places, &identity)), TexturesFailure::NotTheJar);
    }

    /// Windows refuses to open such a file, so an answer that it's another
    /// size can only come from before.
    #[cfg(windows)]
    #[test]
    fn a_file_of_another_size_is_never_opened() {
        use std::os::windows::fs::OpenOptionsExt as _;
        let dir = TempDir::new().unwrap();
        let path = dir.path().join("client.jar");
        let identity = jar_at(&path);
        let held = |path: &Path| {
            let mut options = fs::OpenOptions::new();
            options.read(true).share_mode(0).open(path).unwrap()
        };

        let _the_jar = held(&path);
        assert_eq!(why(read(&path, &identity)), TexturesFailure::Unreadable);

        let other = dir.path().join("other.jar");
        fs::write(&other, b"short").unwrap();
        let _other = held(&other);
        assert_eq!(why(read(&other, &identity)), TexturesFailure::NotTheJar);
    }

    /// A folder's size is 0 to Windows, so the jar looked for has none: what
    /// refuses it is that it's a folder.
    #[test]
    fn a_folder_in_the_jars_place_is_refused() {
        let dir = TempDir::new().unwrap();

        let read = read(dir.path(), &JarIdentity::made_up(b""));

        assert_eq!(why(read), TexturesFailure::NotTheJar);
    }

    /// Windows lets an ordinary user make no link to a file unless its
    /// developer mode is on, so on such a PC the case is CI's.
    #[cfg(windows)]
    #[test]
    fn a_link_in_the_jars_place_is_refused_even_to_the_very_jar() {
        let dir = TempDir::new().unwrap();
        let jar = dir.path().join("client.jar");
        let identity = jar_at(&jar);
        let link = dir.path().join("link.jar");
        if let Err(error) = std::os::windows::fs::symlink_file(&jar, &link) {
            assert!(std::env::var_os("CI").is_none(), "no link made: {error}");
            return;
        }

        assert_eq!(why(read(&link, &identity)), TexturesFailure::NotTheJar);
        assert!(read(&jar, &identity).is_ok());
    }

    /// Junctions, which everyone may make.
    #[cfg(windows)]
    #[test]
    fn a_linked_folder_above_the_jar_is_followed_and_one_in_its_place_isnt() {
        let dir = TempDir::new().unwrap();
        let real = dir.path().join("real");
        let identity = jar_at(&real.join("client.jar"));
        let link = dir.path().join("link");
        let made = std::process::Command::new("cmd")
            .args(["/c", "mklink", "/J"])
            .args([&link, &real])
            .output()
            .unwrap();
        assert!(made.status.success(), "{made:?}");

        assert_eq!(why(read(&link, &identity)), TexturesFailure::NotTheJar);
        assert!(read(&link.join("client.jar"), &identity).is_ok());
    }

    /// What no real jar with the right hash can be.
    #[test]
    fn a_jar_our_reader_cant_read_is_unreadable() {
        let no_zip = b"the right hash, and no zip";

        let read = unpacked(&JarIdentity::made_up(no_zip), &no_zip[..]);

        assert_eq!(why(read), TexturesFailure::Unreadable);
        let empty = Zip::default().build();
        assert!(unpacked(&JarIdentity::made_up(&empty), &empty[..]).is_ok());
    }
}
