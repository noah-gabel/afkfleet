//! A Bedrock login for the tests that need one.

use chrono::DateTime;
use fleet_core::id::BotId;
use fleet_core::mc::{BedrockLogin, DeviceId, LoginKey};

/// A login that's worth nothing anywhere, of an account whose name the server
/// could read as `gamertag`, or couldn't.
pub(crate) fn login(gamertag: Option<&str>) -> BedrockLogin {
    // Any UUID will do.
    let device: BotId = "018bcfe5-6800-7eee-8eee-eeeeeeeeeeee".parse().unwrap();
    BedrockLogin {
        token: "not-a-real.multiplayer.token".parse().unwrap(),
        key: LoginKey::try_from([0x5A; LoginKey::LEN].as_slice()).unwrap(),
        device_id: DeviceId::try_from(*device.as_uuid()).unwrap(),
        gamertag: gamertag.map(|name| name.parse().unwrap()),
        expires_at: DateTime::from_timestamp(1_900_000_000, 0).unwrap(),
    }
}
