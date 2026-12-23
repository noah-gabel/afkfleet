//! The raw log: the packets that make up a server's HUD, one JSON line each. Chat is only
//! counted, never written, and so is every other packet.

use std::{
    collections::{BTreeMap, HashMap},
    fs::File,
    io::{BufWriter, Write as _},
    sync::{Arc, Mutex},
    time::{Instant, SystemTime, UNIX_EPOCH},
};

use azalea::{
    FormattedText,
    app::{App, Plugin, Update},
    codec::Codec,
    disconnect::DisconnectEvent,
    ecs::{self as bevy_ecs, prelude::*},
    join::ConnectionFailedEvent,
    packet::{
        config::{ReceiveConfigPacketEvent, SendConfigPacketEvent},
        game::{ReceiveGamePacketEvent, SendGamePacketEvent},
    },
    protocol::{
        common::number_formatting::NumberFormat,
        connect::ConnectionError,
        packets::{
            ProtocolPacket,
            config::{ClientboundConfigPacket, ServerboundConfigPacket},
            game::{
                ClientboundGamePacket, ClientboundPlayerInfoUpdate, ServerboundGamePacket,
                c_boss_event::Operation, c_set_objective, c_set_player_team,
            },
        },
    },
};
use serde_json::{Map, Value, json};

use crate::{
    REPAIRED,
    faults::{Fault, Times},
    text,
};

/// The raw log stops growing here.
const MAX_BYTES: u64 = 200 * 1024 * 1024;

/// What the plugin and the rest of the tool tell each other while azalea runs.
#[derive(Default)]
pub struct Progress {
    /// When the bot was in the world first.
    pub joined: Option<Instant>,
    pub ended: Option<Ended>,
    /// Whether the tool ends without waiting for azalea: nothing more is recorded then, so that
    /// the log is free for its end after one packet, not after all that wait.
    pub cut: bool,
}

/// How the session ended without the tool ending it.
#[derive(Clone)]
pub enum Ended {
    /// The connection couldn't be made: the kind of the error, never its text.
    NoConnection(String),
    /// Whether the server gave a reason. Its words are in the log's record alone: they can hold
    /// names, addresses and control characters.
    Kicked(bool),
}

pub struct RecordPlugin {
    pub log: Arc<Mutex<Log>>,
    pub progress: Arc<Mutex<Progress>>,
}

impl Plugin for RecordPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(Recorder {
            log: Arc::clone(&self.log),
            progress: Arc::clone(&self.progress),
        })
        .add_systems(Update, (config_packets, game_packets, endings).chain())
        .add_observer(sent_config)
        .add_observer(sent_game);
    }
}

#[derive(Resource)]
struct Recorder {
    log: Arc<Mutex<Log>>,
    progress: Arc<Mutex<Progress>>,
}

impl Recorder {
    fn is_cut(&self) -> bool {
        self.progress.lock().unwrap().cut
    }
}

/// The open raw log and the counts of its last record.
pub struct Log {
    file: BufWriter<File>,
    started: Instant,
    bytes: u64,
    records: u64,
    received: BTreeMap<String, u64>,
    sent: BTreeMap<String, u64>,
    /// The tab list's names by UUID, for the packets that name a player by UUID alone.
    names: HashMap<String, String>,
    /// Whether its last record is written.
    finished: bool,
}

impl Log {
    pub fn new(file: File) -> Self {
        let mut log = Self {
            file: BufWriter::new(file),
            started: Instant::now(),
            bytes: 0,
            records: 0,
            received: BTreeMap::new(),
            sent: BTreeMap::new(),
            names: HashMap::new(),
            finished: false,
        };
        // The one time of day in the log, to hold it against another clock's record.
        let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap();
        let unix_ms = u64::try_from(now.as_millis()).unwrap();
        log.write(0, "start", json!({ "unix_ms": unix_ms }));
        log
    }

