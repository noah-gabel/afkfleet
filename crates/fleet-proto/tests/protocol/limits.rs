//! The shared size limits (Plan.md P10.4; ADR-0019, S25): the largest
//! message each side legitimately sends fits the limit the other side reads
//! with, with every value at its cap. The hello is larger than tonic's
//! default 4 MiB, which is why the limits are set at all. Since Phase 15 the
//! largest full reconcile gives every bot the largest scripted mode, which a
//! mode's bound on its declarations' text keeps within the limit (P15.20).

use core::num::{NonZeroU32, NonZeroU64};

use chrono::{DateTime, Utc};
use fleet_core::bot::{
    BotAccount, BotSnapshot, BotSpec, BotState, DesiredRunState, FailReason, Hangs, Restarts,
    StickyState, UnreadKicks,
};
use fleet_core::chat::{
    ChatFormats, ChatMessage, ChatSender, IncomingChat, MAX_CHAT_FORMATS, PlayerChatKind,
};
use fleet_core::disconnect::{ConflictTexts, DisconnectReason, PermanentKind};
use fleet_core::id::{AccountId, BotId};
use fleet_core::mc::{
    BedrockLogin, DeviceId, GrantedSession, LoginKey, MultiplayerToken, SessionCredentials,
};
use fleet_core::mode::{Action, ModeDefinition, ModeDraft, Schedule, Step};
use fleet_core::script::{
    BlockGuard, CaptureDraft, CaptureKind, Identifier, MessageDraft, PatternDraft, Script,
    ScriptDraft, ScriptSource, ValueDraft, ValueKind, When,
};
use fleet_core::value::{AgentCapacity, AgentName, AgentVersion, Gamertag, ServerAddress};
use fleet_proto::PROTOCOL_VERSION;
use fleet_proto::control::{
    AgentMessage, Assignment, BotEvent, BotEventKind, Hello, MAX_AGENT_MESSAGE_BYTES, MAX_BOTS,
    MAX_SERVER_MESSAGE_BYTES, ServerMessage, SessionGrant, SessionRequestId, ViewSupport,
    server_message_len,
};
use fleet_proto::generated as wire;
use prost::Message as _;
use secrecy::SecretString;

/// A character of four bytes in UTF-8 that no sanitizer strips.
const WIDE: char = '\u{1D538}';
/// A character of three bytes in UTF-8, one UTF-16 unit.
const EURO: char = '\u{20AC}';

/// The earliest time the wire carries: its varint takes the most bytes.
fn earliest() -> DateTime<Utc> {
    DateTime::parse_from_rfc3339("0000-01-01T00:00:00Z")
        .unwrap()
        .with_timezone(&Utc)
}

fn bot(n: usize) -> BotId {
    let mut random = [0xAB; 10];
    random[..8].copy_from_slice(&u64::try_from(n).unwrap().to_be_bytes());
    BotId::new_v7(
        DateTime::from_timestamp_millis(1_790_000_000_000).unwrap(),
        random,
    )
    .unwrap()
}

fn wide(len: usize) -> String {
    core::iter::repeat_n(WIDE, len).collect()
}

/// A bot's status with every field at its largest.
fn largest_snapshot(n: usize) -> BotSnapshot {
    BotSnapshot {
        bot_id: bot(n),
        state: BotState::Online {
            since: earliest(),
            attempt: NonZeroU32::MAX,
            unread_kicks: UnreadKicks::NONE,
            restarts: Restarts::NONE,
            hangs: Hangs::NONE,
        },
        since: earliest(),
        last_disconnect: Some(DisconnectReason::kicked(
            Some(&"k".repeat(128)),
            &wide(1024),
        )),
    }
}

fn largest_hello() -> AgentMessage {
    AgentMessage::Hello(Hello {
        name: AgentName::try_from("a".repeat(AgentName::MAX_LEN).as_str()).unwrap(),
        agent_version: AgentVersion::try_from("1".repeat(AgentVersion::MAX_LEN).as_str()).unwrap(),
        protocol_version: PROTOCOL_VERSION,
        capacity: AgentCapacity::try_from(1000_u32).unwrap(),
        running: (0..MAX_BOTS).map(largest_snapshot).collect(),
        script_api: u32::MAX,
        facts: u32::MAX,
        translator: true,
        views: ViewSupport {
            level: u32::MAX,
            at_once: u32::MAX,
        },
    })
}

