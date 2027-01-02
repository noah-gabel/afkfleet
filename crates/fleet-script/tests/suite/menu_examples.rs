//! The five menu examples, run as written against the fake world through
//! the screens a server shows them (Plan.md P16.12; ADR-0036, M13, M17;
//! ADR-0052). The harness's screens are copied: their titles, their
//! buttons' slots and items.

use core::num::NonZeroU32;
use core::time::Duration;
use std::sync::Arc;

use fleet_core::mc::MenuCommand;
use fleet_core::mode::HotbarSlot;
use fleet_core::script::menu::{
    BotInventory, ClickGate, ClickKind, Item, ItemData, MenuAction, Screen, ScreenKind, StateId,
    WindowId,
};
use fleet_core::script::{ClickOutcome, HookEvent, Input, Limited, MouseButton, Refusal, Script};
use fleet_script::{Action, EXAMPLES, Instance, PressKind, compile};

use crate::support::{World, id};

fn instance_of(name: &str) -> Instance {
    let example = EXAMPLES
        .iter()
        .find(|example| example.id == name)
        .expect("an example of that name");
    let script = Script::try_from(example.draft()).unwrap();
    Instance::new(
        Arc::new(compile(&script).unwrap()),
        7,
        crate::support::still(),
    )
}

fn item(kind: &str, count: u32) -> Item {
    Item::new(
        id(kind),
        NonZeroU32::new(count).unwrap(),
        ItemData::new(Vec::new()),
    )
}

fn named(kind: &str, name: &str) -> Item {
    item(kind, 1).named(name)
}

fn turtle_master() -> Item {
    item("minecraft:potion", 1).with_potion(Some("minecraft:turtle_master"))
}

/// An auction listing as the harness draws it.
fn listing(kind: &str, price: u32, seller: &str) -> Item {
    let base = if kind == "minecraft:potion" {
        turtle_master()
    } else {
        item(kind, 1)
    };
    base.with_lore([
        format!("Price: ${price}.00"),
        format!("Seller: {seller}"),
        "Expires in: 59m 0s".to_owned(),
    ])
}

/// The screen `kind` titled `title`, opened anew in `gate`, with `items` in
/// its numbering (its own slots first, then the bot's 36).
fn screen(gate: &mut ClickGate, kind: ScreenKind, title: &str, items: Vec<Option<Item>>) -> Screen {
    let id = gate.opened(WindowId::new(1));
    Screen::new(id, StateId::new(1), kind, title, items, None)
}

/// `items` at their slots, nothing elsewhere, `len` slots in all.
fn laid_out(len: usize, items: &[(usize, Item)]) -> Vec<Option<Item>> {
    let mut slots = vec![None; len];
    for (slot, item) in items {
        slots[*slot] = Some(item.clone());
    }
    slots
}

/// The bot's inventory with `items` at window 0's slots.
fn inventory(items: &[(usize, Item)]) -> BotInventory {
    BotInventory::new(laid_out(46, items))
}

/// Opens `screen` for the script, then lets its first step's wait pass.
fn show(world: &mut World, instance: &mut Instance, screen: Screen) {
    world.menu.screen = Some(screen);
    world.run(instance, &HookEvent::MenuOpen);
    step(world, instance);
}

/// Lets a step's wait pass: a second, longer than any 300 to 900 ms.
fn step(world: &mut World, instance: &mut Instance) {
    world.pass(instance, Duration::from_secs(1));
}

/// Tells the script its last action's fate came, `ok`, and lets the next
/// step's wait pass.
fn answer(world: &mut World, instance: &mut Instance) {
    world.run(
        instance,
        &HookEvent::Click(ClickOutcome {
            slot: None,
            answer: Ok(()),
        }),
    );
    step(world, instance);
}

/// Tells the script that nobody knows whether its last click counted: 5 s
/// without an answer.
fn no_answer(world: &mut World, instance: &mut Instance) {
    world.run(
        instance,
        &HookEvent::Click(ClickOutcome {
            slot: None,
            answer: Err(Refusal::Unanswered),
        }),
    );
}

/// The open screen closed.
fn closed(world: &mut World, instance: &mut Instance) {
    world.menu.screen = None;
    world.run(instance, &HookEvent::MenuClose);
}

/// The screen commands since `from` in what the world performed.
fn commands(world: &World, from: usize) -> Vec<MenuCommand> {
    world
        .performed
        .iter()
        .skip(from)
        .filter_map(|action| match action {
            Action::Menu(command) => Some(command.clone()),
            _ => None,
        })
        .collect()
}

/// The clicks since `from`: slot and kind.
fn clicks(world: &World, from: usize) -> Vec<(u16, ClickKind)> {
    commands(world, from)
        .into_iter()
        .filter_map(|command| match command {
            MenuCommand::Act(MenuAction::Click(click)) => Some((click.slot(), click.kind())),
            _ => None,
        })
        .collect()
}

fn closes(world: &World, from: usize) -> usize {
    commands(world, from)
        .iter()
        .filter(|command| matches!(command, MenuCommand::Close(_)))
        .count()
}

/// The harness's sell menu: its bottom row of panes, and Sell at 49. The
/// bot's 36 slots hold `own` at window 0's numbering.
fn sell_menu(gate: &mut ClickGate, own: &[(usize, Item)]) -> Screen {
    sell_menu_with(gate, &[], own)
}

/// The same with `inside` in its own slots, to be sold.
fn sell_menu_with(gate: &mut ClickGate, inside: &[(usize, Item)], own: &[(usize, Item)]) -> Screen {
    let mut items: Vec<(usize, Item)> = (45..54)
        .map(|slot| (slot, named("minecraft:black_stained_glass_pane", " ")))
        .collect();
    items.extend_from_slice(inside);
    items.push((49, named("minecraft:emerald", "Sell")));
    // Window 0's 9 to 44 are this screen's 54 to 89.
    items.extend(own.iter().map(|(slot, item)| (slot + 45, item.clone())));
    screen(
        gate,
        ScreenKind::Generic9x6,
        "Sell Items",
        laid_out(90, &items),
    )
}

// --- The sell macro ---

#[test]
fn the_sell_macro_moves_every_potion_in_presses_sell_and_closes() {
    let mut gate = ClickGate::new();
    let mut world = World::new();
    world.menu.inventory = inventory(&[
        (10, turtle_master()),
        (36, item("minecraft:diamond_sword", 1)),
    ]);
    let mut instance = instance_of("sell_macro");
    world.run(&mut instance, &HookEvent::Join { first: true });
    world.pass(&mut instance, Duration::from_secs(60));
    assert_eq!(world.sent, ["/sell"]);

    let from = world.performed.len();
    show(
        &mut world,
        &mut instance,
        sell_menu(
            &mut gate,
            &[
                (10, turtle_master()),
                (36, item("minecraft:diamond_sword", 1)),
            ],
        ),
    );
    // The potion went in; the sword stays.
    world.menu.screen = Some(sell_menu_with(
        &mut gate,
        &[(0, turtle_master())],
        &[(36, item("minecraft:diamond_sword", 1))],
    ));
    answer(&mut world, &mut instance);
    answer(&mut world, &mut instance);

    assert_eq!(
        clicks(&world, from),
        [(55, ClickKind::Shift), (49, ClickKind::Left)]
    );
    assert_eq!(closes(&world, from), 1);
}

// --- The auction scan ---

fn auction_house(gate: &mut ClickGate, listings: &[(usize, Item)]) -> Screen {
    let mut items: Vec<(usize, Item)> = listings.to_vec();
    items.extend((45..54).map(|slot| (slot, named("minecraft:black_stained_glass_pane", " "))));
    items.push((47, named("minecraft:emerald", "Create")));
    screen(
        gate,
        ScreenKind::Generic9x6,
        "Auction House",
        laid_out(54, &items),
    )
}

fn confirm_screen(gate: &mut ClickGate, title: &str, shown: Item) -> Screen {
    let mut items: Vec<(usize, Item)> = (0..27)
        .map(|slot| (slot, named("minecraft:black_stained_glass_pane", " ")))
        .collect();
    items.push((11, named("minecraft:lime_stained_glass_pane", "Confirm")));
    items.push((13, shown));
    items.push((15, named("minecraft:red_stained_glass_pane", "Cancel")));
    screen(gate, ScreenKind::Generic9x3, title, laid_out(27, &items))
}

