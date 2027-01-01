//! Each target's seeds: a few inputs that already reach what the target
//! is about (a valid value, a whole message, a sealed envelope's shape), so
//! a run starts there, not at the empty input.
//!
//! They're built here, from the real types, so they can't go stale in a
//! folder of binary files: this crate's tests run every target over them,
//! and its `seeds` example writes them where cargo-fuzz reads a corpus.

use core::time::Duration;

use fleet_core::id::{AgentId, BotId};
use fleet_core::live::LiveParts;
use fleet_core::value::{AgentCapacity, AgentName, AgentVersion};
use fleet_proto::PROTOCOL_VERSION;
use fleet_proto::control::{
    AgentMessage, Hello, ServerMessage, VIEWS_LEVEL, ViewAsk, ViewSupport, ViewTaken, WatchFacts,
    WatchView, Welcome,
};
use fleet_proto::generated as wire;
use fleet_server::ports::vault::header_of;
use prost::Message as _;
use uuid::Uuid;

/// An ID's UUID: version 7, as every ID is.
const ID: Uuid = Uuid::from_u128(0x0189_0000_0000_7000_8000_0000_0000_0001);

/// The seeds of the target `name`; none for a name that isn't a target's.
#[must_use]
pub fn seeds(name: &str) -> Vec<Vec<u8>> {
    if let Some(seeds) = crate::menu::seeds(name)
        .or_else(|| crate::minecraft::seeds(name))
        .or_else(|| crate::bedrock::seeds(name))
        .or_else(|| crate::gate::seeds(name))
        .or_else(|| crate::textures::seeds(name))
        .or_else(|| crate::live_view::seeds(name))
    {
        return seeds;
    }
    match name {
        "value_objects" => texts(&[
            "alice",
            "AfkBot1",
            "mc.example.com:25565",
            "[2001:db8::1]:25565",
            "192.0.2.0/24",
            "01890000-0000-7000-8000-000000000001",
            "agent-1",
            "0.1.2",
            "owner",
            "manage",
            "shared",
            "bot.start",
            "/spawn\n/home",
            "bedrock",
            "AfkBot#1234",
            "2535400000000001",
        ]),
        "chat_sanitizer" => texts(&[
            "\u{40}\0§aHello\r\nworld",
            "\u{8}\0a\u{202e}b\u{200b}c\nd",
            "\0\u{8}§",
        ]),
        "chat_formats" => texts(&[
            "[{any}] {sender} : \n{sender} : ",
            "{{{sender}}} » ",
            "{sender",
            "",
        ]),
        "chat_sender" => texts(&[
            "[{any}] {sender} : \n{sender} : \0[VIP] Steve : hello",
            "{sender} : \0Steve : hello",
            "<{sender}> \0<Alex> hi\nthere",
        ]),
        "private_targets" => texts(&[
            "10.0.0.0/8\n192.168.1.0/24",
            "fd00::/8\n::1/128",
            "0.0.0.0/0",
        ]),
        "mode_definition" => texts(&[
            r#"{"steps":[{"action":{"type":"swing_arm"},"schedule":{"type":"every","interval_ms":20000,"jitter_ms":0},"probability":100}]}"#,
            r#"{"name":"Farm","visibility":"private","steps":[{"action":{"type":"send_chat","message":"/spawn"},"schedule":{"type":"at_start"},"probability":100}]}"#,
            r#"{"version":1,"name":"Farm","visibility":"shared","steps":[{"action":{"type":"look","yaw":-90.5,"pitch":12.0},"schedule":{"type":"at_start"},"probability":50}]}"#,
            // A scripted mode with every kind of declaration, and the
            // smallest one (Phase 15).
            r#"{"script":{"api":1,"source":"fn on_join(first) {\n    chat.send(\"balance\");\n}\n","leash":8,"tool_guard":2,"block_guard":[],"messages":[{"key":"balance","text":"/balance","values":[]},{"key":"pay","text":"/pay {to} {amount} x{n}","values":[{"name":"to","type":"word","options":["AfkMain","AfkBot2"]},{"name":"amount","type":"decimal","min":0.01,"max":1000000.0,"places":2},{"name":"n","type":"integer","min":1,"max":64}]}],"patterns":[{"key":"balance","when":"reply","text":"Balance: ${amount}","captures":[{"name":"amount","type":"amount","min":0,"max":1000000000,"decimal_mark":"."}]},{"key":"shop","when":"any_time","text":"Shop is {state} with {n} items","captures":[{"name":"state","type":"word","options":["open","closed"]},{"name":"n","type":"integer","min":0,"max":64}]}]}}"#,
            r#"{"script":{"api":1,"source":"","leash":64,"tool_guard":0,"block_guard":[],"messages":[],"patterns":[]}}"#,
        ]),
        "agent_message" => agent_messages(),
        "server_message" => server_messages(),
        "vault_envelope" => {
            let mut shaped = header_of(1).to_vec();
            shaped.extend_from_slice(&[0; 48]);
            vec![b"\x07\x01a secret".to_vec(), shaped, vec![1, 0, 0, 0, 1]]
        }
        "agent_metrics" => texts(&[
            "GET /metrics HTTP/1.1\r\nHost: agent\r\n\r\n",
            "HEAD /metrics?x=1 HTTP/1.0\r\n\r\n",
            "POST /metrics HTTP/1.1\r\n\r\n",
            "GET / HTTP/1.1\r\n\r\n",
            "GET /metrics HTTP/1.1\r\n",
        ]),
        _ => scripted(name),
    }
}