fn chat(len: usize) -> ChatMessage {
    let text: String = core::iter::repeat_n(EURO, len).collect();
    ChatMessage::try_from(text.as_str()).unwrap()
}

/// A mode at its caps: both chat steps, and every other step a look.
fn largest_mode() -> ModeDefinition {
    let every = Schedule::Every {
        interval: ModeDefinition::MAX_INTERVAL,
        jitter: ModeDefinition::MAX_JITTER,
    };
    let mut steps = vec![
        Step {
            action: Action::SendChat {
                message: chat(ChatMessage::MAX_LEN),
            },
            schedule: Schedule::AtStart,
            probability: 100,
        },
        Step {
            action: Action::SendChat {
                message: chat(ChatMessage::MAX_LEN),
            },
            schedule: every,
            probability: 100,
        },
    ];
    while steps.len() < ModeDefinition::MAX_STEPS {
        steps.push(Step {
            action: Action::Look {
                yaw: -ModeDefinition::MAX_YAW,
                pitch: -ModeDefinition::MAX_PITCH,
            },
            schedule: every,
            probability: 100,
        });
    }
    ModeDraft { steps }.validate().unwrap()
}

/// 32 distinct words of `len` characters, from 2.
fn words(len: usize) -> Vec<String> {
    (0..32)
        .map(|n| format!("{n:02}{}", "x".repeat(len - 2)))
        .collect()
}

/// A scripted mode whose every list is full, its words `len` characters
/// long: the most strings, so the most bytes the wire spends besides the text.
fn full_script(len: usize) -> ScriptDraft {
    let names = ["a", "b", "c", "d", "e", "f", "g", "h"];
    let messages = (0..Script::MAX_MESSAGES)
        .map(|n| MessageDraft {
            key: format!("m{n:02}"),
            text: format!("/c {{{}}}", names.join("} {")),
            values: names
                .iter()
                .map(|name| ValueDraft {
                    name: (*name).to_owned(),
                    kind: ValueKind::Word {
                        options: words(len),
                    },
                })
                .collect(),
        })
        .collect();
    let patterns = (0..8)
        .map(|n| PatternDraft {
            key: format!("p{n:02}"),
            when: When::Reply,
            text: "Got {a} x {b} y {c} z {d} done".to_owned(),
            captures: names[..4]
                .iter()
                .map(|name| CaptureDraft {
                    name: (*name).to_owned(),
                    kind: CaptureKind::Word {
                        options: words(len),
                    },
                })
                .collect(),
        })
        .collect();
    ScriptDraft {
        api: 1,
        // The longest source: 16 KiB of 4-byte characters.
        source: wide(ScriptSource::MAX_BYTES / 4),
        leash: 64,
        tool_guard: 100,
        block_guard: (0..BlockGuard::MAX_BLOCKS)
            .map(|n| format!("minecraft:{n:02}{}", "b".repeat(Identifier::MAX_LEN - 12)))
            .collect(),
        messages,
        patterns,
        signs: Vec::new(),
    }
}

/// The largest scripted mode on the wire: every list full, and its words as
/// long as the declarations' bound lets them be.
fn largest_scripted_mode() -> ModeDefinition {
    let script = (2..=32)
        .rev()
        .find_map(|len| Script::try_from(full_script(len)).ok())
        .unwrap();
    ModeDefinition::scripted(script)
}

/// A server's chat formats at their caps: 8 of 64 characters as written.
fn largest_chat_formats() -> ChatFormats {
    let formats: Vec<String> = (0..MAX_CHAT_FORMATS)
        .map(|n| format!("{n:02}{} {{sender}}: ", wide(ChatFormats::MAX_LEN - 13)))
        .collect();
    ChatFormats::try_new(&formats).unwrap()
}

/// The longest server address: a 253-character host and a five-digit port.
fn longest_address() -> ServerAddress {
    let host = format!(
        "{}.{}.{}.{}",
        "a".repeat(63),
        "b".repeat(63),
        "c".repeat(63),
        "d".repeat(61)
    );
    format!("{host}:65535").parse().unwrap()
}