#[test]
fn the_auction_scan_buys_the_cheapest_within_budget_once_and_judges_by_the_inventory() {
    let mut gate = ClickGate::new();
    let mut world = World::new();
    let mut instance = instance_of("auction_scan");
    world.run(&mut instance, &HookEvent::Join { first: true });
    world.pass(&mut instance, Duration::from_secs(30));
    assert_eq!(world.sent, ["/ah"]);

    let from = world.performed.len();
    show(
        &mut world,
        &mut instance,
        auction_house(
            &mut gate,
            &[
                (0, listing("minecraft:diamond", 2000, "Expensive")),
                (1, listing("minecraft:diamond", 1400, "Seller1")),
                (2, listing("minecraft:diamond", 1200, "Seller2")),
                (3, listing("minecraft:emerald", 10, "Bait")),
            ],
        ),
    );
    let picked = clicks(&world, from);
    // The plugin opens the confirm on its next tick: the fate first.
    answer(&mut world, &mut instance);
    let shown = listing("minecraft:diamond", 1200, "Seller2").with_lore([
        "Price: $1200.00",
        "Seller: Seller2",
        "Expires in: 58m 59s",
    ]);
    show(
        &mut world,
        &mut instance,
        confirm_screen(&mut gate, "Confirm Purchase", shown),
    );
    let confirmed = clicks(&world, from);
    // The fate of the confirm, and more time: never a second click.
    answer(&mut world, &mut instance);
    world.pass(&mut instance, Duration::from_secs(5));
    let after = clicks(&world, from);
    // The plugin bought and closed the screen: a diamond more.
    world.menu.inventory = inventory(&[(36, item("minecraft:diamond", 1))]);
    world.menu.screen = None;
    world.run(&mut instance, &HookEvent::MenuClose);

    assert_eq!(picked, [(2, ClickKind::Left)]);
    assert_eq!(confirmed, [(2, ClickKind::Left), (11, ClickKind::Left)]);
    assert_eq!(after, confirmed);
    assert_eq!(world.log, ["Bought 1 diamonds for 1200.0."]);
}

#[test]
fn the_auction_scan_confirms_nothing_but_the_listing_it_picked() {
    let mut gate = ClickGate::new();
    let mut world = World::new();
    let mut instance = instance_of("auction_scan");
    world.run(&mut instance, &HookEvent::Join { first: true });
    show(
        &mut world,
        &mut instance,
        auction_house(
            &mut gate,
            &[(0, listing("minecraft:diamond", 900, "Seller1"))],
        ),
    );
    answer(&mut world, &mut instance);
    let from = world.performed.len();

    // Another player bought it; the confirm shows another seller's.
    show(
        &mut world,
        &mut instance,
        confirm_screen(
            &mut gate,
            "Confirm Purchase",
            listing("minecraft:diamond", 900, "Seller9"),
        ),
    );

    assert_eq!(clicks(&world, from), []);
    assert_eq!(closes(&world, from), 1);
    assert_eq!(world.log, ["Not the listing picked; nothing bought."]);
}

/// `seen` as the plugin redraws it in place, `listings` in its slots: the
/// same screen in its next state.
fn redrawn(seen: &Screen, listings: &[(usize, Item)]) -> Screen {
    let mut items: Vec<(usize, Item)> = listings.to_vec();
    items.extend((45..54).map(|slot| (slot, named("minecraft:black_stained_glass_pane", " "))));
    items.push((47, named("minecraft:emerald", "Create")));
    Screen::new(
        seen.id(),
        StateId::new(seen.state().get() + 1),
        ScreenKind::Generic9x6,
        "Auction House",
        laid_out(54, &items),
        None,
    )
}

/// The other player bought the listing the scan picked between its scan
/// and its click (found live, Plan.md P16.17): the plugin refuses the
/// click and draws the next listing in its slot. The scan logs the miss,
/// closes, never clicks the listing now in that slot, and scans again.
#[test]
fn the_auction_scan_logs_a_listing_gone_before_its_click_and_never_clicks_another_in_its_place() {
    let mut gate = ClickGate::new();
    let mut world = World::new();
    let mut instance = instance_of("auction_scan");
    world.run(&mut instance, &HookEvent::Join { first: true });
    world.pass(&mut instance, Duration::from_secs(30));
    let house = auction_house(
        &mut gate,
        &[
            (0, listing("minecraft:diamond", 1400, "Seller2")),
            (1, listing("minecraft:diamond", 1450, "Seller3")),
        ],
    );
    let from = world.performed.len();
    show(&mut world, &mut instance, house.clone());
    let picked = clicks(&world, from);

    world.menu.screen = Some(redrawn(
        &house,
        &[(0, listing("minecraft:diamond", 1450, "Seller3"))],
    ));
    world.run(&mut instance, &HookEvent::MenuUpdate);
    answer(&mut world, &mut instance);
    world.pass(&mut instance, Duration::from_secs(3));
    let after = clicks(&world, from);
    let closed = closes(&world, from);
    world.menu.screen = None;
    world.run(&mut instance, &HookEvent::MenuClose);
    world.pass(&mut instance, Duration::from_secs(30));

    assert_eq!(picked, [(0, ClickKind::Left)]);
    assert_eq!(after, picked, "nothing clicked in its place");
    assert_eq!(closed, 1);
    assert_eq!(
        world.log,
        ["The listing for 1400.0 was gone before the click; nothing bought."]
    );
    assert_eq!(world.sent, ["/ah", "/ah"], "it scans again");
}

/// A confirm screen that comes after the scan gave up on its listing (a
/// slow server) is closed, never confirmed.
#[test]
fn a_confirm_screen_the_scan_no_longer_waits_for_is_closed_unconfirmed() {
    let mut gate = ClickGate::new();
    let mut world = World::new();
    let mut instance = instance_of("auction_scan");
    world.run(&mut instance, &HookEvent::Join { first: true });
    show(
        &mut world,
        &mut instance,
        auction_house(
            &mut gate,
            &[(0, listing("minecraft:diamond", 900, "Seller1"))],
        ),
    );
    answer(&mut world, &mut instance);
    world.pass(&mut instance, Duration::from_secs(3));
    world.menu.screen = None;
    world.run(&mut instance, &HookEvent::MenuClose);
    let from = world.performed.len();

    show(
        &mut world,
        &mut instance,
        confirm_screen(
            &mut gate,
            "Confirm Purchase",
            listing("minecraft:diamond", 900, "Seller1"),
        ),
    );

    assert_eq!(clicks(&world, from), []);
    assert_eq!(closes(&world, from), 1);
    assert_eq!(
        world.log,
        [
            "The listing for 900.0 was gone before the click; nothing bought.",
            "Not the listing picked; nothing bought."
        ]
    );
    assert_eq!(instance.error(), None, "the script runs on");
}

// --- The farm that sells ---

#[test]
fn the_farm_that_sells_sells_its_potions_drops_its_junk_and_nothing_else_then_farms_on() {
    let mut gate = ClickGate::new();
    let mut world = World::new();
    let sword = item("minecraft:diamond_sword", 1);
    let junk = item("minecraft:rotten_flesh", 12);
    let mut instance = instance_of("farm_that_sells");
    let joined = world.run(&mut instance, &HookEvent::Join { first: true });
    world.pass(&mut instance, Duration::from_secs(300));
    let release = world
        .performed
        .contains(&Action::Release(Input::Mouse(MouseButton::Right)));

    let from = world.performed.len();
    show(
        &mut world,
        &mut instance,
        sell_menu(
            &mut gate,
            &[
                (10, turtle_master()),
                (11, junk.clone()),
                (36, sword.clone()),
            ],
        ),
    );
    let inside = [(0, turtle_master())];
    world.menu.screen = Some(sell_menu_with(
        &mut gate,
        &inside,
        &[(11, junk), (36, sword.clone())],
    ));
    answer(&mut world, &mut instance);
    world.menu.screen = Some(sell_menu_with(&mut gate, &inside, &[(36, sword.clone())]));
    answer(&mut world, &mut instance);
    answer(&mut world, &mut instance);
    let closed = closes(&world, from);
    world.menu.screen = None;
    let farm_again = world.run(&mut instance, &HookEvent::MenuClose);

    let farm = [
        Action::SelectHotbar(HotbarSlot::FIRST),
        Action::Press {
            input: Input::Mouse(MouseButton::Right),
            kind: PressKind::Hold,
        },
    ];
    assert!(joined.actions.ends_with(&farm), "{:?}", joined.actions);
    assert!(release);
    assert_eq!(world.sent, ["/sell"]);
    assert_eq!(
        clicks(&world, from),
        [
            (55, ClickKind::Shift),
            (56, ClickKind::DropStack),
            (49, ClickKind::Left)
        ]
    );
    assert_eq!(closed, 1);
    assert_eq!(farm_again.actions, farm);
}

