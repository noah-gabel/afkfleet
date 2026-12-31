//! [`OAuth`]: Microsoft's sign-in itself, for one client ID. The device-code
//! flow and the refresh are the same for a Java and a Bedrock account; only
//! whose client ID asks differs, and a refresh token belongs to the one it
//! was given to.

use core::time::Duration;

use fleet_core::system::Clock;

use super::client::HttpClient;
use super::{answers, bounded, exchange};
use crate::ports::msauth::{
    DeviceCode, DeviceFlow, Endpoint, Failure, MicrosoftTokens, PollOutcome, RefreshError,
    RefreshToken,
};

/// azalea-auth's default scope, and `MinecraftAuth`'s: Xbox Live's sign-in.
pub(super) const SCOPE: &str = "service::user.auth.xboxlive.com::MBI_SSL";
/// The device-code grant (RFC 8628).
const DEVICE_CODE_GRANT: &str = "urn:ietf:params:oauth:grant-type:device_code";

/// The three calls, as one client.
pub(super) struct OAuth<'a> {
    /// What sends them.
    pub(super) client: &'a HttpClient,
    /// Where a flow is started.
    pub(super) device_code_url: &'a str,
    /// Where it's polled, and where tokens are refreshed.
    pub(super) token_url: &'a str,
    /// Who asks.
    pub(super) client_id: &'static str,
    /// The bound of each call.
    pub(super) bound: Duration,
    /// The server's clock.
    pub(super) clock: &'a dyn Clock,
}

impl OAuth<'_> {
    /// Starts a device-code flow.
    pub(super) async fn start_device_flow(&self) -> Result<DeviceFlow, Failure> {
        bounded("start_device_flow", self.bound, async {
            let now = self.clock.now();
            let request = self.client.post(self.device_code_url).form(&[
                ("scope", SCOPE),
                ("client_id", self.client_id),
                ("response_type", "device_code"),
            ]);
            exchange(Endpoint::DeviceCode, request, |answer| {
                answers::device_flow(answer, now)
            })
            .await
        })
        .await
    }

    /// Polls `code` once.
    pub(super) async fn poll(&self, code: &DeviceCode) -> Result<PollOutcome, Failure> {
        bounded("poll", self.bound, async {
            let now = self.clock.now();
            let request = self
                .client
                .post(format!("{}?client_id={}", self.token_url, self.client_id))
                .form(&[
                    ("client_id", self.client_id),
                    ("device_code", code.expose_secret()),
                    ("grant_type", DEVICE_CODE_GRANT),
                ]);
            exchange(Endpoint::Poll, request, |answer| answers::poll(answer, now)).await
        })
        .await
    }

    /// Exchanges `token` for new tokens.
    pub(super) async fn refresh(
        &self,
        token: &RefreshToken,
    ) -> Result<MicrosoftTokens, RefreshError> {
        bounded("refresh", self.bound, async {
            let now = self.clock.now();
            let request = self.client.post(self.token_url).form(&[
                ("scope", SCOPE),
                ("client_id", self.client_id),
                ("grant_type", "refresh_token"),
                ("refresh_token", token.expose_secret()),
            ]);
            exchange(Endpoint::Refresh, request, |answer| {
                answers::refresh(answer, now, token)
            })
            .await
        })
        .await
    }
}