/// The seeds of the scripted modes' targets (Phase 15); none for another
/// name.
fn scripted(name: &str) -> Vec<Vec<u8>> {
    match name {
        "script_compile" => scripts()
            .into_iter()
            .map(str::as_bytes)
            .chain([
                // What validation refuses, each for its own reason.
                &b"fn on_join(first) {\n  let b = ;\n}"[..],
                b"let x = 1;\nfn on_join(first) { }",
                b"fn on_join(first) { let keys = 1; }",
                b"fn on_join(first) { kees.jump.tap(); }",
                b"fn on_join() { }\nfn on_reconnect() { }",
                b"fn on_join(first) { let f = |x| x; eval(\"1\"); import \"a\" as b; }",
                b"fn f(state) { for bot in [1] { } try { } catch (world) { } }",
                LONG_HOOK_NAME.as_bytes(),
                RAW_STRING.as_bytes(),
                b"fn f() { `a ${ `b ${ \"c\" }` }` + 'x' /* /* nested */ */ }",
            ])
            .map(<[u8]>::to_vec)
            .collect(),
        "script_run" => scripts()
            .into_iter()
            .chain([BUSY_SCRIPT, GREEDY_SCRIPT])
            .map(|script| {
                let mut seed = script.as_bytes().to_vec();
                seed.push(0);
                // A first join, then every event in turn with pauses from
                // none to minutes, and a reconnect.
                seed.extend_from_slice(&[
                    0, 1, 0, 16, 3, 4, 18, 7, 5, 2, 9, 1, 30, 4, 2, 9, 4, 3, 250, 22, 4, 0, 1, 0,
                    8, 13, 5, 4, 2, 4, 12, 8, 4, 40, 1, 6,
                ]);
                seed
            })
            .collect(),
        "script_api" => {
            // Every member in turn, with one to four arguments that move
            // through the whole list; then the facts' shape.
            let mut calls: Vec<Vec<u8>> = (0..4_u8)
                .map(|round| {
                    let mut seed: Vec<u8> = (0..40_u8)
                        .flat_map(|pick| {
                            let member = pick.wrapping_add(round.wrapping_mul(40));
                            let first = pick.wrapping_mul(7).wrapping_add(round);
                            [
                                member,
                                round + 1,
                                first,
                                first.wrapping_add(11),
                                first.wrapping_add(19),
                                first.wrapping_add(23),
                            ]
                        })
                        .collect();
                    seed.extend_from_slice(&[0, 6 + round]);
                    seed
                })
                .collect();
            calls.push(vec![0, 0]);
            calls
        }
        "message_template" => texts(&[
            "{\"key\":\"pay\",\"text\":\"/pay AfkMain {amount}\",\"values\":[{\"name\":\"amount\",\"type\":\"decimal\",\"min\":1.0,\"max\":1000000.0,\"places\":2}]}\0amount=2500.5",
            "{\"key\":\"sell\",\"text\":\"/ah sell {price} x{n}\",\"values\":[{\"name\":\"price\",\"type\":\"integer\",\"min\":1,\"max\":1000000},{\"name\":\"n\",\"type\":\"integer\",\"min\":1,\"max\":64}]}\0price=1500\nn=64",
            "{\"key\":\"warp\",\"text\":\"/warp {place}\",\"values\":[{\"name\":\"place\",\"type\":\"word\",\"options\":[\"farm\",\"spawn\"]}]}\0place=farm",
            "{\"key\":\"hello\",\"text\":\"Hello {{there}}\",\"values\":[]}\0",
            "{\"key\":\"pay\",\"text\":\"/pay AfkMain {amount}\",\"values\":[{\"name\":\"amount\",\"type\":\"decimal\",\"min\":1.0,\"max\":1000000.0,\"places\":2}]}\0amount=NaN\nto=Other",
        ]),
        "chat_pattern" => texts(&[
            "{\"key\":\"balance\",\"when\":\"reply\",\"text\":\"Balance: ${amount}\",\"captures\":[{\"name\":\"amount\",\"type\":\"amount\",\"min\":0,\"max\":1000000000,\"decimal_mark\":\".\"}]}\0Balance: $12,500.50",
            "{\"key\":\"balance\",\"when\":\"reply\",\"text\":\"Balance: ${amount}\",\"captures\":[{\"name\":\"amount\",\"type\":\"amount\",\"min\":0,\"max\":1000000000,\"decimal_mark\":\".\"}]}\0<Steve> Balance: $3M",
            "{\"key\":\"shop\",\"when\":\"any_time\",\"text\":\"Shop is {state} with {n} items\",\"captures\":[{\"name\":\"state\",\"type\":\"word\",\"options\":[\"open\",\"closed\"]},{\"name\":\"n\",\"type\":\"integer\",\"min\":0,\"max\":64}]}\0  Shop is closed with 64 items \n",
            "{\"key\":\"euro\",\"when\":\"reply\",\"text\":\"Kontostand: {amount} Taler\",\"captures\":[{\"name\":\"amount\",\"type\":\"amount\",\"min\":-1000,\"max\":1000,\"decimal_mark\":\",\"}]}\0Kontostand: -1.000,0 Taler",
        ]),
        _ => Vec::new(),
    }
}

