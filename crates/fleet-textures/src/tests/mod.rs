//! Tests of the crate as a whole, over jars they make up themselves. Nothing
//! here is Mojang's, and no test looks for a jar on the PC it runs on.

mod bounds;
mod cache;
mod golden;
mod jar;
mod read;
mod zip;

use crate::{Assets, JarIdentity};

/// The assets of a made-up jar, checked as its own.
fn assets(jar: &[u8]) -> Assets {
    JarIdentity::made_up(jar)
        .check(jar)
        .unwrap()
        .unpack()
        .unwrap()
}