    fn now(&self) -> u64 {
        u64::try_from(self.started.elapsed().as_millis()).unwrap()
    }

    fn write(&mut self, ms: u64, kind: &str, fields: Value) {
        if self.bytes > MAX_BYTES || self.finished {
            return;
        }
        let mut record = Map::new();
        record.insert("ms".to_owned(), json!(ms));
        record.insert("type".to_owned(), json!(kind));
        if let Value::Object(fields) = fields {
            record.extend(fields);
        }
        let mut line = Value::Object(record).to_string();
        line.push('\n');
        self.file.write_all(line.as_bytes()).unwrap();
        self.bytes += line.len() as u64;
        self.records += 1;
    }

    /// The last record: why it ended, and how many packets of each type came and went.
    pub fn finish(&mut self, reason: &str, unreadable: &BTreeMap<Fault, Times>) -> (u64, u64) {
        let unreadable: Vec<Value> = unreadable
            .iter()
            .map(|(fault, times)| {
                json!({ "packet": fault.packet, "kind": fault.kind, "field": fault.field,
                    "times": times.seen, "repaired": times.repaired })
            })
            .collect();
        let fields = json!({
            "reason": reason,
            "received": self.received,
            "sent": self.sent,
            "unreadable": unreadable,
            "cut": self.bytes > MAX_BYTES,
        });
        self.bytes = self.bytes.min(MAX_BYTES);
        self.write(self.now(), "end", fields);
        self.finished = true;
        self.file.flush().unwrap();
        (self.records, self.bytes)
    }
}

/// Makes every shadow's colour the signed number a server sends: azalea holds, and so writes back,
/// the same 32 bits as an unsigned one.
fn signed_shadows(value: &mut Value) {
    match value {
        Value::Object(entries) => {
            for (key, value) in entries {
                match value.as_u64().map(u32::try_from) {
                    Some(Ok(color)) if key == "shadow_color" => *value = json!(color.cast_signed()),
                    _ => signed_shadows(value),
                }
            }
        }
        Value::Array(items) => items.iter_mut().for_each(signed_shadows),
        _ => {}
    }
}

/// A component as azalea's codec writes it back, and beside it the text a player would see.
fn component(text: &FormattedText) -> Value {
    let mut component: Value = text.codec_write().unwrap_or_else(|_| json!("(unwritable)"));
    signed_shadows(&mut component);
    let plain = text::plain(&text::flatten(&component));
    json!({ "component": component, "text": plain })
}

fn optional(text: Option<&FormattedText>) -> Value {
    text.map_or(Value::Null, component)
}

fn number_format(format: Option<&NumberFormat>) -> Value {
    match format {
        None => Value::Null,
        Some(NumberFormat::Blank) => json!({ "kind": "blank" }),
        Some(NumberFormat::Styled { style }) => {
            let mut style: Value = style.codec_write().unwrap_or(Value::Null);
            signed_shadows(&mut style);
            json!({ "kind": "styled", "style": style })
        }
        Some(NumberFormat::Fixed { value }) => {
            json!({ "kind": "fixed", "value": component(value) })
        }
    }
}

fn config_packets(mut packets: MessageReader<ReceiveConfigPacketEvent>, recorder: Res<Recorder>) {
    let mut log = recorder.log.lock().unwrap();
    let ms = log.now();
    for ReceiveConfigPacketEvent { packet, .. } in packets.read() {
        if recorder.is_cut() {
            return;
        }
        *log.received
            .entry(format!("configuration/{}", packet.name()))
            .or_default() += 1;
        match packet.as_ref() {
            ClientboundConfigPacket::ResourcePackPush(p) => log.write(
                ms,
                "resource_pack_push",
                json!({ "phase": "configuration", "id": p.id.to_string(), "url": p.url,
                    "hash": p.hash, "required": p.required, "prompt": optional(p.prompt.as_ref()) }),
            ),
            ClientboundConfigPacket::ResourcePackPop(p) => log.write(
                ms,
                "resource_pack_pop",
                json!({ "phase": "configuration", "id": p.id.map(|id| id.to_string()) }),
            ),
            _ => {}
        }
    }
}