/// The reference's examples: scripts that compile and act.
fn scripts() -> Vec<&'static str> {
    // The menu examples are level 2's: the menus' targets read their
    // screens.
    fleet_script::EXAMPLES
        .iter()
        .filter(|example| example.level == fleet_core::script::ScriptApiLevel::V1)
        .map(|example| example.source)
        .collect()
}

/// A function named like a hook that is none, its name 246 characters
/// long: the input the fuzzer found on CI on 2026-11-17, byte for byte,
/// where the error carried the whole name and its line grew past its bound.
const LONG_HOOK_NAME: &str = "fn on_inconnecton_recojoimmmmmmmmmmmmmtmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmemmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmemmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmmnconnecton_reconnect() { }";

/// A raw string with a quote right before a line break, then a mistake:
/// Rhai 1.27.0 loses a line there, so the mistake's place was a line off,
/// past the end of an empty line. The fuzzer found such an input on CI on
/// 2026-11-21 (column 41 of an empty line); a raw string is now refused at
/// its own place (ADR-0040's amendment, A6).
const RAW_STRING: &str = "fn f() {\n    let s = #\"a\"\nb\"#;\n\n    let t = ) ;\n}";

/// A script that does something of everything in every hook, picked by
/// its own random numbers.
const BUSY_SCRIPT: &str = r#"fn on_join(first) { act(); }
fn on_world_change() { act(); }
fn on_death() { act(); }
fn on_respawn() { act(); }
fn on_timer(name) { act(); }
fn on_chat(key, values) { act(); pay(values); }
fn on_stop() { chat.send("balance"); keys.forward.hold(); }

