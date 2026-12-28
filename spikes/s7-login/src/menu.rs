//! The menu trial, which only `--menu` starts: a few stacks from the bot's own slots into the menu's
//! and back, then the menu is closed. The one rule that keeps it from selling is [`may_click`].

use std::{collections::BTreeSet, time::Duration};

use fleet_core::script::menu::{
    Click, ClickKind, Item, MenuAction, PerTick, Screen, ShiftBatch, Slot,
};
use tokio::time::sleep;

use crate::{
    args::Trial,
    summary::{How, Menu, Step},
};

/// Long enough for whatever a menu does behind a click, and for its second look at its slots.
const SETTLE: Duration = Duration::from_millis(700);

/// The slots of the menu that held nothing when it opened. Whatever a plugin puts in as a button is
/// in the others.
fn free(screen: &Screen) -> BTreeSet<u16> {
    screen
        .own()
        .filter(|slot| slot.item().is_none())
        .map(Slot::index)
        .collect()
}

/// Whether the trial may click `slot`: one of the bot's own, or one that was free at the opening and
/// holds nothing or the bot's own kind of item now. A menu's button is never one of these, not even
/// one that appears once something lies in the menu.
fn may_click(screen: &Screen, free: &BTreeSet<u16>, ours: &Item, slot: u16) -> bool {
    let there = screen.slot(slot).and_then(Slot::item);
    let own = slot >= screen.kind().player_start() && slot < screen.kind().player_start() + 36;
    (own || free.contains(&slot)) && there.is_none_or(|item| item.id() == ours.id())
}

/// Whether a stack of ours that is shift-clicked in can only land in the slots that were free at the
/// opening. A shift-click fills up stacks of the same item, wherever they lie, and then takes the
/// first empty slot (fleet-mc's `menu::quick`), and the plugin clicks on whichever that is.
fn lands_free(screen: &Screen, free: &BTreeSet<u16>, ours: &Item) -> bool {
    screen
        .own()
        .filter(|slot| !free.contains(&slot.index()))
        .all(|slot| slot.item().is_some_and(|item| item.id() != ours.id()))
}

const NOT_OURS: Stopped = "the next click would have been on something that isn't the bot's";

/// The menu's slots with our stacks in them.
fn put_in(screen: &Screen, free: &BTreeSet<u16>, ours: &Item) -> Vec<u16> {
    screen
        .own()
        .filter(|slot| {
            free.contains(&slot.index()) && slot.item().is_some_and(|item| item.id() == ours.id())
        })
        .map(Slot::index)
        .collect()
}

/// The first kind of item of which `slots` hold exactly `stacks` stacks. A batch moves every stack
/// that is like the first, so one more would go along.
fn group<'a>(slots: impl Iterator<Item = &'a Slot>, stacks: usize) -> Option<Item> {
    let items: Vec<&Item> = slots.filter_map(Slot::item).collect();
    items
        .iter()
        .find(|item| items.iter().filter(|other| other.id() == item.id()).count() == stacks)
        .map(|item| (*item).clone())
}

/// How many of `ours` the slots hold, as items: stacks can come back in another size.
fn count<'a>(slots: impl Iterator<Item = &'a Slot>, ours: &Item) -> u32 {
    slots
        .filter_map(Slot::item)
        .filter(|item| item.id() == ours.id())
        .map(|item| item.count().get())
        .sum()
}

type Stopped = &'static str;

/// What the trial needs of the bot (`visit::Bot`; the tests have one of their own).
pub trait Hands {
    fn log(&self, words: &str);
    /// The open menu: none for the bot's own inventory.
    async fn menu(&self) -> Option<Screen>;
    /// The bot's 36 slots, as its own inventory numbers them: 9 to 44.
    async fn own_slots(&self) -> Option<Vec<Slot>>;
    async fn command(&self, command: &str);
    async fn close(&self, screen: &Screen);
    /// Sends one action and waits for what became of it.
    async fn fate(&self, action: MenuAction) -> (String, Option<Duration>);
    /// What the trial has come to so far: a visit can end at any moment.
    fn report(&self, menu: &Menu);
}

