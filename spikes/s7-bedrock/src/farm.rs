//! Plan.md P18.10, part 0: what a farm's script does besides putting things into a menu, each with the
//! server's own word for it: `drops`, `cart` and `press`.

use super::inside::note;
use super::*;

/// What the bot's own slots hold of `id`, by what the bot knows, and what its cursor holds.
struct Own {
    slots: u32,
    cursor: u32,
}

impl Bot {
    async fn own(&self, id: &str) -> Own {
        let of = |item: Option<&Item>| item.filter(|item| item.id().as_str() == id).map_or(0, |item| item.count().get());
        let Ok(seen) = self.session.observe().await else { return Own { slots: 0, cursor: 0 } };
        match &seen.menu.screen {
            Some(screen) => Own { slots: screen.player().map(|slot| of(slot.item())).sum(), cursor: of(screen.cursor()) },
            None => Own { slots: seen.menu.inventory.slots().map(|slot| of(slot.item())).sum(), cursor: 0 },
        }
    }

    /// One case: what the server counts, what the bot counts, and what the server's log had of it.
    async fn counts(&self, what: &str, item: &str, wanted: &str) {
        tokio::time::sleep(Duration::from_millis(1200)).await;
        let server = self.s7(&format!("count {} {item}", self.name)).await;
        let own = self.own(&format!("minecraft:{}", item.to_lowercase())).await;
        let bot = format!("own={} cursor={}", own.slots, own.cursor);
        let ours = |part: &str| server.split(' ').any(|have| have == part);
        let same = ours(&format!("own={}", own.slots)) && ours(&format!("cursor={}", own.cursor));
        let lie = rcon("execute as @e[type=minecraft:item] run data get entity @s Pos").await;
        let seen: Vec<_> = self.log("harness-drop").await.iter().map(|line| line.split_once("item=").map_or(line.clone(), |(_, rest)| rest.to_owned())).collect();
        self.logged.store(server_log().await.lines().count(), Relaxed);
        note("drops.txt", &format!(
            "{} {what}: the server {server}; the bot {bot}\n    dropped, by the server's log: {seen:?}\n    on the ground at: {lie}",
            if server == wanted && same { "ok  " } else { "FAIL" }
        ));
    }

    async fn fresh(&self, what: &[(usize, &str)]) {
        self.clean().await;
        rcon("kill @e[type=minecraft:item]").await;
        rcon(&format!("tp {} 0.5 -60 0.5 0 0", self.name)).await;
        self.act(GameAction::SelectHotbarSlot { slot: fleet_core::mode::HotbarSlot::try_from(0u8).unwrap() }).await;
        for (slot, what) in what {
            self.give(*slot, what).await;
        }
        tokio::time::sleep(Duration::from_secs(1)).await;
        self.logged.store(server_log().await.lines().count(), Relaxed);
    }

