//! The summary: what the raw log says, with every value, name and address taken out.

use std::{
    collections::{BTreeMap, BTreeSet, HashMap},
    fmt::Write as _,
};

use serde_json::Value;

use crate::{
    faults::UNNAMED,
    text::{Piece, Pieces, Redactor, flatten, flatten_name, plain},
};

/// At most this many shapes of one text are listed.
const MAX_SHAPES: usize = 40;
/// Vanilla draws at most this many lines.
const MAX_LINES: usize = 15;
/// A line whose score's owner went away and came back under another name within this time, at
/// the same score, is the same line: many servers write a line's text into the owner.
const SAME_LINE_MS: u64 = 1_000;

struct Objective {
    title: Pieces,
    format: Value,
}

struct Score {
    value: i64,
    display_name: Value,
    format: Value,
}

#[derive(Default)]
struct Team {
    prefix: Pieces,
    suffix: Pieces,
    color: Option<String>,
}

/// The scoreboard as a vanilla client keeps it.
#[derive(Default)]
struct Board {
    objectives: BTreeMap<String, Objective>,
    slots: BTreeMap<String, String>,
    /// By objective, then owner.
    scores: BTreeMap<String, BTreeMap<String, Score>>,
    teams: HashMap<String, Team>,
    team_of: HashMap<String, String>,
}

/// One line of the sidebar as it's drawn.
struct Line {
    owner: String,
    value: i64,
    /// Where each part's text sits, and the part. A part without visible text is left out.
    parts: Vec<(String, Pieces)>,
}

struct Sidebar {
    slot: String,
    objective: String,
    title: Pieces,
    lines: Vec<Line>,
}

fn string(record: &Value, key: &str) -> String {
    record[key].as_str().unwrap_or_default().to_owned()
}

/// The pieces of a component the raw log holds (`{"component": …, "text": …}`).
fn pieces(logged: &Value) -> Pieces {
    flatten(&logged["component"])
}

impl Board {
    fn apply(&mut self, record: &Value) -> bool {
        match record["type"].as_str().unwrap_or_default() {
            "phase" => *self = Self::default(),
            "objective" => {
                let name = string(record, "objective");
                if record["method"] == "remove" {
                    self.objectives.remove(&name);
                    self.scores.remove(&name);
                    self.slots.retain(|_, shown| *shown != name);
                } else {
                    let title = pieces(&record["display_name"]);
                    let format = record["number_format"].clone();
                    self.objectives.insert(name, Objective { title, format });
                }
            }
            "display_slot" => {
                let objective = string(record, "objective");
                if objective.is_empty() {
                    self.slots.remove(&string(record, "slot"));
                } else {
                    self.slots.insert(string(record, "slot"), objective);
                }
            }
            "score" => {
                let score = Score {
                    value: record["value"].as_i64().unwrap_or_default(),
                    display_name: record["display_name"].clone(),
                    format: record["number_format"].clone(),
                };
                self.scores
                    .entry(string(record, "objective"))
                    .or_default()
                    .insert(string(record, "owner"), score);
            }
            "score_reset" => {
                let owner = string(record, "owner");
                match record["objective"].as_str() {
                    Some(objective) => {
                        if let Some(scores) = self.scores.get_mut(objective) {
                            scores.remove(&owner);
                        }
                    }
                    None => {
                        for scores in self.scores.values_mut() {
                            scores.remove(&owner);
                        }
                    }
                }
            }
            "team" => self.team(record),
            _ => return false,
        }
        true
    }

    fn team(&mut self, record: &Value) {
        let name = string(record, "team");
        let method = record["method"].as_str().unwrap_or_default();
        if method == "remove" {
            self.teams.remove(&name);
            self.team_of.retain(|_, team| *team != name);
            return;
        }
        if method == "add" || method == "change" {
            let team = self.teams.entry(name.clone()).or_default();
            team.prefix = pieces(&record["prefix"]);
            team.suffix = pieces(&record["suffix"]);
            team.color = record["color"].as_str().map(str::to_owned);
        }
        for member in record["members"].as_array().into_iter().flatten() {
            let member = member.as_str().unwrap_or_default();
            if method == "leave" {
                if self.team_of.get(member) == Some(&name) {
                    self.team_of.remove(member);
                }
            } else {
                self.team_of.insert(member.to_owned(), name.clone());
            }
        }
    }

    /// The sidebar as vanilla draws it for the player `me`: the slot of their team's colour if
    /// it holds an objective, else the plain one; the highest scores first, then by owner;
    /// owners that begin with `#` hidden.
    fn sidebar(&self, me: &str) -> Option<Sidebar> {
        let color = self
            .team_of
            .get(me)
            .and_then(|team| self.teams.get(team)?.color.as_deref());
        let own_slot = color.map(|color| {
            let words = color
                .split('_')
                .map(|word| word[..1].to_uppercase() + &word[1..]);
            format!("Team{}", words.collect::<String>())
        });
        let shown = |slot: String| {
            let objective = self.slots.get(&slot)?;
            Some((slot, objective.clone(), self.objectives.get(objective)?))
        };
        let (slot, name, objective) = own_slot
            .and_then(shown)
            .or_else(|| shown("Sidebar".to_owned()))?;
        let mut scores: Vec<(&String, &Score)> = self
            .scores
            .get(&name)
            .into_iter()
            .flatten()
            .filter(|(owner, _)| !owner.starts_with('#'))
            .collect();
        scores.sort_by_key(|(owner, score)| (std::cmp::Reverse(score.value), owner.to_lowercase()));
        let lines = scores
            .into_iter()
            .take(MAX_LINES)
            .map(|(owner, score)| self.line(owner, score, &objective.format))
            .collect();
        Some(Sidebar {
            slot,
            objective: name,
            title: objective.title.clone(),
            lines,
        })
    }

    fn line(&self, owner: &str, score: &Score, objectives_format: &Value) -> Line {
        let team = self
            .team_of
            .get(owner)
            .and_then(|team| self.teams.get(team));
        let mut parts = Vec::new();
        if let Some(team) = team {
            parts.push(("team prefix".to_owned(), team.prefix.clone()));
        }
        parts.push(if score.display_name.is_null() {
            ("entry name".to_owned(), flatten_name(owner))
        } else {
            ("entry display name".to_owned(), pieces(&score.display_name))
        });
        if let Some(team) = team {
            parts.push(("team suffix".to_owned(), team.suffix.clone()));
        }
        let (format, whose) = if !score.format.is_null() {
            (&score.format, "the entry's own")
        } else {
            (objectives_format, "the objective's")
        };
        let number = || flatten_name(&score.value.to_string());
        parts.push(match format["kind"].as_str() {
            Some("blank") => (format!("number, blank ({whose})"), Vec::new()),
            Some("fixed") => (format!("number, fixed ({whose})"), pieces(&format["value"])),
            Some("styled") => {
                let font = format["style"]["font"].as_str().map(std::rc::Rc::from);
                let styled = number()
                    .into_iter()
                    .map(|piece| Piece {
                        font: font.clone(),
                        ..piece
                    })
                    .collect();
                (format!("number, styled ({whose})"), styled)
            }
            _ => ("number, the score itself (no format)".to_owned(), number()),
        });
        // A blank number says how the line is built, so it stays.
        parts.retain(|(place, text)| !text.is_empty() || place.contains("blank"));
        Line {
            owner: owner.to_owned(),
            value: score.value,
            parts,
        }
    }
}