/// Runs the user's command and waits for the menu it opens, and until that has looked the same for a
/// second: in one that is still filling, a button's slot seems free.
async fn open(bot: &impl Hands, command: &str) -> Result<Screen, Stopped> {
    bot.log("the menu's command goes out");
    bot.command(command).await;
    let (mut last, mut same) = (None::<Screen>, 0);
    for _ in 0..20 {
        sleep(Duration::from_millis(500)).await;
        let now = bot.menu().await;
        if last.is_some() && last.as_ref().map(Screen::id) != now.as_ref().map(Screen::id) {
            return Err("the menu closed or another one took its place before the first click");
        }
        same = if now.is_some() && now == last {
            same + 1
        } else {
            0
        };
        if let Some(now) = now.as_ref().filter(|_| same == 2) {
            return Ok(now.clone());
        }
        last = now;
    }
    Err(if last.is_some() {
        "the menu was still changing after ten seconds"
    } else {
        "the command opened no menu within ten seconds"
    })
}

/// Closes the menu that is open, whichever it is, and one that opens in its place.
async fn close(bot: &impl Hands) {
    for _ in 0..3 {
        let Some(open) = bot.menu().await else { return };
        bot.close(&open).await;
        sleep(SETTLE).await;
    }
}

struct Run<'a, Bot> {
    bot: &'a Bot,
    menu: &'a mut Menu,
    free: BTreeSet<u16>,
    ours: &'a Item,
    first: Screen,
}

pub async fn trial(bot: &impl Hands, trial: &Trial) {
    let mut menu = Menu::new(trial.stacks);
    let Some(own) = bot.own_slots().await else {
        return;
    };
    let Some(ours) = group(own.iter(), trial.stacks) else {
        menu.how = How::NotBegun("the bot must hold exactly that many stacks of one kind of item");
        return bot.report(&menu);
    };
    if bot.menu().await.is_some() {
        menu.how = How::NotBegun("a menu was already open, which the bot hadn't asked for");
        return bot.report(&menu);
    }
    menu.how = How::Running;
    bot.report(&menu);
    let ended = match open(bot, &trial.command).await {
        Ok(first) => {
            menu.rows = first.kind().grid().map(|grid| u16::from(grid.rows));
            Run {
                bot,
                menu: &mut menu,
                free: free(&first),
                ours: &ours,
                first,
            }
            .whole(trial.stacks)
            .await
        }
        Err(why) => Err(why),
    };
    close(bot).await;
    sleep(Duration::from_secs(3)).await;
    let after = bot
        .own_slots()
        .await
        .map(|slots| count(slots.iter(), &ours));
    menu.how = ended.map_or_else(How::Stopped, |()| How::Whole);
    menu.all_back = after.map(|after| after >= count(own.iter(), &ours));
    bot.report(&menu);
}

