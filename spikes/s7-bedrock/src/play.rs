//! ADR-0075, the play: what only the product's translator does (compose.product.yaml), and what it tells the
//! agent for it (translator/protocol/README.md, E). Before the product's agent reads it, this does.

use super::*;

const TRANSLATOR: &str = "afkfleet-s7-translator-1";

/// The counts of message 3, by the kind's number.
fn dropped(told: &[u8]) -> Vec<(u8, u32)> {
    match told {
        [3, _, entries @ ..] => entries.chunks_exact(5).map(|one| (one[0], u32::from_be_bytes([one[1], one[2], one[3], one[4]]))).collect(),
        _ => Vec::new(),
    }
}

async fn stats() -> String {
    docker(&["stats", "--no-stream", "--format", "{{.CPUPerc}} of a core, {{.MemUsage}}", TRANSLATOR]).await
}

impl Bot {
    /// `tick:<n>`: the clicks a game tick may take, told as the agent will before a batch.
    pub async fn tick(&self, clicks: u8) {
        self.raw.0.lock().unwrap().tick = Some(clicks);
        tokio::time::sleep(Duration::from_millis(300)).await;
    }

    /// One stack picked up and put down again in the menu that allows it, for so long: what each click took.
    async fn clicks_for(&self, how_long: Duration) -> String {
        self.clean().await;
        self.give(0, "cobblestone 64").await;
        tokio::time::sleep(Duration::from_secs(1)).await;
        let Some(screen) = self.open("/menu sell4", "Sell Items").await else { return "no menu".into() };
        let slot = self.held_or("noise", &screen, "minecraft:cobblestone", 0);
        let (started, mut took, mut other) = (Instant::now(), Vec::new(), Vec::new());
        while started.elapsed() < how_long {
            let Some(screen) = self.screen().await else { other.push("the menu is gone".to_owned()); break };
            let sent = Instant::now();
            let fate = self.fate(MenuAction::Click(Click::on(&screen, ClickKind::Left, slot).unwrap())).await;
            took.push(sent.elapsed());
            if fate != "ok" {
                other.push(fate);
            }
        }
        self.close("it").await;
        took.sort();
        let pick = |share: usize| took.get(took.len().saturating_sub(1) * share / 100).copied().unwrap_or_default();
        format!("{} clicks, median {:.0?}, 90% {:.0?}, worst {:.0?}, not ok {other:?}", took.len(), pick(50), pick(90), pick(100))
    }

    /// `noise:<each>/<seconds>`: so many sounds and as many particles a tick, while the bot clicks. What the
    /// translator drops, what it says of it, and whether the bot's own clicks still take what they took.
    pub async fn noise(&self, how: &str) {
        let (each, seconds) = how.split_once('/').unwrap_or((how, "60"));
        let seconds: u64 = seconds.parse().unwrap();
        self.say(&format!("quiet: {}; {}", self.clicks_for(Duration::from_secs(10)).await, stats().await));
        let mark = self.wire.len();
        self.s7(&format!("noise {} {each} {}", self.name, seconds * 20)).await;
        let (clicks, costs) = tokio::join!(self.clicks_for(Duration::from_secs(seconds)), async {
            let mut costs = Vec::new();
            for _ in 0..3 {
                tokio::time::sleep(Duration::from_secs(seconds / 4)).await;
                costs.push(stats().await);
            }
            costs
        });
        self.say(&format!("loud: {clicks}; {costs:?}"));
        // The last counts come a minute after the first packet of theirs.
        tokio::time::sleep(Duration::from_secs(65)).await;
        let told: Vec<_> = self.wire.told(mark).iter().map(|(at, told)| (*at, dropped(told))).filter(|(_, counts)| !counts.is_empty()).collect();
        let sum = told.iter().flat_map(|(_, counts)| counts).fold(0u64, |sum, (_, count)| sum + u64::from(*count));
        self.say(&format!("dropped as the translator counts them: {sum}, in {} messages: {told:?}; afterwards {}", told.len(), stats().await));
    }

    /// `second:<rounds>`: a click in one menu opens another, as a sell menu with a confirmation does. Is the
    /// second one the bot's, with the server's content, and does a click in it hear its answer?
    pub async fn second(&self, rounds: usize) {
        self.clean().await;
        self.stock_some().await;
        for kind in ["asks", "askslater", "askscloses"] {
            for round in 1..=rounds {
                let Some(first) = self.open(&format!("/menu {kind}"), &format!("Menu {kind}")).await else { continue };
                let clicked = Instant::now();
                let fate = self.fate(MenuAction::Click(Click::on(&first, ClickKind::Left, 4).unwrap())).await;
                let (there, next) = self.screen_where(|screen| screen.title().as_str() == "Menu six" && filled(screen.own()).0 == 54).await;
                let took = clicked.elapsed();
                let Some(next) = next.filter(|_| there) else {
                    self.say(&format!("second {kind} {round}: THE SECOND MENU ISN'T THERE after {took:.0?}, the click {fate}"));
                    continue;
                };
                self.say(&format!("second {kind} {round}: there after {took:.0?}, the click in the first {fate}"));
                self.view(&format!("second-{kind}"), &next).await;
                let inside = self.fate(MenuAction::Click(Click::on(&next, ClickKind::Left, 7).unwrap())).await;
                self.close(&format!("second {kind} {round}: the click in it {inside}")).await;
            }
        }
    }

    /// `transfer:<host>`: the server sends the player to another address. With `plain.` before it, the rig's
    /// Geyser has no add-on for it and kicks.
    pub async fn transfer(&self, host: &str) {
        let mark = self.mark();
        let said = rcon(&format!("transfer {host} 19132 {}", self.name)).await;
        let over = self.event(mark, |event| matches!(event, SessionEvent::Disconnected(_))).await;
        self.say(&format!("transfer to {host}: the server {said:?}; the bot {:?}", over.map(|(_, event)| event)));
    }
}