fn largest_conflict_texts() -> ConflictTexts {
    let entries: Vec<String> = (0..ConflictTexts::MAX_ENTRIES)
        .map(|n| format!("{n:02}{}", wide(ConflictTexts::MAX_LEN - 2)))
        .collect();
    ConflictTexts::try_new(&entries).unwrap()
}

fn largest_reconcile() -> ServerMessage {
    // A scripted mode is the larger.
    let mode = largest_scripted_mode();
    let chat_formats = largest_chat_formats();
    let server = longest_address();
    let conflict_texts = largest_conflict_texts();
    let account = AccountId::new_v7(
        DateTime::from_timestamp_millis(1_790_000_000_000).unwrap(),
        [0xCD; 10],
    )
    .unwrap();
    ServerMessage::Reconcile(
        (0..MAX_BOTS)
            .map(|n| Assignment {
                spec: BotSpec {
                    id: bot(n),
                    account: BotAccount::Online(account),
                    server: server.clone(),
                    mode: mode.clone(),
                    desired: DesiredRunState::Running,
                    conflict_texts: conflict_texts.clone(),
                    chat_rate: fleet_core::chat::ChatRate::default(),
                    chat_formats: chat_formats.clone(),
                },
                restore: Some(StickyState::Failed(FailReason::Permanent {
                    kind: PermanentKind::Banned,
                })),
            })
            .collect(),
    )
}

fn agent_bytes(message: AgentMessage) -> usize {
    wire::AgentMessage::try_from(message).unwrap().encoded_len()
}

fn server_bytes(message: ServerMessage) -> usize {
    wire::ServerMessage::try_from(message)
        .unwrap()
        .encoded_len()
}

#[test]
fn the_largest_hello_fits_the_agent_message_limit_and_tonics_default_doesnt() {
    let size = agent_bytes(largest_hello());

    assert!(size > 4 * 1024 * 1024, "{size} bytes");
    assert!(size <= MAX_AGENT_MESSAGE_BYTES, "{size} bytes");
}

#[test]
fn the_largest_scripted_mode_is_larger_than_the_largest_step_mode_and_bounded() {
    let step = wire::ModeDefinition::from(largest_mode()).encoded_len();
    let scripted = wire::ModeDefinition::from(largest_scripted_mode()).encoded_len();

    assert!(scripted > step, "{scripted} bytes against {step}");
    // The source's 16 KiB, the declarations' 16 KiB, and what the wire
    // spends on their structure.
    assert!(scripted <= 48 * 1024, "{scripted} bytes");
}

#[test]
fn the_largest_reconcile_fits_the_server_message_limit() {
    let size = server_bytes(largest_reconcile());

    assert!(size > 64 * 1024 * 1024, "{size} bytes");
    assert!(size <= MAX_SERVER_MESSAGE_BYTES, "{size} bytes");
}

#[test]
fn the_largest_event_and_grants_fit_their_limits() {
    let chat = AgentMessage::Event(BotEvent {
        bot_id: bot(1),
        at: earliest(),
        kind: BotEventKind::ChatReceived(IncomingChat::player(
            PlayerChatKind::Whisper,
            &wide(ChatSender::MAX_NAME_LEN),
            Some(uuid::Uuid::from_bytes([0x11; 16])),
            &wide(IncomingChat::MAX_TEXT_LEN),
        )),
    });
    let grant = |credentials: GrantedSession| {
        ServerMessage::SessionGrant(SessionGrant {
            id: SessionRequestId::new(NonZeroU64::MAX),
            bot_id: bot(1),
            credentials,
        })
    };
    let java = SessionCredentials::Online {
        username: "AfkBot1".parse().unwrap(),
        uuid: "0123456789ab4def8123456789abcdef".parse().unwrap(),
        access_token: SecretString::from("t".repeat(16 * 1024)),
        expires_at: earliest(),
    };

    let bedrock = server_bytes(grant(largest_login().into()));

    assert!(agent_bytes(chat) <= MAX_AGENT_MESSAGE_BYTES);
    assert!(server_bytes(grant(java.into())) <= MAX_SERVER_MESSAGE_BYTES);
    assert!(bedrock > MultiplayerToken::MAX_LEN, "{bedrock} bytes");
    // The token, and little else.
    assert!(
        bedrock <= MultiplayerToken::MAX_LEN + 512,
        "{bedrock} bytes"
    );
}