impl<Bot: Hands> Run<'_, Bot> {
    async fn whole(&mut self, stacks: usize) -> Result<(), Stopped> {
        let ended = self.rounds(stacks).await;
        // Whatever went wrong, what is still in the menu is taken back first.
        match (ended, self.screen().await) {
            (Err(why), Ok(screen)) if !put_in(&screen, &self.free, self.ours).is_empty() => {
                self.take_back().await.and(Err(why))
            }
            (ended, _) => ended,
        }
    }

    /// The menu as it is now, as long as it's still the same one.
    async fn screen(&self) -> Result<Screen, Stopped> {
        self.bot.menu().await.filter(|now| now.id() == self.first.id()).ok_or("the menu closed or another one took its place. A click that was on its way then may have landed in that one")
    }

    fn step(&mut self, what: String, fate: String, took: Option<Duration>) {
        self.bot.log(&format!(
            "menu: {what}: {fate}{}",
            took.map_or(String::new(), |took| format!(
                " after {} ms",
                took.as_millis()
            ))
        ));
        self.menu.steps.push(Step { what, fate, took });
        self.bot.report(self.menu);
    }

    async fn act(&mut self, what: String, action: MenuAction) -> Result<(), Stopped> {
        let (fate, took) = self.bot.fate(action).await;
        let unanswered = matches!(fate.as_str(), "unanswered" | "no fate");
        self.step(what, fate, took);
        if unanswered {
            Err("the server left a click without an answer")
        } else {
            Ok(())
        }
    }

    async fn click(&mut self, what: String, kind: ClickKind, slot: u16) -> Result<(), Stopped> {
        let screen = self.screen().await?;
        if !may_click(&screen, &self.free, self.ours, slot) {
            return Err(NOT_OURS);
        }
        if kind == ClickKind::Shift && slot >= screen.kind().player_start() {
            self.lands_free(&screen)?;
        }
        let click = Click::on(&screen, kind, slot).map_err(|_| "the menu has no such slot")?;
        self.act(what, MenuAction::Click(click)).await
    }

    async fn rounds(&mut self, stacks: usize) -> Result<(), Stopped> {
        if !self.first.kind().takes_shift_batches() {
            return Err("it isn't a menu of plain rows");
        }
        if self.free.len() < stacks {
            return Err("the menu has too few free slots");
        }
        // First as a script does it: `menu.shift_click_all(slot, 1)`.
        let screen = self.screen().await?;
        self.lands_free(&screen)?;
        let from = self
            .own(&screen)
            .first()
            .copied()
            .ok_or("the bot's stacks aren't to be seen in the menu")?;
        let batch = ShiftBatch::on(&screen, from, PerTick::try_from(1).ok())
            .map_err(|_| "the menu takes no batch")?;
        if !batch
            .slots()
            .all(|slot| may_click(&screen, &self.free, self.ours, slot))
        {
            return Err(NOT_OURS);
        }
        self.act(
            format!("{stacks} stacks in, with one `shift_click_all(slot, 1)`"),
            MenuAction::ShiftBatch(Box::new(batch)),
        )
        .await?;
        self.arrived(stacks).await?;
        self.take_back().await?;
        // Then one by one, so that each has a fate of its own.
        for number in 1..=stacks {
            let screen = self.screen().await?;
            let Some(from) = self.own(&screen).first().copied() else {
                break;
            };
            self.click(
                format!("stack {number} in by itself"),
                ClickKind::Shift,
                from,
            )
            .await?;
            sleep(Duration::from_millis(100)).await;
        }
        self.arrived(stacks).await?;
        self.take_back().await
    }

    /// No stack goes in where it could land on something that isn't the bot's.
    fn lands_free(&self, screen: &Screen) -> Result<(), Stopped> {
        if lands_free(screen, &self.free, self.ours) {
            Ok(())
        } else {
            Err(
                "the menu has an item like the bot's in a slot that wasn't free, or has cleared such a slot, and a stack would have landed there",
            )
        }
    }

    /// The bot's own slots with our stacks in them.
    fn own(&self, screen: &Screen) -> Vec<u16> {
        screen
            .player()
            .filter(|slot| slot.item().is_some_and(|item| item.id() == self.ours.id()))
            .map(Slot::index)
            .collect()
    }

    /// Where the stacks are a moment later: that is what counts, whatever the clicks' fates say.
    async fn arrived(&mut self, stacks: usize) -> Result<(), Stopped> {
        sleep(SETTLE).await;
        let screen = self.screen().await?;
        let (there, left) = (
            put_in(&screen, &self.free, self.ours).len(),
            self.own(&screen).len(),
        );
        let cursor = if screen.cursor().is_some() {
            ", one on the cursor"
        } else {
            ""
        };
        self.step(
            "where they are then".into(),
            format!("{there} of {stacks} in the menu, {left} with the bot{cursor}"),
            None,
        );
        if there == 0 && left == 0 && screen.cursor().is_none() {
            return Err(
                "the stacks are neither in the menu nor with the bot: the server took them",
            );
        }
        Ok(())
    }

    /// Everything of ours out of the menu: with shift-clicks, and where those don't do it with a click
    /// on the stack and one on a free slot of the bot's own.
    async fn take_back(&mut self) -> Result<(), Stopped> {
        let screen = self.screen().await?;
        for (at, slot) in put_in(&screen, &self.free, self.ours)
            .into_iter()
            .enumerate()
        {
            self.click(format!("stack {} back", at + 1), ClickKind::Shift, slot)
                .await?;
            sleep(Duration::from_millis(100)).await;
        }
        sleep(SETTLE).await;
        let screen = self.screen().await?;
        for slot in put_in(&screen, &self.free, self.ours) {
            self.click(
                format!("slot {slot} onto the cursor"),
                ClickKind::Left,
                slot,
            )
            .await?;
            self.put_down().await?;
        }
        if self.screen().await?.cursor().is_some() {
            self.put_down().await?;
        }
        sleep(SETTLE).await;
        let screen = self.screen().await?;
        let (there, with_bot) = (
            put_in(&screen, &self.free, self.ours).len(),
            self.own(&screen).len(),
        );
        self.step(
            "where they are then".into(),
            format!("{there} in the menu, {with_bot} with the bot"),
            None,
        );
        if there == 0 && screen.cursor().is_none() {
            return Ok(());
        }
        Err("the menu doesn't give a stack back")
    }

    async fn put_down(&mut self) -> Result<(), Stopped> {
        let screen = self.screen().await?;
        let slot = screen
            .player()
            .find(|slot| slot.item().is_none())
            .map(Slot::index)
            .ok_or("the bot has no free slot")?;
        self.click(
            "the cursor's stack into a free slot of the bot's".into(),
            ClickKind::Left,
            slot,
        )
        .await
    }
}