fn game_packets(mut packets: MessageReader<ReceiveGamePacketEvent>, recorder: Res<Recorder>) {
    let mut log = recorder.log.lock().unwrap();
    // One frame's packets share their time: what a server sends at once is one change.
    let ms = log.now();
    for ReceiveGamePacketEvent { packet, .. } in packets.read() {
        if recorder.is_cut() {
            return;
        }
        *log.received
            .entry(format!("play/{}", packet.name()))
            .or_default() += 1;
        if matches!(packet.as_ref(), ClientboundGamePacket::Login(_)) {
            recorder
                .progress
                .lock()
                .unwrap()
                .joined
                .get_or_insert_with(Instant::now);
        }
        game_packet(&mut log, ms, packet);
    }
    // Those come after the moment's others, whose order among them isn't known.
    for packet in std::mem::take(&mut *REPAIRED.lock().unwrap()) {
        if recorder.is_cut() {
            return;
        }
        game_packet(&mut log, ms, &packet);
    }
}

fn game_packet(log: &mut Log, ms: u64, packet: &ClientboundGamePacket) {
    match packet {
        // A login, and a server's return to the configuration phase, start the HUD anew.
        ClientboundGamePacket::Login(_) => log.write(ms, "phase", json!({ "now": "play" })),
        ClientboundGamePacket::StartConfiguration(_) => {
            log.write(ms, "phase", json!({ "now": "configuration" }));
        }
        ClientboundGamePacket::SetObjective(p) => {
            let (method, shown) = match &p.method {
                c_set_objective::Method::Add { display_name, render_type, number_format } => {
                    ("add", Some((display_name, render_type, number_format)))
                }
                c_set_objective::Method::Change { display_name, render_type, number_format } => {
                    ("change", Some((display_name, render_type, number_format)))
                }
                c_set_objective::Method::Remove => ("remove", None),
            };
            let mut fields = json!({ "objective": p.objective_name, "method": method });
            if let Some((display_name, render_type, format)) = shown {
                fields["display_name"] = component(display_name);
                fields["render_type"] = json!(render_type.to_string());
                fields["number_format"] = number_format(format.as_ref());
            }
            log.write(ms, "objective", fields);
        }
        ClientboundGamePacket::SetDisplayObjective(p) => log.write(
            ms,
            "display_slot",
            json!({ "slot": format!("{:?}", p.slot), "objective": p.objective_name }),
        ),
        ClientboundGamePacket::SetScore(p) => log.write(
            ms,
            "score",
            json!({ "owner": p.owner, "objective": p.objective_name,
                // azalea reads vanilla's signed number as an unsigned one.
                "value": p.score.cast_signed(), "display_name": optional(p.display.as_ref()),
                "number_format": number_format(p.number_format.as_ref()) }),
        ),
        ClientboundGamePacket::ResetScore(p) => log.write(
            ms,
            "score_reset",
            json!({ "owner": p.owner, "objective": p.objective_name }),
        ),
        ClientboundGamePacket::SetPlayerTeam(p) => {
            let (method, shown, members) = match &p.method {
                c_set_player_team::Method::Add((shown, members)) => ("add", Some(shown), Some(members)),
                c_set_player_team::Method::Remove => ("remove", None, None),
                c_set_player_team::Method::Change(shown) => ("change", Some(shown), None),
                c_set_player_team::Method::Join(members) => ("join", None, Some(members)),
                c_set_player_team::Method::Leave(members) => ("leave", None, Some(members)),
            };
            let mut fields = json!({ "team": p.name, "method": method });
            if let Some(shown) = shown {
                fields["display_name"] = component(&shown.display_name);
                fields["prefix"] = component(&shown.player_prefix);
                fields["suffix"] = component(&shown.player_suffix);
                fields["color"] = json!(shown.color.map(|color| color.name()));
                fields["name_tags"] = json!(format!("{:?}", shown.nametag_visibility));
                fields["collision"] = json!(format!("{:?}", shown.collision_rule));
                fields["options"] = json!(shown.options);
            }
            if let Some(members) = members {
                fields["members"] = json!(members);
            }
            log.write(ms, "team", fields);
        }
        ClientboundGamePacket::SetActionBarText(p) => log.write(
            ms,
            "action_bar",
            json!({ "packet": packet.name(), "content": component(&p.text) }),
        ),
        // The one chat packet that isn't chat: with this flag its text is the action bar's.
        ClientboundGamePacket::SystemChat(p) if p.overlay => log.write(
            ms,
            "action_bar",
            json!({ "packet": format!("{} (overlay)", packet.name()), "content": component(&p.content) }),
        ),
        ClientboundGamePacket::BossEvent(p) => {
            let mut fields = json!({ "bar": p.id.to_string() });
            let style = |style: &azalea::protocol::packets::game::c_boss_event::Style| {
                json!(format!("{:?}, {:?}", style.color, style.overlay))
            };
            let operation = match &p.operation {
                Operation::Add(add) => {
                    fields["name"] = component(&add.name);
                    fields["progress"] = json!(add.progress);
                    fields["style"] = style(&add.style);
                    "add"
                }
                Operation::Remove => "remove",
                Operation::UpdateProgress(progress) => {
                    fields["progress"] = json!(progress);
                    "progress"
                }
                Operation::UpdateName(name) => {
                    fields["name"] = component(name);
                    "name"
                }
                Operation::UpdateStyle(new) => {
                    fields["style"] = style(new);
                    "style"
                }
                Operation::UpdateProperties(_) => "properties",
            };
            fields["operation"] = json!(operation);
            log.write(ms, "boss_bar", fields);
        }
        ClientboundGamePacket::TabList(p) => log.write(
            ms,
            "tab_list",
            json!({ "header": component(&p.header), "footer": component(&p.footer) }),
        ),
        ClientboundGamePacket::PlayerInfoUpdate(p) => players(log, ms, p),
        ClientboundGamePacket::PlayerInfoRemove(p) => {
            for id in &p.profile_ids {
                if let Some(name) = log.names.remove(&id.to_string()) {
                    log.write(ms, "player", json!({ "name": name, "removed": true }));
                }
            }
        }
        ClientboundGamePacket::ResourcePackPush(p) => log.write(
            ms,
            "resource_pack_push",
            json!({ "phase": "play", "id": p.id.to_string(), "url": p.url, "hash": p.hash,
                "required": p.required, "prompt": optional(p.prompt.as_ref()) }),
        ),
        ClientboundGamePacket::ResourcePackPop(p) => log.write(
            ms,
            "resource_pack_pop",
            json!({ "phase": "play", "id": p.id.map(|id| id.to_string()) }),
        ),
        _ => {}
    }
}

