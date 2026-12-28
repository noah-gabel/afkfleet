//! The menu trial, which only `--menu` starts: a few stacks from the bot's own slots into the menu's
//! and back, then the menu is closed. The one rule that keeps it from selling is [`may_click`].

use std::{collections::BTreeSet, time::Duration};

use fleet_core::script::menu::{Click, ClickKind, Item, MenuAction, PerTick, Screen, ShiftBatch, Slot};
use tokio::time::sleep;

use crate::{
    args::Trial,
    summary::{How, Menu, Step},
    visit::Bot,
};

/// Long enough for whatever a menu does behind a click, and for its second look at its slots.
const SETTLE: Duration = Duration::from_millis(700);

/// The slots of the menu that held nothing when it opened. Whatever a plugin puts in as a button is
/// in the others.
fn free(screen: &Screen) -> BTreeSet<u16> {
    screen.own().filter(|slot| slot.item().is_none()).map(Slot::index).collect()
}

/// Whether the trial may click `slot`: one of the bot's own, or one that was free at the opening and
/// holds nothing or the bot's own kind of item now. A menu's button is never one of these, not even
/// one that appears once something lies in the menu.
fn may_click(screen: &Screen, free: &BTreeSet<u16>, ours: &Item, slot: u16) -> bool {
    let there = screen.slot(slot).and_then(Slot::item);
    let own = slot >= screen.kind().player_start() && slot < screen.kind().player_start() + 36;
    (own || free.contains(&slot)) && there.is_none_or(|item| item.id() == ours.id())
}

/// The menu's slots with our stacks in them.
fn put_in(screen: &Screen, free: &BTreeSet<u16>, ours: &Item) -> Vec<u16> {
    screen
        .own()
        .filter(|slot| free.contains(&slot.index()) && slot.item().is_some_and(|item| item.id() == ours.id()))
        .map(Slot::index)
        .collect()
}

/// The first kind of item of which `slots` hold exactly `stacks` stacks. A batch moves every stack
/// that is like the first, so one more would go along.
fn group<'a>(slots: impl Iterator<Item = &'a Slot>, stacks: usize) -> Option<Item> {
    let items: Vec<&Item> = slots.filter_map(Slot::item).collect();
    items.iter().find(|item| items.iter().filter(|other| other.id() == item.id()).count() == stacks).map(|item| (*item).clone())
}

/// How many of `ours` the slots hold, as items: stacks can come back in another size.
fn count<'a>(slots: impl Iterator<Item = &'a Slot>, ours: &Item) -> u32 {
    slots.filter_map(Slot::item).filter(|item| item.id() == ours.id()).map(|item| item.count().get()).sum()
}

struct Run<'a> {
    bot: &'a Bot,
    menu: Menu,
    free: BTreeSet<u16>,
    ours: Item,
    first: Screen,
}

type Stopped = &'static str;

pub async fn trial(bot: &Bot, trial: &Trial) -> Menu {
    let mut menu = Menu::new(trial.stacks);
    let Some(ours) = bot.own_slots().await.and_then(|slots| group(slots.iter(), trial.stacks)) else {
        menu.how = How::NotBegun("the bot must hold exactly that many stacks of one kind of item");
        return menu;
    };
    let before = bot.own_slots().await.map(|slots| count(slots.iter(), &ours));
    let Some(first) = bot.open(&trial.command).await else {
        menu.how = How::Stopped("the command opened no menu within ten seconds");
        return menu;
    };
    menu.rows = first.kind().grid().map(|grid| u16::from(grid.rows));
    let mut run = Run { bot, menu, free: free(&first), ours, first };
    let ended = run.rounds(trial.stacks).await;
    // Whatever went wrong, what is still in the menu is taken back first.
    let ended = match (ended, run.screen().await) {
        (Err(why), Ok(screen)) if !put_in(&screen, &run.free, &run.ours).is_empty() => run.take_back().await.and(Err(why)),
        (ended, _) => ended,
    };
    run.menu.how = ended.map_or_else(How::Stopped, |()| How::Whole);
    if let Ok(screen) = run.screen().await {
        bot.close(&screen).await;
    }
    sleep(Duration::from_secs(3)).await;
    let after = bot.own_slots().await.map(|slots| count(slots.iter(), &run.ours));
    run.menu.all_back = before.zip(after).map(|(before, after)| after >= before);
    run.menu
}