#[cfg(test)]
mod tests {
    use std::{
        cell::{Cell, RefCell},
        num::NonZeroU32,
    };

    use fleet_core::script::menu::{ClickGate, ItemData, ScreenId, ScreenKind, StateId, WindowId};

    use super::*;

    fn item(id: &str, count: u32) -> Item {
        Item::new(
            id.parse().unwrap(),
            NonZeroU32::new(count).unwrap(),
            ItemData::new(Vec::new()),
        )
    }

    /// A menu of four rows with a button in slot 35 and a pane in slot 27, and the bot's 36 slots
    /// behind it with `own` from its first on.
    fn menu(inside: &[(usize, Item)], own: &[Item]) -> Screen {
        let mut slots = vec![None; 72];
        slots[27] = Some(item("minecraft:gray_stained_glass_pane", 1));
        slots[35] = Some(item("minecraft:lime_stained_glass_pane", 1));
        for (slot, held) in inside {
            slots[*slot] = Some(held.clone());
        }
        for (at, held) in own.iter().enumerate() {
            slots[36 + at] = Some(held.clone());
        }
        Screen::shown(ScreenKind::Generic9x4, "Sell", slots, None)
    }

    /// The number of a session's `count`th menu.
    fn opening(count: u32) -> ScreenId {
        let mut gate = ClickGate::new();
        for _ in 1..count {
            gate.opened(WindowId::new(1));
        }
        gate.opened(WindowId::new(1))
    }

    /// A pretend server. Its menu opens at the user's command, and a shift-click there does what it
    /// does in a chest: it fills up stacks of the same item, and then takes the first empty slot.
    struct Server {
        /// What the menu shows when it opens, and the bot's own 36 slots.
        shows: Vec<Option<Item>>,
        own: RefCell<Vec<Option<Item>>>,
        /// The menu that is open, by its number.
        open: RefCell<Option<(u32, Vec<Option<Item>>)>>,
        /// Another menu stands in the first one's place from this act on.
        swaps: Option<usize>,
        /// The same, from this look on.
        settles: Option<u32>,
        /// It never stops changing: each look is another state of it.
        restless: bool,
        looks: Cell<u32>,
        /// All that reached it: commands, clicks and closes, with the menu's number.
        got: RefCell<Vec<String>>,
        report: RefCell<Option<Menu>>,
    }