    /// On a server that never names a distance (`rcon s7 distance 4 4`, before the bot joins), in the menu
    /// that keeps its items: a batch's first stack isn't confirmed. What the bot and the server have then, a
    /// while later, and once the bot has closed the menu: with room for the stack, and with none. With
    /// `leave` or `leavefull` the bot goes with the menu open, and `back` says what it has when it comes again.
    pub async fn silent(&self, how: &str) {
        if how == "line" {
            return self.line_behind_a_selection().await;
        }
        if how == "back" {
            return self.both("back again").await;
        }
        let leaves = how.starts_with("leave");
        for full in match how { "leave" => vec![false], "leavefull" => vec![true], _ => vec![false, true] } {
            let what = if full { "no room" } else { "room" };
            self.fresh(&[]).await;
            if full {
                self.s7(&format!("stock {} COBBLESTONE", self.name)).await;
            } else {
                for slot in 0..3 {
                    self.give(slot, "cobblestone 64").await;
                }
            }
            tokio::time::sleep(Duration::from_secs(1)).await;
            self.logged.store(server_log().await.lines().count(), Relaxed);
            let Some(screen) = self.open("/menu sell4", "Sell Items").await else { continue };
            let (mark, sent) = (self.mark(), Instant::now());
            let fate = match ShiftBatch::on(&screen, screen.kind().own_slots(), Some(PerTick::try_from(10).unwrap())) {
                Ok(batch) => self.fate(MenuAction::ShiftBatch(Box::new(batch))).await,
                Err(refused) => format!("refused {refused:?}"),
            };
            self.say(&format!("{what}: the batch reads {fate} after {:?}", sent.elapsed()));
            self.both(&format!("{what}, then")).await;
            if let Ok(click) = Click::on(&screen, ClickKind::Left, 35) {
                let next = self.session.menu(MenuCommand::Act(MenuAction::Click(click))).await;
                self.say(&format!("{what}: another click is {next:?}"));
            }
            tokio::time::sleep(Duration::from_secs(20)).await;
            self.both(&format!("{what}, 20 s later")).await;
            let closed = self.since(mark).iter().filter(|(_, event)| matches!(event, SessionEvent::MenuClosed(_))).count();
            self.say(&format!("{what}: the menu closed {closed} times"));
            self.show_log("harness-click").await;
            if full {
                self.give(0, "dirt 64").await; // where the stack came from
                tokio::time::sleep(Duration::from_millis(500)).await;
            }
            if leaves {
                return;
            }
            self.close(&format!("{what}: that menu")).await;
            self.both(&format!("{what}, after the close")).await;
        }
    }

    /// Lines behind a selection: what the session says, and with which item the server ran each (`/hand`).
    async fn line_behind_a_selection(&self) {
        let slot = |n: u8| fleet_core::mode::HotbarSlot::try_from(n).unwrap();
        tokio::time::sleep(Duration::from_secs(8)).await; // until the plugin knows whether the server answers
        let _ = self.session.send_chat(fleet_core::chat::ChatMessage::try_from("/hand first").unwrap(), None).await;
        for (id, n) in [("same", None), ("other", Some(3)), ("later", None), ("again", Some(3)), ("back", Some(0))] {
            if let Some(n) = n {
                self.act(GameAction::SelectHotbarSlot { slot: slot(n) }).await;
            }
            let given = Instant::now();
            let text = fleet_core::chat::ChatMessage::try_from(format!("/hand {id}").as_str()).unwrap();
            let answer = self.session.send_chat(text, n.map(slot)).await;
            self.say(&format!("line {id}, behind the slot {n:?}: {answer:?} after {:?}", given.elapsed()));
            tokio::time::sleep(Duration::from_secs(1)).await;
        }
        for line in server_log().await.lines().filter(|line| line.contains("s7-ran")) {
            self.say(line);
        }
    }

    async fn both(&self, when: &str) {
        let server = self.s7(&format!("count {} COBBLESTONE", self.name)).await;
        let own = self.own("minecraft:cobblestone").await;
        let open = self.screen().await.is_some();
        self.say(&format!("{when}: the server {server}; the bot own={} cursor={}, a menu open={open}", own.slots, own.cursor));
    }