/// The farm's first sell comes 30 to 60 s after a join, then every 5
/// minutes from the last: a farm kicked more often than every 5 minutes
/// still sells (found live, Plan.md P16.17). Here the sell menu never
/// opens, so each sell is only its command.
#[test]
fn the_farms_first_sell_comes_soon_after_a_join_then_every_5_minutes() {
    let mut world = World::new();
    let mut instance = instance_of("farm_that_sells");
    world.run(&mut instance, &HookEvent::Join { first: true });

    world.pass(&mut instance, Duration::from_millis(29_999));
    let before_30_s = world.sent.len();
    world.pass(&mut instance, Duration::from_millis(30_001));
    let by_60_s = world.sent.len();
    world.pass(&mut instance, Duration::from_secs(240));
    let within_5_minutes = world.sent.len();
    world.pass(&mut instance, Duration::from_secs(60));

    assert_eq!((before_30_s, by_60_s, within_5_minutes), (0, 1, 1));
    assert_eq!(world.sent, ["/sell", "/sell"]);
}

#[test]
fn the_farm_that_sells_closes_a_screen_it_didnt_open() {
    let mut gate = ClickGate::new();
    let mut world = World::new();
    let mut instance = instance_of("farm_that_sells");
    world.run(&mut instance, &HookEvent::Join { first: true });
    let from = world.performed.len();

    world.menu.screen = Some(auction_house(&mut gate, &[]));
    world.run(&mut instance, &HookEvent::MenuOpen);

    assert_eq!(closes(&world, from), 1);
    assert_eq!(world.log, ["Closed a screen it didn't open: Auction House"]);
}

// --- The auction lister ---

fn potions_listed(gate: &mut ClickGate, prices: &[(u32, &str)]) -> Screen {
    let listings: Vec<(usize, Item)> = prices
        .iter()
        .enumerate()
        .map(|(slot, (price, seller))| (slot, listing("minecraft:potion", *price, seller)))
        .collect();
    auction_house(gate, &listings)
}

#[test]
fn the_auction_lister_lists_at_the_middle_of_the_three_cheapest_of_others_and_collects() {
    let mut gate = ClickGate::new();
    let mut world = World::new();
    // The potion in hotbar slot 3: window 0's 38.
    world.menu.inventory = inventory(&[(38, turtle_master())]);
    let mut instance = instance_of("auction_lister");
    world.run(&mut instance, &HookEvent::Join { first: true });
    world.pass(&mut instance, Duration::from_secs(600));
    assert_eq!(world.sent, ["/ah"]);

    let from = world.performed.len();
    show(
        &mut world,
        &mut instance,
        potions_listed(
            &mut gate,
            &[
                (500, "Seller1"),
                (300, "AfkBot1"),
                (450, "Seller2"),
                (400, "Seller3"),
                (999, "Seller4"),
            ],
        ),
    );
    let selected = world
        .performed
        .contains(&Action::SelectHotbar(HotbarSlot::try_from(2).unwrap()));
    world.menu.screen = None;
    show(
        &mut world,
        &mut instance,
        confirm_screen(
            &mut gate,
            "Confirm Listing",
            turtle_master().with_lore(["Price: $450.00"]),
        ),
    );
    answer(&mut world, &mut instance);
    let listed = clicks(&world, from);
    // The plugin lists the potion and closes its screen.
    world.menu.inventory = inventory(&[]);
    closed(&mut world, &mut instance);
    world.pass(&mut instance, Duration::from_secs(3));
    let expired_from = world.performed.len();
    show(
        &mut world,
        &mut instance,
        auction_house_titled(
            &mut gate,
            "Expired Listings",
            &[(0, turtle_master()), (1, turtle_master())],
        ),
    );
    answer(&mut world, &mut instance);

    assert!(selected);
    assert_eq!(world.sent, ["/ah", "/ah sell 450", "/ah expired"]);
    assert_eq!(listed, [(11, ClickKind::Left)]);
    assert_eq!(
        clicks(&world, expired_from),
        [(0, ClickKind::Left), (0, ClickKind::Left)]
    );
}

/// The harness lists what's in the hand at `/ah sell`, and the bot holds
/// another item: the potion is selected behind the auction house's close and
/// ahead of the line, in one hook. The session keeps the two in that order
/// (Plan.md P18.36).
#[test]
fn the_lister_selects_its_potion_ahead_of_the_line_that_lists_it() {
    let mut gate = ClickGate::new();
    let mut world = World::new();
    // Something else in the slot the bot holds, the potion in slot 6.
    world.menu.inventory = inventory(&[
        (36, named("minecraft:diamond_pickaxe", "Diamond Pickaxe")),
        (41, turtle_master()),
    ]);
    let mut instance = instance_of("auction_lister");
    world.run(&mut instance, &HookEvent::Join { first: true });
    world.pass(&mut instance, Duration::from_secs(30));
    let from = world.performed.len();
    show(
        &mut world,
        &mut instance,
        potions_listed(
            &mut gate,
            &[(500, "Seller1"), (450, "Seller2"), (400, "Seller3")],
        ),
    );

    let listing: Vec<&str> = (world.performed.iter().skip(from))
        .filter_map(|action| match action {
            Action::Menu(MenuCommand::Close(_)) => Some("close"),
            Action::SelectHotbar(slot) if slot.get() == 5 => Some("select the potion"),
            Action::SelectHotbar(_) => Some("select another slot"),
            Action::Send { .. } => Some("send"),
            _ => None,
        })
        .collect();
    assert_eq!(listing, ["close", "select the potion", "send"]);
    assert_eq!(world.sent, ["/ah", "/ah sell 450"]);
}

fn auction_house_titled(gate: &mut ClickGate, title: &str, items: &[(usize, Item)]) -> Screen {
    let mut items: Vec<(usize, Item)> = items.to_vec();
    items.extend((45..54).map(|slot| (slot, named("minecraft:black_stained_glass_pane", " "))));
    screen(gate, ScreenKind::Generic9x6, title, laid_out(54, &items))
}

#[test]
fn a_bait_below_the_floor_never_sets_the_listers_price() {
    let mut gate = ClickGate::new();
    let mut world = World::new();
    world.menu.inventory = inventory(&[(36, turtle_master())]);
    let mut instance = instance_of("auction_lister");
    world.run(&mut instance, &HookEvent::Join { first: true });
    world.pass(&mut instance, Duration::from_secs(600));

    show(
        &mut world,
        &mut instance,
        potions_listed(
            &mut gate,
            &[
                (10, "Bait1"),
                (20, "Bait2"),
                (30, "Bait3"),
                (450, "Seller1"),
            ],
        ),
    );

    assert_eq!(world.sent, ["/ah"]);
    assert_eq!(world.log, ["Not listed at 20.0: below the floor."]);
}

/// The lister closes the auction house itself before it lists, and the
/// runtime tells it of that close as of any other (found live, Plan.md
/// P16.17: it took that close for the confirm's and sent `/ah expired`,
/// whose screen replaced Confirm Listing before it was confirmed). Only
/// Confirm Listing's own close moves it on to the expired listings.
#[test]
fn the_lister_hears_its_own_close_of_the_auction_house_and_still_confirms_its_listing() {
    let mut gate = ClickGate::new();
    let mut world = World::new();
    world.menu.inventory = inventory(&[(38, turtle_master())]);
    let mut instance = instance_of("auction_lister");
    world.run(&mut instance, &HookEvent::Join { first: true });
    world.pass(&mut instance, Duration::from_secs(30));
    show(
        &mut world,
        &mut instance,
        potions_listed(
            &mut gate,
            &[(500, "Seller1"), (450, "Seller2"), (400, "Seller3")],
        ),
    );
    world.menu.screen = None;
    world.run(&mut instance, &HookEvent::MenuClose);
    let after_its_own_close = world.sent.clone();

    let from = world.performed.len();
    show(
        &mut world,
        &mut instance,
        confirm_screen(
            &mut gate,
            "Confirm Listing",
            turtle_master().with_lore(["Price: $450.00"]),
        ),
    );
    let confirmed = clicks(&world, from);
    world.menu.inventory = inventory(&[]);
    closed(&mut world, &mut instance);
    world.pass(&mut instance, Duration::from_secs(3));

    assert_eq!(after_its_own_close, ["/ah", "/ah sell 450"]);
    assert_eq!(confirmed, [(11, ClickKind::Left)]);
    assert_eq!(world.sent, ["/ah", "/ah sell 450", "/ah expired"]);
}