    impl Server {
        fn new(shows: &[(usize, Item)], own: &[Item]) -> Self {
            let mut slots = vec![None; 36];
            for (slot, item) in shows {
                slots[*slot] = Some(item.clone());
            }
            let mut held: Vec<Option<Item>> = own.iter().cloned().map(Some).collect();
            held.resize(36, None);
            Self {
                shows: slots,
                own: RefCell::new(held),
                open: RefCell::new(None),
                swaps: None,
                settles: None,
                restless: false,
                looks: Cell::new(0),
                got: RefCell::default(),
                report: RefCell::new(None),
            }
        }

        fn note(&self, what: &str, id: u32) {
            self.got.borrow_mut().push(format!("{what} {id}"));
        }

        fn shift(&self, slot: u16) {
            let (mut own, mut open) = (self.own.borrow_mut(), self.open.borrow_mut());
            let Some((_, inside)) = open.as_mut() else {
                return;
            };
            let slot = usize::from(slot);
            let (from, to) = if slot < 36 {
                (&mut inside[slot], &mut *own)
            } else {
                (&mut own[slot - 36], &mut *inside)
            };
            let Some(stack) = from.take() else { return };
            match to.iter().position(|there| {
                there
                    .as_ref()
                    .is_some_and(|there| there.is_like(&stack) && there.count().get() < 64)
            }) {
                Some(at) => to[at] = Some(item(stack.id().as_str(), 64)),
                None => *to.iter_mut().find(|there| there.is_none()).unwrap() = Some(stack),
            }
        }

        async fn run(&self, stacks: usize) -> Menu {
            trial(
                self,
                &Trial {
                    command: "/sell".into(),
                    stacks,
                },
            )
            .await;
            self.report.borrow().clone().unwrap()
        }

        fn clicks(&self) -> Vec<String> {
            self.got
                .borrow()
                .iter()
                .filter(|what| what.starts_with("click"))
                .cloned()
                .collect()
        }
    }

    impl Hands for Server {
        fn log(&self, _: &str) {}

        async fn menu(&self) -> Option<Screen> {
            self.looks.set(self.looks.get() + 1);
            if self.settles == Some(self.looks.get()) {
                *self.open.borrow_mut() = Some((2, vec![None; 36]));
            }
            let state = StateId::new(if self.restless { self.looks.get() } else { 1 });
            let slots = |inside: &[Option<Item>]| {
                inside
                    .iter()
                    .chain(self.own.borrow().iter())
                    .cloned()
                    .collect::<Vec<_>>()
            };
            let open = self.open.borrow();
            let (id, inside) = open.as_ref()?;
            Some(Screen::new(
                opening(*id),
                state,
                ScreenKind::Generic9x4,
                "Sell",
                slots(inside),
                None,
            ))
        }

        async fn own_slots(&self) -> Option<Vec<Slot>> {
            Some(
                menu(
                    &[],
                    &self
                        .own
                        .borrow()
                        .iter()
                        .flatten()
                        .cloned()
                        .collect::<Vec<_>>(),
                )
                .player()
                .cloned()
                .collect(),
            )
        }

        async fn command(&self, _: &str) {
            self.note("command", 0);
            *self.open.borrow_mut() = Some((1, self.shows.clone()));
        }

        async fn close(&self, screen: &Screen) {
            let mut open = self.open.borrow_mut();
            if open
                .as_ref()
                .is_some_and(|(id, _)| screen.id().opening() == u64::from(*id))
            {
                self.note("close", open.take().unwrap().0);
            }
        }

        async fn fate(&self, action: MenuAction) -> (String, Option<Duration>) {
            let slots = match &action {
                MenuAction::ShiftBatch(batch) => batch.slots().collect(),
                MenuAction::Click(click) => vec![click.slot()],
                _ => Vec::new(),
            };
            let id = self.open.borrow().as_ref().map_or(0, |(id, _)| *id);
            for slot in slots {
                self.note(&format!("click {slot} in"), id);
                self.shift(slot);
            }
            if self.swaps == Some(self.clicks().len()) {
                *self.open.borrow_mut() = Some((2, vec![None; 36]));
            }
            ("ok".into(), Some(Duration::from_millis(50)))
        }