/// One text over time: a line, a title, a boss bar's name.
#[derive(Default)]
struct Track {
    parts: Vec<(String, Pieces)>,
    first_ms: u64,
    sets: u64,
    changes: Vec<u64>,
    places: Vec<String>,
    shapes: Vec<String>,
    /// A sidebar line's score, and when the line went away.
    value: i64,
    gone_ms: Option<u64>,
}

impl Track {
    /// Takes the text as it is at `ms`. A change is one of the text a player sees, not of its
    /// colour alone.
    fn set(&mut self, ms: u64, parts: Vec<(String, Pieces)>, redactor: &Redactor) {
        if self.sets > 0 && self.parts == parts {
            // As at most lines whenever one of them changes: searching them again takes seconds.
            self.sets += 1;
            return;
        }
        let text = |parts: &[(String, Pieces)]| {
            parts
                .iter()
                .map(|(_, text)| plain(text))
                .collect::<Vec<_>>()
                .join("\n")
        };
        if self.sets == 0 {
            self.first_ms = ms;
        } else if text(&self.parts) != text(&parts) {
            self.changes.push(ms);
        }
        self.sets += 1;
        self.parts = parts;
        for (place, _) in &self.parts {
            if !self.places.contains(place) {
                self.places.push(place.clone());
            }
        }
        let shape = self.shape(redactor);
        if !self.shapes.contains(&shape) {
            self.shapes.push(shape);
        }
    }

    /// The parts before the number are searched as the one text they're drawn as, and the number
    /// apart from them: vanilla draws it at the line's other end, so its digits belong to no name
    /// and no address.
    fn shape(&self, redactor: &Redactor) -> String {
        let parts: Vec<&[Piece]> = self.parts.iter().map(|(_, text)| text.as_slice()).collect();
        let number = self
            .parts
            .iter()
            .position(|(place, _)| place.starts_with("number"));
        let (text, number) = parts.split_at(number.unwrap_or(parts.len()));
        let mut shapes = redactor.shapes(text);
        shapes.extend(redactor.shapes(number));
        if let [shape] = shapes.as_slice() {
            return format!("`{shape}`");
        }
        self.parts
            .iter()
            .zip(shapes)
            .map(|((place, text), shape)| {
                if text.is_empty() {
                    return "no number".to_owned();
                }
                let place = place.split(['(', ',']).next().unwrap_or(place).trim();
                if shape.is_empty() {
                    // All of it belongs to a name or an address that began earlier.
                    return format!("{place} (in the part before)");
                }
                format!("{place} `{shape}`")
            })
            .collect::<Vec<_>>()
            .join(" + ")
    }

    fn write(&self, out: &mut String, what: &str) {
        let _ = writeln!(out, "- **Changed** {}.", self.changed());
        let _ = writeln!(out, "- **{what}**");
        for shape in self.shapes.iter().take(MAX_SHAPES) {
            let _ = writeln!(out, "  - {shape}");
        }
        if self.shapes.len() > MAX_SHAPES {
            let _ = writeln!(out, "  - … and {} more", self.shapes.len() - MAX_SHAPES);
        }
    }

    fn changed(&self) -> String {
        let mut gaps: Vec<u64> = self
            .changes
            .windows(2)
            .map(|pair| pair[1] - pair[0])
            .collect();
        gaps.sort_unstable();
        let times = match self.changes.len() {
            0 => return "never".to_owned(),
            1 => "once".to_owned(),
            times => format!("{times} times"),
        };
        match (gaps.first(), gaps.get(gaps.len() / 2), gaps.last()) {
            (Some(least), Some(median), Some(most)) => {
                format!("{times}, {median} ms apart (median; {least} to {most} ms)")
            }
            _ => times,
        }
    }
}

/// The sidebar's lines over time.
#[derive(Default)]
struct Lines {
    /// By the score's owner, the line it is.
    current: HashMap<String, usize>,
    lines: Vec<Track>,
    /// The lines as they stand, from the top.
    order: Vec<usize>,
}

impl Lines {
    fn update(&mut self, ms: u64, lines: Vec<Line>, redactor: &Redactor) {
        let owners: BTreeSet<&String> = lines.iter().map(|line| &line.owner).collect();
        self.current.retain(|owner, index| {
            let stays = owners.contains(owner);
            if !stays {
                self.lines[*index].gone_ms = Some(ms);
            }
            stays
        });
        self.order.clear();
        for line in lines {
            let index = self.current.get(&line.owner).copied().unwrap_or_else(|| {
                let same = self.lines.iter().position(|old| {
                    old.value == line.value
                        && old
                            .gone_ms
                            .is_some_and(|gone| ms.saturating_sub(gone) <= SAME_LINE_MS)
                });
                let index = same.unwrap_or_else(|| {
                    self.lines.push(Track::default());
                    self.lines.len() - 1
                });
                self.current.insert(line.owner.clone(), index);
                index
            });
            let track = &mut self.lines[index];
            track.gone_ms = None;
            track.value = line.value;
            track.set(ms, line.parts, redactor);
            self.order.push(index);
        }
    }
}

#[derive(Default)]
struct BossBar {
    name: Track,
    progress: u64,
    styles: BTreeSet<String>,
    removed: bool,
}

#[derive(Default)]
struct Player {
    listed: bool,
    display_name: Option<String>,
    ordered: bool,
}

/// What the summary of `records` must never show, for the account `me` on `host`.
pub fn redactor(records: &[Value], me: &str, host: &str) -> Redactor {
    let players = || records.iter().filter(|record| record["type"] == "player");
    let names = players().filter_map(|record| record["name"].as_str());
    let shown = players().map(|record| pieces(&record["display_name"]));
    Redactor::new(me, host, names).with_words_of(shown)
}

/// The words the server kicked with, as the terminal and the summary may show them.
pub fn kicks(records: &[Value], redactor: &Redactor) -> Vec<String> {
    records
        .iter()
        .filter(|record| record["type"] == "kick")
        .map(|record| redactor.shape(&pieces(&record["reason"])))
        .collect()
}