    /// Items on the ground: from the hand, and from a menu's slots and its cursor.
    pub async fn drops(&self) {
        let tap = |key| GameAction::Tap(Input::Key(key));
        rcon("harness drops allow").await;
        self.fresh(&[(27, "cobblestone 64")]).await;
        self.act(tap(Key::Drop)).await;
        self.counts("one of 64 from the hand", "COBBLESTONE", "own=63 menu=0 cursor=0 ground=1").await;
        self.act(tap(Key::DropStack)).await;
        self.counts("the other 63 at once", "COBBLESTONE", "own=0 menu=0 cursor=0 ground=64").await;

        self.fresh(&[(27, "cobblestone 64")]).await;
        for _ in 0..10 {
            self.act(tap(Key::Drop)).await;
            tokio::time::sleep(Duration::from_millis(250)).await;
        }
        self.counts("ten, one each 250 ms, as fast as a script may", "COBBLESTONE", "own=54 menu=0 cursor=0 ground=10").await;

        self.fresh(&[(27, "cobblestone 64")]).await;
        for _ in 0..5 {
            self.act(tap(Key::Drop)).await;
        }
        self.counts("five without a wait", "COBBLESTONE", "own=59 menu=0 cursor=0 ground=5").await;

        self.fresh(&[(27, "diamond 1"), (28, "cobblestone 64")]).await;
        self.act(tap(Key::Drop)).await;
        self.counts("the last one of a stack", "DIAMOND", "own=0 menu=0 cursor=0 ground=1").await;
        self.act(tap(Key::Drop)).await;
        self.counts("with an empty hand", "COBBLESTONE", "own=64 menu=0 cursor=0 ground=0").await;
        self.act(GameAction::SelectHotbarSlot { slot: fleet_core::mode::HotbarSlot::try_from(1u8).unwrap() }).await;
        self.act(tap(Key::DropStack)).await;
        self.counts("a stack, straight after its slot was selected", "COBBLESTONE", "own=0 menu=0 cursor=0 ground=64").await;

        self.fresh(&[(27, "cobblestone 64")]).await;
        self.say(&rcon("harness drops cancel").await);
        self.act(tap(Key::Drop)).await;
        self.counts("one, on a server that forbids it", "COBBLESTONE", "own=64 menu=0 cursor=0 ground=0").await;
        rcon("harness drops allow").await;

        // In a menu: Q and Ctrl+Q over the bot's own slot, and the cursor's stack beside the menu.
        for (what, kind, wanted) in [
            ("Q over a slot of 64", ClickKind::Drop, "own=63 menu=0 cursor=0 ground=1"),
            ("Ctrl+Q over a slot of 64", ClickKind::DropStack, "own=0 menu=0 cursor=0 ground=64"),
        ] {
            self.fresh(&[(27, "cobblestone 64")]).await;
            let Some(screen) = self.open("/menu sell4", "Sell Items").await else { continue };
            let Some(&slot) = Self::holding(&screen, "minecraft:cobblestone").first() else { continue };
            self.click(what, &screen, kind, slot).await;
            self.counts(&format!("in a menu, {what}"), "COBBLESTONE", wanted).await;
            self.close("it").await;
        }
        for (what, button, wanted) in [
            ("a left-click beside it, 64 on the cursor", 0, "own=0 menu=0 cursor=0 ground=64"),
            ("a right-click beside it, 64 on the cursor", 1, "own=0 menu=0 cursor=63 ground=1"),
        ] {
            self.fresh(&[(27, "cobblestone 64")]).await;
            let Some(screen) = self.open("/menu sell4", "Sell Items").await else { continue };
            let Some(&slot) = Self::holding(&screen, "minecraft:cobblestone").first() else { continue };
            self.click("the stack onto the cursor", &screen, ClickKind::Left, slot).await;
            self.raw.0.lock().unwrap().beside = Some(button);
            self.counts(&format!("in a menu, {what}"), "COBBLESTONE", wanted).await;
            self.close("it").await;
            let after = if button == 0 { "own=0 menu=0 cursor=0 ground=64" } else { "own=63 menu=0 cursor=0 ground=1" };
            self.counts("    and when it's closed", "COBBLESTONE", after).await;
        }
        rcon("kill @e[type=minecraft:item]").await;
    }

    /// Where the server has the bot, what it sits in there, and where the bot believes to be.
    async fn place(&self) -> (Option<[f64; 3]>, Option<[f64; 3]>, Option<[f64; 3]>, bool) {
        let on = |text: String| -> Option<[f64; 3]> {
            let (_, list) = text.rsplit_once('[')?;
            let mut parts = list.trim_end_matches(']').split(',').filter_map(|n| n.trim().trim_end_matches('d').parse().ok());
            Some([parts.next()?, parts.next()?, parts.next()?])
        };
        let seen = self.session.observe().await.ok();
        let bot = seen.as_ref().map(|seen| { let at = seen.facts.bot().position; [at.x(), at.y(), at.z()] });
        let riding = seen.is_some_and(|seen| seen.facts.bot().riding.is_some());
        let server = on(rcon(&format!("data get entity {} Pos", self.name)).await);
        let cart = on(rcon(&format!("execute as {} on vehicle run data get entity @s Pos", self.name)).await);
        (server, cart, bot, riding)
    }