        fn report(&self, menu: &Menu) {
            *self.report.borrow_mut() = Some(menu.clone());
        }
    }

    /// Two full stacks for the bot, and a menu with a pane and a button.
    fn server() -> Server {
        let dirt = item("minecraft:dirt", 64);
        Server::new(
            &[
                (27, item("minecraft:gray_stained_glass_pane", 1)),
                (35, item("minecraft:lime_dye", 1)),
            ],
            &[dirt.clone(), dirt],
        )
    }

    #[tokio::test(start_paused = true)]
    async fn a_trial_puts_every_stack_in_and_takes_it_back() {
        let server = server();
        let menu = server.run(2).await;
        assert_eq!(
            (menu.how, menu.all_back, menu.rows),
            (How::Whole, Some(true), Some(4)),
            "{menu:?}"
        );
        assert_eq!(server.clicks().len(), 8, "{:?}", server.got.borrow());
        assert_eq!(
            server.got.borrow().last().map(String::as_str),
            Some("close 1")
        );
    }

    /// A shift-click fills up the button's stack before it takes a free slot.
    #[tokio::test(start_paused = true)]
    async fn nothing_is_clicked_in_a_menu_that_shows_the_bots_own_item() {
        let dirt = item("minecraft:dirt", 64);
        let server = Server::new(&[(35, item("minecraft:dirt", 1))], &[dirt.clone(), dirt]);
        let menu = server.run(2).await;
        assert_eq!(server.clicks(), [""; 0], "{menu:?}");
        assert!(
            matches!(menu.how, How::Stopped(why) if why.contains("an item like the bot's")),
            "{menu:?}"
        );
        assert_eq!(*server.got.borrow(), ["command 0", "close 1"]);
    }

    #[tokio::test(start_paused = true)]
    async fn no_command_goes_out_while_a_menu_is_open() {
        let server = server();
        *server.open.borrow_mut() = Some((7, vec![None; 36]));
        let menu = server.run(2).await;
        assert!(
            matches!(menu.how, How::NotBegun(why) if why.contains("already open")),
            "{menu:?}"
        );
        assert_eq!(*server.got.borrow(), [""; 0]);
    }

    #[tokio::test(start_paused = true)]
    async fn nothing_is_clicked_in_a_menu_that_never_stops_changing() {
        let server = Server {
            restless: true,
            ..server()
        };
        let menu = server.run(2).await;
        assert!(
            matches!(menu.how, How::Stopped(why) if why.contains("still changing")),
            "{menu:?}"
        );
        assert_eq!(
            *server.got.borrow(),
            ["command 0", "close 1"],
            "and it's closed"
        );
    }

    #[tokio::test(start_paused = true)]
    async fn another_menu_in_its_place_gets_no_click_and_is_closed() {
        let server = Server {
            swaps: Some(2),
            ..server()
        };
        let menu = server.run(2).await;
        assert!(
            matches!(menu.how, How::Stopped(why) if why.contains("another one")),
            "{menu:?}"
        );
        assert_eq!(
            *server.got.borrow(),
            ["command 0", "click 36 in 1", "click 37 in 1", "close 2"]
        );
    }

    /// The first look is the one before the command, the second one sees the menu.
    #[tokio::test(start_paused = true)]
    async fn a_menu_that_another_one_replaces_before_it_has_settled_gets_no_click() {
        let server = Server {
            settles: Some(3),
            ..server()
        };
        let menu = server.run(2).await;
        assert!(
            matches!(menu.how, How::Stopped(why) if why.contains("before the first click")),
            "{menu:?}"
        );
        assert_eq!(*server.got.borrow(), ["command 0", "close 2"]);
    }

    #[tokio::test(start_paused = true)]
    async fn a_trial_that_is_cut_off_leaves_what_it_did() {
        let server = server();
        let cut = tokio::time::timeout(
            Duration::from_secs(3),
            trial(
                &server,
                &Trial {
                    command: "/sell".into(),
                    stacks: 2,
                },
            ),
        )
        .await;
        assert!(cut.is_err());
        let menu = server.report.borrow().clone();
        assert!(
            menu.as_ref()
                .is_some_and(|menu| menu.how == How::Running && !menu.steps.is_empty()),
            "{menu:?}"
        );
    }