/// A listing whose screen never came (the server refused `/ah sell`)
/// doesn't hold the next try back: 10 minutes later it reads the prices
/// again.
#[test]
fn a_listing_whose_screen_never_came_doesnt_hold_the_next_try_back() {
    let mut gate = ClickGate::new();
    let mut world = World::new();
    world.menu.inventory = inventory(&[(38, turtle_master())]);
    let mut instance = instance_of("auction_lister");
    world.run(&mut instance, &HookEvent::Join { first: true });
    world.pass(&mut instance, Duration::from_secs(30));
    show(
        &mut world,
        &mut instance,
        potions_listed(
            &mut gate,
            &[(500, "Seller1"), (450, "Seller2"), (400, "Seller3")],
        ),
    );
    world.menu.screen = None;
    world.run(&mut instance, &HookEvent::MenuClose);

    // No Confirm Listing ever opens.
    world.pass(&mut instance, Duration::from_secs(600));

    assert_eq!(world.sent, ["/ah", "/ah sell 450", "/ah"]);
}

/// A server may list at `/ah sell` itself, with no screen that asks (the
/// harness's `confirm off`): the potion left the hotbar, so the lister goes on
/// to its expired listings, as behind a confirm (Plan.md P18.36).
#[rstest::rstest]
#[case::its_only_one(1, None)]
#[case::one_of_two(2, Some(1))]
fn the_lister_collects_its_expired_listings_where_the_server_lists_at_once(
    #[case] before: u32,
    #[case] after: Option<u32>,
) {
    let holding = |potions: Option<u32>| {
        let potions = potions.map(|count| {
            let potion = item("minecraft:potion", count);
            (38, potion.with_potion(Some("minecraft:turtle_master")))
        });
        inventory(&Vec::from_iter(potions))
    };
    let mut gate = ClickGate::new();
    let mut world = World::new();
    world.menu.inventory = holding(Some(before));
    let mut instance = instance_of("auction_lister");
    world.run(&mut instance, &HookEvent::Join { first: true });
    world.pass(&mut instance, Duration::from_secs(30));
    show(
        &mut world,
        &mut instance,
        potions_listed(
            &mut gate,
            &[(500, "Seller1"), (450, "Seller2"), (400, "Seller3")],
        ),
    );
    world.menu.screen = None;
    world.run(&mut instance, &HookEvent::MenuClose);
    world.menu.inventory = holding(after);

    world.pass(&mut instance, Duration::from_secs(15));
    let from = world.performed.len();
    show(
        &mut world,
        &mut instance,
        auction_house_titled(&mut gate, "Expired Listings", &[(0, turtle_master())]),
    );

    assert_eq!(world.sent, ["/ah", "/ah sell 450", "/ah expired"]);
    assert_eq!(clicks(&world, from), [(0, ClickKind::Left)]);
}

/// The potion isn't in the hand: whatever is there would be listed instead.
#[test]
fn a_lister_that_couldnt_select_its_potion_lists_nothing() {
    let mut gate = ClickGate::new();
    let mut world = World::new();
    world.menu.inventory = inventory(&[(38, turtle_master())]);
    let mut instance = instance_of("auction_lister");
    world.run(&mut instance, &HookEvent::Join { first: true });
    world.pass(&mut instance, Duration::from_secs(30));
    // The script's step comes within a second: a selection is too soon there.
    let by_then = fleet_core::time::add(world.now, Duration::from_secs(1));
    assert_eq!(world.limiter.try_act(Limited::Hotbar, by_then), Ok(()));
    show(
        &mut world,
        &mut instance,
        potions_listed(
            &mut gate,
            &[(500, "Seller1"), (450, "Seller2"), (400, "Seller3")],
        ),
    );
    world.menu.screen = None;
    world.run(&mut instance, &HookEvent::MenuClose);
    let sent = world.sent.clone();
    // The next try is on time.
    world.pass(&mut instance, Duration::from_secs(600));

    assert_eq!(sent, ["/ah"]);
    assert_eq!(
        world.log,
        ["The potion's slot couldn't be selected: too_soon"]
    );
    assert_eq!(world.sent, ["/ah", "/ah"]);
}

/// A lister's first listing comes 10 to 30 s after a join, then every 10
/// minutes from the last try: a bot kicked more often than every 10
/// minutes still lists (found live, Plan.md P16.17). Each try here finds
/// fewer than three potions listed, so it ends at once.
#[rstest::rstest]
#[case::the_lister(
    "auction_lister",
    "Fewer than three potions listed by others; nothing listed."
)]
#[case::the_anvil_lister(
    "auction_lister_anvil",
    "Listing stopped: fewer than three potions listed by others."
)]
fn a_listers_first_try_comes_soon_after_a_join_then_every_10_minutes(
    #[case] name: &str,
    #[case] nothing: &str,
) {
    let mut gate = ClickGate::new();
    let mut world = World::new();
    world.menu.inventory = inventory(&[(36, turtle_master())]);
    let mut instance = instance_of(name);
    world.run(&mut instance, &HookEvent::Join { first: true });

    world.pass(&mut instance, Duration::from_millis(9_999));
    let before_10_s = world.sent.len();
    world.pass(&mut instance, Duration::from_millis(20_001));
    let by_30_s = world.sent.len();
    show(
        &mut world,
        &mut instance,
        potions_listed(&mut gate, &[(450, "Seller1")]),
    );
    world.menu.screen = None;
    world.run(&mut instance, &HookEvent::MenuClose);
    world.pass(&mut instance, Duration::from_secs(570));
    let within_10_minutes = world.sent.len();
    world.pass(&mut instance, Duration::from_secs(30));

    assert_eq!((before_10_s, by_30_s), (0, 1));
    assert_eq!(within_10_minutes, 1);
    assert_eq!(world.sent, ["/ah", "/ah"]);
    assert_eq!(world.log, [nothing]);
}

// --- The auction lister on the anvil's flow ---

/// The user's server's auction house: listings, a trap renamed "Create"
/// in the rows above the buttons, and Create at the last row's third slot.
fn house_with_trap(gate: &mut ClickGate) -> Screen {
    auction_house(
        gate,
        &[
            (0, listing("minecraft:potion", 500, "Seller1")),
            (1, listing("minecraft:potion", 450, "Seller2")),
            (2, listing("minecraft:potion", 300, "AfkBot1")),
            (
                3,
                named("minecraft:emerald", "Create").with_lore(["Price: $1.00", "Seller: Trap"]),
            ),
            (4, listing("minecraft:potion", 400, "Seller3")),
        ],
    )
}

fn price_anvil(gate: &mut ClickGate) -> Screen {
    screen(
        gate,
        ScreenKind::Anvil,
        "Preis eingeben",
        laid_out(
            3,
            &[
                (0, named("minecraft:paper", "Preis")),
                (2, named("minecraft:lime_dye", "Bestätigen")),
            ],
        ),
    )
}

/// The flow up to the anvil, its price named: what was clicked.
fn up_to_the_anvil(
    world: &mut World,
    instance: &mut Instance,
    gate: &mut ClickGate,
) -> Vec<(u16, ClickKind)> {
    // The potion in the main inventory, window 0's 20.
    world.menu.inventory = inventory(&[(20, turtle_master())]);
    world.run(instance, &HookEvent::Join { first: true });
    world.pass(instance, Duration::from_secs(30));
    let from = world.performed.len();
    show(world, instance, house_with_trap(gate));
    answer(world, instance);
    // Create Listing: the potion is the screen's 27 + (20 - 9) = 38.
    let create = screen(
        gate,
        ScreenKind::Generic9x3,
        "Create Listing",
        laid_out(
            63,
            &[
                (13, named("minecraft:paper", "Select an item")),
                (38, turtle_master()),
            ],
        ),
    );
    show(world, instance, create);
    answer(world, instance);
    show(
        world,
        instance,
        confirm_screen(gate, "Confirm Item", turtle_master()),
    );
    answer(world, instance);
    show(world, instance, price_anvil(gate));
    clicks(world, from)
}

#[test]
fn the_anvil_lister_never_clicks_the_trap_finds_the_potion_and_names_the_price() {
    let mut gate = ClickGate::new();
    let mut world = World::new();
    let mut instance = instance_of("auction_lister_anvil");

    let clicked = up_to_the_anvil(&mut world, &mut instance, &mut gate);
    let from = world.performed.len();
    let named_price = commands(&world, 0)
        .into_iter()
        .find_map(|command| match command {
            MenuCommand::Act(MenuAction::Rename(rename)) => Some(rename.name().as_str().to_owned()),
            _ => None,
        });
    answer(&mut world, &mut instance);
    let confirmed = clicks(&world, from);
    world.menu.screen = None;
    show(
        &mut world,
        &mut instance,
        confirm_screen(
            &mut gate,
            "Confirm Listing",
            turtle_master().with_lore(["Price: $450.00"]),
        ),
    );
    answer(&mut world, &mut instance);
    let last = clicks(&world, from);
    world.menu.inventory = inventory(&[]);
    closed(&mut world, &mut instance);
    world.pass(&mut instance, Duration::from_secs(120));

    // Create by its slot (47), never the trap (3); the potion where it is.
    assert_eq!(
        clicked,
        [
            (47, ClickKind::Left),
            (38, ClickKind::Left),
            (11, ClickKind::Left)
        ]
    );
    assert_eq!(named_price.as_deref(), Some("450"));
    assert_eq!(confirmed, [(2, ClickKind::Left)]);
    assert_eq!(last, [(2, ClickKind::Left), (11, ClickKind::Left)]);
    assert_eq!(world.sent, ["/ah"]);
    // The watchdog was cancelled: one line, the listing's.
    assert_eq!(world.log, ["Listed a potion for 450.0."]);
}