/// A Bedrock login with every field at its largest.
fn largest_login() -> BedrockLogin {
    BedrockLogin {
        token: "t".repeat(MultiplayerToken::MAX_LEN).parse().unwrap(),
        key: LoginKey::try_from([0xFE; LoginKey::LEN].as_slice()).unwrap(),
        device_id: DeviceId::try_from(uuid::Uuid::max()).unwrap(),
        gamertag: Some(wide(Gamertag::MAX_LEN).parse().unwrap()),
        expires_at: earliest(),
    }
}

#[test]
fn a_server_messages_length_is_what_it_encodes_to() {
    let messages = [
        wire::ServerMessage::try_from(largest_reconcile()).unwrap(),
        wire::ServerMessage::try_from(ServerMessage::Unassign(bot(1))).unwrap(),
        wire::ServerMessage::default(),
    ];

    for message in &messages {
        assert_eq!(server_message_len(message), message.encode_to_vec().len());
    }
}

#[test]
fn the_limits_hold_a_power_of_two_above_their_largest_message() {
    assert_eq!(MAX_AGENT_MESSAGE_BYTES, 8 * 1024 * 1024);
    assert_eq!(MAX_SERVER_MESSAGE_BYTES, 128 * 1024 * 1024);
}

#[test]
fn an_agent_notices_a_dead_server_within_its_longest_reconnect_wait() {
    let noticed =
        fleet_proto::control::KEEPALIVE_INTERVAL + fleet_proto::control::KEEPALIVE_TIMEOUT;

    assert!(
        noticed <= fleet_proto::control::RECONNECT_DELAY_MAX,
        "{noticed:?}"
    );
    assert!(fleet_proto::control::WELCOME_TIMEOUT > fleet_proto::control::HELLO_TIMEOUT);
}

mod facts {
    //! A bot's live facts (Plan.md P18.7; ADR-0063): fleet-core cuts an
    //! update by its weight, so the weight must never be less than what the
    //! update takes on the wire.

    use core::num::NonZeroU32;

    use fleet_core::live::{
        Food, Health, LiveItem, LivePart, LiveParts, LiveSlot, LiveUpdate, MaxHealth, SlotValue,
        Vitals,
    };
    use fleet_core::script::menu::{Enchantments, Item, ItemData, Lore};
    use fleet_proto::generated as wire;
    use proptest::prelude::*;
    use prost::Message as _;
    use rstest::rstest;

    use crate::strategies::bot_facts;

    /// Every slot of a bot filled with `item`: see [`every_slot`].
    fn full_of(item: &Item, max: Option<u32>) -> LiveUpdate {
        every_slot(&SlotValue::Item(LiveItem::new(item.clone(), max)))
    }

    /// Every slot of a bot with `value`, the hotbar slot and the vitals set,
    /// as the first update after a watch tells them, and every part forgotten
    /// before.
    fn every_slot(value: &SlotValue) -> LiveUpdate {
        let mut update = LiveUpdate::forgetting(LiveParts::of(LivePart::ALL))
            .with_vitals(Vitals {
                health: Some(Health::try_new(f32::MAX).unwrap()),
                max_health: Some(MaxHealth::try_new(f32::MAX).unwrap()),
                food: Some(Food::try_new(20).unwrap()),
            })
            .with_held(fleet_core::mode::HotbarSlot::LAST);
        for slot in LiveSlot::all() {
            update = update.with_slot(slot, value.clone());
        }
        update
    }

