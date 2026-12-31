//! Pure mapping from azalea's `Event` to what it means for the session
//! ([`Mapped`]), before the bridge applies the delivery rules.
//!
//! **A kick's key counts in two places** ([`kick_key`]; ADR-0066): at its
//! text's root, where a server puts it, and in a root of plain words with
//! exactly one translation among its direct parts, which is how a proxy
//! passes on the kick of the server behind it ("You were kicked from lobby:
//! …"). Nothing else in the text is looked at.
//!
//! **A kick whose reason azalea can't read never reaches this mapping.**
//! azalea 0.17.0 can't read some components as vanilla writes them (a
//! selector without its `separator`, an object without its kind,
//! `object`), and a packet it can't read is dropped whole, with an `error`
//! line of azalea's own ("Error reading packet"). Such a kick ends the
//! session only once the server closes the connection: azalea then reports
//! a disconnect without a reason, which is a closed connection here,
//! whatever the kick's key was. The bridge knows that a kick was lost right
//! before and reports the end as `DisconnectReason::KickUnread` instead
//! (ADR-0062; `bridge.rs`), so a duplicate login whose reason holds such a
//! component isn't retried as a passing fault. Vanilla's own
//! duplicate-login kick is its bare key, which azalea reads.

use std::io;

use azalea::client_chat::ChatPacket;
use azalea::protocol::connect::ConnectionError;
use azalea::protocol::packets::game::c_player_chat::DirectChatType;
use azalea::registry::Holder;
use azalea::registry::data::ChatKind as RegistryChatKind;
use azalea::{Event, FormattedText};
use fleet_core::chat::{ChatKind, IncomingChat, PlayerChatKind};
use fleet_core::disconnect::{ConnectFailure, DisconnectReason};
use fleet_core::mc::SessionEvent;
use tracing::debug;

use super::render::{render, render_plain};

/// What an azalea event means for the session.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Mapped {
    /// A game tick with the bot in a world: stamps that it's in one. azalea
    /// reports no other, so the ticks themselves are heard of elsewhere
    /// ([`EventSink::ticked`](super::EventSink::ticked)).
    Tick,
    /// A sign of life from the server, such as a `KeepAlive`: stamps packet
    /// liveness.
    Packet,
    /// The bot spawned in the world. The first one is `Joined`.
    Spawn,
    /// The bot died. azalea can report one death twice (ADR-0008 §4). It
    /// comes from azalea's `DeathEvent`, read inside the frame
    /// ([`super::BridgeControl::died`]), never from `Event::Death`
    /// (ADR-0020, S27).
    Death,
    /// A chat message, already sanitized.
    Chat(IncomingChat),
    /// An action-bar message: a status display, not chat, so it's dropped and
    /// counted (ADR-0011).
    ActionBar,
    /// The session ended.
    Terminal(Terminal),
    /// Nothing the session reports.
    Ignored,
}

/// A terminal session event. The bridge delivers at most one per session:
/// the first one wins, whether azalea reported it or another source injected
/// it (the account's auth result, the connect timeout, `AppExit`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Terminal {
    /// The session ended after it connected.
    Disconnected(DisconnectReason),
    /// Connecting failed.
    ConnectionFailed(ConnectFailure),
}

impl From<Terminal> for SessionEvent {
    fn from(terminal: Terminal) -> Self {
        match terminal {
            Terminal::Disconnected(reason) => Self::Disconnected(reason),
            Terminal::ConnectionFailed(failure) => Self::ConnectionFailed(failure),
        }
    }
}

/// Maps one azalea event.
///
/// `Event` is `#[non_exhaustive]`, so a variant that a later azalea adds is
/// ignored and logged at `debug`; every azalea bump re-checks the variants
/// against this mapping (ADR-0003).
pub(crate) fn map_event(event: &Event) -> Mapped {
    match event {
        Event::Tick => Mapped::Tick,
        Event::KeepAlive(_) => Mapped::Packet,
        Event::Spawn => Mapped::Spawn,
        Event::Chat(packet) => map_chat(packet),
        Event::Disconnect(reason) => {
            Mapped::Terminal(Terminal::Disconnected(disconnect_reason(reason.as_ref())))
        }
        Event::ConnectionFailed(error) => {
            Mapped::Terminal(Terminal::ConnectionFailed(connect_failure(error)))
        }
        // A death is read inside the frame instead, so its report comes
        // before the next load (ADR-0020, S27).
        Event::Death(_)
        | Event::Init
        | Event::Login
        | Event::AddPlayer(_)
        | Event::RemovePlayer(_)
        | Event::UpdatePlayer(_)
        | Event::ReceiveChunk(_) => Mapped::Ignored,
        other => {
            debug!(event = ?other, "ignored an azalea event this mapping doesn't know");
            Mapped::Ignored
        }
    }
}

/// Maps a chat packet (ADR-0008 §7, ADR-0011).
///
/// The sender comes only from player packets: for system messages, azalea
/// guesses one from the text, which anyone can fake with `tellraw`. The text
/// is what the vanilla client shows, without the chat-type decoration; a
/// system message keeps its whole text. Both are rendered within the
/// renderer's budget. Text it cut off is marked truncated; a cut-off sender
/// name is only capped, like any long name.
fn map_chat(packet: &ChatPacket) -> Mapped {
    let (kind, sender, text) = match packet {
        ChatPacket::System(system) if system.overlay => return Mapped::ActionBar,
        ChatPacket::System(system) => (ChatKind::System, None, render(&system.content)),
        ChatPacket::Player(player) => (
            player_kind(&player.chat_type.chat_type).into(),
            Some((render(&player.chat_type.name), Some(player.sender))),
            // The unsigned content if the server sent one, else the signed text.
            player
                .unsigned_content
                .as_ref()
                .map_or_else(|| render_plain(&player.body.content), render),
        ),
        ChatPacket::Disguised(disguised) => (
            player_kind(&disguised.chat_type.chat_type).into(),
            Some((render(&disguised.chat_type.name), None)),
            render(&disguised.message),
        ),
    };
    let sender = sender
        .as_ref()
        .map(|(name, uuid)| (name.text.as_str(), *uuid));
    // `from_parts` only refuses a system message with a sender, or a player
    // message without one, and the arms above build neither.
    IncomingChat::from_parts(kind, sender, &text.text, text.stopped)
        .map_or(Mapped::Ignored, Mapped::Chat)
}

