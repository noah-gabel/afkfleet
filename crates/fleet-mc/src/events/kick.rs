//! Tells the session's bridge of a kick azalea couldn't read (ADR-0062).
//!
//! The server says why it ends a session in one packet, then closes the
//! connection. azalea drops the packet when it can't read its text, and the
//! session would end as a closed connection, as if the network had failed. So
//! the bridge hears of the lost packet inside the frame that lost it
//! ([`crate::unread`]), before azalea's own report of the end can reach it,
//! and a connection that closes right after was a kick whose reason couldn't
//! be read.
//!
//! Only a packet known by its name counts: one azalea couldn't even tell may
//! have been anything.

use azalea::app::{App, Plugin, Update};
use azalea::ecs::system::Res;

use super::BridgeControl;
use crate::unread::Unread;

/// The packets a kick comes in, by the names azalea gives them: the
/// configuration's and the game's, which share one, and the login's.
const KICKS: [&str; 2] = ["disconnect", "login_disconnect"];

/// Hears of the kicks in what azalea couldn't read. One App runs one
/// session, so its system holds that session's bridge control, which doesn't
/// count as an event source.
pub(crate) struct UnreadKickPlugin(pub(crate) BridgeControl);

impl Plugin for UnreadKickPlugin {
    fn build(&self, app: &mut App) {
        let control = self.0.clone();
        // `Unread` is this frame's own from `PreUpdate` on.
        app.init_resource::<Unread>()
            .add_systems(Update, move |unread: Res<Unread>| {
                let kicked = (unread.counts())
                    .any(|(name, _)| name.is_some_and(|name| KICKS.contains(&name)));
                if kicked {
                    control.kick_lost();
                }
            });
    }
}

#[cfg(test)]
mod tests {
    use core::num::NonZeroUsize;
    use core::time::Duration;
    use std::sync::Arc;
    use std::time::Instant;

    use azalea::Event;
    use azalea::chunks::ReceiveChunkEvent;
    use azalea::connection::ConnectionPlugin;
    use azalea::disconnect::DisconnectPlugin;
    use azalea::ecs::entity::Entity;
    use azalea::entity::LocalEntity;
    use azalea::events::{EventsPlugin, LocalPlayerEvents};
    use azalea::join::ConnectionFailedEvent;
    use azalea::packet::PacketPlugin;
    use azalea::protocol::packets::config::ClientboundConfigPacket;
    use azalea::protocol::packets::game::ClientboundGamePacket;
    use azalea::protocol::packets::login::ClientboundLoginPacket;
    use azalea::protocol::packets::{ConnectionProtocol, ProtocolPacket as _, config, game};
    use azalea::protocol::simdnbt::owned::{NbtCompound, NbtList, NbtTag};
    use fleet_core::disconnect::{ConflictKind, DisconnectClass, DisconnectReason, PermanentKind};
    use fleet_core::mc::SessionEvent;
    use rstest::rstest;
    use tokio::sync::mpsc;

    use super::super::{EventSink, LivenessStamps, McEvents, bridge};
    use super::*;
    use crate::testing::{Wire, Written, mark, read_as_azalea, sent_with};
    use crate::unread::UnreadPlugin;

    /// Every wait has this bound, which only runs out when a test fails.
    const WITHIN: Duration = Duration::from_secs(5);

    /// A bot with azalea's own reader and events, on a connection to a
    /// server the test plays, and its session's bridge.
    struct Bot {
        app: App,
        wire: Wire,
        azalea: mpsc::UnboundedReceiver<Event>,
        sink: EventSink,
        events: McEvents,
    }

    impl Bot {
        fn in_phase(phase: ConnectionProtocol) -> Self {
            let (sink, events) = bridge(
                "018bcfe5-6800-7bab-abab-abababababab".parse().unwrap(),
                NonZeroUsize::MIN,
                Arc::default(),
                Arc::new(LivenessStamps::new(Instant::now())),
            );
            let mut app = App::new();
            // Of azalea's plugins that this App leaves out.
            app.add_message::<ConnectionFailedEvent>()
                .add_message::<ReceiveChunkEvent>();
            app.add_plugins((
                PacketPlugin,
                ConnectionPlugin,
                DisconnectPlugin,
                EventsPlugin,
                UnreadPlugin { placed: |_| false },
                UnreadKickPlugin(sink.control()),
            ));
            let (reports, azalea) = crate::connector::event_channel();
            let bot: Entity = app
                .world_mut()
                .spawn((LocalEntity, LocalPlayerEvents(reports)))
                .id();
            let wire = Wire::connect_in(app.world_mut(), bot, phase);
            Self {
                app,
                wire,
                azalea,
                sink,
                events,
            }
        }