/// The summary of `records`, the raw log's lines.
#[expect(
    clippy::too_many_lines,
    reason = "a spike's one report, read from top to bottom"
)]
pub fn write(records: &[Value], me: &str, redactor: &Redactor, bytes: u64) -> String {
    let one = |place: &str, text: Pieces| vec![(place.to_owned(), text)];
    let mut board = Board::default();
    let mut titles: BTreeMap<String, Track> = BTreeMap::new();
    let mut slots: BTreeSet<(String, String)> = BTreeSet::new();
    let mut lines = Lines::default();
    let mut sidebar_from = String::new();
    let mut action_bar = Track::default();
    let mut bars: Vec<(String, BossBar)> = Vec::new();
    let (mut header, mut footer) = (Track::default(), Track::default());
    let mut players: BTreeMap<String, Player> = BTreeMap::new();
    let mut display_names: BTreeMap<String, u64> = BTreeMap::new();
    let mut packs = String::new();
    let mut entered = None;
    // Whether a record of the moment at hand touched the scoreboard.
    let mut changed = false;

    for (at, record) in records.iter().enumerate() {
        let ms = record["ms"].as_u64().unwrap_or_default();
        changed |= board.apply(record);
        match record["type"].as_str().unwrap_or_default() {
            "phase" => {
                if record["now"] == "play" {
                    entered.get_or_insert(ms);
                }
            }
            "display_slot" => {
                slots.insert((
                    string(record, "slot"),
                    redactor.name_shape(&string(record, "objective")),
                ));
            }
            "action_bar" => {
                action_bar.set(
                    ms,
                    one(&string(record, "packet"), pieces(&record["content"])),
                    redactor,
                );
            }
            "boss_bar" => {
                let id = string(record, "bar");
                let index = bars
                    .iter()
                    .rposition(|(known, bar)| *known == id && !bar.removed);
                let index = index.unwrap_or_else(|| {
                    bars.push((id, BossBar::default()));
                    bars.len() - 1
                });
                let bar = &mut bars[index].1;
                if !record["name"].is_null() {
                    bar.name
                        .set(ms, one("name", pieces(&record["name"])), redactor);
                }
                if let Some(style) = record["style"].as_str() {
                    bar.styles.insert(style.to_owned());
                }
                match record["operation"].as_str() {
                    Some("progress") => bar.progress += 1,
                    Some("remove") => bar.removed = true,
                    _ => {}
                }
            }
            "tab_list" => {
                header.set(ms, one("header", pieces(&record["header"])), redactor);
                footer.set(ms, one("footer", pieces(&record["footer"])), redactor);
            }
            "player" => {
                let player = players.entry(string(record, "name")).or_default();
                if let Some(listed) = record["listed"].as_bool() {
                    player.listed = listed;
                }
                if record["removed"] == true {
                    player.listed = false;
                }
                player.ordered |= record["list_order"]
                    .as_i64()
                    .is_some_and(|order| order != 0);
                if let Some(name) = record.get("display_name") {
                    player.display_name =
                        (!name.is_null()).then(|| redactor.words_shape(&pieces(name)));
                    if let Some(shape) = &player.display_name {
                        *display_names.entry(shape.clone()).or_default() += 1;
                    }
                }
            }
            "resource_pack_push" => {
                let _ = writeln!(
                    packs,
                    "- Pushed in the {} phase: required: {}, prompt: {}.",
                    string(record, "phase"),
                    record["required"],
                    if record["prompt"].is_null() {
                        "none".to_owned()
                    } else {
                        format!("`{}`", redactor.shape(&pieces(&record["prompt"])))
                    }
                );
            }
            "resource_pack_answer" => {
                let _ = writeln!(packs, "  - Answered: {}.", string(record, "action"));
            }
            "resource_pack_pop" => packs.push_str("- One or all taken away again.\n"),
            _ => {}
        }
        // One frame's packets are one change: they share their time.
        let frame_ends = records
            .get(at + 1)
            .is_none_or(|next| next["ms"] != record["ms"]);
        if frame_ends && std::mem::take(&mut changed) {
            if let Some(sidebar) = board.sidebar(me) {
                sidebar_from = format!(
                    "the objective `{}` in the slot {}",
                    redactor.name_shape(&sidebar.objective),
                    sidebar.slot
                );
                titles.entry(sidebar.objective).or_default().set(
                    ms,
                    one("title", sidebar.title),
                    redactor,
                );
                lines.update(ms, sidebar.lines, redactor);
            } else {
                lines.update(ms, Vec::new(), redactor);
            }
        }
    }

    let end = records
        .iter()
        .rfind(|record| record["type"] == "end")
        .unwrap_or(&Value::Null);
    let end_ms = end["ms"].as_u64().unwrap_or_default();
    let seconds = end_ms.saturating_sub(entered.unwrap_or(end_ms)) as f64 / 1000.0;
    let minutes = (seconds / 60.0).max(1.0 / 60.0);
    let mut out = String::from("# What a server sends for its HUD\n\n");
    if names_are_missing(records, end) {
        out.push_str(NAMES_MISSING);
    }
    out.push_str(HEAD);
    let _ = writeln!(out, "## The run\n");
    let _ = writeln!(
        out,
        "- In the world for {seconds:.0} s; the end: {}.",
        string(end, "reason")
    );
    let _ = writeln!(
        out,
        "- The raw log: {} records, {bytes} bytes; {:.0} records and {:.0} bytes a minute.",
        records.len(),
        records.len() as f64 / minutes,
        bytes as f64 / minutes
    );
    if end["cut"] == true {
        out.push_str("- **The raw log reached its largest size and was cut.**\n");
    }
    for words in kicks(records, redactor) {
        let _ = writeln!(out, "- The server's reason: `{words}`.");
    }
    unreadable(&mut out, end);

    out.push_str("\n## The sidebar\n\n");
    if lines.lines.is_empty() {
        out.push_str("No line was ever shown in it.\n");
    } else {
        let _ = writeln!(out, "Last shown: {sidebar_from}.");
    }
    if !slots.is_empty() {
        let slots: Vec<String> = slots
            .iter()
            .map(|(slot, objective)| format!("{slot}: `{objective}`"))
            .collect();
        let _ = writeln!(
            out,
            "\nEvery slot that was set (an empty name clears it): {}.",
            slots.join("; ")
        );
    }
    for title in titles.values() {
        out.push_str("\n### A title (the objective's display name)\n\n");
        title.write(&mut out, "Its shapes");
    }
    for (place, index) in lines.order.iter().enumerate() {
        let line = &lines.lines[*index];
        let _ = writeln!(out, "\n### Line {}\n", place + 1);
        line_text(&mut out, line, redactor);
    }
    for line in lines.lines.iter().filter(|line| line.gone_ms.is_some()) {
        let shown = line
            .gone_ms
            .unwrap_or_default()
            .saturating_sub(line.first_ms);
        let _ = writeln!(
            out,
            "\n### A line that was gone at the end (there for {shown} ms)\n"
        );
        line_text(&mut out, line, redactor);
    }

    out.push_str("\n## The action bar\n\n");
    if action_bar.sets == 0 {
        out.push_str("Never set.\n");
    } else {
        let packets: Vec<&str> = action_bar.places.iter().map(String::as_str).collect();
        let _ = writeln!(
            out,
            "- **Set** {} times, by: {}.",
            action_bar.sets,
            packets.join(", ")
        );
        action_bar.write(&mut out, "Its shapes");
    }

    out.push_str("\n## The boss bars\n");
    if bars.is_empty() {
        out.push_str("\nNone.\n");
    }
    for (place, (_, bar)) in bars.iter().enumerate() {
        let _ = writeln!(
            out,
            "\n### Boss bar {}{}\n",
            place + 1,
            if bar.removed { " (removed)" } else { "" }
        );
        let styles: Vec<&str> = bar.styles.iter().map(String::as_str).collect();
        let _ = writeln!(out, "- **Colour and notches:** {}.", styles.join("; "));
        let _ = writeln!(out, "- **Its progress moved** {} times.", bar.progress);
        bar.name.write(&mut out, "Its name's shapes");
    }

    out.push_str("\n## The tab list\n");
    for (what, track) in [("header", &header), ("footer", &footer)] {
        let _ = writeln!(out, "\n### Its {what}\n");
        if track.sets == 0 {
            out.push_str("Never set.\n");
        } else {
            track.write(&mut out, "Its shapes");
        }
    }
    let listed = players.values().filter(|player| player.listed).count();
    let named = players
        .values()
        .filter(|player| player.display_name.is_some())
        .count();
    let ordered = players.values().filter(|player| player.ordered).count();
    let _ = writeln!(
        out,
        "\n### Its entries\n\n- {} players in all, {listed} listed at the end; {named} with a display name, {ordered} with a list order.",
        players.len()
    );
    if !display_names.is_empty() {
        out.push_str("- **The display names' shapes** (how often each was set):\n");
        for (shape, times) in display_names.iter().take(MAX_SHAPES) {
            let _ = writeln!(out, "  - `{shape}` ({times})");
        }
        if display_names.len() > MAX_SHAPES {
            let _ = writeln!(out, "  - … and {} more", display_names.len() - MAX_SHAPES);
        }
    }

    out.push_str("\n## Resource packs\n\n");
    out.push_str(if packs.is_empty() {
        "None pushed.\n"
    } else {
        &packs
    });

    let _ = writeln!(
        out,
        "\n## Packets\n\n- **Received:** {}.",
        counts(&end["received"])
    );
    let _ = writeln!(out, "- **Sent:** {}.", counts(&end["sent"]));
    out
}