/// The kind of a player message, from its chat type.
///
/// azalea reads the server's number for it through the world's own
/// registry, so the kind is the one the server means whatever order its
/// data packs give the chat types (ADR-0011). A chat type that isn't
/// vanilla's, and an inline one, count as chat.
fn player_kind(chat_type: &Holder<RegistryChatKind, DirectChatType>) -> PlayerChatKind {
    let Holder::Reference(kind) = chat_type else {
        return PlayerChatKind::Chat;
    };
    match kind {
        RegistryChatKind::EmoteCommand => PlayerChatKind::Emote,
        RegistryChatKind::MsgCommandIncoming => PlayerChatKind::Whisper,
        RegistryChatKind::SayCommand => PlayerChatKind::Announcement,
        // Chat, the echo of a whisper the bot sent, team chat, and a chat
        // type a data pack added.
        RegistryChatKind::Chat
        | RegistryChatKind::MsgCommandOutgoing
        | RegistryChatKind::TeamMsgCommandIncoming
        | RegistryChatKind::TeamMsgCommandOutgoing
        | RegistryChatKind::Other(_) => PlayerChatKind::Chat,
    }
}

/// A kick reason, or a closed connection when there's none (ADR-0008 §6):
/// azalea reports none when the connection closed, a kick it couldn't read
/// included (the module's docs; the bridge tells that one apart, ADR-0062).
/// The core classifies by the [`kick_key`],
/// never by the text. The text is only for display, so the renderer's budget
/// cutting it off doesn't change the class.
fn disconnect_reason(reason: Option<&FormattedText>) -> DisconnectReason {
    reason.map_or(DisconnectReason::ConnectionClosed, |reason| {
        DisconnectReason::kicked(kick_key(reason), &render(reason).text)
    })
}

/// The translation key a kick is read by (ADR-0066): the one at the root of
/// its text, or, when the root is plain words, the one among the root's direct
/// parts, if exactly one of them is a translation.
///
/// The second is a proxy's sentence around the kick of the server behind it.
/// Whoever can put a translation there can put one at the root too: the
/// server, the proxy and their plugins. A player's name and an operator's
/// words arrive as words (ADR-0066 names the one detour). So it's never a
/// search: not a part's own parts, not a translation's arguments, not what a
/// text shows under the cursor. That holds for the text as it arrives: a
/// proxy may have joined a server's words to its own sentence before, and
/// one whose owner styled a part of that sentence hides the key a level
/// deeper, where it isn't read (ADR-0066, "What stays unread").
fn kick_key(reason: &FormattedText) -> Option<&str> {
    match reason {
        FormattedText::Translatable(own) => Some(own.key.as_str()),
        FormattedText::Text(words) => {
            let mut keys = (words.base.siblings.iter()).filter_map(|part| match part {
                FormattedText::Translatable(servers) => Some(servers.key.as_str()),
                _ => None,
            });
            // With two of them, nothing says which one the server meant.
            keys.next().filter(|_| keys.next().is_none())
        }
        FormattedText::Keybind(_)
        | FormattedText::Score(_)
        | FormattedText::Selector(_)
        | FormattedText::Nbt(_)
        | FormattedText::Object(_) => None,
    }
}