    /// The same as a line, and whether both agree on the seat and, to `within` blocks, on the place.
    async fn seated(&self, what: &str, wanted: bool, within: f64) -> bool {
        let (server, cart, bot, riding) = self.place().await;
        let apart = apart(server, bot);
        let ok = cart.is_some() == wanted && riding == wanted && apart <= within;
        note("cart.txt", &format!(
            "{} {what}: on the server riding={} at {}; the bot thinks riding={riding} at {}; {apart:.2} blocks apart",
            if ok { "ok  " } else { "FAIL" }, cart.is_some(), show(server), show(bot)
        ));
        ok
    }

    async fn walks(&self, what: &str) {
        let (from, _, _, _) = self.place().await;
        self.act(GameAction::Press(Input::Key(Key::Forward))).await;
        tokio::time::sleep(Duration::from_secs(1)).await;
        self.act(GameAction::Release(Input::Key(Key::Forward))).await;
        tokio::time::sleep(Duration::from_secs(1)).await;
        let (to, _, bot, _) = self.place().await;
        let (went, off) = (apart(from, to), apart(to, bot));
        let looks = rcon(&format!("data get entity {} Rotation", self.name)).await;
        note("cart.txt", &format!("{} {what}: a second's walk took it {went:.2} blocks on the server, and the bot is {off:.2} off; from {} to {}, {}", if went > 1. && off < 0.5 { "ok  " } else { "FAIL" }, show(from), show(to), looks.rsplit(": ").next().unwrap_or_default().trim()));
    }

    async fn rides(&self, what: &str, push: &str, end: &str) {
        rcon(&format!("data merge entity @e[type=minecraft:minecart,limit=1] {{Motion:{push}}}")).await;
        let (started, mut furthest, mut last, mut still, mut samples) = (Instant::now(), 0f64, None, 0, 0);
        while started.elapsed() < Duration::from_secs(60) && still < 4 && self.alive() {
            tokio::time::sleep(Duration::from_millis(250)).await;
            let (server, cart, bot, riding) = self.place().await;
            samples += 1;
            furthest = furthest.max(apart(server, bot));
            if cart.is_none() || !riding {
                note("cart.txt", &format!("FAIL {what}: after {:?} riding={} on the server, {riding} by the bot", started.elapsed(), cart.is_some()));
                return;
            }
            still = if apart(server, last) < 0.01 { still + 1 } else { 0 };
            last = server;
        }
        note("cart.txt", &format!("     {what}: {:.1?} long, {samples} looks, at most {furthest:.2} blocks between the bot's place and the server's; it should end near {end}", started.elapsed()));
        self.seated(what, true, 0.1).await;
    }