/// The tab list's entries: a name, and what of it is part of the question. Never the profile's
/// properties or its chat session, and not its latency.
fn players(log: &mut Log, ms: u64, p: &ClientboundPlayerInfoUpdate) {
    for entry in &p.entries {
        let id = entry.profile.uuid.to_string();
        let mut fields = Map::new();
        if p.actions.add_player {
            log.names.insert(id.clone(), entry.profile.name.clone());
            fields.insert("added".to_owned(), json!(true));
        }
        if p.actions.update_listed {
            fields.insert("listed".to_owned(), json!(entry.listed));
        }
        if p.actions.update_display_name {
            fields.insert(
                "display_name".to_owned(),
                optional(entry.display_name.as_deref()),
            );
        }
        if p.actions.update_list_order {
            fields.insert("list_order".to_owned(), json!(entry.list_order));
        }
        if fields.is_empty() {
            continue;
        }
        fields.insert("name".to_owned(), json!(log.names.get(&id)));
        log.write(ms, "player", Value::Object(fields));
    }
}

fn endings(
    mut disconnects: MessageReader<DisconnectEvent>,
    mut failures: MessageReader<ConnectionFailedEvent>,
    recorder: Res<Recorder>,
) {
    let mut progress = recorder.progress.lock().unwrap();
    for failure in failures.read() {
        let ConnectionError::Io(error) = failure.error.as_ref();
        progress
            .ended
            .get_or_insert(Ended::NoConnection(error.kind().to_string()));
    }
    for disconnect in disconnects.read() {
        if let Some(reason) = disconnect.reason.as_ref().map(component) {
            let mut log = recorder.log.lock().unwrap();
            let ms = log.now();
            log.write(ms, "kick", json!({ "reason": reason }));
        }
        progress
            .ended
            .get_or_insert(Ended::Kicked(disconnect.reason.is_some()));
    }
}