#[test]
fn the_anvil_lister_stops_when_the_anvil_keeps_its_price() {
    let mut gate = ClickGate::new();
    let mut world = World::new();
    let mut instance = instance_of("auction_lister_anvil");
    up_to_the_anvil(&mut world, &mut instance, &mut gate);
    answer(&mut world, &mut instance);
    let from = world.performed.len();

    // The plugin refused the price: no screen follows, the anvil stays.
    answer(&mut world, &mut instance);
    world.pass(&mut instance, Duration::from_secs(4));

    assert_eq!(closes(&world, from), 1);
    assert_eq!(world.log, ["Listing stopped: the price was refused."]);
}

#[test]
fn the_anvil_lister_closes_an_unexpected_screen_and_its_watchdog_ends_a_stuck_listing() {
    let mut gate = ClickGate::new();
    let mut world = World::new();
    world.menu.inventory = inventory(&[(20, turtle_master())]);
    let mut instance = instance_of("auction_lister_anvil");
    world.run(&mut instance, &HookEvent::Join { first: true });
    world.pass(&mut instance, Duration::from_secs(30));
    let from = world.performed.len();
    show(&mut world, &mut instance, sell_menu(&mut gate, &[]));
    let unexpected = closes(&world, from);

    // A new listing 10 minutes after the first try, which never gets a
    // screen: the watchdog ends it a minute later, before the next try.
    world.menu.screen = None;
    world.pass(&mut instance, Duration::from_secs(661));

    assert_eq!(unexpected, 1);
    assert_eq!(
        world.log,
        [
            "Listing stopped: an unexpected screen, Sell Items.",
            "Listing stopped: it took longer than a minute."
        ]
    );
    assert_eq!(world.sent, ["/ah", "/ah"]);
}

// --- A click that isn't confirmed is never repeated (the maintainer's
// condition, 2027-01-01) ---

/// The scan up to its click on Confirm Purchase, for the diamond of
/// `seller` at 900.
fn up_to_the_purchase(
    world: &mut World,
    instance: &mut Instance,
    gate: &mut ClickGate,
    seller: &str,
) {
    let diamond = listing("minecraft:diamond", 900, seller);
    show(
        world,
        instance,
        auction_house(gate, &[(0, diamond.clone())]),
    );
    answer(world, instance);
    show(
        world,
        instance,
        confirm_screen(gate, "Confirm Purchase", diamond),
    );
}

/// The lister up to its click on Confirm Listing, for the potion in the
/// first hotbar slot that has one.
fn up_to_the_listing(world: &mut World, instance: &mut Instance, gate: &mut ClickGate) {
    show(
        world,
        instance,
        potions_listed(
            gate,
            &[(500, "Seller1"), (450, "Seller2"), (400, "Seller3")],
        ),
    );
    closed(world, instance);
    show(world, instance, listing_to_confirm(gate));
}

fn listing_to_confirm(gate: &mut ClickGate) -> Screen {
    confirm_screen(
        gate,
        "Confirm Listing",
        turtle_master().with_lore(["Price: $450.00"]),
    )
}

/// No diamond came by 3 s after the close: nobody knows whether it was
/// bought, so that listing isn't tried again, and another one is.
#[test]
fn a_purchase_without_an_answer_is_left_out_and_never_tried_again() {
    let mut gate = ClickGate::new();
    let mut world = World::new();
    let mut instance = instance_of("auction_scan");
    world.run(&mut instance, &HookEvent::Join { first: true });
    world.pass(&mut instance, Duration::from_secs(30));
    let from = world.performed.len();
    up_to_the_purchase(&mut world, &mut instance, &mut gate, "Seller1");

    no_answer(&mut world, &mut instance);
    let at_once = (clicks(&world, from), closes(&world, from));
    closed(&mut world, &mut instance);
    world.pass(&mut instance, Duration::from_secs(30));
    let again = world.performed.len();
    show(
        &mut world,
        &mut instance,
        auction_house(
            &mut gate,
            &[
                (0, listing("minecraft:diamond", 900, "Seller1")),
                (1, listing("minecraft:diamond", 1000, "Seller2")),
            ],
        ),
    );

    let bought = vec![(0, ClickKind::Left), (11, ClickKind::Left)];
    assert_eq!(
        at_once,
        (bought, 1),
        "it closes the menu and clicks no more"
    );
    assert_eq!(world.sent, ["/ah", "/ah"]);
    assert_eq!(clicks(&world, again), [(1, ClickKind::Left)]);
    assert_eq!(
        world.log,
        [
            "No diamond came for the listing for 900.0: it may have been bought or not. It's left out until the bot is started again."
        ]
    );
    assert_eq!(instance.error(), None);
}

#[test]
fn a_purchase_without_an_answer_counts_as_done_once_the_diamond_is_there() {
    let mut gate = ClickGate::new();
    let mut world = World::new();
    let mut instance = instance_of("auction_scan");
    world.run(&mut instance, &HookEvent::Join { first: true });
    up_to_the_purchase(&mut world, &mut instance, &mut gate, "Seller1");

    no_answer(&mut world, &mut instance);
    closed(&mut world, &mut instance);
    world.menu.inventory = inventory(&[(36, item("minecraft:diamond", 1))]);
    world.pass(&mut instance, Duration::from_secs(3));

    assert_eq!(world.log, ["Bought 1 diamonds for 900.0."]);
}

/// The bot was disconnected right after its click: the script looks first,
/// and buys no such listing again.
#[test]
fn a_purchase_before_a_disconnect_is_looked_after_at_the_next_scan() {
    let mut gate = ClickGate::new();
    let mut world = World::new();
    let mut instance = instance_of("auction_scan");
    world.run(&mut instance, &HookEvent::Join { first: true });
    up_to_the_purchase(&mut world, &mut instance, &mut gate, "Seller1");

    instance.disconnected();
    world.menu.screen = None;
    world.run(&mut instance, &HookEvent::Join { first: false });
    world.pass(&mut instance, Duration::from_secs(30));
    let from = world.performed.len();
    show(
        &mut world,
        &mut instance,
        auction_house(
            &mut gate,
            &[(0, listing("minecraft:diamond", 900, "Seller1"))],
        ),
    );

    assert_eq!(clicks(&world, from), []);
    assert_eq!(world.log.len(), 1, "{:?}", world.log);
}

/// A session too busy to say what the bot sees skips the hook of the
/// confirm screen's close. The server shows the same confirm screen again:
/// it's closed, never confirmed a second time.
#[rstest::rstest]
#[case::a_purchase("auction_scan")]
#[case::a_listing("auction_lister")]
#[case::a_listing_with_the_price_in_an_anvil("auction_lister_anvil")]
fn a_confirm_screen_shown_again_is_never_confirmed_again(#[case] name: &str) {
    let mut gate = ClickGate::new();
    let mut world = World::new();
    let mut instance = instance_of(name);
    let again: fn(&mut ClickGate) -> Screen = if name == "auction_scan" {
        world.run(&mut instance, &HookEvent::Join { first: true });
        up_to_the_purchase(&mut world, &mut instance, &mut gate, "Seller1");
        |gate| {
            confirm_screen(
                gate,
                "Confirm Purchase",
                listing("minecraft:diamond", 900, "Seller1"),
            )
        }
    } else if name == "auction_lister" {
        world.menu.inventory = inventory(&[(38, turtle_master())]);
        world.run(&mut instance, &HookEvent::Join { first: true });
        world.pass(&mut instance, Duration::from_secs(30));
        up_to_the_listing(&mut world, &mut instance, &mut gate);
        listing_to_confirm
    } else {
        up_to_the_anvil(&mut world, &mut instance, &mut gate);
        answer(&mut world, &mut instance);
        answer(&mut world, &mut instance);
        show(&mut world, &mut instance, listing_to_confirm(&mut gate));
        listing_to_confirm
    };
    let first = clicks(&world, 0);
    let from = world.performed.len();

    answer(&mut world, &mut instance);
    show(&mut world, &mut instance, again(&mut gate));

    assert_eq!(first.last(), Some(&(11, ClickKind::Left)), "{first:?}");
    assert_eq!(clicks(&world, from), []);
    assert_eq!(closes(&world, from), 1);
}