fn act() {
    if !("n" in state) { state.n = 0; }
    state.n += 1;
    press(random.between(0, 14));
    let ms = random.between(250, 3000);
    let which = random.between(0, 20);
    if random.chance(40) { timer.after(ms, `t${which}`); }
    if random.chance(20) { timer.every(ms, "again"); }
    if random.chance(15) { mouse.left.release(); mouse.right.release(); }
    if random.chance(20) { ask(); }
    log.info(`${state.n} ${bot.riding} ${world.nearest_free("minecart") == ()}`);
}

fn ask() {
    if chat.send("balance").ok { chat.expect("balance", 1000); }
}

fn pay(values) {
    chat.send("pay", #{ amount: values.amount - 1000 });
}

fn press(pick) {
    let a = random.between(-180, 180);
    let b = random.between(-90, 90);
    let ms = random.between(50, 2000);
    let slot = random.between(1, 9);
    switch pick {
        0 => keys.forward.hold(),
        1 => keys.forward.tap(),
        2 => keys.jump.hold_for(ms),
        3 => mouse.left.tap(),
        4 => mouse.left.hold(),
        5 => mouse.right.tap(),
        6 => mouse.right.hold(),
        7 => look.at(a, b),
        8 => look.turn(1, 1),
        9 => hotbar.select(slot),
        10 => vehicle.mount("minecart"),
        11 => vehicle.dismount(),
        12 => keys.release_all(),
        13 => mouse.right.hold_until_used(),
        _ => keys.sneak.hold_for(60),
    }
}
"#;

/// A script that wants more than it may have: every hook holds a key and
/// then fills the state, loops for ever or calls itself for ever.
const GREEDY_SCRIPT: &str = r#"fn on_join(first) { keys.sprint.hold(); grow(); }
fn on_world_change() { mouse.left.hold(); loop { } }
fn on_death() { down(1); }
fn on_respawn() { keys.jump.hold_for(500); state = 5; }
fn on_timer(name) { state.f = Fn("grow"); }
fn on_chat(key, values) { let s = "x"; loop { s += s; } }
fn on_stop() { loop { } }

fn grow() {
    let i = 0;
    loop { state[`k${i}`] = state; i += 1; }
}

fn down(n) { down(n + 1) }
"#;

/// `texts` as byte strings.
fn texts(texts: &[&str]) -> Vec<Vec<u8>> {
    texts.iter().map(|text| text.as_bytes().to_vec()).collect()
}

/// A hello, a heartbeat, a script's reports, a bot's live facts, its live view and an
/// enrollment request, as an agent sends them.
fn agent_messages() -> Vec<Vec<u8>> {
    let hello = AgentName::try_from("agent-1")
        .ok()
        .zip(AgentVersion::try_from("0.1.2").ok())
        .zip(AgentCapacity::try_from(20).ok())
        .map(|((name, agent_version), capacity)| {
            AgentMessage::Hello(Hello {
                name,
                agent_version,
                protocol_version: PROTOCOL_VERSION,
                capacity,
                running: Vec::new(),
                script_api: 1,
                facts: 1,
                translator: true,
                views: ViewSupport {
                    level: VIEWS_LEVEL,
                    at_once: 4,
                },
            })
        });
    let scripts = script_reports();
    let enroll = wire::EnrollRequest {
        token: "a-token".to_owned(),
        name: "agent-1".to_owned(),
        csr_der: vec![0x30, 0x00],
    };
    hello
        .into_iter()
        .chain([AgentMessage::Heartbeat])
        .chain(scripts)
        .chain(live_facts())
        .chain(live_view())
        .filter_map(|message| wire::AgentMessage::try_from(message).ok())
        .map(|message| message.encode_to_vec())
        .chain([enroll.encode_to_vec()])
        .collect()
}

/// A bot's script's status with its problem's place, and a line of its
/// log, as an agent reports them (Phase 15).
fn script_reports() -> Vec<AgentMessage> {
    use fleet_core::script::{
        Hook, LogKind, ProblemKind, ReportText, ScriptLogLine, ScriptPlace, ScriptProblem,
        ScriptState,
    };
    use fleet_proto::control::{BotEvent, BotEventKind};

    let Ok(bot_id) = BotId::try_from(ID) else {
        return Vec::new();
    };
    let at = chrono::DateTime::UNIX_EPOCH;
    let event = |kind| AgentMessage::Event(BotEvent { bot_id, at, kind });
    vec![
        event(BotEventKind::ScriptStatus(ScriptState::Stopped(
            ScriptProblem {
                kind: ProblemKind::Error,
                hook: Some(Hook::Chat),
                place: ScriptPlace::new(3, 7),
                message: ReportText::clean("Function not found: pay"),
            },
        ))),
        event(BotEventKind::ScriptLog(ScriptLogLine {
            kind: LogKind::Sent,
            text: ReportText::clean("sent `balance`"),
        })),
    ]
}

/// A watched bot's live facts with every kind of value: each part forgotten
/// and told anew, a slot with a worn item, an empty one and one that isn't
/// known (P18.7).
fn live_facts() -> Option<AgentMessage> {
    use core::num::NonZeroU32;

    use fleet_core::live::{
        Food, Health, LiveItem, LiveSlot, LiveUpdate, MaxHealth, Place, SlotValue, Vitals,
    };
    use fleet_core::mode::HotbarSlot;
    use fleet_core::script::Position;
    use fleet_core::script::menu::{Item, ItemData};
    use fleet_proto::control::BotFacts;

    let position = Position::try_new(10.5, 64.0, -3.25).ok()?;
    let dimension = "minecraft:the_nether".parse().ok()?;
    let pickaxe = Item::new(
        "minecraft:diamond_pickaxe".parse().ok()?,
        NonZeroU32::MIN,
        ItemData::default(),
    )
    .with_durability(Some(1200))
    .named("Pick")
    .with_lore(["Mined 64"])
    .with_enchantments([("minecraft:efficiency", 5)]);
    let update = LiveUpdate::forgetting(LiveParts::ALL)
        .with_vitals(Vitals {
            health: Some(Health::try_new(35.5).ok()?),
            max_health: Some(MaxHealth::try_new(40.0).ok()?),
            food: Some(Food::try_new(18).ok()?),
        })
        .with_place(Place::try_new(position, 90.0, -12.5, dimension).ok()?)
        .with_held(HotbarSlot::FIRST)
        .with_slot(
            LiveSlot::try_new(36).ok()?,
            SlotValue::Item(LiveItem::new(pickaxe, Some(1561))),
        )
        .with_slot(LiveSlot::LAST, SlotValue::Empty)
        .with_slot(LiveSlot::FIRST, SlotValue::NotKnown);
    Some(AgentMessage::Facts(BotFacts {
        bot_id: BotId::try_from(ID).ok()?,
        update,
    }))
}

/// A watched bot's live view as an agent sends it: that something couldn't be
/// read, and a picture's first message in one part (P18.9).
fn live_view() -> Vec<AgentMessage> {
    use fleet_proto::control::{ViewLacks, ViewMessage, ViewStatus};

    let Ok(bot_id) = BotId::try_from(ID) else {
        return Vec::new();
    };
    let status = AgentMessage::ViewStatus(ViewStatus {
        bot_id,
        no_picture: true,
        lacks: ViewLacks::Unreadable,
    });
    let mut messages = vec![status];
    if let Ok(picture) = ViewMessage::try_new(vec![0x78, 0x9C, 0x01], true) {
        messages.extend(picture.parts(bot_id).map(AgentMessage::ViewPart));
    }
    messages
}

/// The scripted mode with every kind of declaration, as a mode stores it.
const SCRIPTED: &str = r#"{"script":{"api":1,"source":"fn on_join(first) {\n    chat.send(\"balance\");\n}\n","leash":8,"tool_guard":2,"block_guard":["minecraft:cobblestone"],"messages":[{"key":"balance","text":"/balance","values":[]},{"key":"pay","text":"/pay {to} {amount} x{n}","values":[{"name":"to","type":"word","options":["AfkMain","AfkBot2"]},{"name":"amount","type":"decimal","min":0.01,"max":1000000.0,"places":2},{"name":"n","type":"integer","min":1,"max":64}]}],"patterns":[{"key":"balance","when":"reply","text":"Balance: ${amount}","captures":[{"name":"amount","type":"amount","min":0,"max":1000000000,"decimal_mark":"."}]}]}}"#;

/// A bot's assignment to the scripted mode, with a server's chat formats,
/// as the server sends one (Phase 15).
fn scripted_assignment() -> Option<ServerMessage> {
    use fleet_core::bot::{BotAccount, BotSpec, DesiredRunState};
    use fleet_core::chat::{ChatFormats, ChatRate};
    use fleet_core::disconnect::ConflictTexts;
    use fleet_proto::control::Assignment;

    Some(ServerMessage::Assign(Assignment {
        spec: BotSpec {
            id: BotId::try_from(ID).ok()?,
            account: BotAccount::Offline("AfkBot1".parse().ok()?),
            server: "mc.example.com".try_into().ok()?,
            mode: serde_json::from_str(SCRIPTED).ok()?,
            desired: DesiredRunState::Running,
            conflict_texts: ConflictTexts::default(),
            chat_rate: ChatRate::default(),
            chat_formats: ChatFormats::try_new(&["[{any}] {sender} : ", "<{sender}> "]).ok()?,
        },
        restore: None,
    }))
}

/// A Bedrock bot's assignment, and the login it's granted, as a server will
/// send them (ADR-0067). The token, the key and the player are made up.
fn bedrock_messages() -> Option<[ServerMessage; 2]> {
    use core::num::NonZeroU64;

    use fleet_core::bot::{BotAccount, BotSpec, DesiredRunState};
    use fleet_core::chat::{ChatFormats, ChatRate};
    use fleet_core::disconnect::ConflictTexts;
    use fleet_core::mc::{BedrockLogin, LoginKey};
    use fleet_core::mode::ModeDefinition;
    use fleet_proto::control::{Assignment, SessionGrant, SessionRequestId};

    let bot_id = BotId::try_from(ID).ok()?;
    let assignment = ServerMessage::Assign(Assignment {
        spec: BotSpec {
            id: bot_id,
            account: BotAccount::Bedrock(ID.try_into().ok()?),
            server: "mc.example.com".try_into().ok()?,
            mode: ModeDefinition::afk(),
            desired: DesiredRunState::Running,
            conflict_texts: ConflictTexts::default(),
            chat_rate: ChatRate::default(),
            chat_formats: ChatFormats::default(),
        },
        restore: None,
    });
    let login = BedrockLogin {
        token: "header.claims.signature".parse().ok()?,
        key: LoginKey::try_from([1; LoginKey::LEN].as_slice()).ok()?,
        device_id: ID.try_into().ok()?,
        gamertag: "AfkBot#1234".parse().ok(),
        expires_at: chrono::DateTime::from_timestamp(1_790_000_000, 0)?,
    };
    let grant = ServerMessage::SessionGrant(SessionGrant {
        id: SessionRequestId::new(NonZeroU64::MIN),
        bot_id,
        credentials: login.into(),
    });
    Some([assignment, grant])
}

/// A welcome, an unassignment, a scripted bot's assignment, a watch of a
/// bot's live facts, a Bedrock bot's assignment and login, and a live view's
/// watch and count, as the server sends them.
fn server_messages() -> Vec<Vec<u8>> {
    let welcome = AgentId::try_from(ID).ok().map(|agent_id| {
        ServerMessage::Welcome(Welcome {
            heartbeat_interval: Duration::from_secs(10),
            agent_id,
        })
    });
    let unassign = BotId::try_from(ID).ok().map(ServerMessage::Unassign);
    let watch = BotId::try_from(ID).ok().map(|bot_id| {
        ServerMessage::WatchFacts(WatchFacts {
            bot_id,
            parts: LiveParts::ALL,
        })
    });
    let views = BotId::try_from(ID).ok().map(|bot_id| {
        let ask = Some(ViewAsk::FIRST);
        [
            ServerMessage::WatchView(WatchView { bot_id, ask }),
            ServerMessage::ViewTaken(ViewTaken { bytes: 65_536 }),
        ]
    });
    welcome
        .into_iter()
        .chain(unassign)
        .chain(scripted_assignment())
        .chain(watch)
        .chain(bedrock_messages().into_iter().flatten())
        .chain(views.into_iter().flatten())
        .filter_map(|message| wire::ServerMessage::try_from(message).ok())
        .map(|message| message.encode_to_vec())
        .collect()
}

#[cfg(test)]
mod tests {
    use fleet_core::live::SlotValue;

    use super::*;
    use crate::TARGETS;

    #[test]
    fn every_target_has_seeds_and_no_other_name_has() {
        for (name, _) in TARGETS {
            assert!(!seeds(name).is_empty(), "{name}");
        }
        assert_eq!(seeds("no_such_target"), Vec::<Vec<u8>>::new());
    }

    /// The scripted mode a seed's text is, under the balance example's
    /// declarations, compiled.
    fn compiled(source: &[u8]) -> Result<fleet_script::Program, String> {
        let declared = fleet_script::EXAMPLES
            .iter()
            .find(|example| example.id == "balance")
            .unwrap();
        let script = fleet_core::script::Script::try_from(fleet_core::script::ScriptDraft {
            source: String::from_utf8(source.to_vec()).unwrap(),
            ..declared.draft()
        })
        .map_err(|error| error.to_string())?;
        fleet_script::compile(&script).map_err(|error| error.to_string())
    }

    // A seed that didn't compile would pass every property of its target
    // without running a line.
    #[test]
    fn the_script_seeds_that_are_meant_to_run_compile() {
        for seed in seeds("script_run") {
            let (source, steps) = crate::halves(&seed);

            assert!(compiled(source).is_ok(), "{:?}", compiled(source).err());
            assert!(steps.len() >= 30);
        }
        assert_eq!(seeds("script_run").len(), 6);
    }

    #[test]
    fn the_compile_seeds_are_the_examples_and_one_script_for_each_refusal() {
        let seeds = seeds("script_compile");
        let (examples, refused) = seeds.split_at(4);

        for seed in examples {
            assert!(compiled(seed).is_ok(), "{:?}", compiled(seed).err());
        }
        // The last is no refusal: texts in texts and comments in
        // comments, for the scan that finds an error's place.
        let (scanned, refused) = refused.split_last().unwrap();
        assert!(compiled(scanned).is_ok());
        let reasons: Vec<String> = refused
            .iter()
            .map(|seed| compiled(seed).unwrap_err())
            .collect();
        assert_eq!(reasons.len(), 9);
        // Each for a reason of its own.
        let mut distinct = reasons.clone();
        distinct.sort();
        distinct.dedup();
        assert!(distinct.len() >= 7, "{reasons:?}");
    }

    #[test]
    fn the_long_hook_name_is_the_input_the_fuzzer_found() {
        let input = seeds("script_compile")
            .into_iter()
            .find(|seed| seed.starts_with(b"fn on_inconnecton_"))
            .unwrap();
        let name = input
            .strip_prefix(b"fn ")
            .and_then(|rest| rest.strip_suffix(b"() { }"))
            .unwrap();

        assert_eq!((input.len(), name.len()), (255, 246));
        assert!(name.len() > fleet_script::CompileError::MAX_MESSAGE_CHARS);
        assert!(compiled(&input).unwrap_err().contains("isn't a hook"));
    }

    #[test]
    fn the_declaration_seeds_are_declarations_fleet_core_takes() {
        use fleet_core::script::{ChatPattern, MessageDraft, MessageTemplate, PatternDraft};

        for seed in seeds("message_template") {
            let (declaration, _) = crate::halves(&seed);
            let draft: MessageDraft = serde_json::from_slice(declaration).unwrap();

            assert!(MessageTemplate::try_from(draft).is_ok());
        }
        let fits: Vec<bool> = seeds("chat_pattern")
            .iter()
            .map(|seed| {
                let (declaration, line) = crate::halves(seed);
                let draft: PatternDraft = serde_json::from_slice(declaration).unwrap();
                let pattern = ChatPattern::try_from(draft).unwrap();
                pattern.matches(&String::from_utf8_lossy(line)).is_some()
            })
            .collect();
        // A reply, the same line as a player's, a line with spaces around
        // it, and another decimal mark at its range's very end.
        assert_eq!(fits, [true, false, true, true]);
    }

    #[test]
    fn the_message_seeds_are_whole_messages() {
        // A hello, a heartbeat, a script's status and a line of its log, a
        // bot's live facts, how its live view stands and a part of it, and an
        // enrollment request.
        let agent = agent_messages();
        assert_eq!(agent.len(), 8);
        let view = agent[5..7].iter().map(|message| {
            let message = wire::AgentMessage::decode(message.as_slice()).unwrap();
            AgentMessage::try_from(message).unwrap()
        });
        let view: Vec<AgentMessage> = view.collect();
        let [
            AgentMessage::ViewStatus(status),
            AgentMessage::ViewPart(part),
        ] = view.as_slice()
        else {
            panic!("a live view: {view:?}");
        };
        assert!(status.no_picture);
        assert!(part.begins_picture && part.ends_message);
        let facts = wire::AgentMessage::decode(agent[4].as_slice()).unwrap();
        let Ok(AgentMessage::Facts(facts)) = AgentMessage::try_from(facts) else {
            panic!("live facts");
        };
        assert_eq!(facts.update.forgotten(), LiveParts::ALL);
        assert!(facts.update.vitals().is_some() && facts.update.place().is_some());
        assert!(facts.update.held().is_some());
        let slots: Vec<&SlotValue> = facts.update.slots().map(|(_, value)| value).collect();
        assert!(
            matches!(
                slots[..],
                [SlotValue::NotKnown, SlotValue::Item(_), SlotValue::Empty]
            ),
            "{slots:?}"
        );
        // A welcome, an unassignment, a scripted bot's assignment, a watch
        // of every part, a Bedrock bot's assignment and login, and a live
        // view's watch and count.
        let server = server_messages();
        assert_eq!(server.len(), 8);
        let views = server[6..].iter().map(|message| {
            let message = wire::ServerMessage::decode(message.as_slice()).unwrap();
            ServerMessage::try_from(message).unwrap()
        });
        let views: Vec<ServerMessage> = views.collect();
        let [
            ServerMessage::WatchView(watch),
            ServerMessage::ViewTaken(taken),
        ] = views.as_slice()
        else {
            panic!("a live view's two: {views:?}");
        };
        assert_eq!(watch.ask, Some(ViewAsk::FIRST));
        assert!(taken.bytes > 0);
        let bedrock = wire::ServerMessage::decode(server[4].as_slice()).unwrap();
        let Ok(ServerMessage::Assign(bedrock)) = ServerMessage::try_from(bedrock) else {
            panic!("a Bedrock bot's assignment");
        };
        assert_eq!(
            bedrock.spec.account.edition(),
            fleet_core::account::Edition::Bedrock
        );
        let login = wire::ServerMessage::decode(server[5].as_slice()).unwrap();
        let Ok(ServerMessage::SessionGrant(login)) = ServerMessage::try_from(login) else {
            panic!("a grant");
        };
        assert_eq!(
            login.credentials.edition(),
            fleet_core::account::Edition::Bedrock
        );
        let watch = wire::ServerMessage::decode(server[3].as_slice()).unwrap();
        let Ok(ServerMessage::WatchFacts(watch)) = ServerMessage::try_from(watch) else {
            panic!("a watch");
        };
        assert_eq!(watch.parts, LiveParts::ALL);
        let assigned = wire::ServerMessage::decode(server[2].as_slice()).unwrap();
        let Ok(ServerMessage::Assign(assignment)) = ServerMessage::try_from(assigned) else {
            panic!("an assignment");
        };
        assert!(assignment.spec.mode.script().is_some());
        assert_eq!(assignment.spec.chat_formats.iter().count(), 2);
    }
}