/// What goes out is counted by type, so a log shows that the tool sent no chat and no command,
/// and a resource pack's answers are written.
fn sent_config(sent: On<SendConfigPacketEvent>, recorder: Res<Recorder>) {
    let mut log = recorder.log.lock().unwrap();
    *log.sent
        .entry(format!("configuration/{}", sent.packet.name()))
        .or_default() += 1;
    if let ServerboundConfigPacket::ResourcePack(answer) = &sent.packet {
        let ms = log.now();
        log.write(
            ms,
            "resource_pack_answer",
            json!({ "phase": "configuration",
            "id": answer.id.to_string(), "action": format!("{:?}", answer.action) }),
        );
    }
}

fn sent_game(sent: On<SendGamePacketEvent>, recorder: Res<Recorder>) {
    let mut log = recorder.log.lock().unwrap();
    *log.sent
        .entry(format!("play/{}", sent.packet.name()))
        .or_default() += 1;
    if let ServerboundGamePacket::ResourcePack(answer) = &sent.packet {
        let ms = log.now();
        log.write(
            ms,
            "resource_pack_answer",
            json!({ "phase": "play",
            "id": answer.id.to_string(), "action": format!("{:?}", answer.action) }),
        );
    }
}

#[cfg(test)]
mod tests {
    use std::io::Cursor;

    use azalea::{
        buf::Ctx,
        protocol::{
            packets::game::{ClientboundSetActionBarText, ClientboundSystemChat},
            read::deserialize_packet,
        },
    };

    use super::*;
    use crate::repair::{
        repair,
        tests::{shadowed, style},
    };

    fn logged(packets: &[ClientboundGamePacket]) -> String {
        let name = format!("s5-hud-test-{}-{:p}", std::process::id(), packets.as_ptr());
        let path = std::env::temp_dir().join(name);
        let mut log = Log::new(File::create(&path).unwrap());
        for packet in packets {
            game_packet(&mut log, 1, packet);
        }
        log.file.flush().unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        std::fs::remove_file(&path).unwrap();
        text
    }

    fn repaired(name: &str, packet: &[u8]) -> ClientboundGamePacket {
        let packet = repair(name, packet).unwrap();
        deserialize_packet(Ctx::default(), &mut Cursor::new(&packet)).unwrap()
    }

