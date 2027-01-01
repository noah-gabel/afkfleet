//! [`PlayerFingerprint`]: which player an account has at `PlayFab`, as the
//! fleet remembers it (ADR-0072, L17).
//!
//! `PlayFab` is asked never to make a player, and if it did all the same, only
//! that one answer would say so. It can get lost: on its way, or with a write
//! the database had no time for and a restart behind it. So the account's
//! record holds which player it was linked with, and every session's start
//! compares it.

use core::fmt;

use subtle::ConstantTimeEq as _;

/// The SHA-256 of a player's ID at `PlayFab`. It's as long for every ID, and it
/// opens nothing.
#[derive(Clone)]
pub struct PlayerFingerprint([u8; Self::LEN]);

impl PlayerFingerprint {
    /// How many bytes it has.
    pub const LEN: usize = 32;

    /// Its bytes, for the account's sealed record.
    #[must_use]
    pub const fn as_bytes(&self) -> &[u8; Self::LEN] {
        &self.0
    }
}

impl From<[u8; PlayerFingerprint::LEN]> for PlayerFingerprint {
    fn from(hash: [u8; Self::LEN]) -> Self {
        Self(hash)
    }
}

/// In constant time, as every hash is compared here.
impl PartialEq for PlayerFingerprint {
    fn eq(&self, other: &Self) -> bool {
        self.0.ct_eq(&other.0).into()
    }
}

impl Eq for PlayerFingerprint {}

/// Opaque: it says whose account it is.
impl fmt::Debug for PlayerFingerprint {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("PlayerFingerprint(..)")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_are_the_same_only_with_the_same_bytes() {
        let player = PlayerFingerprint::from([0x5a; 32]);
        let mut last = [0x5a; 32];
        last[31] = 0x5b;

        assert_eq!(player, PlayerFingerprint::from([0x5a; 32]));
        assert_ne!(player, PlayerFingerprint::from(last));
    }

    #[test]
    fn no_debug_shows_it() {
        let player = PlayerFingerprint::from([0x5a; 32]);

        assert_eq!(format!("{player:?}"), "PlayerFingerprint(..)");
    }
}