/// Why connecting failed, from the IO error's kind (ADR-0008 §5).
fn connect_failure(error: &ConnectionError) -> ConnectFailure {
    let ConnectionError::Io(error) = error;
    match error.kind() {
        io::ErrorKind::ConnectionRefused => ConnectFailure::Refused,
        io::ErrorKind::TimedOut => ConnectFailure::TimedOut,
        _ => ConnectFailure::Other,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    use azalea::buf::{AzBuf as _, AzBufVar as _, BufReadError, Ctx};
    use azalea::core::entity_id::MinecraftEntityId;
    use azalea::core::position::ChunkPos;
    use azalea::protocol::packets::ProtocolPacket as _;
    use azalea::protocol::packets::game::c_player_chat::{
        ChatTypeBound, ChatTypeDecoration, FilterMask, PackedLastSeenMessages,
        PackedSignedMessageBody,
    };
    use azalea::protocol::packets::game::{
        ClientboundDisconnect, ClientboundDisguisedChat, ClientboundGamePacket,
        ClientboundPlayerChat, ClientboundPlayerCombatKill, ClientboundSystemChat,
    };
    use azalea::protocol::packets::login::ClientboundLoginPacket;
    use azalea::protocol::read::{ReadPacketError, deserialize_packet};
    use azalea::protocol::simdnbt::owned::{NbtCompound, NbtList, NbtTag};
    use azalea::registry::holder::Registries;
    use fleet_core::chat::{ChatKind as FleetChatKind, ChatSender};
    use fleet_core::disconnect::{
        ConflictKind, ConflictTexts, DisconnectClass, Kick, PermanentKind, TranslationKey,
    };
    use rstest::rstest;
    use serde_json::{Value, json};

    const PLAYER_UUID: &str = "0123e567-89ab-4def-8123-456789abcdef";

    /// A registry chat type.
    fn kind(kind: RegistryChatKind) -> Holder<RegistryChatKind, DirectChatType> {
        Holder::Reference(kind)
    }

    /// A chat type that isn't vanilla's, as a data pack adds one.
    fn not_vanilla(path: &str) -> RegistryChatKind {
        RegistryChatKind::Other(Box::new(azalea::Identifier::new(format!("example:{path}"))))
    }

    fn bound(
        chat_type: Holder<RegistryChatKind, DirectChatType>,
        name: FormattedText,
    ) -> ChatTypeBound {
        ChatTypeBound {
            chat_type,
            name,
            target_name: None,
        }
    }

    fn system(text: &str, overlay: bool) -> ChatPacket {
        ChatPacket::System(Arc::new(ClientboundSystemChat {
            content: FormattedText::from(text),
            overlay,
        }))
    }

    fn player(
        kind_id: RegistryChatKind,
        name: &str,
        signed: &str,
        unsigned: Option<&str>,
    ) -> ChatPacket {
        player_named(kind_id, FormattedText::from(name), signed, unsigned)
    }

    fn player_named(
        kind_id: RegistryChatKind,
        name: FormattedText,
        signed: &str,
        unsigned: Option<&str>,
    ) -> ChatPacket {
        ChatPacket::Player(Arc::new(ClientboundPlayerChat {
            global_index: 0,
            sender: PLAYER_UUID.parse().unwrap(),
            index: 0,
            signature: None,
            body: PackedSignedMessageBody {
                content: signed.to_owned(),
                timestamp: 0,
                salt: 0,
                last_seen: PackedLastSeenMessages { entries: vec![] },
            },
            unsigned_content: unsigned.map(FormattedText::from),
            filter_mask: FilterMask::PassThrough,
            chat_type: bound(kind(kind_id), name),
        }))
    }

    fn disguised(
        chat_type: Holder<RegistryChatKind, DirectChatType>,
        name: &str,
        text: &str,
    ) -> ChatPacket {
        ChatPacket::Disguised(Arc::new(ClientboundDisguisedChat {
            message: FormattedText::from(text),
            chat_type: bound(chat_type, FormattedText::from(name)),
        }))
    }

    /// The chat message `packet` maps to.
    fn chat(packet: &ChatPacket) -> IncomingChat {
        match map_event(&Event::Chat(packet.clone())) {
            Mapped::Chat(chat) => chat,
            other => panic!("expected chat, got {other:?}"),
        }
    }

    /// A kick reason as the server sends it: JSON text.
    fn reason(json: &str) -> FormattedText {
        serde_json::from_str(json).unwrap()
    }

    fn disconnected(event: &Event) -> DisconnectReason {
        match map_event(event) {
            Mapped::Terminal(Terminal::Disconnected(reason)) => reason,
            other => panic!("expected a disconnect, got {other:?}"),
        }
    }

    // --- Chat ---

    #[test]
    fn system_chat_has_no_sender_even_when_its_text_names_one() {
        let chat = chat(&system("<AfkBot7> I am not really AfkBot7", false));

        assert_eq!(chat.kind(), FleetChatKind::System);
        assert_eq!(chat.sender(), None);
        assert_eq!(chat.text(), "<AfkBot7> I am not really AfkBot7");
    }

    #[test]
    fn system_chat_keeps_its_whole_text() {
        let chat = chat(&system("[CLAN] AfkBot2 : hello there", false));

        assert_eq!(chat.text(), "[CLAN] AfkBot2 : hello there");
    }

    #[test]
    fn action_bar_messages_are_not_chat() {
        let mapped = map_event(&Event::Chat(system("Mana: 20/20", true)));

        assert_eq!(mapped, Mapped::ActionBar);
    }

    #[test]
    fn player_chat_takes_the_sender_from_the_packet() {
        let chat = chat(&player(RegistryChatKind::Chat, "AfkBot2", "hello", None));

        assert_eq!(chat.kind(), FleetChatKind::Chat);
        let sender = chat.sender().unwrap();
        assert_eq!(sender.name(), "AfkBot2");
        assert_eq!(sender.uuid(), Some(PLAYER_UUID.parse().unwrap()));
    }

    #[test]
    fn player_chat_shows_the_unsigned_content_when_there_is_one() {
        let chat = chat(&player(
            RegistryChatKind::Chat,
            "AfkBot2",
            "signed text",
            Some("server's version"),
        ));

        assert_eq!(chat.text(), "server's version");
    }

    #[test]
    fn player_chat_falls_back_to_the_signed_content() {
        let chat = chat(&player(
            RegistryChatKind::Chat,
            "AfkBot2",
            "signed text",
            None,
        ));

        assert_eq!(chat.text(), "signed text");
    }

    #[test]
    fn player_chat_text_has_no_chat_type_decoration() {
        let chat = chat(&player(RegistryChatKind::Chat, "AfkBot2", "hello", None));

        assert_eq!(chat.text(), "hello");
    }

    #[test]
    fn disguised_chat_has_a_sender_without_a_uuid() {
        let chat = chat(&disguised(
            kind(RegistryChatKind::SayCommand),
            "Server",
            "Hello from the console",
        ));

        assert_eq!(chat.kind(), FleetChatKind::Announcement);
        let sender = chat.sender().unwrap();
        assert_eq!(sender.name(), "Server");
        assert_eq!(sender.uuid(), None);
        assert_eq!(chat.text(), "Hello from the console");
    }

    #[rstest]
    #[case::chat(RegistryChatKind::Chat, FleetChatKind::Chat)]
    #[case::emote(RegistryChatKind::EmoteCommand, FleetChatKind::Emote)]
    #[case::whisper_incoming(RegistryChatKind::MsgCommandIncoming, FleetChatKind::Whisper)]
    #[case::whisper_echo(RegistryChatKind::MsgCommandOutgoing, FleetChatKind::Chat)]
    #[case::say(RegistryChatKind::SayCommand, FleetChatKind::Announcement)]
    #[case::team_incoming(RegistryChatKind::TeamMsgCommandIncoming, FleetChatKind::Chat)]
    #[case::team_echo(RegistryChatKind::TeamMsgCommandOutgoing, FleetChatKind::Chat)]
    #[case::unknown(not_vanilla("unknown"), FleetChatKind::Chat)]
    #[case::far_out(not_vanilla("far_out"), FleetChatKind::Chat)]
    fn chat_kinds_map_by_the_chat_types_key(
        #[case] chat_kind: RegistryChatKind,
        #[case] expected: FleetChatKind,
    ) {
        assert_eq!(
            chat(&disguised(kind(chat_kind), "AfkBot2", "hi")).kind(),
            expected
        );
    }

    /// A server's chat types in another order than vanilla's, as a data
    /// pack can give them: `say_command` first.
    fn reordered_chat_types() -> Registries {
        let mut registries = Registries::default();
        registries.contents.append(
            azalea::Identifier::new("minecraft:chat_type"),
            ["say_command", "chat", "emote_command"]
                .into_iter()
                .map(|path| {
                    (
                        azalea::Identifier::new(format!("minecraft:{path}")),
                        Some(NbtCompound::new()),
                    )
                })
                .collect(),
        );
        registries
    }

    /// A disguised chat's bytes whose chat type is the server's number
    /// `holder` (0 is an inline type, N is the registry's entry N - 1),
    /// read as azalea reads it, with the world's registries.
    fn read_disguised(
        registries: &Registries,
        holder: u8,
    ) -> Result<ClientboundDisguisedChat, BufReadError> {
        let mut bytes = Vec::new();
        NbtTag::from("hi").write(&mut bytes);
        bytes.push(holder);
        NbtTag::from("AfkBot2").write(&mut bytes);
        // No target name.
        bytes.push(0);
        ClientboundDisguisedChat::azalea_read(Ctx::new(registries), &mut io::Cursor::new(&bytes))
    }

    /// The server's first chat type is `say_command`, where vanilla's is
    /// `chat`: azalea reads the number through the server's own registry,
    /// so the kind is the one the server means.
    #[test]
    fn a_chat_kind_is_read_through_the_servers_own_registry() {
        let registries = reordered_chat_types();

        let packet = read_disguised(&registries, 1).unwrap();

        assert_eq!(
            packet.chat_type.chat_type,
            kind(RegistryChatKind::SayCommand)
        );
        assert_eq!(
            chat(&ChatPacket::Disguised(Arc::new(packet))).kind(),
            FleetChatKind::Announcement
        );
    }

    /// A number the server's registry doesn't have: azalea can't read the
    /// packet, so it's dropped whole and never reaches the session.
    #[test]
    fn a_chat_kind_the_servers_registry_lacks_makes_the_packet_unreadable() {
        let registries = reordered_chat_types();

        let read = read_disguised(&registries, 4);

        let error = read.unwrap_err().to_string();
        assert!(error.contains("isn't in our registry"), "{error}");
    }

    #[test]
    fn inline_chat_types_count_as_chat() {
        let decoration = ChatTypeDecoration {
            translation_key: "chat.type.emote".to_owned(),
            parameters: vec![],
            style: NbtCompound::default(),
        };
        let inline = Holder::Direct(DirectChatType {
            chat: decoration.clone(),
            narration: decoration,
        });

        assert_eq!(
            chat(&disguised(inline, "AfkBot2", "hi")).kind(),
            FleetChatKind::Chat
        );
    }

    #[test]
    fn chat_text_and_sender_are_sanitized() {
        let chat = chat(&player(
            RegistryChatKind::Chat,
            "Afk\u{7}Bot2",
            "a§cb\u{202E}c",
            None,
        ));

        assert_eq!(chat.text(), "abc");
        assert_eq!(chat.sender().unwrap().name(), "AfkBot2");
    }

    // --- Disconnects and failed connects ---

    #[rstest]
    #[case::banned(
        r#"{"translate":"multiplayer.disconnect.banned"}"#,
        DisconnectClass::Permanent { kind: PermanentKind::Banned }
    )]
    #[case::duplicate_login(
        r#"{"translate":"multiplayer.disconnect.duplicate_login"}"#,
        DisconnectClass::Conflict { kind: ConflictKind::DuplicateLogin }
    )]
    #[case::kicked(
        r#"{"translate":"multiplayer.disconnect.kicked"}"#,
        DisconnectClass::Transient
    )]
    fn translatable_kick_reasons_keep_their_key(
        #[case] json: &str,
        #[case] class: DisconnectClass,
    ) {
        let reason = disconnected(&Event::Disconnect(Some(reason(json))));

        assert_eq!(reason.classify(), class);
        let DisconnectReason::Kicked(kick) = reason else {
            panic!("expected a kick");
        };
        assert!(json.contains(kick.key().unwrap().as_str()));
    }

    #[rstest]
    #[case::text_component(r#"{"text":"You were kicked by a plugin"}"#)]
    #[case::plain_string(r#""You were kicked by a plugin""#)]
    fn plain_text_kick_reasons_have_no_key(#[case] json: &str) {
        let reason = disconnected(&Event::Disconnect(Some(reason(json))));

        let DisconnectReason::Kicked(kick) = reason else {
            panic!("expected a kick");
        };
        assert_eq!(kick.key(), None);
        assert_eq!(kick.message(), "You were kicked by a plugin");
    }

    /// A kick reason whose top level is a kind without text of its own has
    /// no key, as a plain text has none, so it's transient: the core
    /// classifies by the key, never by the text, which here comes from the
    /// siblings.
    #[rstest]
    #[case::a_keybind(r#"{"keybind":"key.jump","extra":["You are banned"]}"#)]
    #[case::a_score(r#"{"score":{"name":"@p","objective":"points"},"extra":["You are banned"]}"#)]
    #[case::a_selector(r#"{"selector":"@a","separator":", ","extra":["You are banned"]}"#)]
    #[case::an_nbt_path(r#"{"nbt":"Inventory","entity":"@s","extra":["You are banned"]}"#)]
    #[case::an_object(r#"{"object":"atlas","sprite":"block/stone","extra":["You are banned"]}"#)]
    fn a_kick_reason_of_a_kind_without_text_has_no_key_and_is_transient(#[case] json: &str) {
        let reason = disconnected(&Event::Disconnect(Some(reason(json))));

        assert_eq!(reason.classify(), DisconnectClass::Transient);
        let DisconnectReason::Kicked(kick) = reason else {
            panic!("expected a kick");
        };
        assert_eq!(kick.key(), None);
        assert_eq!(kick.message(), "You are banned");
    }

    // --- A kick in a proxy's words (ADR-0066) ---

    const BANNED: DisconnectClass = DisconnectClass::Permanent {
        kind: PermanentKind::Banned,
    };
    const NOT_WHITELISTED: DisconnectClass = DisconnectClass::Permanent {
        kind: PermanentKind::NotWhitelisted,
    };
    const DUPLICATE_LOGIN: DisconnectClass = DisconnectClass::Conflict {
        kind: ConflictKind::DuplicateLogin,
    };

    /// The kick a session makes of the reason `json`.
    fn kick(json: &str) -> (Kick, DisconnectClass) {
        let reason = disconnected(&Event::Disconnect(Some(reason(json))));
        let class = reason.classify();
        let DisconnectReason::Kicked(kick) = reason else {
            panic!("expected a kick");
        };
        (kick, class)
    }

    /// The shapes in which the common proxies pass on the kick of the server
    /// behind them. The first three and the operator's selector are what
    /// Velocity 4.4.1 sent in spike S7's rig, word for word; the others up to
    /// `BungeeCord`'s are read in the proxies' sources (ADR-0066 names the
    /// lines). The two "an owner's words" cases are no proxy's own: they
    /// hold the rule for words an owner might write.
    #[rstest]
    #[case::velocity_an_ip_ban_at_the_login(
        r#"{"text":"Unable to connect to lobby: ","color":"red","extra":[{"translate":"multiplayer.disconnect.banned_ip.reason","with":["no bots"]}]}"#,
        "multiplayer.disconnect.banned_ip.reason",
        "Unable to connect to lobby: Your IP address is banned from this server.\nReason: no bots",
        BANNED
    )]
    #[case::velocity_not_on_the_whitelist(
        r#"{"text":"Unable to connect to lobby: ","color":"red","extra":[{"translate":"multiplayer.disconnect.not_whitelisted"}]}"#,
        "multiplayer.disconnect.not_whitelisted",
        "Unable to connect to lobby: You are not white-listed on this server!",
        NOT_WHITELISTED
    )]
    #[case::velocity_the_server_stops(
        r#"{"text":"You were kicked from lobby: ","color":"red","extra":[{"translate":"multiplayer.disconnect.server_shutdown"}]}"#,
        "multiplayer.disconnect.server_shutdown",
        "You were kicked from lobby: Server closed",
        DisconnectClass::Transient
    )]
    #[case::velocity_banned_while_on(
        r#"{"text":"You were kicked from lobby: ","color":"red","extra":[{"translate":"multiplayer.disconnect.banned"}]}"#,
        "multiplayer.disconnect.banned",
        "You were kicked from lobby: You are banned from this server",
        BANNED
    )]
    #[case::velocity_a_second_login_the_server_sees(
        r#"{"text":"You were kicked from lobby: ","color":"red","extra":[{"translate":"multiplayer.disconnect.duplicate_login"}]}"#,
        "multiplayer.disconnect.duplicate_login",
        "You were kicked from lobby: You logged in from another location",
        DUPLICATE_LOGIN
    )]
    #[case::velocity_before_2026_each_word_a_part_of_its_own(
        r#"{"text":"","color":"red","extra":["You were kicked from ","lobby",": ",{"translate":"multiplayer.disconnect.duplicate_login"}]}"#,
        "multiplayer.disconnect.duplicate_login",
        "You were kicked from lobby: You logged in from another location",
        DUPLICATE_LOGIN
    )]
    #[case::gate_at_the_login(
        r#"{"text":"Can't connect to server \"lobby\": ","color":"red","extra":[{"translate":"multiplayer.disconnect.banned.reason","with":["no bots"]}]}"#,
        "multiplayer.disconnect.banned.reason",
        "Can't connect to server \"lobby\": You are banned from this server.\nReason: no bots",
        BANNED
    )]
    #[case::bungeecord_while_on_the_bare_key(
        r#"{"translate":"multiplayer.disconnect.duplicate_login"}"#,
        "multiplayer.disconnect.duplicate_login",
        "You logged in from another location",
        DUPLICATE_LOGIN
    )]
    #[case::velocity_an_operators_selector_joined_to_the_sentence(
        r#"{"text":"You were kicked from lobby: Put off by ","color":"red","extra":[{"translate":"multiplayer.disconnect.banned"}]}"#,
        "multiplayer.disconnect.banned",
        "You were kicked from lobby: Put off by You are banned from this server",
        BANNED
    )]
    #[case::an_owners_words_in_colour_codes(
        r#"{"text":"\u00a7cKicked\u00a7r from lobby: ","extra":[{"translate":"multiplayer.disconnect.banned"}]}"#,
        "multiplayer.disconnect.banned",
        "Kicked from lobby: You are banned from this server",
        BANNED
    )]
    #[case::an_owners_words_behind_it(
        r#"{"text":"","extra":[{"translate":"multiplayer.disconnect.banned"},{"text":" (lobby)","color":"gray"}]}"#,
        "multiplayer.disconnect.banned",
        "You are banned from this server (lobby)",
        BANNED
    )]
    fn a_kick_in_a_proxys_words_is_read_for_what_the_server_said(
        #[case] json: &str,
        #[case] key: &str,
        #[case] message: &str,
        #[case] class: DisconnectClass,
    ) {
        let (kick, read_as) = kick(json);

        assert_eq!(read_as, class);
        assert_eq!(kick.key().map(TranslationKey::as_str), Some(key));
        assert_eq!(kick.message(), message, "the whole text stays the message");
    }

    /// A key anywhere but in the two places it counts in is no key of the
    /// kick's: the kick stays a passing fault.
    #[rstest]
    #[case::two_parts_with_a_key(
        r#"{"text":"Kicked: ","extra":[{"translate":"multiplayer.disconnect.banned"},{"translate":"multiplayer.disconnect.duplicate_login"}]}"#
    )]
    #[case::the_same_key_twice(
        r#"{"text":"Kicked: ","extra":[{"translate":"multiplayer.disconnect.banned"},{"translate":"multiplayer.disconnect.banned"}]}"#
    )]
    #[case::a_part_of_a_part(
        r#"{"text":"Kicked: ","extra":[{"text":"","extra":[{"translate":"multiplayer.disconnect.banned"}]}]}"#
    )]
    #[case::a_part_of_a_part_beside_a_passing_key(
        r#"{"text":"Kicked: ","extra":[{"translate":"multiplayer.disconnect.kicked"},{"text":"","extra":[{"translate":"multiplayer.disconnect.banned"}]}]}"#
    )]
    #[case::an_argument_of_the_one_part(
        r#"{"text":"Kicked: ","extra":[{"translate":"%s","with":[{"translate":"multiplayer.disconnect.banned"}]}]}"#
    )]
    #[case::an_argument_at_the_root(
        r#"{"translate":"disconnect.genericReason","with":[{"translate":"multiplayer.disconnect.banned"}]}"#
    )]
    #[case::a_part_behind_a_key_at_the_root(
        r#"{"translate":"multiplayer.disconnect.kicked","extra":[{"translate":"multiplayer.disconnect.banned"}]}"#
    )]
    #[case::a_part_behind_a_keybind(
        r#"{"keybind":"key.jump","extra":[{"translate":"multiplayer.disconnect.banned"}]}"#
    )]
    #[case::a_text_to_hover_over(
        r#"{"text":"Kicked","hover_event":{"action":"show_text","value":{"translate":"multiplayer.disconnect.banned"}}}"#
    )]
    #[case::a_key_no_server_has(
        r#"{"text":"Kicked: ","extra":[{"translate":"Multiplayer.Disconnect.Banned"}]}"#
    )]
    #[case::a_key_as_a_plain_word(
        r#"{"text":"Kicked: ","extra":["multiplayer.disconnect.banned"]}"#
    )]
    #[case::the_words_of_a_ban(
        r#"{"text":"You were kicked from lobby: You are banned from this server"}"#
    )]
    #[case::velocity_an_owners_sentence_with_one_part_in_another_colour(
        r#"{"text":"Kicked from lobby\n","color":"red","extra":[{"text":"Reason: ","color":"gray","extra":[{"translate":"multiplayer.disconnect.banned"}]}]}"#
    )]
    #[case::bungeecord_at_the_login_words_alone(
        r#"{"text":"Kicked whilst connecting to lobby: You are banned from this server","color":"red"}"#
    )]
    fn a_key_in_any_other_place_leaves_a_kick_passing(#[case] json: &str) {
        let (_, class) = kick(json);

        assert_eq!(class, DisconnectClass::Transient);
    }

    /// Keys of every class a kick can have, a passing one among them.
    const KEYS: [&str; 6] = [
        "multiplayer.disconnect.banned",
        "multiplayer.disconnect.not_whitelisted",
        "multiplayer.disconnect.incompatible",
        "multiplayer.disconnect.duplicate_login",
        "multiplayer.disconnect.unverified_username",
        "multiplayer.disconnect.kicked",
    ];

    /// Every way a direct part can hold `key` without its being the part's
    /// own: as words, which is all a player's name, a player's chat and an
    /// operator's `/kick` words can bring, in what is shown or run at a
    /// click, and in a part of the part's own.
    fn beside_the_key(key: &str) -> Vec<Value> {
        vec![
            json!(key),
            json!({ "text": key, "color": "red" }),
            json!("You are banned from this server"),
            json!({ "text": "AfkBot1", "insertion": key }),
            json!({ "text": "AfkBot1", "hover_event": {
                "action": "show_text", "value": { "translate": key } } }),
            json!({ "text": "", "extra": [{ "translate": key }] }),
            json!({ "keybind": key, "extra": [{ "translate": key }] }),
            json!({ "selector": "@a", "separator": { "translate": key } }),
        ]
    }

    /// A root of each kind that is neither words nor a translation, with
    /// `part` as its one direct part.
    fn other_roots(part: &Value) -> [Value; 5] {
        [
            json!({ "keybind": "key.jump", "extra": [part] }),
            json!({ "score": { "name": "@p", "objective": "points" }, "extra": [part] }),
            json!({ "selector": "@a", "separator": ", ", "extra": [part] }),
            json!({ "nbt": "Inventory", "entity": "@s", "extra": [part] }),
            json!({ "object": "atlas", "sprite": "block/stone", "extra": [part] }),
        ]
    }

    fn class_of(reason: &Value) -> DisconnectClass {
        kick(&reason.to_string()).1
    }

    /// Whatever else a kick's text holds, its class is the one of the key at
    /// its root, or else of the one key among a plain root's direct parts, or
    /// else a passing fault: every pair of parts of [`beside_the_key`] for
    /// every key, around every key, in each order (ADR-0066).
    #[test]
    fn nothing_but_the_two_places_changes_a_kicks_class() {
        for hidden in KEYS {
            let parts = beside_the_key(hidden);
            for (one, other) in
                (parts.iter()).flat_map(|one| parts.iter().map(move |other| (one, other)))
            {
                for words in ["", "You were kicked from lobby: ", hidden] {
                    let plain = json!({ "text": words, "extra": [one, other] });
                    assert_eq!(class_of(&plain), DisconnectClass::Transient, "{plain}");
                }
                for key in KEYS {
                    let class = DisconnectReason::kicked(Some(key), "").classify();
                    let own = json!({ "translate": key, "extra": [one],
                        "with": [other, { "translate": hidden }] });
                    assert_eq!(class_of(&own), class, "{own}");
                    for parts in [[&own, one, other], [one, &own, other], [one, other, &own]] {
                        let wrapped = json!({ "text": "Kicked: ", "extra": parts });
                        assert_eq!(class_of(&wrapped), class, "{wrapped}");
                    }
                    for other in other_roots(&own) {
                        assert_eq!(class_of(&other), DisconnectClass::Transient, "{other}");
                    }
                    let two =
                        json!({ "text": "Kicked: ", "extra": [own, one, { "translate": hidden }] });
                    assert_eq!(class_of(&two), DisconnectClass::Transient, "{two}");
                }
            }
        }
    }

    /// What a proxy says for itself carries no key, so it stays a passing
    /// fault: "already connected" too, since the proxy turned the newcomer
    /// away and nobody was put off (ADR-0066). An owner whose network means a
    /// second login by it lists the text (ADR-0013).
    #[rstest]
    #[case::velocity_and_bungeecord_a_second_login("You are already connected to this proxy!")]
    #[case::gate_a_second_login("You are already connected to this server!")]
    #[case::a_plugin_for_several_proxies_puts_the_older_session_off(
        "You logged in from another location!"
    )]
    #[case::velocity_two_logins_too_soon("You are logging in too fast, try again later.")]
    #[case::velocity_stops("Proxy shutting down.")]
    #[case::velocity_the_server_dies("Your connection to lobby encountered a problem.")]
    #[case::velocity_the_server_is_away("Unable to connect you to lobby. Please try again later.")]
    #[case::velocity_no_server_left(
        "There are no available servers to connect you to. Try again later or contact an admin."
    )]
    #[case::bungeecord_the_server_dies("Proxy lost connection to server.")]
    #[case::bungeecord_full("Server is full!")]
    fn a_proxys_own_refusal_stays_a_passing_fault(#[case] words: &str) {
        let json = json!({ "text": words, "color": "red" }).to_string();

        let (kick, class) = kick(&json);

        assert_eq!(class, DisconnectClass::Transient);
        assert_eq!(kick.key(), None);
        assert_eq!(kick.message(), words);
        assert_eq!(
            ConflictTexts::try_new(&[words])
                .unwrap()
                .classify(&DisconnectReason::Kicked(kick)),
            DUPLICATE_LOGIN,
            "an owner's list still names it"
        );
    }

    #[test]
    fn disconnect_without_a_reason_is_a_closed_connection() {
        assert_eq!(
            disconnected(&Event::Disconnect(None)),
            DisconnectReason::ConnectionClosed
        );
    }

    #[rstest]
    #[case::refused(io::ErrorKind::ConnectionRefused, ConnectFailure::Refused)]
    #[case::timed_out(io::ErrorKind::TimedOut, ConnectFailure::TimedOut)]
    #[case::unreachable(io::ErrorKind::HostUnreachable, ConnectFailure::Other)]
    #[case::reset(io::ErrorKind::ConnectionReset, ConnectFailure::Other)]
    fn failed_connects_map_by_io_error_kind(
        #[case] kind: io::ErrorKind,
        #[case] expected: ConnectFailure,
    ) {
        let error = Arc::new(ConnectionError::Io(io::Error::from(kind)));

        assert_eq!(
            map_event(&Event::ConnectionFailed(error)),
            Mapped::Terminal(Terminal::ConnectionFailed(expected))
        );
    }

    // --- Bounded rendering of server text ---

    /// A translation that repeats its argument four times, nested `depth`
    /// deep around `innermost`: azalea's own rendering grows as 4^depth.
    fn nested(depth: usize, innermost: &str) -> String {
        (0..depth).fold(serde_json::to_string(innermost).unwrap(), |inner, _| {
            format!(r#"{{"translate":"%1$s%1$s%1$s%1$s","with":[{inner}]}}"#)
        })
    }

    fn system_text(content: FormattedText) -> ChatPacket {
        ChatPacket::System(Arc::new(ClientboundSystemChat {
            content,
            overlay: false,
        }))
    }

    #[test]
    fn nested_system_chat_is_cut_off_and_marked_truncated() {
        let chat = chat(&system_text(reason(&nested(12, "x"))));

        assert!(chat.is_truncated());
        assert_eq!(chat.text(), "x".repeat(IncomingChat::MAX_TEXT_LEN));
    }

    #[test]
    fn nested_empty_system_chat_is_marked_truncated() {
        let chat = chat(&system_text(reason(&nested(12, ""))));

        assert!(chat.is_truncated());
        assert_eq!(chat.text(), "");
    }

    #[test]
    fn nested_sender_name_is_capped_without_truncating_the_text() {
        let chat = chat(&player_named(
            RegistryChatKind::Chat,
            reason(&nested(12, "x")),
            "hello",
            None,
        ));

        assert_eq!(
            chat.sender().unwrap().name(),
            "x".repeat(ChatSender::MAX_NAME_LEN)
        );
        assert_eq!(chat.text(), "hello");
        assert!(!chat.is_truncated());
    }

    #[rstest]
    #[case::cut_off_text("x")]
    #[case::empty_text("")]
    fn nested_args_keep_a_ban_permanent(#[case] innermost: &str) {
        let json = format!(
            r#"{{"translate":"multiplayer.disconnect.banned.reason","with":[{}]}}"#,
            nested(12, innermost)
        );

        let reason = disconnected(&Event::Disconnect(Some(reason(&json))));

        assert_eq!(
            reason.classify(),
            DisconnectClass::Permanent {
                kind: PermanentKind::Banned
            }
        );
        let DisconnectReason::Kicked(kick) = reason else {
            panic!("expected a kick");
        };
        assert!(
            kick.message()
                .starts_with("You are banned from this server.")
        );
        assert!(kick.message().chars().count() <= Kick::MAX_MESSAGE_LEN);
    }

    // --- Server text as a packet's bytes ---

    /// A compound of `entries`, as NBT.
    fn compound<const N: usize>(entries: [(&str, NbtTag); N]) -> NbtCompound {
        let mut compound = NbtCompound::new();
        for (name, tag) in entries {
            compound.insert(name, tag);
        }
        compound
    }

    /// A system message's packet body: `content` as network NBT, not an
    /// action bar.
    fn system_chat_bytes(content: &NbtTag) -> Vec<u8> {
        let mut bytes = Vec::new();
        content.write(&mut bytes);
        bytes.push(0);
        bytes
    }

    /// A system message read from its bytes as azalea reads it.
    fn read_system_chat(bytes: &[u8]) -> ClientboundSystemChat {
        ClientboundSystemChat::azalea_read(Ctx::default(), &mut io::Cursor::new(bytes)).unwrap()
    }

    /// NBT numbers keep their type: a long renders whole, a double is read
    /// as a float, and a byte is a number, never `true` (azalea 0.16
    /// rendered a byte 1 as `true`).
    #[rstest]
    #[case::a_long(NbtList::Long(vec![i64::MAX]), "9223372036854775807")]
    #[case::a_double(NbtList::Double(vec![core::f64::consts::PI]), "3.1415927")]
    #[case::a_byte(NbtList::Byte(vec![1]), "1")]
    fn a_number_as_an_argument_renders_as_azalea_reads_it(
        #[case] with: NbtList,
        #[case] expected: &str,
    ) {
        let content = NbtTag::Compound(compound([
            ("translate", NbtTag::from("t.x")),
            ("fallback", NbtTag::from("%s")),
            ("with", NbtTag::List(with)),
        ]));

        let packet = read_system_chat(&system_chat_bytes(&content));

        assert_eq!(
            packet.content.to_string(),
            expected,
            "azalea-chat renders it the same"
        );
        assert_eq!(chat(&ChatPacket::System(Arc::new(packet))).text(), expected);
    }

    // --- The deepest text, on a host thread (P17.10) ---

    use crate::testing::{Nesting, text_chain};

    /// A system message's bytes as a connection reads them, its ID first,
    /// whose text is `text` (network NBT): not an action bar.
    fn system_chat_packet(text: &[u8]) -> Vec<u8> {
        let chat = ClientboundGamePacket::SystemChat(ClientboundSystemChat {
            content: FormattedText::default(),
            overlay: false,
        });
        let mut bytes = Vec::new();
        chat.id()
            .azalea_write_var(Ctx::default(), &mut bytes)
            .unwrap();
        bytes.extend_from_slice(text);
        bytes.push(0);
        bytes
    }

    /// What a session makes of a system message's `bytes` on a host
    /// thread: read as azalea's connection reads it and mapped, its
    /// chat's text, or why azalea refused it.
    fn read_and_mapped_on_a_host_thread(bytes: Vec<u8>) -> Result<String, String> {
        crate::testing::on_a_host_thread(move || match read_game_packet(&bytes) {
            Ok(ClientboundGamePacket::SystemChat(packet)) => {
                Ok(chat(&ChatPacket::System(Arc::new(packet)))
                    .text()
                    .to_owned())
            }
            Ok(other) => panic!("expected a system message, got {other:?}"),
            Err(error) => Err(error.to_string()),
        })
    }

    /// The deepest text azalea accepts, as a system message: 255
    /// components below its top one, each held by the one before, in each
    /// of the three ways a text holds another. It's read and mapped on a
    /// host thread, as a session reads it, within a bounded wait.
    #[rstest]
    #[case::text_in_extra(Nesting::Extra, "x".repeat(256))]
    #[case::translation_in_with(Nesting::With, "x".to_owned())]
    #[case::text_in_a_hover_event(Nesting::HoverEvent, "x".to_owned())]
    fn the_deepest_text_azalea_accepts_is_read_and_mapped_on_a_host_thread(
        #[case] nesting: Nesting,
        #[case] text: String,
    ) {
        let bytes = system_chat_packet(&text_chain(nesting, 255));

        let read = read_and_mapped_on_a_host_thread(bytes);

        assert_eq!(read, Ok(text));
    }

    /// One component deeper, azalea's reader refuses the text (NBT's own
    /// depth limit): the packet is dropped whole, on a host thread, within
    /// a bounded wait.
    #[rstest]
    #[case::text_in_extra(Nesting::Extra)]
    #[case::translation_in_with(Nesting::With)]
    #[case::text_in_a_hover_event(Nesting::HoverEvent)]
    fn text_one_component_deeper_than_azalea_accepts_is_refused_on_a_host_thread(
        #[case] nesting: Nesting,
    ) {
        let bytes = system_chat_packet(&text_chain(nesting, 256));

        let read = read_and_mapped_on_a_host_thread(bytes);

        assert!(read.is_err(), "read: {read:?}");
    }

    /// The login's kick is JSON text, which azalea reads with `serde_json`
    /// since the pinned commit (ADR-0064): 127 levels of maps and lists, so
    /// 63 components below the top one, each two levels. One deeper, and the
    /// packet is dropped whole, on a host thread, within a bounded wait: a
    /// kick whose reason couldn't be read (`super::kick`).
    #[rstest]
    #[case::the_deepest(63, Some("x".repeat(64)))]
    #[case::one_component_deeper(64, None)]
    #[case::as_deep_as_a_text_holds(1_400, None)]
    fn a_kick_at_the_login_is_read_as_deep_as_azaleas_json_goes(
        #[case] nested: usize,
        #[case] text: Option<String>,
    ) {
        let json = format!(
            r#"{}{{"text":"x"}}{}"#,
            r#"{"text":"x","extra":["#.repeat(nested),
            "]}".repeat(nested)
        );

        let read = crate::testing::on_a_host_thread(move || {
            let mut bytes = Vec::new();
            0_u32.azalea_write_var(Ctx::default(), &mut bytes).unwrap();
            json.azalea_write(Ctx::default(), &mut bytes).unwrap();
            match crate::testing::read_as_azalea(&bytes) {
                Ok(ClientboundLoginPacket::LoginDisconnect(kick)) => {
                    Some(render(&kick.reason).text)
                }
                Ok(other) => panic!("expected a kick, got {other:?}"),
                Err(_) => None,
            }
        });

        assert_eq!(read, text);
    }

    /// The bytes of a Disconnect packet in the game state, its ID first,
    /// with `reason` as network NBT.
    fn disconnect_packet_bytes(reason: &NbtTag) -> Vec<u8> {
        let disconnect = ClientboundGamePacket::Disconnect(ClientboundDisconnect {
            reason: FormattedText::default(),
        });
        let mut bytes = Vec::new();
        disconnect
            .id()
            .azalea_write_var(Ctx::default(), &mut bytes)
            .unwrap();
        reason.write(&mut bytes);
        bytes
    }

    /// A game packet read from its bytes as azalea's connection reads it.
    fn read_game_packet(bytes: &[u8]) -> Result<ClientboundGamePacket, Box<ReadPacketError>> {
        deserialize_packet::<ClientboundGamePacket>(Ctx::default(), &mut io::Cursor::new(bytes))
    }

    /// A duplicate login's kick whose reason has a selector as a sibling.
    fn duplicate_login_with_a_selector(selector: NbtCompound) -> NbtTag {
        NbtTag::Compound(compound([
            (
                "translate",
                NbtTag::from("multiplayer.disconnect.duplicate_login"),
            ),
            ("extra", NbtTag::List(NbtList::Compound(vec![selector]))),
        ]))
    }

    /// A kick whose reason azalea 0.17.0 can't read, here a selector
    /// without its `separator`, as vanilla writes one, ends the session as a
    /// closed connection, which is transient, where the same kick read whole
    /// is a conflict (the module's docs). Its two halves hold two sides:
    /// - **The first, azalea's reader:** both kicks are read from their bytes
    ///   as azalea's connection reads them. azalea drops the one without a
    ///   `separator` whole, so nothing of it reaches the session, and reads
    ///   the other, which fleet-mc takes as a duplicate login.
    /// - **The second, fleet-mc's own mapping alone:** a disconnect without a
    ///   reason (`Event::Disconnect(None)`) is a closed connection, transient.
    ///   That the session gets one once the server closes the connection is
    ///   azalea's, and this half would still pass if azalea stopped reporting
    ///   a dead connection so: an azalea bump reads it at the pinned commit in
    ///   `azalea-client/src/plugins/disconnect.rs`,
    ///   `disconnect_on_connection_dead`, which sends a `DisconnectEvent`
    ///   without a reason.
    #[test]
    fn a_kick_whose_reason_azalea_cant_read_ends_as_a_closed_connection() {
        let unreadable =
            duplicate_login_with_a_selector(compound([("selector", NbtTag::from("@a"))]));
        let readable = duplicate_login_with_a_selector(compound([
            ("selector", NbtTag::from("@a")),
            ("separator", NbtTag::from(", ")),
        ]));

        let dropped = read_game_packet(&disconnect_packet_bytes(&unreadable));
        let read = read_game_packet(&disconnect_packet_bytes(&readable));

        assert!(dropped.is_err(), "azalea reads it now: {dropped:?}");
        let Ok(ClientboundGamePacket::Disconnect(kick)) = read else {
            panic!("expected the readable kick, got {read:?}");
        };
        assert_eq!(
            disconnected(&Event::Disconnect(Some(kick.reason))).classify(),
            DisconnectClass::Conflict {
                kind: ConflictKind::DuplicateLogin
            }
        );
        let closed = disconnected(&Event::Disconnect(None));
        assert_eq!(closed, DisconnectReason::ConnectionClosed);
        assert_eq!(closed.classify(), DisconnectClass::Transient);
    }

    // --- Other events ---

    #[rstest]
    #[case::tick(Event::Tick, Mapped::Tick)]
    #[case::keep_alive(Event::KeepAlive(42), Mapped::Packet)]
    #[case::spawn(Event::Spawn, Mapped::Spawn)]
    #[case::death_by_health(Event::Death(None), Mapped::Ignored)]
    #[case::death_by_kill(Event::Death(Some(Arc::new(ClientboundPlayerCombatKill {
        player_id: MinecraftEntityId(1),
        message: FormattedText::from("AfkBot1 was slain"),
    }))), Mapped::Ignored)]
    #[case::init(Event::Init, Mapped::Ignored)]
    #[case::login(Event::Login, Mapped::Ignored)]
    #[case::chunk(Event::ReceiveChunk(ChunkPos::new(0, 0)), Mapped::Ignored)]
    fn events_map_to_what_they_mean_for_the_session(
        #[case] event: Event,
        #[case] expected: Mapped,
    ) {
        assert_eq!(map_event(&event), expected);
    }

    #[test]
    fn terminal_events_become_session_events() {
        assert_eq!(
            SessionEvent::from(Terminal::Disconnected(DisconnectReason::AuthRejected)),
            SessionEvent::Disconnected(DisconnectReason::AuthRejected)
        );
        assert_eq!(
            SessionEvent::from(Terminal::ConnectionFailed(ConnectFailure::TimedOut)),
            SessionEvent::ConnectionFailed(ConnectFailure::TimedOut)
        );
    }
}