/// The potion is still in the hotbar: that slot is left out, and the next
/// listing is the potion of another one.
#[test]
fn a_listing_without_an_answer_leaves_its_slot_out_and_never_lists_it_again() {
    let mut gate = ClickGate::new();
    let mut world = World::new();
    world.menu.inventory = inventory(&[(38, turtle_master()), (40, turtle_master())]);
    let mut instance = instance_of("auction_lister");
    world.run(&mut instance, &HookEvent::Join { first: true });
    world.pass(&mut instance, Duration::from_secs(30));
    up_to_the_listing(&mut world, &mut instance, &mut gate);

    no_answer(&mut world, &mut instance);
    closed(&mut world, &mut instance);
    world.pass(&mut instance, Duration::from_secs(600));
    let from = world.performed.len();
    up_to_the_listing(&mut world, &mut instance, &mut gate);

    let selected: Vec<u8> = (world.performed.iter().skip(from))
        .filter_map(|action| match action {
            Action::SelectHotbar(slot) => Some(slot.get()),
            _ => None,
        })
        .collect();
    assert_eq!(selected, [4], "slot 5, for slot 3 is left out");
    assert_eq!(
        world.log,
        [
            "The potion in hotbar slot 3 is still there: it may have been listed or not. That slot is left out until the bot is started again."
        ]
    );
    // It may have been listed: nothing is collected for it, or sent again.
    assert_eq!(world.sent, ["/ah", "/ah sell 450", "/ah", "/ah sell 450"]);
}

/// The same with the price in an anvil, for a potion that lies anywhere.
#[test]
fn the_anvil_lister_leaves_a_slot_out_whose_listing_had_no_answer() {
    let mut gate = ClickGate::new();
    let mut world = World::new();
    let mut instance = instance_of("auction_lister_anvil");
    up_to_the_anvil(&mut world, &mut instance, &mut gate);
    answer(&mut world, &mut instance);
    answer(&mut world, &mut instance);
    show(&mut world, &mut instance, listing_to_confirm(&mut gate));

    no_answer(&mut world, &mut instance);
    closed(&mut world, &mut instance);
    world.pass(&mut instance, Duration::from_secs(600));

    assert_eq!(world.sent, ["/ah"], "its only potion is left out");
    assert_eq!(
        world.log,
        [
            "Listing stopped: a click got no answer.",
            "The potion in slot 20 is still there: it may have been listed or not. That slot is left out until the bot is started again."
        ]
    );
}

/// Lets time pass until the script sends its next line: ten minutes at most,
/// the longest that one of them waits.
fn until_it_asks(world: &mut World, instance: &mut Instance) {
    let sent = world.sent.len();
    for _ in 0..20 {
        if world.sent.len() == sent {
            world.pass(instance, Duration::from_secs(30));
        }
    }
}

/// The server never answered the shift-click of the first potion. What the
/// inventory shows then is what the click would have done, a guess. So the
/// next round asks for the menu whatever the inventory shows, and sells only
/// what the server shows in it.
#[rstest::rstest]
#[case::it_took_the_potion(&[], &[])]
#[case::it_did_not_take_it(&[(10, turtle_master())], &[(55, ClickKind::Shift)])]
fn a_sale_begins_anew_only_from_the_servers_own_word(
    #[values("sell_macro", "farm_that_sells")] name: &str,
    #[case] shown: &[(usize, Item)],
    #[case] clicked: &[(u16, ClickKind)],
) {
    let mut gate = ClickGate::new();
    let mut world = World::new();
    world.menu.inventory = inventory(&[(10, turtle_master())]);
    let mut instance = instance_of(name);
    world.run(&mut instance, &HookEvent::Join { first: true });
    world.pass(&mut instance, Duration::from_secs(60));
    let from = world.performed.len();
    show(
        &mut world,
        &mut instance,
        sell_menu(&mut gate, &[(10, turtle_master())]),
    );

    world.menu.inventory = inventory(&[]);
    no_answer(&mut world, &mut instance);
    step(&mut world, &mut instance);
    let first = (clicks(&world, from), closes(&world, from));
    closed(&mut world, &mut instance);
    until_it_asks(&mut world, &mut instance);
    let from = world.performed.len();
    show(&mut world, &mut instance, sell_menu(&mut gate, shown));

    assert_eq!(first, (vec![(55, ClickKind::Shift)], 1));
    assert_eq!(world.sent.len(), 2, "it asks for the menu anew");
    assert_eq!(clicks(&world, from), clicked);
}

/// The screen `open` with `cursor` on the cursor, and `own` in the bot's
/// slots at window 0's numbering.
fn with_cursor(open: &Screen, own: &[(usize, Item)], cursor: Item) -> Screen {
    let carried = laid_out(45, own).into_iter().skip(9);
    Screen::new(
        open.id(),
        open.state(),
        open.kind(),
        open.title().as_str(),
        (open.own().map(|slot| slot.item().cloned())).chain(carried),
        Some(cursor),
    )
}

/// The bot's 36 slots full: `first` at window 0's 9, and dirt.
fn full_but_for(first: Option<Item>) -> Vec<(usize, Item)> {
    (first.into_iter().map(|item| (9, item)))
        .chain((10..45).map(|slot| (slot, named("minecraft:dirt", "Dirt"))))
        .collect()
}

/// The screen `open` with nothing left in it, nor in the bot's slots.
fn emptied(open: &Screen) -> Screen {
    let slots = open.own().count() + 36;
    Screen::new(
        open.id(),
        open.state(),
        open.kind(),
        open.title().as_str(),
        core::iter::repeat_n(None, slots),
        None,
    )
}

/// How an example's click ended, and what its menu shows from then on.
#[derive(Debug, Clone, Copy)]
struct After {
    answer: Result<(), Refusal>,
    /// The menu's own slots are empty, its buttons too, and not as they were.
    empty: bool,
    /// The server sends the menu anew behind the answer.
    redrawn: bool,
}

/// The click on the open menu ends as `after` says, its potion on the cursor,
/// and something else lies in the potion's slot: nothing is clicked or closed
/// until a slot is free, and the log says it once.
fn stays_open_until_theres_room(world: &mut World, instance: &mut Instance, after: After) {
    let menu = world.menu.screen.clone().unwrap();
    let menu = if after.empty { emptied(&menu) } else { menu };
    let from = world.performed.len();
    let answer = after.answer;
    world.run(
        instance,
        &HookEvent::Click(ClickOutcome { slot: None, answer }),
    );
    if after.redrawn {
        world.run(instance, &HookEvent::MenuUpdate);
    }
    let dirt = full_but_for(Some(named("minecraft:dirt", "Dirt")));
    world.menu.screen = Some(with_cursor(&menu, &dirt, turtle_master()));
    world.pass(instance, Duration::from_mins(15));
    let without_room = (clicks(world, from), closes(world, from));
    world.menu.screen = Some(with_cursor(&menu, &full_but_for(None), turtle_master()));
    world.pass(instance, Duration::from_secs(30));

    assert_eq!(without_room, (vec![], 0));
    assert_eq!((clicks(world, from), closes(world, from)), (vec![], 1));
    let said = (world.log.iter())
        .filter(|line| line.contains("no free slot for the item on the cursor"))
        .count();
    assert_eq!(said, 1, "{:?}", world.log);
}

/// A click without an answer can leave its potion on the cursor, and the bot
/// may see it there only a moment later. So can one that the server put back.
/// As the menu closes, the server puts the potion into the inventory, but
/// throws it on the ground if that's full.
#[rstest::rstest]
fn a_sale_doesnt_close_its_menu_on_a_potion_that_has_no_room(
    #[values("sell_macro", "farm_that_sells")] name: &str,
    #[values(Err(Refusal::Unanswered), Err(Refusal::Rejected), Ok(()))] answer: Result<(), Refusal>,
    #[values(false, true)] empty: bool,
    #[values(false, true)] redrawn: bool,
) {
    let mut gate = ClickGate::new();
    let mut world = World::new();
    let own = full_but_for(Some(turtle_master()));
    world.menu.inventory = inventory(&own);
    let mut instance = instance_of(name);
    world.run(&mut instance, &HookEvent::Join { first: true });
    world.pass(&mut instance, Duration::from_secs(60));
    show(&mut world, &mut instance, sell_menu(&mut gate, &own));

    let after = After {
        answer,
        empty,
        redrawn,
    };
    stays_open_until_theres_room(&mut world, &mut instance, after);
}