        /// The server sends `packets` and closes the connection. The
        /// session's own loop then hands azalea's report to the bridge.
        fn ends_with(mut self, packets: &[Vec<u8>]) -> Vec<SessionEvent> {
            self.wire.send(packets);
            self.wire.hang_up();
            let deadline = Instant::now() + WITHIN;
            while Instant::now() < deadline {
                self.app.update();
                while let Ok(event) = self.azalea.try_recv() {
                    self.sink.forward(&event);
                }
                let queued = self.events.queued();
                if !queued.is_empty() {
                    return queued;
                }
            }
            Vec::new()
        }
    }

    fn ended(reason: DisconnectReason) -> Vec<SessionEvent> {
        vec![SessionEvent::Disconnected(reason)]
    }

    /// The game's kick with `text`.
    fn game_kick(text: Written) -> Vec<u8> {
        let kick = game::ClientboundDisconnect { reason: mark() };
        sent_with(&ClientboundGamePacket::Disconnect(kick), &text.nbt())
    }

    /// The configuration's kick with `text`.
    fn config_kick(text: Written) -> Vec<u8> {
        let kick = config::ClientboundDisconnect { reason: mark() };
        sent_with(&ClientboundConfigPacket::Disconnect(kick), &text.nbt())
    }

    /// The login's kick: the state's first packet, with its text as JSON.
    fn login_kick(json: &str) -> Vec<u8> {
        let length = u8::try_from(json.len()).unwrap();
        assert!(length < 0x80, "one byte holds the length");
        [&[0, length], json.as_bytes()].concat()
    }