    /// The heaviest item fleet-core makes: its texts as long and as wide as
    /// they can be, a potion, and every enchantment an item keeps, each
    /// identifier 128 characters long and each level the highest.
    fn heaviest() -> Item {
        let wide = |chars: usize| "\u{10FFFF}".repeat(chars);
        let enchantments: Vec<(String, i32)> = (0..Enchantments::MAX)
            .map(|n| {
                let id = format!("minecraft:{}{n:02}", "e".repeat(116));
                (id, i32::from(Enchantments::MAX_LEVEL))
            })
            .collect();
        let named = || enchantments.iter().map(|(id, level)| (id.as_str(), *level));
        let item = Item::new(
            "minecraft:lingering_potion".parse().unwrap(),
            NonZeroU32::new(u32::MAX).unwrap(),
            ItemData::new(Vec::new()),
        )
        .with_durability(Some(u32::MAX))
        .named(&wide(Item::MAX_NAME))
        .with_lore(vec![wide(Lore::MAX_LINE); Lore::MAX_LINES])
        .with_potion(Some(&format!("minecraft:{}", "p".repeat(118))))
        .with_enchantments(named())
        .with_stored_enchantments(named());
        // fleet-core leaves out what it doesn't take, so what this item is
        // here for is checked, not assumed.
        assert_eq!(item.name().as_str().len(), 4 * Item::MAX_NAME);
        assert_eq!(item.lore().lines().len(), Lore::MAX_LINES);
        assert_eq!(item.potion().map(|potion| potion.as_str().len()), Some(128));
        for kept in [item.enchantments(), item.stored_enchantments()] {
            assert_eq!(kept.len(), Enchantments::MAX);
            assert!(kept.iter().all(|(id, level)| id.as_str().len() == 128
                && level == Enchantments::MAX_LEVEL));
        }
        item
    }

    fn encoded(update: LiveUpdate) -> usize {
        let facts = fleet_proto::control::BotFacts {
            bot_id: super::bot(0),
            update,
        };
        wire::BotFacts::from(facts).encoded_len()
    }

    /// The property below has few slots, where an update's own allowance
    /// hides an item that weighs too little; 41 of them don't hide it.
    #[test]
    fn a_full_inventory_of_the_lightest_items_weighs_at_least_its_bytes() {
        let light = Item::new(
            "minecraft:tnt".parse().unwrap(),
            NonZeroU32::new(u32::MAX).unwrap(),
            ItemData::new(Vec::new()),
        )
        .with_durability(Some(u32::MAX));
        let update = full_of(&light, Some(u32::MAX));
        let weight = update.weight();
        let bytes = encoded(update);
        assert!(bytes <= weight, "{bytes} bytes for a weight of {weight}");
    }

    /// What a slot without an item takes has no text to hide it either.
    #[rstest]
    #[case::empty(SlotValue::Empty)]
    #[case::not_known(SlotValue::NotKnown)]
    fn an_inventory_without_an_item_weighs_at_least_its_bytes(#[case] value: SlotValue) {
        let update = every_slot(&value);
        let weight = update.weight();
        let bytes = encoded(update);
        assert!(bytes <= weight, "{bytes} bytes for a weight of {weight}");
    }

    /// Its enchantments are the values that take the most bytes beside their
    /// text, and without lore nothing outweighs them.
    #[test]
    fn a_full_inventory_of_the_heaviest_items_without_lore_weighs_at_least_its_bytes() {
        let update = full_of(&heaviest().with_lore([""; 0]), Some(u32::MAX));
        let weight = update.weight();
        let bytes = encoded(update);
        assert!(bytes <= weight, "{bytes} bytes for a weight of {weight}");
    }

    #[test]
    fn a_full_inventory_of_the_heaviest_items_is_cut_into_messages_that_fit() {
        let update = full_of(&heaviest(), Some(u32::MAX));
        let weight = update.weight();
        let bytes = encoded(update.clone());
        assert!(bytes <= weight, "{bytes} bytes for a weight of {weight}");

        let pieces = update.split();

        assert!(pieces.len() > 1, "{} pieces", pieces.len());
        for piece in pieces {
            let bytes = encoded(piece);
            assert!(bytes <= LiveUpdate::MAX_WEIGHT, "{bytes} bytes");
        }
    }

    proptest! {
        #[test]
        fn an_update_never_takes_more_on_the_wire_than_it_weighs(facts in bot_facts()) {
            let weight = facts.update.weight();
            let encoded = wire::BotFacts::from(facts).encoded_len();
            prop_assert!(encoded <= weight, "{encoded} bytes for a weight of {weight}");
        }

        #[test]
        fn every_piece_of_an_update_fits_a_message_of_its_weight(facts in bot_facts()) {
            for piece in facts.update.clone().split() {
                let piece = fleet_proto::control::BotFacts { bot_id: facts.bot_id, update: piece };
                let encoded = wire::BotFacts::from(piece).encoded_len();
                prop_assert!(encoded <= LiveUpdate::MAX_WEIGHT, "{encoded} bytes");
            }
        }
    }
}