/// The same for the lister's expired potion.
#[rstest::rstest]
fn the_lister_doesnt_close_its_expired_listings_on_a_potion_that_has_no_room(
    #[values(Err(Refusal::Unanswered), Err(Refusal::Rejected), Ok(()))] answer: Result<(), Refusal>,
    #[values(false, true)] empty: bool,
    #[values(false, true)] redrawn: bool,
) {
    let mut gate = ClickGate::new();
    let (mut world, mut instance) = up_to_the_expired(&mut gate);

    let after = After {
        answer,
        empty,
        redrawn,
    };
    stays_open_until_theres_room(&mut world, &mut instance, after);
}

/// Nobody knows yet what the click left on the cursor: the menu isn't closed for
/// being empty before the lister has looked at it, a second later.
#[test]
fn the_lister_closes_nothing_right_behind_a_click_without_an_answer() {
    let mut gate = ClickGate::new();
    let (mut world, mut instance) = up_to_the_expired(&mut gate);
    world.menu.screen = world.menu.screen.as_ref().map(emptied);
    let from = world.performed.len();

    no_answer(&mut world, &mut instance);
    world.run(&mut instance, &HookEvent::MenuUpdate);
    world.pass(&mut instance, Duration::from_millis(950));
    let at_once = closes(&world, from);
    world.pass(&mut instance, Duration::from_millis(100));

    assert_eq!(at_once, 0);
    assert_eq!((clicks(&world, from), closes(&world, from)), (vec![], 1));
}

/// The lister has listed a potion, and clicked the one in its expired listings.
fn up_to_the_expired(gate: &mut ClickGate) -> (World, Instance) {
    let mut world = World::new();
    world.menu.inventory = inventory(&[(38, turtle_master())]);
    let mut instance = instance_of("auction_lister");
    world.run(&mut instance, &HookEvent::Join { first: true });
    world.pass(&mut instance, Duration::from_secs(30));
    up_to_the_listing(&mut world, &mut instance, gate);
    self::answer(&mut world, &mut instance);
    world.menu.inventory = inventory(&[]);
    closed(&mut world, &mut instance);
    world.pass(&mut instance, Duration::from_secs(5));
    let expired = auction_house_titled(gate, "Expired Listings", &[(0, turtle_master())]);
    show(&mut world, &mut instance, expired);
    assert_eq!(world.sent, ["/ah", "/ah sell 450", "/ah expired"]);
    (world, instance)
}

/// The same for the potion that the other lister picks.
#[rstest::rstest]
fn the_anvil_lister_doesnt_close_a_menu_on_a_potion_that_has_no_room(
    #[values(Err(Refusal::Unanswered), Err(Refusal::Rejected), Ok(()))] fate: Result<(), Refusal>,
    #[values(false, true)] empty: bool,
    #[values(false, true)] redrawn: bool,
) {
    let mut gate = ClickGate::new();
    let mut world = World::new();
    let own = full_but_for(Some(turtle_master()));
    world.menu.inventory = inventory(&own);
    let mut instance = instance_of("auction_lister_anvil");
    world.run(&mut instance, &HookEvent::Join { first: true });
    world.pass(&mut instance, Duration::from_secs(30));
    show(&mut world, &mut instance, house_with_trap(&mut gate));
    answer(&mut world, &mut instance);
    let create = screen(
        &mut gate,
        ScreenKind::Generic9x3,
        "Create Listing",
        laid_out(63, &[(27, turtle_master())]),
    );
    show(&mut world, &mut instance, create);

    let after = After {
        answer: fate,
        empty,
        redrawn,
    };
    stays_open_until_theres_room(&mut world, &mut instance, after);
}

/// A server that doesn't say that it has the potion's slot, and every line behind
/// the selection stays unsent, `/ah` too: the lister says what it sees, and after
/// three rounds in a row it tries no more.
#[test]
fn a_listing_that_nothing_comes_of_is_said_and_tried_three_times_at_most() {
    let mut gate = ClickGate::new();
    let mut world = World::new();
    world.menu.inventory = inventory(&[(38, turtle_master())]);
    let mut instance = instance_of("auction_lister");
    world.run(&mut instance, &HookEvent::Join { first: true });
    world.pass(&mut instance, Duration::from_secs(30));
    show(
        &mut world,
        &mut instance,
        potions_listed(
            &mut gate,
            &[(500, "Seller1"), (450, "Seller2"), (400, "Seller3")],
        ),
    );
    closed(&mut world, &mut instance);

    world.pass(&mut instance, Duration::from_hours(2));

    assert_eq!(world.sent, ["/ah", "/ah sell 450", "/ah", "/ah"]);
    assert_eq!(
        world.log,
        [
            "Nothing came of the sell command: no screen opened, and the potion is still in hotbar slot 3.",
            "Three rounds in a row got no answer: it lists nothing more until the bot is started again."
        ]
    );
}

/// A server that lists at once, without a screen: each potion that left the
/// hotbar ends the count, so the lister never stops for the ones before it.
#[test]
fn a_potion_that_left_the_hotbar_ends_the_count_of_listings_nothing_came_of() {
    let mut gate = ClickGate::new();
    let mut world = World::new();
    let mut instance = instance_of("auction_lister");
    world.menu.inventory = inventory(&[(38, turtle_master())]);
    world.run(&mut instance, &HookEvent::Join { first: true });
    let mut listed = Vec::new();

    for works in [false, false, true, false, false, true] {
        world.menu.inventory = inventory(&[(38, turtle_master())]);
        let sent = world.sent.len();
        until_it_asks(&mut world, &mut instance);
        let house = potions_listed(
            &mut gate,
            &[(500, "Seller1"), (450, "Seller2"), (400, "Seller3")],
        );
        show(&mut world, &mut instance, house);
        closed(&mut world, &mut instance);
        if works {
            world.menu.inventory = inventory(&[]);
        }
        world.pass(&mut instance, Duration::from_secs(15));
        listed.push(world.sent.split_off(sent).len());
    }

    assert_eq!(listed, [2, 2, 3, 2, 2, 3]);
}

/// A button only seems to lie on the cursor after a click without an answer:
/// it holds no menu open, however full the inventory is.
#[rstest::rstest]
#[case::the_sell_macro("sell_macro", up_to_sell)]
#[case::the_farm("farm_that_sells", up_to_sell)]
#[case::the_lister("auction_lister", up_to_a_listing)]
#[case::the_anvil_lister("auction_lister_anvil", up_to_create)]
fn a_button_on_the_cursor_holds_no_menu_open(#[case] name: &str, #[case] up_to_a_button: Round) {
    let mut gate = ClickGate::new();
    let mut world = World::new();
    world.menu.inventory = inventory(&[(38, turtle_master())]);
    let mut instance = instance_of(name);
    world.run(&mut instance, &HookEvent::Join { first: true });
    world.pass(&mut instance, Duration::from_secs(60));
    up_to_a_button(&mut world, &mut instance, &mut gate, 0);
    let menu = world.menu.screen.clone().unwrap();
    let from = world.performed.len();
    let button = named("minecraft:emerald", "Sell");
    let dirt = full_but_for(Some(named("minecraft:dirt", "Dirt")));
    world.menu.screen = Some(with_cursor(&menu, &dirt, button));

    no_answer(&mut world, &mut instance);
    world.pass(&mut instance, Duration::from_secs(2));

    assert_eq!(closes(&world, from), 1);
    assert!(
        !(world.log.iter()).any(|line| line.contains("no free slot")),
        "{:?}",
        world.log
    );
}

/// A sell menu with a potion in it: the next click is Sell.
fn up_to_sell(world: &mut World, instance: &mut Instance, gate: &mut ClickGate, _: u32) {
    show(
        world,
        instance,
        sell_menu_with(gate, &[(0, turtle_master())], &[]),
    );
}

/// Sell without an answer: a menu that the server shows empty then gets no
/// second press, for nobody knows of anything to sell.
#[rstest::rstest]
#[case::the_sell_macro("sell_macro")]
#[case::the_farm("farm_that_sells")]
fn sell_is_pressed_once_and_only_for_something_in_the_menu(#[case] name: &str) {
    let mut gate = ClickGate::new();
    let mut world = World::new();
    world.menu.inventory = inventory(&[(10, turtle_master())]);
    let mut instance = instance_of(name);
    world.run(&mut instance, &HookEvent::Join { first: true });
    world.pass(&mut instance, Duration::from_secs(60));
    let from = world.performed.len();
    show(
        &mut world,
        &mut instance,
        sell_menu_with(&mut gate, &[(0, turtle_master())], &[]),
    );

    no_answer(&mut world, &mut instance);
    step(&mut world, &mut instance);
    // The server closes nothing, and opens the same menu once more.
    show(&mut world, &mut instance, sell_menu(&mut gate, &[]));

    assert_eq!(clicks(&world, from), [(49, ClickKind::Left)]);
    assert_eq!(closes(&world, from), 2);
}