fn line_text(out: &mut String, line: &Track, redactor: &Redactor) {
    let places: Vec<&str> = line.places.iter().map(String::as_str).collect();
    let _ = writeln!(out, "- **Its text sits in:** {}.", places.join("; "));
    let _ = writeln!(out, "- **Its shape:** {}", line.shape(redactor));
    line.write(out, "Every shape it took");
}

fn counts(counts: &Value) -> String {
    let counts = counts.as_object().into_iter().flatten();
    counts
        .map(|(name, times)| format!("{name} {times}"))
        .collect::<Vec<_>>()
        .join(", ")
}

/// The packets azalea couldn't read, and why as a kind: words of `faults` alone, none of the
/// server's.
fn unreadable(out: &mut String, end: &Value) {
    let faults = end["unreadable"].as_array().map_or(&[][..], Vec::as_slice);
    if faults.is_empty() {
        return;
    }
    out.push_str(
        "- **Packets azalea couldn't read.** What this tool repaired of the HUD's and the tab \
         list's is in here all the same. Any other of them is missing.\n\n  \
         | Packet | Why | At | How often | Repaired |\n  |---|---|---|---:|---:|\n",
    );
    for fault in faults {
        let _ = writeln!(
            out,
            "  | {} | {} | {} | {} | {} |",
            string(fault, "packet"),
            string(fault, "kind"),
            string(fault, "field"),
            fault["times"],
            fault["repaired"]
        );
    }
}

/// Whether a name of the tab list can be missing: in a packet that stayed unreadable (one whose
/// name isn't known, too), in a record that is lost, or behind the raw log's end.
fn names_are_missing(records: &[Value], end: &Value) -> bool {
    let faults = end["unreadable"].as_array().into_iter().flatten();
    faults
        .filter(|fault| fault["packet"] == "player_info_update" || fault["packet"] == UNNAMED)
        .any(|fault| fault["times"] != fault["repaired"])
        || end["cut"] == true
        || records.iter().any(|record| record["type"] == "lost")
}

const NAMES_MISSING: &str = "\
**The tab list's names aren't all known: some of what held them couldn't be read. So other players'
names may stand in here in clear: look for them in every line.**

";

const HEAD: &str = "\
**Read this before you share it.** It was made from the raw log, which stays on your PC and is
never to be shared. What was replaced here:

- every digit by `0` (one of another script or form by `[U+digit]`);
- your account's name by `<me>`, every other name the tab list held by `<player>`;
- an ID by `<id>`: eight or more hexadecimal digits, or eight or more letters and digits mixed, also
  in groups of one length with dashes between them;
- in the display names of the tab list's entries, every word by `<word>`. Each such word of four
  characters or more counts as a player's name everywhere else (not an amount or a level: `250K`,
  `5Mio`, `Lvl50`), so a label or a value that the tab list shows too can read `<player>`;
- the server's address, and anything that looks like an address, an IP address included, by
  `<address>`, with what hangs on it (a path, an invite's code, a number);
- the server's name by `<server>`: every part of the address you gave but its ending (`play`,
  `craft` and the like only as words of their own);
- a resource pack's address and its hash, which would name the server, are left out;
- a small capital, a full-width, mathematical, circled or raised letter by the plain one;
- every other character that isn't printable Latin-1 by `[U+XXXX]`. `{font …}` says which font the
  text after it is drawn in.

The letters a name hangs on go with it.

**Letters are kept, so look at every line. This can't be found, take it out by hand:**

- **The server's name,** if it isn't part of the address you gave (its brand, or any name if you gave
  an IP address), if it has only one or two characters, or where a text abbreviates it, cuts it
  short, types it letter by letter, spells it another way or spreads it over two lines.
- **A name the tab list doesn't hold:** a clan, a nickname, a friend who is offline.
- **A name that is cut short** or spelled another way, yours too, as some plugins do in an
  objective's name.
- **A name of two or three characters** with something between its letters, yours too; and another
  player's inside a longer word, or if only a display name holds it.
- **A name that a display name holds only glued to other letters** (a rank before it, without a
  space), where it stands by itself elsewhere.
- **A name written apart that hangs on another letter,** the server's too: a rank or an ending glued
  to a name of two words with a space between them.
- **A name that a tab entry's own name holds with more beside it** (its own, not its display name),
  where it stands by itself elsewhere.
- **A name like `7Steve`** that only a display name holds: it reads as an amount.
- **An ID or a code** of fewer than eight characters, or one that reads as a label with its number
  (`XKCD0000`) or a number with its unit.
- **An address or an invite with another character inside it** can stay: only a single one that isn't
  ASCII, an emoji say, is looked past, and none beside an amount.
- **An address with a rare ending,** with a letter right behind its ending, or with spaces around its
  dots; and an invite's code that stands apart from its address.
- **What a font's, an icon's or an objective's name says.**
- **What is shown as code points:** a word in another script can be read from them, and a value
  drawn with glyphs instead of digits by someone with the server's resource pack.

