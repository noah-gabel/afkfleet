//! What the app stores of a jar, and which stored files are read.

use std::io;

use super::assets;
use super::jar::Endless;
use crate::limits::Limits;
use crate::made_up::{STATES, Zip, blocks};
use crate::{CacheError, JarIdentity};

/// A small jar's identity and what's stored of it.
fn stored() -> (JarIdentity, Vec<u8>) {
    let jar = Zip::default()
        .file("assets/minecraft/blockstates/stone.json", b"{}")
        .file("assets/minecraft/models/block/stone.json", b"[]")
        .build();
    (JarIdentity::made_up(&jar), assets(&jar).to_cache())
}

#[test]
fn a_stored_jar_gives_the_same_pack() {
    let jar = blocks().build();
    let from_the_jar = assets(&jar);

    let stored = from_the_jar.to_cache();
    let back = JarIdentity::made_up(&jar).open_cache(&stored[..]).unwrap();

    assert_eq!(back.identity(), from_the_jar.identity());
    assert_eq!(back.to_cache(), stored);
    assert_eq!(
        back.pack(&STATES).unwrap(),
        from_the_jar.pack(&STATES).unwrap()
    );
}

#[test]
fn a_stored_jar_cut_off_anywhere_isnt_read() {
    let (identity, stored) = stored();

    for length in 0..stored.len() {
        assert!(identity.open_cache(&stored[..length]).is_err(), "{length}");
    }
}

#[test]
fn a_stored_jar_with_any_byte_changed_isnt_read() {
    let (identity, mut stored) = stored();

    for at in 0..stored.len() {
        stored[at] ^= 0x10;
        let error = identity.open_cache(&stored[..]).unwrap_err();
        // The form's number and the jar's hash say "another version", all else "damaged".
        let other = matches!(error, CacheError::OtherVersion);
        assert_eq!(other, (8..44).contains(&at), "{at}: {error}");
        stored[at] ^= 0x10;
    }
    assert!(identity.open_cache(&stored[..]).is_ok());
}

#[test]
fn a_stored_jar_of_another_version_is_told_apart_from_a_damaged_one() {
    let (_, stored) = stored();
    let other = JarIdentity::made_up(b"another jar");

    assert!(matches!(
        other.open_cache(&stored[..]),
        Err(CacheError::OtherVersion)
    ));
    assert!(matches!(
        other.open_cache(&b"something else"[..]),
        Err(CacheError::Damaged)
    ));
}

#[test]
fn a_stored_jar_someone_else_wrote_is_read_within_the_same_rules() {
    let (identity, stored) = stored();
    let files = &stored[44..stored.len() - 32];
    assert_eq!(identity.sealed(files), stored);

    // One file more than there is, one fewer, and a name that is never kept.
    for (at, value) in [(0, 3), (0, 1), (6, b'x')] {
        let mut changed = files.to_vec();
        changed[at] = value;
        let read = identity.open_cache(&identity.sealed(&changed)[..]);
        assert!(matches!(read, Err(CacheError::Damaged)), "{at}");
    }
    // A name twice.
    let mut twice = files.to_vec();
    twice[0] = 4;
    twice.extend(&files[4..]);
    let read = identity.open_cache(&identity.sealed(&twice)[..]);
    assert!(matches!(read, Err(CacheError::Damaged)));
}

#[test]
fn a_stored_file_is_read_as_far_as_the_bounds_let_one_be() {
    let jar = Zip::default()
        .file("assets/minecraft/blockstates/one.json", b"{}")
        .file("assets/minecraft/blockstates/two.json", b"[]")
        .build();
    let identity = JarIdentity::made_up(&jar);
    let stored = assets(&jar).to_cache();
    let packed = assets(&jar)
        .files()
        .iter()
        .map(|(.., packed)| packed.len())
        .sum();
    // As tight as these two files let them be: then the largest file there can be is this one.
    let limits = Limits {
        files: 2,
        name: "blockstates/one.json".len(),
        packed,
        ..Limits::SHIPPED
    };
    let mut endless = Endless(0);

    assert!(identity.open_cache_within(&stored[..], &limits).is_ok());
    let read = identity.open_cache_within(&mut endless, &limits);

    assert!(matches!(read, Err(CacheError::Damaged)));
    assert_eq!(endless.0, u64::try_from(stored.len()).unwrap() + 1);
}

#[test]
fn a_stored_file_that_cant_be_read_says_so() {
    struct Failing;
    impl io::Read for Failing {
        fn read(&mut self, _: &mut [u8]) -> io::Result<usize> {
            Err(io::ErrorKind::PermissionDenied.into())
        }
    }
    let (identity, _) = stored();

    assert!(matches!(
        identity.open_cache(Failing),
        Err(CacheError::Read(_))
    ));
}