/// What an example is shown up to its next click, in this round.
type Round = fn(&mut World, &mut Instance, &mut ClickGate, u32);

fn up_to_a_sale(world: &mut World, instance: &mut Instance, gate: &mut ClickGate, _: u32) {
    show(world, instance, sell_menu(gate, &[(36, turtle_master())]));
}

fn up_to_a_diamond(world: &mut World, instance: &mut Instance, gate: &mut ClickGate, round: u32) {
    let diamond = listing("minecraft:diamond", 900 + round, "Seller1");
    show(world, instance, auction_house(gate, &[(0, diamond)]));
}

fn up_to_a_listing(world: &mut World, instance: &mut Instance, gate: &mut ClickGate, _: u32) {
    up_to_the_listing(world, instance, gate);
}

fn up_to_create(world: &mut World, instance: &mut Instance, gate: &mut ClickGate, _: u32) {
    show(world, instance, house_with_trap(gate));
}

/// A server that never answers: three rounds leave a click each that isn't
/// confirmed, then no round begins any more, and the log says so once. It's
/// the same where not even a menu comes after the first of them, as on a
/// Java server that doesn't answer the bot's close either (ADR-0036, R1).
#[rstest::rstest]
#[case::the_sell_macro(
    "sell_macro",
    up_to_a_sale,
    "Three rounds in a row got no answer: it sells no more until the bot is started again."
)]
#[case::the_farm(
    "farm_that_sells",
    up_to_a_sale,
    "Three rounds in a row got no answer: it sells no more until the bot is started again, and farms on."
)]
#[case::the_scan(
    "auction_scan",
    up_to_a_diamond,
    "Three rounds in a row got no answer: it buys nothing more until the bot is started again."
)]
#[case::the_lister(
    "auction_lister",
    up_to_a_listing,
    "Three rounds in a row got no answer: it lists nothing more until the bot is started again."
)]
#[case::the_anvil_lister(
    "auction_lister_anvil",
    up_to_create,
    "Three listings in a row got no answer: it lists nothing more until the bot is started again."
)]
fn after_three_rounds_without_an_answer_nothing_more_is_tried(
    #[case] name: &str,
    #[case] up_to_a_click: Round,
    #[case] sentence: &str,
    #[values(true, false)] menus_come: bool,
) {
    let mut gate = ClickGate::new();
    let mut world = World::new();
    // A potion in each hotbar slot: one left out leaves others.
    let potions: Vec<(usize, Item)> = (36..45).map(|slot| (slot, turtle_master())).collect();
    world.menu.inventory = inventory(&potions);
    let mut instance = instance_of(name);
    world.run(&mut instance, &HookEvent::Join { first: true });

    let (mut asked, mut clicked) = (Vec::new(), Vec::new());
    for round in 0..5 {
        let (sent, from) = (world.sent.len(), world.performed.len());
        until_it_asks(&mut world, &mut instance);
        asked.push(world.sent.len() > sent);
        if world.sent.len() > sent && (menus_come || round == 0) {
            up_to_a_click(&mut world, &mut instance, &mut gate, round);
            no_answer(&mut world, &mut instance);
            step(&mut world, &mut instance);
            closed(&mut world, &mut instance);
            step(&mut world, &mut instance);
        }
        clicked.push(clicks(&world, from).len());
    }

    if menus_come {
        assert_eq!(clicked, [1, 1, 1, 0, 0]);
    } else {
        assert_eq!(clicked, [1, 0, 0, 0, 0]);
    }
    assert_eq!(asked, [true, true, true, false, false]);
    // Nor in a screen that opens by itself, or for a line the app sent.
    let from = world.performed.len();
    match name {
        "auction_scan" => up_to_a_diamond(&mut world, &mut instance, &mut gate, 9),
        "sell_macro" | "farm_that_sells" => up_to_a_sale(&mut world, &mut instance, &mut gate, 9),
        _ => show(&mut world, &mut instance, house_with_trap(&mut gate)),
    }
    step(&mut world, &mut instance);
    assert_eq!(clicks(&world, from), []);
    let said = world.log.iter().filter(|line| *line == sentence).count();
    assert_eq!(said, 1, "{:?}", world.log);
    assert_eq!(instance.error(), None);
    if name == "farm_that_sells" {
        closed(&mut world, &mut instance);
        step(&mut world, &mut instance);
        let last = world.presses().last().copied();
        let hold = (Input::Mouse(MouseButton::Right), PressKind::Hold);
        assert_eq!(last, Some(hold));
        let released = (world.performed.iter())
            .rposition(|action| matches!(action, Action::Release(_)))
            .unwrap();
        let held = (world.performed.iter())
            .rposition(|action| matches!(action, Action::Press { .. }))
            .unwrap();
        assert!(held > released, "it farms on");
    }
}

/// A round whose clicks were all answered ends the count: only three in a
/// row end the selling.
#[test]
fn an_answered_round_ends_the_count_of_those_without_an_answer() {
    let mut gate = ClickGate::new();
    let mut world = World::new();
    world.menu.inventory = inventory(&[(36, turtle_master())]);
    let mut instance = instance_of("sell_macro");
    world.run(&mut instance, &HookEvent::Join { first: true });

    for answered in [false, false, true, false, false, true, false] {
        let sent = world.sent.len();
        world.pass(&mut instance, Duration::from_secs(60));
        assert_eq!(world.sent.len(), sent + 1);
        show(
            &mut world,
            &mut instance,
            sell_menu(&mut gate, &[(36, turtle_master())]),
        );
        if answered {
            world.menu.screen = Some(sell_menu(&mut gate, &[]));
            answer(&mut world, &mut instance);
        } else {
            no_answer(&mut world, &mut instance);
        }
        closed(&mut world, &mut instance);
    }

    assert_eq!(world.log, Vec::<String>::new());
}

// --- The operation budget on real pages (Plan.md P16.14) ---

/// A full page of the harness's auction house: 45 listings with their
/// price, seller and time left, and its buttons.
fn full_page(gate: &mut ClickGate, kind: &str) -> Screen {
    let listings: Vec<(usize, Item)> = (0..45)
        .map(|slot| {
            let price = u32::try_from(slot).unwrap() * 37 + 400;
            (slot, listing(kind, price, &format!("Seller{slot}")))
        })
        .collect();
    auction_house(gate, &listings)
}

/// The operations the hook that reads `screen` ran for the example `name`:
/// the step a timer of `timer`'s name runs after the screen opened.
fn operations_on(name: &str, screen: Screen, inventory_items: &[(usize, Item)]) -> u64 {
    let mut world = World::new();
    world.menu.inventory = inventory(inventory_items);
    let mut instance = instance_of(name);
    world.run(&mut instance, &HookEvent::Join { first: true });
    // Its own timer first: a listing starts with the auction house.
    world.pass(&mut instance, Duration::from_secs(30));
    world.menu.screen = Some(screen);
    world.run(&mut instance, &HookEvent::MenuOpen);
    let wakes = world.pass(&mut instance, Duration::from_secs(1));
    wakes
        .iter()
        .filter_map(|ran| match ran.outcome {
            fleet_script::Outcome::Ran { operations } => Some(operations),
            _ => None,
        })
        .max()
        .unwrap_or(0)
}

#[test]
fn reading_a_full_page_takes_each_example_well_within_a_hooks_operations() {
    let mut gate = ClickGate::new();
    let scan = operations_on(
        "auction_scan",
        full_page(&mut gate, "minecraft:diamond"),
        &[],
    );
    let lister = operations_on(
        "auction_lister",
        full_page(&mut gate, "minecraft:potion"),
        &[(36, turtle_master())],
    );
    let anvil = operations_on(
        "auction_lister_anvil",
        full_page(&mut gate, "minecraft:potion"),
        &[(20, turtle_master())],
    );
    eprintln!(
        "MEASURE a full page's read: scan {scan}, lister {lister}, anvil lister {anvil} operations"
    );

    // A hook may run 10,000; a page's read stays under a third of it.
    for operations in [scan, lister, anvil] {
        assert!(operations > 500, "{operations}: the page wasn't read");
        assert!(operations < 3_300, "{operations}");
    }
}