";

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn shown(text: &str) -> Value {
        json!({ "component": text, "text": text })
    }

    fn summary(records: &[Value]) -> String {
        let redactor = redactor(records, "AfkBot1", "mc.example.com");
        write(records, "AfkBot1", &redactor, 0)
    }

    fn sidebar() -> Vec<Value> {
        vec![
            json!({"ms": 0, "type": "phase", "now": "play"}),
            json!({"ms": 10, "type": "objective", "objective": "hud", "method": "add",
                "display_name": shown("Title"), "render_type": "integer", "number_format": {"kind": "blank"}}),
            json!({"ms": 10, "type": "display_slot", "slot": "Sidebar", "objective": "hud"}),
        ]
    }

    #[test]
    fn a_line_built_from_a_team_is_one_line_with_its_parts() {
        let mut records = sidebar();
        records.extend([
            json!({"ms": 10, "type": "team", "team": "t1", "method": "add", "prefix": shown("Label "),
                "suffix": shown("123,45M"), "color": null, "members": ["§a"]}),
            json!({"ms": 10, "type": "score", "owner": "§a", "objective": "hud", "value": 5,
                "display_name": null, "number_format": null}),
            json!({"ms": 1010, "type": "team", "team": "t1", "method": "change", "prefix": shown("Label "),
                "suffix": shown("124,00M"), "color": null}),
            json!({"ms": 2010, "type": "team", "team": "t1", "method": "change", "prefix": shown("Label "),
                "suffix": shown("1,24B"), "color": null}),
        ]);

        let summary = summary(&records);

        assert!(
            summary.contains("team prefix `Label ` + team suffix `000,00M` + no number"),
            "{summary}"
        );
        assert!(summary.contains("team suffix `0,00B`"), "{summary}");
        assert!(summary.contains("2 times, 1000 ms apart"), "{summary}");
        assert!(
            !summary.contains("123") && !summary.contains("Line 2"),
            "{summary}"
        );
    }

    #[test]
    fn a_line_whose_text_is_its_owner_stays_the_same_line_when_the_owner_changes() {
        let mut records = sidebar();
        for (ms, old, new) in [(10, None, "Label 1"), (510, Some("Label 1"), "Label 2")] {
            if let Some(old) = old {
                records.push(
                    json!({"ms": ms, "type": "score_reset", "owner": old, "objective": "hud"}),
                );
            }
            records.push(
                json!({"ms": ms, "type": "score", "owner": new, "objective": "hud", "value": 5,
                "display_name": null, "number_format": null}),
            );
        }

        let summary = summary(&records);

        assert!(
            summary.contains("### Line 1") && !summary.contains("gone at the end"),
            "{summary}"
        );
        assert!(summary.contains("**Changed** once"), "{summary}");
    }

    #[test]
    fn lines_stand_by_score_and_a_hidden_one_is_left_out() {
        let mut records = sidebar();
        for (owner, value) in [("low", -3), ("high", 7), ("#hidden", 9)] {
            records.push(
                json!({"ms": 10, "type": "score", "owner": owner, "objective": "hud",
                "value": value, "display_name": null, "number_format": null}),
            );
        }

        let summary = summary(&records);

        let (high, low) = (
            summary.find("`high`").unwrap(),
            summary.find("`low`").unwrap(),
        );
        assert!(high < low && !summary.contains("hidden`"), "{summary}");
    }

    #[test]
    fn the_accounts_own_teams_slot_wins() {
        let mut records = sidebar();
        records.extend([
            json!({"ms": 20, "type": "objective", "objective": "red", "method": "add",
                "display_name": shown("Red"), "render_type": "integer", "number_format": null}),
            json!({"ms": 20, "type": "display_slot", "slot": "TeamDarkRed", "objective": "red"}),
            json!({"ms": 20, "type": "score", "owner": "x", "objective": "red", "value": 1,
                "display_name": shown("mine"), "number_format": null}),
            json!({"ms": 20, "type": "team", "team": "t", "method": "add", "prefix": shown(""),
                "suffix": shown(""), "color": "dark_red", "members": ["AfkBot1"]}),
        ]);

        let summary = summary(&records);

        assert!(
            summary.contains("`red` in the slot TeamDarkRed"),
            "{summary}"
        );
        assert!(summary.contains("entry display name `mine`"), "{summary}");
    }

    /// The numbers a line can end in, as the raw log holds them, and what is shown of each.
    fn numbers(value: i64) -> [(Value, String); 3] {
        let zeros = "0".repeat(value.to_string().len());
        [
            (Value::Null, format!("number `{zeros}`")),
            (
                json!({"kind": "styled", "style": {"color": "red"}}),
                format!("number `{zeros}`"),
            ),
            (
                json!({"kind": "fixed", "value": shown("7K")}),
                "number `0K`".to_owned(),
            ),
        ]
    }

    /// Many networks build the tab list from made-up entries: their profile's name is a slot's, and
    /// the player's own stands in the display name alone.
    fn made_up_entry(name: &str, shown: Value) -> Value {
        json!({"ms": 10, "type": "player", "name": name, "added": true, "listed": true,
            "display_name": { "component": shown }})
    }

    #[test]
    fn a_tab_entrys_display_name_shows_no_letters() {
        let mut records = sidebar();
        records.extend([
            made_up_entry("|slot_1", json!("[VIP] Some_Player 12")),
            made_up_entry("|slot_2", json!("ꜱᴏᴍᴇ·Player2\u{200b}x — Иван_7 ５")),
            made_up_entry(
                "|slot_3",
                json!([{"text": "[sprite minecraft:block/stone]"}, {"text": "[player head]"}, " Kit"]),
            ),
            made_up_entry(
                "|slot_4",
                json!([{"text": "\u{e001}", "font": "x:hud"}, "AfkBot1 on play.example.com"]),
            ),
            json!({"ms": 11, "type": "player", "name": null, "display_name": shown("Lost_One")}),
        ]);

        let summary = summary(&records);

        let shapes: Vec<&str> = summary
            .split("(how often each was set):\n")
            .nth(1)
            .unwrap()
            .lines()
            .take_while(|line| !line.is_empty())
            .collect();
        assert_eq!(
            shapes,
            [
                "  - `<word>` (1)",
                "  - `<word>·<word> [U+2014] <word> <word>` (1)",
                "  - `[<word>] <word> <word>` (1)",
                "  - `[sprite minecraft:block/stone][player head] <word>` (1)",
                "  - `{font x:hud}[U+E001]<word> <word> <word>.<word>.<word>` (1)",
            ]
        );
    }

    /// How the summary lists `text` if the action bar shows it after `records`.
    fn action_bar(records: &[Value], text: &str) -> String {
        let mut records = records.to_vec();
        records
            .push(json!({"ms": 12, "type": "action_bar", "packet": "x", "content": shown(text)}));
        let summary = summary(&records);
        let bar = summary.split("## The action bar").nth(1).unwrap();
        let bar = bar.lines().find(|line| line.starts_with("  - ")).unwrap();
        bar.to_owned()
    }

    #[test]
    fn a_word_that_only_a_display_name_holds_is_a_name_everywhere() {
        let mut records = sidebar();
        records.extend([
            made_up_entry("|slot_1", json!("[VIP] Some_Player")),
            made_up_entry(
                "|slot_2",
                json!(["Example ", {"text": "gradi", "color": "red"}, "ent_x"]),
            ),
            made_up_entry("|slot_3", json!("Money: 1250K, 250k, 35ms")),
            made_up_entry(
                "|slot_4",
                json!("Lobby AfkBot1 VIP A_Name_Longer_Than_Sixteen"),
            ),
        ]);
        let mut wrong = Vec::new();
        for (text, shape) in [
            ("Top: Some_Player 12", "Top: <player> 00"),
            ("VIPSome_Player", "<player>"),
            ("S o m e _ P l a y e r", "<player>"),
            ("ɢʀᴀᴅɪᴇɴᴛ_x", "<player>"),
            ("a_name_longer_than_sixteen", "<player>"),
            // A label can be one of them. A number with its unit is none.
            ("Money: 1250K, 35ms", "<player>: 0000K, 00ms"),
            // A word that stands in many others counts by itself only, a short one not at all.
            ("Lobby, Lobbyist VIP", "<player>, Lobbyist VIP"),
            // The other tokens say more.
            ("AfkBot1 on Example", "<me> on <server>"),
        ] {
            let bar = action_bar(&records, text);

            if bar != format!("  - `{shape}`") {
                wrong.push(format!("{text}: {bar}, not {shape}"));
            }
        }
        assert!(wrong.is_empty(), "{wrong:#?}");
    }

    /// Else the sidebar's amount with the same unit would lose its form.
    #[test]
    fn an_amount_or_a_level_in_a_display_name_is_no_name() {
        let mut records = sidebar();
        records.extend([
            made_up_entry("|slot_1", json!("2,5Mio, 1250Coins")),
            made_up_entry("|slot_2", json!("Lvl50 12h30m Steve42")),
        ]);
        let mut wrong = Vec::new();
        for (text, shape) in [
            ("3,5Mio", "0,0Mio"),
            ("5Mio", "0Mio"),
            ("1250 Coins, 1250Coins", "0000 Coins, 0000Coins"),
            ("Lvl: 50, Lvl50", "Lvl: 00, Lvl00"),
            ("12h 30m", "00h 00m"),
            // Many a player is called so.
            ("Top: Steve42 7", "Top: <player> 0"),
        ] {
            let bar = action_bar(&records, text);

            if bar != format!("  - `{shape}`") {
                wrong.push(format!("{text}: {bar}, not {shape}"));
            }
        }
        assert!(wrong.is_empty(), "{wrong:#?}");
    }

    /// The scores of ordinary sidebars: a list of players, or the address at the score 1.
    #[test]
    fn a_lines_number_hides_no_name_and_no_address_before_it() {
        let mut wrong = Vec::new();
        for (host, owner, name, value, text) in [
            (
                "mc.example.com",
                "Other_Player",
                Value::Null,
                12,
                "entry name `<player>`",
            ),
            (
                "mc.example.com",
                "x",
                shown("Owner: Other_Player"),
                7,
                "entry display name `Owner: <player>`",
            ),
            (
                "mc.example.com",
                "x",
                shown("www.example.net"),
                1,
                "entry display name `<address>`",
            ),
            (
                "mc.example.com",
                "x",
                shown("play.example.com"),
                1,
                "entry display name `<address>`",
            ),
            (
                "mc.abc.example",
                "x",
                shown("mc.abc.example"),
                1,
                "entry display name `<address>`",
            ),
        ] {
            for (format, number) in numbers(value) {
                let mut records = sidebar();
                records.extend([
                    json!({"ms": 10, "type": "player", "name": "Other_Player", "added": true}),
                    json!({"ms": 10, "type": "objective", "objective": "hud", "method": "change",
                        "display_name": shown("Title"), "render_type": "integer", "number_format": null}),
                    json!({"ms": 10, "type": "score", "owner": owner, "objective": "hud",
                        "value": value, "display_name": name, "number_format": format}),
                ]);
                let redactor = redactor(&records, "AfkBot1", host);

                let summary = write(&records, "AfkBot1", &redactor, 0);

                let shape = summary.lines().find(|line| line.contains("Its shape:"));
                if shape != Some(&format!("- **Its shape:** {text} + {number}")) {
                    wrong.push(shape.unwrap_or_default().to_owned());
                }
            }
        }
        assert!(wrong.is_empty(), "{wrong:#?}");
    }

    /// The parts before the number are drawn as one text, so a name can begin in one of them and
    /// end in another.
    #[test]
    fn a_name_split_between_a_teams_parts_is_found_before_a_number() {
        let mut records = sidebar();
        records.extend([
            json!({"ms": 10, "type": "player", "name": "Other_Player", "added": true}),
            json!({"ms": 10, "type": "team", "team": "t1", "method": "add", "prefix": shown("1. Oth"),
                "suffix": shown("yer"), "color": null, "members": ["er_Pla"]}),
            json!({"ms": 10, "type": "score", "owner": "er_Pla", "objective": "hud", "value": 5,
                "display_name": null, "number_format": numbers(5)[1].0}),
        ]);

        let summary = summary(&records);

        assert!(
            summary.contains(
                "team prefix `0. <player>` + entry name (in the part before) + team suffix (in the \
                 part before) + number `0`"
            ),
            "{summary}"
        );
    }

    /// A moment's last record is often a player's, as at a join.
    #[test]
    fn a_change_counts_whatever_the_moments_last_record_is() {
        let mut records = sidebar();
        records.extend([
            json!({"ms": 10, "type": "score", "owner": "early", "objective": "hud", "value": 1,
                "display_name": null, "number_format": null}),
            json!({"ms": 10, "type": "player", "name": "AfkBot1", "added": true, "listed": true}),
            json!({"ms": 900, "type": "score_reset", "owner": "early", "objective": null}),
        ]);

        let summary = summary(&records);

        assert!(
            summary.contains("there for 890 ms") && summary.contains("`early`"),
            "{summary}"
        );
    }

    /// The names are what other players are known by.
    #[test]
    fn its_top_says_so_if_the_tab_lists_names_are_not_all_known() {
        let end = |unreadable: Value, cut: bool| {
            json!({"ms": 60_000, "type": "end", "reason": "it left after its time",
                "unreadable": unreadable, "cut": cut})
        };
        let packet = |name: &str, times: u64, repaired: u64| {
            json!({"packet": name, "kind": "other", "field": null, "times": times,
                "repaired": repaired})
        };
        let tab = |times, repaired| packet("player_info_update", times, repaired);
        let lost = json!({"type": "lost"});
        let mut wrong = Vec::new();
        for (warned, records) in [
            (true, vec![end(json!([tab(1, 0)]), false)]),
            (true, vec![end(json!([tab(2, 2), tab(3, 2)]), false)]),
            // One whose name isn't known can be the tab list's.
            (true, vec![end(json!([packet(UNNAMED, 1, 0)]), false)]),
            (true, vec![lost, end(json!([]), false)]),
            (true, vec![end(json!([]), true)]),
            (false, vec![end(json!([tab(2, 2)]), false)]),
            (false, vec![end(json!([packet("set_score", 1, 0)]), false)]),
            (false, vec![end(json!([]), false)]),
        ] {
            let summary = summary(&records);
            let begins =
                "# What a server sends for its HUD\n\n**The tab list's names aren't all known";
            if summary.starts_with(begins) != warned {
                wrong.push(format!("warned: {}: {records:?}", !warned));
            }
        }
        assert!(wrong.is_empty(), "{wrong:#?}");
    }

    #[test]
    fn its_table_says_why_packets_were_unreadable() {
        let end = json!({"ms": 60_000, "type": "end", "reason": "it left after its time",
        "unreadable": [
            {"packet": "server_data", "kind": "other", "field": null, "times": 1, "repaired": 0},
            {"packet": "set_player_team", "kind": "a number out of its range",
                "field": "shadow_color", "times": 896, "repaired": 895},
        ]});

        let summary = summary(&[end]);

        let table: Vec<&str> = summary
            .lines()
            .skip_while(|line| !line.starts_with("- **Packets azalea couldn't read."))
            .take_while(|line| !line.starts_with("## "))
            .filter(|line| line.starts_with("  |"))
            .collect();
        assert_eq!(
            table,
            [
                "  | Packet | Why | At | How often | Repaired |",
                "  |---|---|---|---:|---:|",
                "  | server_data | other |  | 1 | 0 |",
                "  | set_player_team | a number out of its range | shadow_color | 896 | 895 |",
            ]
        );
    }

    #[test]
    fn its_top_says_what_is_replaced_and_what_can_not_be_found() {
        let summary = summary(&sidebar());
        let top: Vec<&str> = summary
            .split("## The run")
            .next()
            .unwrap()
            .split_whitespace()
            .collect();
        let top = top.join(" ");
        let missing: Vec<&str> = [
            // Replaced.
            "every word by `<word>`",
            "a label or a value that the tab list shows too can read `<player>`",
            "eight or more letters and digits mixed",
            "an IP address included",
            // Not found.
            "isn't part of the address you gave",
            "its brand",
            "you gave an IP address",
            "one or two characters",
            "abbreviates it",
            "spreads it over two lines",
            "A name that is cut short",
            "with something between its letters",
            "only a display name holds",
            "glued to other letters",
            "written apart that hangs on another letter",
            "a tab entry's own name holds with more beside it",
            "it reads as an amount",
            "fewer than eight characters",
            "a label with its number",
            "An address or an invite with another character inside it** can stay",
            "a rare ending",
            "a letter right behind its ending",
        ]
        .into_iter()
        .filter(|words| !top.contains(words))
        .collect();
        assert!(missing.is_empty(), "{missing:?} not in {top}");
    }

    /// The terminal prints these words: an escape sequence there could clear the screen or set the
    /// clipboard, and a ban's reason names the account.
    #[test]
    fn a_kicks_words_hold_no_control_character_no_name_and_no_address() {
        let words = "\u{1b}[2J\u{1b}]52;c;eA==\u{7}Afk\u{9b}Bot1 is AfkBot1\r\n\
             (0a1b2c3d-4e5f-6071-8293-a4b5c6d7e8f9, 192.0.2.10): see play.example.com/ban/7, \
             ᴇxᴀᴍᴘʟᴇ";
        let mut records = sidebar();
        records.push(json!({"ms": 20, "type": "kick", "reason": shown(words)}));
        let redactor = redactor(&records, "AfkBot1", "mc.example.com");

        let kicks = kicks(&records, &redactor);

        assert_eq!(
            kicks,
            [
                "[U+001B][0J[U+001B]]00;c;eA==[U+0007]<me> is <me>[U+000D][U+000A]\
              (<id>, <address>): see <address> <server>"
            ]
        );
        assert!(!kicks[0].contains(char::is_control));
    }

    /// A public server's pack is the same for everyone, so its hash names the server.
    #[test]
    fn a_resource_packs_hash_never_reaches_it() {
        let hash = "0a1b2c3d4e5f60718293a4b5c6d7e8f901234567";
        let mut records = sidebar();
        records.extend([
            json!({"ms": 13, "type": "resource_pack_push", "phase": "configuration", "id": "1",
                "url": format!("https://packs.example.com/{hash}.zip"), "hash": hash,
                "required": true, "prompt": shown("Get it at play.example.com, AfkBot1")}),
            json!({"ms": 14, "type": "resource_pack_answer", "phase": "configuration", "id": "1",
                "action": "Accepted"}),
            json!({"ms": 15, "type": "resource_pack_push", "phase": "play", "id": "2", "url": "x",
                "hash": "0a1b2c", "required": false, "prompt": null}),
        ]);

        let summary = summary(&records);

        let packs = summary.split("## Resource packs\n\n").nth(1).unwrap();
        assert_eq!(
            packs.split("\n\n").next().unwrap(),
            "- Pushed in the configuration phase: required: true, prompt: `Get it at <address>, \
             <me>`.\n  - Answered: Accepted.\n- Pushed in the play phase: required: false, prompt: none."
        );
        for private in ["0a1b2c", "0a0b0c", "a1b2", "https"] {
            assert!(!summary.contains(private), "{private} in {summary}");
        }
    }

    /// All reviews' cases in one log, on a server at `play.myserver.hoster.example`.
    #[test]
    fn a_log_full_of_names_and_addresses_leaves_none_in_it() {
        let hash = "0a1b2c3d4e5f60718293a4b5c6d7e8f901234567";
        let line = |value: i64, owner: &str, name: Value, format: Value| {
            json!({"ms": 10, "type": "score", "owner": owner, "objective": "sb_AfkBot1",
                "value": value, "display_name": name, "number_format": format})
        };
        let fixed = |text: &str| json!({"kind": "fixed", "value": shown(text)});
        let styled = json!({"kind": "styled", "style": {"font": "myserver:digits"}});
        let action_bar = |text: &str| {
            json!({"ms": 11, "type": "action_bar", "packet": "set_action_bar_text",
                "content": shown(text)})
        };
        let mut records = vec![json!({"ms": 0, "type": "phase", "now": "play"})];
        for name in ["AfkBot1", "Other_Player", "Abcdef123_xy", "Kit", "Foo-Bar"] {
            records.push(
                json!({"ms": 5, "type": "player", "name": name, "added": true, "listed": true}),
            );
        }
        records.extend([
            json!({"ms": 6, "type": "player", "name": "Other_Player",
                "display_name": shown("[VIP] ᴏᴛʜᴇʀ_ᴘʟᴀʏᴇʀ 42")}),
            // Made-up entries, and one of a player whose name was in a packet that is lost.
            made_up_entry("|slot_12", json!("[VIP] Some_Player 12ms")),
            made_up_entry(
                "|slot_13",
                json!([{"text": "[player head]"}, " Kit | Лена_7"]),
            ),
            json!({"ms": 6, "type": "player", "name": null, "display_name": shown("Lost_Player")}),
            made_up_entry("|slot_14", json!("2,5Mio 1250Coins Lvl50")),
            json!({"ms": 10, "type": "objective", "objective": "sb_AfkBot1", "method": "add",
                "display_name": shown("» My Server «"), "render_type": "integer",
                "number_format": null}),
            json!({"ms": 10, "type": "display_slot", "slot": "Sidebar", "objective": "sb_AfkBot1"}),
            line(12, "Other_Player", Value::Null, Value::Null),
            line(11, "a", shown("Owner: Other_Player"), Value::Null),
            line(10, "b", shown("Owner: Other_Player"), styled),
            line(9, "c", shown("VIPOther_Player"), fixed("12K")),
            line(8, "d", shown("Abcdef123_xy, Kit, Foo-Bar"), Value::Null),
            line(7, "e", shown("ᴍᴏɴᴇʏ: 12,5M"), json!({"kind": "blank"})),
            line(6, "f", shown("Ｃｏｉｎｓ １２"), json!({"kind": "blank"})),
            line(
                5,
                "g",
                shown("ᴇxᴀᴍᴘʟᴇ-ᴘʟᴀᴄᴇʜᴏʟᴅᴇʀ.ɢɢ/Example-Code"),
                Value::Null,
            ),
            line(
                4,
                "h",
                shown("example-placeholder.gg/Example-Code"),
                fixed("5"),
            ),
            line(3, "ther_Pla", Value::Null, Value::Null),
            json!({"ms": 10, "type": "team", "team": "t", "method": "add", "prefix": shown("O"),
                "suffix": shown("yer"), "color": null, "members": ["ther_Pla"]}),
            line(2, "www.example.net", Value::Null, Value::Null),
            line(1, "play.myserver.hoster.example", Value::Null, Value::Null),
            line(0, "i", shown("ᴘʟᴀʏ.ᴍʏꜱᴇʀᴠᴇʀ.ʜᴏꜱᴛᴇʀ.ᴇxᴀᴍᴘʟᴇ"), Value::Null),
            action_bar("HosterCoins 5, vote at example-placeholder.vip/vote?u=AfkBot1"),
            action_bar("Top: Some_Player 12, Lost_Player 3, лена_7"),
            action_bar("A\u{f801}f\u{f801}k\u{f801}B\u{f801}o\u{f801}t\u{f801}1 +5"),
            action_bar("Hi A f k B o t 1, O t h e r _ P l a y e r, S.o.m.e P.l.a.y.e.r"),
            action_bar("Vote...www.example.net"),
            action_bar("Discord..example-placeholder.gg/Example-Code"),
            action_bar("Discord··example-placeholder.gg/Example-Code"),
            action_bar("Discord••example-placeholder.gg/Example-Code"),
            action_bar("www.example.net-7 www.example.net_7 www.example.net.Vote"),
            action_bar("Balance: ⓪➊➐ ⓪➓"),
            action_bar("example-placeholder.g🎂g/Example"),
            action_bar("example-placeholder.gg/Exam🎂ple"),
            action_bar("shop.placeholder-x.n🎂et"),
            action_bar("w\u{f801}w\u{f801}w\u{f801}.\u{f801}f\u{f801}o\u{f801}o\u{f801}.\u{f801}n\u{f801}e\u{f801}t"),
            action_bar("www.myse🎂rver.example"),
            action_bar("Ban ID: #X7GK29QM"),
            action_bar("Link: XKCD-93FQ"),
            action_bar("See 192.0.2.10/abc/Path?x=Token"),
            action_bar("Bank: 3,5Mio, 1250 Coins, Lvl: 50"),
            json!({"ms": 12, "type": "boss_bar", "bar": "b", "operation": "add",
                "name": shown("𝐌𝐲𝐒𝐞𝐫𝐯𝐞𝐫 Event 3"), "progress": 0.5, "style": "Red, Progress"}),
            json!({"ms": 13, "type": "tab_list", "header": shown("MYSERVER Network\nHi AfkBot1"),
                "footer": shown("play.myserver.hoster.example:25565 · .gg/Example-Code")}),
            json!({"ms": 14, "type": "resource_pack_push", "phase": "play", "id": "1",
                "url": format!("https://packs.example.net/{hash}"), "hash": hash,
                "required": true, "prompt": shown("MyServer needs this pack")}),
            json!({"ms": 15, "type": "resource_pack_answer", "phase": "play", "id": "1",
                "action": "Accepted"}),
            json!({"ms": 20, "type": "kick",
                "reason": shown("\u{1b}[2JAfkBot1 (2001:db8:85a3::8a2e), see \
                    hoster.example/ban/0a1b2c3d-4e5f")}),
            json!({"ms": 60_000, "type": "end", "reason": "the server kicked it",
                "unreadable": [{"packet": "player_info_update", "kind": "the data ended early", "field": null,
                    "times": 2, "repaired": 1}]}),
        ]);
        let host = "play.myserver.hoster.example";
        let redactor = redactor(&records, "AfkBot1", host);

        let summary = write(&records, "AfkBot1", &redactor, 0);

        println!("{summary}");
        let body = summary.split("## The run").nth(1).unwrap();
        // The summary's own words on the packet that is lost.
        let lower = body.replace("Any other of them", "").to_lowercase();
        let private: Vec<&str> = [
            "afkbot",
            "other",
            "player`",
            "yer`",
            "abcdef",
            "_xy",
            "kit",
            "foo-bar",
            "myserver",
            "my server",
            "hoster",
            "example",
            "placeholder",
            "code",
            "gg/",
            "vote?",
            "0a1b",
            "0a0b",
            "http",
            "[u+1d",
            "some",
            "lost",
            "vip]",
            "s.o.m",
            "o t h",
            "a f k",
            "a[u+f801]",
            "w[u+f801]",
            "[u+1f382]",
            "x0gk",
            "xkcd",
            "0fq",
            "000.0.0.00",
            "/abc",
            "token",
            "www",
            "db0",
            "0a0e",
            "[u+04",
            "[u+24",
            "[u+27",
            "\u{1b}",
        ]
        .into_iter()
        .filter(|private| lower.contains(private))
        .collect();
        assert!(private.is_empty(), "{private:?}");
        // What the summary is for is still in it.
        for shape in [
            "`money: 00,0M`",
            "`Coins [U+digit][U+digit]`",
            "Owner: <player>",
            "`Top: <player> 00, <player> 0, <player>`",
            "`[<word>] <word> <word>`",
            "`Balance: [U+digit][U+digit][U+digit] [U+digit][U+digit]`",
            "`Ban ID: #<id>`",
            "`Link: <id>`",
            "`See <address>`",
            "`Bank: 0,0Mio, 0000 Coins, Lvl: 00`",
        ] {
            assert!(body.contains(shape), "{shape}");
        }
        assert!(summary.contains("names aren't all known"));
    }

    #[test]
    fn names_values_and_addresses_never_reach_it() {
        let mut records = sidebar();
        records.extend([
            json!({"ms": 10, "type": "player", "name": "Other_Player", "added": true, "listed": true,
                "display_name": shown("[Clan] Other_Player 42")}),
            json!({"ms": 10, "type": "tab_list", "header": shown("play.example.com"),
                "footer": shown("AfkBot1: 77")}),
            json!({"ms": 11, "type": "action_bar", "packet": "set_action_bar_text", "content": shown("99/100")}),
            json!({"ms": 12, "type": "boss_bar", "bar": "b", "operation": "add", "name": shown("Event 3"),
                "progress": 0.5, "style": "Red, Progress"}),
            json!({"ms": 13, "type": "resource_pack_push", "phase": "play", "url": "https://packs.example.com/a",
                "hash": "h", "required": true, "prompt": null}),
        ]);

        let summary = summary(&records);

        for private in [
            "AfkBot1",
            "Other_Player",
            "example",
            "42",
            "77",
            "99",
            "https",
        ] {
            assert!(!summary.contains(private), "{private} in {summary}");
        }
        for shape in [
            "`[<word>] <word> <word>`",
            "`<address>`",
            "`<me>: 00`",
            "`00/000`",
            "`Event 0`",
        ] {
            assert!(summary.contains(shape), "{shape} not in {summary}");
        }
    }
}
