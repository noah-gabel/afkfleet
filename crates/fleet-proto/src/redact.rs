//! The `Debug` and `Drop` of every generated message that holds a secret
//! (ADR-0019), and the `Debug` of the one that holds a picture of where a bot
//! is (ADR-0081) and of the one that says where a server sent it (ADR-0082).
//!
//! The build script skips prost's derived `Debug` for them, so the derived
//! `Debug` of the oneofs and envelopes that contain them calls these instead,
//! and forgetting one fails to compile. Each `Debug` names the message and the
//! fields that aren't sensitive; the secret and whatever identifies the
//! account stay out, like fleet-server's `MinecraftSession`. Each `Drop` wipes
//! the secret, so a copy that never reaches the conversion (a decode error, a
//! clone, the server's message after it's encoded) doesn't linger in freed
//! memory. The buffers tonic, h2 and rustls read and write can't be wiped; the
//! threat model accepts that.

use core::fmt;

use zeroize::Zeroize;

use crate::generated::{BedrockSession, EnrollRequest, OnlineSession, Transfer, ViewPart};

impl fmt::Debug for OnlineSession {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // Every field is named here, so a new one has to be placed: shown or
        // hidden.
        let Self {
            username: _,
            uuid: _,
            access_token: _,
            expires_at_unix_ms,
        } = self;
        f.debug_struct("OnlineSession")
            .field("expires_at_unix_ms", expires_at_unix_ms)
            .finish_non_exhaustive()
    }
}

impl Drop for OnlineSession {
    fn drop(&mut self) {
        self.access_token.zeroize();
    }
}

impl fmt::Debug for BedrockSession {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // Every field is named here, so a new one has to be placed: shown or
        // hidden.
        let Self {
            multiplayer_token: _,
            login_key: _,
            device_id: _,
            gamertag: _,
            expires_at_unix_ms,
        } = self;
        f.debug_struct("BedrockSession")
            .field("expires_at_unix_ms", expires_at_unix_ms)
            .finish_non_exhaustive()
    }
}

impl Drop for BedrockSession {
    fn drop(&mut self) {
        self.multiplayer_token.zeroize();
        self.login_key.zeroize();
    }
}

impl fmt::Debug for EnrollRequest {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // Every field is named here, so a new one has to be placed: shown or
        // hidden. The CSR isn't secret, but its bytes say nothing in a log.
        let Self {
            token: _,
            name,
            csr_der: _,
        } = self;
        f.debug_struct("EnrollRequest")
            .field("name", name)
            .finish_non_exhaustive()
    }
}

impl Drop for EnrollRequest {
    fn drop(&mut self) {
        self.token.zeroize();
    }
}

/// How many bytes it has, and never one of them: inflated, they say where the
/// bot stands and what's around it, which no log line does (ADR-0063). They're
/// no secret, so nothing wipes them.
impl fmt::Debug for ViewPart {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self {
            bot_id,
            data,
            begins_picture,
            ends_message,
        } = self;
        f.debug_struct("ViewPart")
            .field("bot_id", bot_id)
            .field("bytes", &data.len())
            .field("begins_picture", begins_picture)
            .field("ends_message", ends_message)
            .finish()
    }
}

/// Whether there's an address, never which: only the Owner and Admins may read
/// it, like fleet-core's own `Transfer`. It's no secret, so nothing wipes it.
impl fmt::Debug for Transfer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self { address } = self;
        f.debug_struct("Transfer")
            .field("has_address", &address.is_some())
            .finish()
    }
}