    /// A minecart: in, a ride with a bend in it, out, a kick on the way, and the cart's end. It's the last
    /// step of a run: the kick ends the session that the others have.
    pub async fn cart(&self, connector: &AzaleaConnector, address: &str) {
        self.clean().await;
        for command in [
            "gamerule spawn_mobs false", "kill @e[type=!player]", "fill -3 -60 -3 45 -58 30 minecraft:air",
            "fill 0 -60 4 30 -60 4 minecraft:rail[shape=east_west]", "fill 30 -60 5 30 -60 24 minecraft:rail[shape=north_south]",
            "setblock 30 -60 4 minecraft:rail[shape=south_west]", "setblock -1 -60 4 minecraft:stone", "setblock 30 -60 25 minecraft:stone",
            "summon minecraft:minecart 0.5 -60 4.5",
        ] {
            rcon(command).await;
        }
        rcon(&format!("tp {} 0.5 -60 2.5 0 0", self.name)).await;
        tokio::time::sleep(Duration::from_secs(2)).await;
        self.seated("on foot beside it", false, 0.1).await;
        self.act(GameAction::Mount).await;
        tokio::time::sleep(Duration::from_secs(2)).await;
        self.seated("in it", true, 0.1).await;
        self.rides("there, 50 blocks with a bend", "[0.4d,0.0d,0.0d]", "30.5 -60 24.5").await;
        self.act(GameAction::Dismount).await;
        tokio::time::sleep(Duration::from_secs(2)).await;
        self.seated("out of it", false, 0.1).await;
        self.walks("on foot again").await;

        rcon(&format!("tp {} 28.5 -60 22.5 0 0", self.name)).await;
        tokio::time::sleep(Duration::from_secs(2)).await;
        self.act(GameAction::Mount).await;
        tokio::time::sleep(Duration::from_secs(2)).await;
        self.seated("in it again", true, 0.1).await;
        rcon("data merge entity @e[type=minecraft:minecart,limit=1] {Motion:[0.0d,0.0d,-0.4d]}").await;
        tokio::time::sleep(Duration::from_secs(2)).await;
        self.seated("on its way back", true, 1.5).await;
        let mark = self.mark();
        note("cart.txt", &format!("     {}", rcon(&format!("kick {} rig", self.name)).await));
        let gone = self.event(mark, |event| matches!(event, SessionEvent::Disconnected(_))).await;
        note("cart.txt", &format!("     the bot hears {:?}; carts on the server: {}", gone.map(|(_, event)| event), rcon("execute if entity @e[type=minecraft:minecart]").await));
        tokio::time::sleep(Duration::from_secs(5)).await;
        let Some((session, events)) = connect(connector, address, "AfkBot1", 1).await else {
            return note("cart.txt", "FAIL the join after the kick");
        };
        let bot = Bot { label: self.label.clone(), name: self.name.clone(), session, events, logged: Default::default(), raw: self.raw.clone(), wire: self.wire.clone(), flow: self.flow.clone() };
        tokio::time::sleep(Duration::from_secs(4)).await;
        // The server keeps the seat of a player who leaves, and the cart with it, which still rolls.
        bot.seated("joined again after the kick: in the cart it left in", true, 1.5).await;
        bot.rides("the rest of the way", "[-0.4d,0.0d,-0.4d]", "0.5 -60 4.5").await;
        bot.act(GameAction::Dismount).await;
        tokio::time::sleep(Duration::from_secs(2)).await;
        bot.seated("out of it after the join", false, 0.1).await;
        bot.walks("on foot after the join").await;
        note("cart.txt", &format!("     carts on the server: {}", rcon("execute if entity @e[type=minecraft:minecart]").await));

        rcon("kill @e[type=minecraft:minecart]").await;
        rcon("summon minecraft:minecart 0.5 -60 4.5").await;
        rcon(&format!("tp {} 0.5 -60 2.5 0 0", bot.name)).await;
        tokio::time::sleep(Duration::from_secs(2)).await;
        bot.act(GameAction::Mount).await;
        tokio::time::sleep(Duration::from_secs(2)).await;
        bot.seated("in a new one", true, 0.1).await;
        rcon("kill @e[type=minecraft:minecart]").await;
        tokio::time::sleep(Duration::from_secs(2)).await;
        bot.seated("the cart gone from under it", false, 0.1).await;
        bot.walks("on foot after the cart's end").await;
        bot.say(&format!("connected={}", bot.alive()));
        bot.session.disconnect().await;
    }

