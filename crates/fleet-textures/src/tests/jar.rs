//! Which file is taken for the jar.

use std::io::{self, Read};

use crate::made_up::blocks;
use crate::{JarError, JarIdentity, MINECRAFT};

/// Gives out bytes without end and counts them.
pub(super) struct Endless(pub(super) u64);

impl Read for Endless {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        buffer.fill(b'P');
        self.0 += u64::try_from(buffer.len()).unwrap();
        Ok(buffer.len())
    }
}

#[test]
fn the_jar_is_mojangs_client_of_26_4_1() {
    assert_eq!(MINECRAFT.version(), "26.4.1");
    // From the version's own metadata at Mojang.
    assert_eq!(MINECRAFT.size(), 42_629_497);
    assert_eq!(
        format!("{:02x?}", MINECRAFT.sha256).replace(['[', ']', ',', ' '], ""),
        "32a48281531d930e37901a7dda4bfa945f4ad92cbd3bd00308bfcc63a52809a1"
    );
}

#[test]
fn only_the_very_jar_passes_its_check() {
    let jar = blocks().build();
    let identity = JarIdentity::made_up(&jar);

    assert!(identity.check(&jar[..]).is_ok());

    let shorter = &jar[..jar.len() - 1];
    let longer = [&jar[..], &[0]].concat();
    for other in [shorter, &longer, &[]] {
        assert!(matches!(identity.check(other), Err(JarError::Size)));
    }
    let mut changed = jar.clone();
    for at in [0, jar.len() / 2, jar.len() - 1] {
        changed[at] ^= 1;
        assert!(matches!(
            identity.check(&changed[..]),
            Err(JarError::Content)
        ));
        changed[at] ^= 1;
    }
    assert!(matches!(MINECRAFT.check(&jar[..]), Err(JarError::Size)));
}

#[test]
fn a_file_without_end_is_read_one_byte_past_the_jars_size() {
    let identity = JarIdentity::made_up(&vec![0; 200_000]);
    let mut endless = Endless(0);

    assert!(matches!(identity.check(&mut endless), Err(JarError::Size)));
    assert_eq!(endless.0, 200_001);
}

#[test]
fn a_file_that_cant_be_read_is_no_jar_and_an_interruption_is_no_error() {
    struct Failing(Vec<io::ErrorKind>);
    impl Read for Failing {
        fn read(&mut self, _: &mut [u8]) -> io::Result<usize> {
            self.0.pop().map_or(Ok(0), |kind| Err(kind.into()))
        }
    }
    let identity = JarIdentity::made_up(&[]);

    let failed = identity.check(Failing(vec![io::ErrorKind::PermissionDenied]));
    let interrupted = identity.check(Failing(vec![io::ErrorKind::Interrupted; 3]));

    assert!(matches!(failed, Err(JarError::Read(_))));
    assert!(interrupted.is_ok());
}

#[test]
fn no_debug_output_has_a_jars_content() {
    let jar = blocks().build();
    let checked = JarIdentity::made_up(&jar).check(&jar[..]).unwrap();
    let of_the_jar = format!("{checked:?}");
    let assets = checked.unpack().unwrap();
    let of_the_assets = format!("{assets:?}");
    let of_a_pack = format!("{:?}", assets.pack(&["stone"]).unwrap());

    // Each says what it is, and is far shorter than anything it holds.
    assert!(of_the_jar.starts_with("ClientJar") && of_the_jar.contains("made up"));
    assert!(of_the_assets.starts_with("Assets") && of_the_assets.contains("files: 35"));
    assert!(of_a_pack.starts_with("Pack") && of_a_pack.contains("faces: 1"));
    for text in [of_the_jar, of_the_assets, of_a_pack] {
        assert!(text.len() < 400, "{text}");
    }
}