impl Run<'_> {
    /// The menu as it is now, as long as it's still the same one.
    async fn screen(&self) -> Result<Screen, Stopped> {
        self.bot.screen().await.filter(|now| now.id() == self.first.id()).ok_or("the menu closed or another one opened")
    }

    fn step(&mut self, what: String, fate: String, took: Option<Duration>) {
        self.bot.log(&format!("menu: {what}: {fate}{}", took.map_or(String::new(), |took| format!(" after {} ms", took.as_millis()))));
        self.menu.steps.push(Step { what, fate, took });
    }

    async fn act(&mut self, what: String, action: MenuAction) -> Result<(), Stopped> {
        let (fate, took) = self.bot.fate(action).await;
        let unanswered = matches!(fate.as_str(), "unanswered" | "no fate");
        self.step(what, fate, took);
        if unanswered { Err("the server left a click without an answer") } else { Ok(()) }
    }

    async fn click(&mut self, what: String, kind: ClickKind, slot: u16) -> Result<(), Stopped> {
        let screen = self.screen().await?;
        if !may_click(&screen, &self.free, &self.ours, slot) {
            return Err("the next click would have been on something that isn't the bot's");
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
        let from = self.own(&screen).first().copied().ok_or("the bot's stacks aren't to be seen in the menu")?;
        let batch = ShiftBatch::on(&screen, from, PerTick::try_from(1).ok()).map_err(|_| "the menu takes no batch")?;
        self.act(format!("{stacks} stacks in, with one `shift_click_all(slot, 1)`"), MenuAction::ShiftBatch(Box::new(batch))).await?;
        self.arrived(stacks).await?;
        self.take_back().await?;
        // Then one by one, so that each has a fate of its own.
        for number in 1..=stacks {
            let screen = self.screen().await?;
            let Some(from) = self.own(&screen).first().copied() else { break };
            self.click(format!("stack {number} in by itself"), ClickKind::Shift, from).await?;
            sleep(Duration::from_millis(100)).await;
        }
        self.arrived(stacks).await?;
        self.take_back().await
    }

    /// The bot's own slots with our stacks in them.
    fn own(&self, screen: &Screen) -> Vec<u16> {
        screen.player().filter(|slot| slot.item().is_some_and(|item| item.id() == self.ours.id())).map(Slot::index).collect()
    }

    /// Where the stacks are a moment later: that is what counts, whatever the clicks' fates say.
    async fn arrived(&mut self, stacks: usize) -> Result<(), Stopped> {
        sleep(SETTLE).await;
        let screen = self.screen().await?;
        let (there, left) = (put_in(&screen, &self.free, &self.ours).len(), self.own(&screen).len());
        let cursor = if screen.cursor().is_some() { ", one on the cursor" } else { "" };
        self.step("where they are then".into(), format!("{there} of {stacks} in the menu, {left} with the bot{cursor}"), None);
        if there == 0 && left == 0 && screen.cursor().is_none() {
            return Err("the stacks are neither in the menu nor with the bot: the server took them");
        }
        Ok(())
    }

    /// Everything of ours out of the menu: with shift-clicks, and where those don't do it with a click
    /// on the stack and one on a free slot of the bot's own.
    async fn take_back(&mut self) -> Result<(), Stopped> {
        let screen = self.screen().await?;
        for (at, slot) in put_in(&screen, &self.free, &self.ours).into_iter().enumerate() {
            self.click(format!("stack {} back", at + 1), ClickKind::Shift, slot).await?;
            sleep(Duration::from_millis(100)).await;
        }
        sleep(SETTLE).await;
        let screen = self.screen().await?;
        for slot in put_in(&screen, &self.free, &self.ours) {
            self.click(format!("slot {slot} onto the cursor"), ClickKind::Left, slot).await?;
            self.put_down().await?;
        }
        if self.screen().await?.cursor().is_some() {
            self.put_down().await?;
        }
        sleep(SETTLE).await;
        let screen = self.screen().await?;
        let (there, with_bot) = (put_in(&screen, &self.free, &self.ours).len(), self.own(&screen).len());
        self.step("where they are then".into(), format!("{there} in the menu, {with_bot} with the bot"), None);
        if there == 0 && screen.cursor().is_none() {
            return Ok(());
        }
        Err("the menu doesn't give a stack back")
    }

    async fn put_down(&mut self) -> Result<(), Stopped> {
        let screen = self.screen().await?;
        let slot = screen.player().find(|slot| slot.item().is_none()).map(Slot::index).ok_or("the bot has no free slot")?;
        self.click("the cursor's stack into a free slot of the bot's".into(), ClickKind::Left, slot).await
    }
}

#[cfg(test)]
mod tests {
    use std::num::NonZeroU32;

    use fleet_core::script::menu::{ItemData, ScreenKind};

    use super::*;

    fn item(id: &str, count: u32) -> Item {
        Item::new(id.parse().unwrap(), NonZeroU32::new(count).unwrap(), ItemData::new(Vec::new()))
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

    #[test]
    fn a_button_is_never_clicked_whenever_it_came() {
        let dirt = item("minecraft:dirt", 64);
        let opened = menu(&[], &[dirt.clone(), dirt.clone()]);
        let free = free(&opened);
        // A stack of ours lies in slot 0, and a second button has appeared in slot 34.
        let now = menu(&[(0, dirt.clone()), (34, item("minecraft:emerald", 1))], std::slice::from_ref(&dirt));
        for (slot, may) in [(0, true), (1, true), (27, false), (34, false), (35, false), (36, true), (37, true), (71, true), (72, false), (999, false)] {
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
    fn another_item_of_the_bots_is_left_alone() {
        let dirt = item("minecraft:dirt", 64);
        let now = menu(&[], &[dirt.clone(), item("minecraft:diamond", 3)]);
        assert!(!may_click(&now, &free(&now), &dirt, 37));
    }

    #[test]
    fn the_stacks_must_be_exactly_as_many_as_were_asked_for() {
        let (dirt, stone) = (item("minecraft:dirt", 64), item("minecraft:stone", 64));
        let holding = |own: &[Item], stacks| group(menu(&[], own).player(), stacks).map(|item| item.id().as_str().to_owned());
        assert_eq!(holding(&[dirt.clone(), dirt.clone()], 2).as_deref(), Some("minecraft:dirt"));
        assert_eq!(holding(&[dirt.clone(), dirt.clone(), dirt.clone()], 2), None);
        assert_eq!(holding(std::slice::from_ref(&dirt), 2), None);
        assert_eq!(holding(&[dirt.clone(), stone.clone(), stone.clone()], 2).as_deref(), Some("minecraft:stone"));
        assert_eq!(holding(&[], 2), None);
    }

    #[test]
    fn items_are_counted_and_not_stacks() {
        let dirt = item("minecraft:dirt", 40);
        let now = menu(&[(0, dirt.clone())], &[item("minecraft:dirt", 64), item("minecraft:dirt", 16), item("minecraft:stone", 5)]);
        assert_eq!(count(now.player(), &dirt), 80);
    }
}