    /// The button of the menu that keeps its items, whose plugin closes it at the sale. `how`:
    /// - `gate`: 27 stacks slot to slot, each click behind the fate of the one before;
    /// - `open`: a script presses it while its last click has no fate yet;
    /// - `flow`: five stacks and the button a click a game tick, the last stack's answer still open;
    /// - `back`: the server puts the last stack back, and the button is pressed all the same.
    pub async fn press(&self, how: &str) {
        let stacks = if how == "gate" { 27 } else { 5 };
        self.fresh(&[]).await;
        for slot in 0..stacks {
            self.give(slot, "cobblestone 64").await;
        }
        let all = stacks * 64;
        self.chat("/menu sells").await;
        let (ready, screen) = self.screen_where(|screen| screen.title().as_str() == "Sell Items" && filled(screen.player()).0 == stacks).await;
        let Some(screen) = screen.filter(|_| ready) else { return note("press.txt", &format!("FAIL {how}: the menu didn't come")) };
        let clicks: Vec<usize> = Self::holding(&screen, "minecraft:cobblestone").iter().enumerate().flat_map(|(to, from)| [usize::from(*from), to]).collect();
        let before = self.s7(&format!("count {} COBBLESTONE", self.name)).await;
        let (mark, mut told) = (self.mark(), String::new());
        let button = |screen: &Screen| MenuAction::Click(Click::on(screen, ClickKind::Left, 35).unwrap());
        match how {
            "flow" => {
                self.s7(&format!("slow {} 400", clicks.len())).await;
                let _ = write!(told, "{}", self.flow([clicks, vec![35]].concat()).await);
            }
            _ => {
                let (last, first) = clicks.split_last().unwrap();
                let _ = write!(told, "{}", self.two_clicks(first).await);
                match how {
                    "open" => { self.s7("slow 1 400").await; }
                    "back" => { self.s7("cancel 1").await; }
                    _ => {}
                }
                let Some(screen) = self.screen().await else { return note("press.txt", &format!("FAIL {how}: the menu is gone")) };
                if how == "open" {
                    let given = self.session.menu(MenuCommand::Act(MenuAction::Click(Click::on(&screen, ClickKind::Left, *last as u16).unwrap()))).await;
                    let pressed = self.session.menu(MenuCommand::Act(button(&screen))).await;
                    let _ = write!(told, "; the last click {given:?}, the button behind it {pressed:?}");
                    self.event(mark, |event| matches!(event, SessionEvent::Clicked(_))).await;
                    until(WITHIN, || self.since(mark).iter().filter(|(_, event)| matches!(event, SessionEvent::Clicked(_))).count() >= first.len() + 1).await;
                } else {
                    let _ = write!(told, "; the last click {}", self.fate(MenuAction::Click(Click::on(&screen, ClickKind::Left, *last as u16).unwrap())).await);
                }
                let held = self.s7(&format!("count {} COBBLESTONE", self.name)).await;
                let pressed = Instant::now();
                let fate = match self.screen().await { Some(screen) => self.fate(button(&screen)).await, None => "no menu is left".to_owned() };
                let _ = write!(told, "; the server then {held}; the button {fate} after {:.0?}", pressed.elapsed());
            }
        }
        let closed = self.event(mark, |event| matches!(event, SessionEvent::MenuClosed(_))).await;
        tokio::time::sleep(Duration::from_millis(1200)).await;
        let sold: u32 = self.log("s7-sold").await.iter().filter_map(|line| line.split_once("count=")?.1.split(' ').next()?.parse::<u32>().ok()).sum();
        let sales = self.log("s7-sold").await.len();
        let after = self.s7(&format!("count {} COBBLESTONE", self.name)).await;
        let own = self.own("minecraft:cobblestone").await.slots;
        let (state, open) = (self.server_state().await, self.screen().await.is_some());
        let left = if how == "back" { 64 } else { 0 };
        let ok = sold + left == all as u32 && own == left && after == format!("own={left} menu=0 cursor=0 ground=0") && sales == 1 && closed.is_some() && !open && state.contains("screen=none");
        note("press.txt", &format!(
            "{} {how}: before {before}; {told}\n    sold {sold} in {sales} sale(s); after {after}, and the bot counts {own}; closed: {:?}, the bot has a menu={open}, the server {}",
            if ok { "ok  " } else { "FAIL" }, closed.map(|(_, event)| event), state.split(' ').take(2).collect::<Vec<_>>().join(" ")
        ));
        if open {
            self.close("it").await;
        }
    }
}

fn apart(one: Option<[f64; 3]>, other: Option<[f64; 3]>) -> f64 {
    one.zip(other).map_or(f64::INFINITY, |(a, b)| a.iter().zip(b).map(|(a, b)| (a - b).powi(2)).sum::<f64>().sqrt())
}

fn show(at: Option<[f64; 3]>) -> String {
    at.map_or("?".into(), |[x, y, z]| format!("{x:.2} {y:.2} {z:.2}"))
}