    /// As the user's run found them: a line whose text is its team's, each part with a dark shadow,
    /// and a blank number.
    #[test]
    fn a_line_of_a_team_with_shadows_is_in_the_summary() {
        let text = |text| shadowed(text, -16_777_216);
        let objective = [b"m\x03hud\x00".as_slice(), &text("Title"), b"\x00\x01\x00"].concat();
        let team = [
            b"p\x01t\x00".as_slice(),
            &text("t"),
            &text("Label "),
            &text("123,45M"),
            b"\x00\x00\x00\x03\x01\x01o",
        ]
        .concat();
        let slot = b"e\x01\x03hud".as_slice();
        let log = logged(&[
            repaired("set_objective", &objective),
            deserialize_packet(Ctx::default(), &mut Cursor::new(slot)).unwrap(),
            repaired("set_score", b"q\x01o\x03hud\x05\x00\x00"),
            repaired("set_player_team", &team),
        ]);
        let records: Vec<Value> = log
            .lines()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect();
        let redactor = crate::summary::redactor(&records, "AfkBot1", "mc.example.com");

        let summary = crate::summary::write(&records, "AfkBot1", &redactor, 0);

        let line = "team prefix `Label ` + entry name `o` + team suffix `000,00M` + no number";
        assert!(summary.contains(line), "{summary}");
        assert!(summary.contains("  - `Title`"), "{summary}");
    }

    #[test]
    fn a_shadows_colour_is_logged_as_the_server_sent_it() {
        let mut wrong = Vec::new();
        for color in [0x3f00_0000, i32::MAX, -16_777_216, -1] {
            // A score with a display name, and its number in a style: both have the colour.
            let (name, style) = (shadowed("Label", color), style(color));
            let packet = [
                b"q\x01a\x03hud\x05\x01".as_slice(),
                &name,
                b"\x01\x01",
                &style,
            ]
            .concat();

            let log = logged(&[repaired("set_score", &packet)]);

            if log.matches(&format!("\"shadow_color\":{color}")).count() != 2 {
                wrong.push(format!("{color}: {log}"));
            }
        }
        assert!(wrong.is_empty(), "{wrong:#?}");
    }

    /// The tool's other thread writes the end while azalea's still has packets to record.
    #[test]
    fn nothing_is_recorded_once_the_tool_ends_without_azalea() {
        let path = std::env::temp_dir().join(format!("s5-hud-cut-{}", std::process::id()));
        let log = Arc::new(Mutex::new(Log::new(File::create(&path).unwrap())));
        let mut app = App::new();
        app.add_message::<ReceiveConfigPacketEvent>()
            .add_message::<ReceiveGamePacketEvent>()
            .add_message::<DisconnectEvent>()
            .add_message::<ConnectionFailedEvent>()
            .add_plugins(RecordPlugin {
                log: Arc::clone(&log),
                progress: Arc::new(Mutex::new(Progress {
                    cut: true,
                    ..Progress::default()
                })),
            });
        let bar = ClientboundSetActionBarText {
            text: "words".into(),
        };
        app.world_mut().write_message(ReceiveGamePacketEvent {
            entity: Entity::PLACEHOLDER,
            packet: Arc::new(ClientboundGamePacket::SetActionBarText(bar)),
        });

        app.update();
        let mut log = log.lock().unwrap();
        log.finish("it left after its time", &BTreeMap::new());
        log.write(1, "late", json!({}));
        log.file.flush().unwrap();

        let text = std::fs::read_to_string(&path).unwrap();
        std::fs::remove_file(&path).unwrap();
        let types: Vec<Value> = text
            .lines()
            .map(|line| serde_json::from_str::<Value>(line).unwrap()["type"].clone())
            .collect();
        assert_eq!(types, ["start", "end"]);
    }

    /// The harness has no command that sends the action bar as a chat packet, and nothing else
    /// here shows that chat stays out.
    #[test]
    fn a_chat_packet_is_logged_only_when_its_text_is_the_action_bars() {
        let chat = |overlay| {
            logged(&[ClientboundGamePacket::SystemChat(ClientboundSystemChat {
                content: "words".into(),
                overlay,
            })])
        };
        assert!(chat(true).contains("action_bar") && chat(true).contains("words"));
        assert!(!chat(false).contains("words"));
        let bar = ClientboundSetActionBarText {
            text: "words".into(),
        };
        assert!(logged(&[ClientboundGamePacket::SetActionBarText(bar)]).contains("words"));
    }
}