    /// `disconnect` in the configuration and the game, and the login's own.
    #[rstest]
    #[case::game(ConnectionProtocol::Game, game_kick(Written::Sprite))]
    #[case::configuration(ConnectionProtocol::Configuration, config_kick(Written::Sprite))]
    #[case::login(
        ConnectionProtocol::Login,
        login_kick(r#"{"sprite":"minecraft:block/stone"}"#)
    )]
    fn a_connection_that_closes_after_a_kick_azalea_cant_read_was_a_kick(
        #[case] phase: ConnectionProtocol,
        #[case] kick: Vec<u8>,
    ) {
        let bot = Bot::in_phase(phase);

        assert_eq!(bot.ends_with(&[kick]), ended(DisconnectReason::KickUnread));
    }

    #[rstest]
    #[case::game(ConnectionProtocol::Game, game_kick(Written::Plain))]
    #[case::configuration(ConnectionProtocol::Configuration, config_kick(Written::Plain))]
    #[case::login(ConnectionProtocol::Login, login_kick(r#"{"text":"x"}"#))]
    #[case::a_dark_shadow(ConnectionProtocol::Game, game_kick(Written::DarkShadow))]
    #[case::a_dark_shadow_at_the_login(
        ConnectionProtocol::Login,
        login_kick(r#"{"text":"x","shadow_color":-16777216}"#)
    )]
    fn a_kick_azalea_can_read_keeps_its_reason(
        #[case] phase: ConnectionProtocol,
        #[case] kick: Vec<u8>,
    ) {
        let bot = Bot::in_phase(phase);

        assert_eq!(
            bot.ends_with(&[kick]),
            ended(DisconnectReason::kicked(None, "x"))
        );
    }

    /// The network NBT of `words` in front of the server's own kick `key`,
    /// as Velocity 4.4.1 sends it (ADR-0066).
    fn in_a_proxys_words(words: &str, key: &str) -> Vec<u8> {
        let part = NbtCompound::from_values(vec![("translate".into(), NbtTag::from(key))]);
        with_parts(words, vec![part])
    }

    /// The network NBT of the text `words` with `parts` behind it.
    fn with_parts(words: &str, parts: Vec<NbtCompound>) -> Vec<u8> {
        let root = NbtCompound::from_values(vec![
            ("text".into(), NbtTag::from(words)),
            ("color".into(), NbtTag::from("red")),
            ("extra".into(), NbtTag::List(NbtList::Compound(parts))),
        ]);
        let mut bytes = Vec::new();
        NbtTag::Compound(root).write(&mut bytes);
        bytes
    }

    /// A kick a proxy passed on, from its bytes through azalea's own reader
    /// and the bridge, in each state of the connection: the configuration is
    /// where Velocity sends the one for a login the server refused, the game
    /// where it sends the one for a bot that was on.
    #[rstest]
    #[case::game(
        ConnectionProtocol::Game,
        {
            let kick = game::ClientboundDisconnect { reason: mark() };
            sent_with(
                &ClientboundGamePacket::Disconnect(kick),
                &in_a_proxys_words(
                    "You were kicked from lobby: ",
                    "multiplayer.disconnect.duplicate_login",
                ),
            )
        },
        DisconnectClass::Conflict { kind: ConflictKind::DuplicateLogin }
    )]
    #[case::configuration(
        ConnectionProtocol::Configuration,
        {
            let kick = config::ClientboundDisconnect { reason: mark() };
            sent_with(
                &ClientboundConfigPacket::Disconnect(kick),
                &in_a_proxys_words(
                    "Unable to connect to lobby: ",
                    "multiplayer.disconnect.not_whitelisted",
                ),
            )
        },
        DisconnectClass::Permanent { kind: PermanentKind::NotWhitelisted }
    )]
    #[case::login(
        ConnectionProtocol::Login,
        login_kick(r#"{"text":"lobby: ","extra":[{"translate":"multiplayer.disconnect.banned"}]}"#),
        DisconnectClass::Permanent { kind: PermanentKind::Banned }
    )]
    fn a_kick_in_a_proxys_words_ends_the_session_as_the_servers_kick(
        #[case] phase: ConnectionProtocol,
        #[case] kick: Vec<u8>,
        #[case] class: DisconnectClass,
    ) {
        let bot = Bot::in_phase(phase);

        let ends = bot.ends_with(&[kick]);

        let [SessionEvent::Disconnected(reason)] = &ends[..] else {
            panic!("expected one end, got {ends:?}");
        };
        assert_eq!(reason.classify(), class, "{reason:?}");
    }

    /// A list of words and a translation is a list of compounds in NBT, the
    /// words in one without a name each: how Velocity's texts before 2026
    /// come over the wire.
    #[test]
    fn a_proxys_words_each_a_part_of_its_own_are_read_from_their_bytes() {
        let word = |word: &str| NbtCompound::from_values(vec![("".into(), NbtTag::from(word))]);
        let key = NbtTag::from("multiplayer.disconnect.banned");
        let parts = vec![
            word("You were kicked from "),
            word("lobby"),
            word(": "),
            NbtCompound::from_values(vec![("translate".into(), key)]),
        ];
        let kick = game::ClientboundDisconnect { reason: mark() };
        let kick = sent_with(
            &ClientboundGamePacket::Disconnect(kick),
            &with_parts("", parts),
        );

        let ends = Bot::in_phase(ConnectionProtocol::Game).ends_with(&[kick]);

        assert_eq!(
            ends,
            ended(DisconnectReason::kicked(
                Some("multiplayer.disconnect.banned"),
                "You were kicked from lobby: You are banned from this server"
            ))
        );
    }

    #[rstest]
    #[case::nothing(Vec::new())]
    #[case::a_packet_without_a_name(vec![vec![0xff, 0x7f]])]
    fn a_connection_that_closes_after_anything_else_only_closed(#[case] packets: Vec<Vec<u8>>) {
        let bot = Bot::in_phase(ConnectionProtocol::Game);

        assert_eq!(
            bot.ends_with(&packets),
            ended(DisconnectReason::ConnectionClosed)
        );
    }

    /// A renamed packet would never be heard as a kick.
    #[test]
    fn each_name_is_the_one_azalea_has_for_a_kick() {
        let names = [
            ClientboundConfigPacket::Disconnect(config::ClientboundDisconnect { reason: mark() })
                .name(),
            ClientboundGamePacket::Disconnect(game::ClientboundDisconnect { reason: mark() })
                .name(),
            read_as_azalea::<ClientboundLoginPacket>(&login_kick(r#"{"text":"x"}"#))
                .unwrap()
                .name(),
        ];

        assert_eq!(names, [KICKS[0], KICKS[0], KICKS[1]]);
    }
}