    #[test]
    fn a_button_is_never_clicked_whenever_it_came() {
        let dirt = item("minecraft:dirt", 64);
        let opened = menu(&[], &[dirt.clone(), dirt.clone()]);
        let free = free(&opened);
        // A stack of ours lies in slot 0, and a second button has appeared in slot 34.
        let now = menu(
            &[(0, dirt.clone()), (34, item("minecraft:emerald", 1))],
            std::slice::from_ref(&dirt),
        );
        for (slot, may) in [
            (0, true),
            (1, true),
            (27, false),
            (34, false),
            (35, false),
            (36, true),
            (37, true),
            (71, true),
            (72, false),
            (999, false),
        ] {
            assert_eq!(may_click(&now, &free, &dirt, slot), may, "slot {slot}");
        }
    }

    /// Where a menu's own button is the very item the bot sells, it isn't ours for that.
    #[test]
    fn a_button_that_looks_like_the_bots_item_stays_untouched() {
        let pane = item("minecraft:lime_stained_glass_pane", 64);
        let opened = menu(&[], &[pane.clone(), pane.clone()]);
        let free = free(&opened);
        let now = menu(&[(3, pane.clone())], &[]);
        assert_eq!(put_in(&now, &free, &pane), [3]);
        assert!(!may_click(&now, &free, &pane, 35));
    }

    #[test]
    fn a_stack_goes_in_only_where_it_can_land_on_nothing_but_free_slots() {
        let dirt = item("minecraft:dirt", 64);
        let opened = menu(&[(5, item("minecraft:emerald", 1))], &[]);
        let free = free(&opened);
        assert!(lands_free(&opened, &free, &dirt));
        assert!(
            lands_free(
                &menu(&[(5, item("minecraft:emerald", 1)), (0, dirt.clone())], &[]),
                &free,
                &dirt
            ),
            "our own stack"
        );
        assert!(
            !lands_free(&menu(&[(5, item("minecraft:dirt", 1))], &[]), &free, &dirt),
            "a button that became the bot's item"
        );
        assert!(
            !lands_free(&menu(&[], &[]), &free, &dirt),
            "a button's slot that is empty now"
        );
        assert!(!lands_free(&menu(&[(35, dirt.clone())], &[]), &free, &dirt));
    }

    #[test]
    fn another_item_of_the_bots_is_left_alone() {
        let dirt = item("minecraft:dirt", 64);
        let now = menu(&[], &[dirt.clone(), item("minecraft:diamond", 3)]);
        assert!(!may_click(&now, &free(&now), &dirt, 37));
    }

    #[test]
    fn the_stacks_must_be_exactly_as_many_as_were_asked_for() {
        let (dirt, stone) = (item("minecraft:dirt", 64), item("minecraft:stone", 64));
        let holding = |own: &[Item], stacks| {
            group(menu(&[], own).player(), stacks).map(|item| item.id().as_str().to_owned())
        };
        assert_eq!(
            holding(&[dirt.clone(), dirt.clone()], 2).as_deref(),
            Some("minecraft:dirt")
        );
        assert_eq!(
            holding(&[dirt.clone(), dirt.clone(), dirt.clone()], 2),
            None
        );
        assert_eq!(holding(std::slice::from_ref(&dirt), 2), None);
        assert_eq!(
            holding(&[dirt.clone(), stone.clone(), stone.clone()], 2).as_deref(),
            Some("minecraft:stone")
        );
        assert_eq!(holding(&[], 2), None);
    }

    #[test]
    fn items_are_counted_and_not_stacks() {
        let dirt = item("minecraft:dirt", 40);
        let now = menu(
            &[(0, dirt.clone())],
            &[
                item("minecraft:dirt", 64),
                item("minecraft:dirt", 16),
                item("minecraft:stone", 5),
            ],
        );
        assert_eq!(count(now.player(), &dirt), 80);
    }
}
