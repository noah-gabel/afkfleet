//! The Minecraft ports: how the runtime drives a Minecraft session without
//! knowing azalea (Plan.md P2.10; ADR-0008, ADR-0010).
//!
//! - [`MinecraftConnector::connect`] starts a session with [`ConnectParams`]
//!   and returns a [`SessionHandle`] and the session's [`SessionEvents`].
//!   Failures to even start a session are a [`ConnectError`]; everything
//!   that happens on the network arrives as a [`SessionEvent`].
//! - The [`SessionHandle`] performs [`GameAction`](crate::mode::GameAction)s,
//!   sends chat, respawns, reads the session's [`Liveness`] and tears the
//!   session down. Its calls fail with a [`SessionError`]. For a scripted
//!   mode it also takes an [`Observation`] of the game and applies the
//!   mode's [`Guards`]; what it lets go of by itself is a [`LetGo`]. Its
//!   [`MenuCommand`]s act in a screen or a sign editor, each decided on the
//!   host thread at the moment of sending ([`MenuError`]), and an
//!   observation's [`MenuView`] shows the inventory and the screen. Two
//!   looks are for a page that's open: the bot's live facts
//!   ([`SessionHandle::facts`]) and the server's sidebar
//!   ([`SessionHandle::sidebar`]).
//! - [`SessionCredentials`] carry the Minecraft access token as a secret. A
//!   [`SessionCredentialProvider`] hands them out for each connection
//!   attempt. A Bedrock account's login is a [`BedrockLogin`], which no
//!   connector takes: what the server grants is one or the other, a
//!   [`GrantedSession`] (ADR-0067).
//!
//! fleet-mc implements the ports with azalea, on one host thread per session
//! (ADR-0008 §2), and fleet-testkit with a scriptable fake. Every future they
//! return is `Send`, so a bot's actor can run on any tokio worker:
//!
//! ```
//! use fleet_core::mc::{
//!     ConnectParams, MinecraftConnector, SessionEvent, SessionEvents, SessionHandle,
//! };
//! use fleet_core::mode::GameAction;
//!
//! /// Runs one session until it ends.
//! async fn run_once<C: MinecraftConnector>(connector: &C, params: ConnectParams) {
//!     let Ok((session, mut events)) = connector.connect(params).await else {
//!         return;
//!     };
//!     while let Some(event) = events.next().await {
//!         match event {
//!             SessionEvent::Joined => {
//!                 let _ = session.perform(GameAction::SwingArm).await;
//!             }
//!             SessionEvent::Died => {
//!                 let _ = session.respawn().await;
//!             }
//!             SessionEvent::Respawned
//!             | SessionEvent::WorldChanged
//!             | SessionEvent::LetGo(_)
//!             | SessionEvent::MenuOpened(_)
//!             | SessionEvent::MenuUpdated(_)
//!             | SessionEvent::MenuClosed(_)
//!             | SessionEvent::Clicked(_)
//!             | SessionEvent::SignOpened(_)
//!             | SessionEvent::Chat(_) => {}
//!             SessionEvent::Disconnected(_) | SessionEvent::ConnectionFailed(_) => break,
//!         }
//!     }
//!     let _stamps = session.liveness();
//!     session.disconnect().await;
//! }
//!
//! fn assert_send<F: Send>(_: &F) {}
//!
//! fn run_once_is_send<C: MinecraftConnector>(connector: &C, params: ConnectParams) {
//!     assert_send(&run_once(connector, params));
//! }
//! ```

mod bedrock;
mod connector;
mod credentials;
mod event;
mod liveness;
mod menu;
mod observe;
mod session;

pub use bedrock::{
    BedrockLogin, DeviceId, LoginKey, LoginKeyError, MultiplayerToken, MultiplayerTokenError,
    NilDeviceIdError,
};
pub use connector::{ConnectError, ConnectParams, MinecraftConnector};
pub use credentials::{
    CredentialError, GrantedSession, SessionCredentialProvider, SessionCredentials, SessionRequest,
};
pub use event::{SessionEvent, SessionEvents};
pub use liveness::Liveness;
pub use menu::{MenuCommand, MenuError, MenuView};
pub use observe::{Game, Guards, LetGo, Observation};
pub use session::{SessionError, SessionHandle};
