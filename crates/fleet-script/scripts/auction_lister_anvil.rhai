// An auction lister for a server whose auction house takes the price in an
// anvil, written the safe way:
// - every button is clicked by its slot, and only while that slot holds the
//   item and the name expected, so a listing renamed "Create" above the
//   buttons is never clicked;
// - the potion is found by its kind, wherever it is in the inventory;
// - every step is judged by the screen that follows it, never by a click's
//   fate alone: the plugin answers its buttons "rejected" or "unclear"
//   though they did their work;
// - an unexpected screen closes the menu and logs why, and a watchdog ends
//   a listing that takes longer than a minute;
// - nothing is listed twice: the script remembers its last confirm until it
//   has looked whether the potion left the inventory. When it didn't, nobody
//   knows whether it was listed, and that slot is left out until the bot is
//   started again;
// - a click without an answer ("unanswered") ends the listing, and after
//   three listings in a row that ended so it lists nothing more until then.
//
// The flow: /ah, Create (the last row's third slot), the potion, Confirm
// Item, the price in the anvil "Preis eingeben", then Confirm Listing. The
// declared price's range starts at 100, the floor a bait listing can't push
// the price below. It lists 10 to 30 seconds after it joins, then every 10
// minutes.
fn on_join(first) {
    if first {
        state.final = false;
        state.left_out = [];
        state.silent = 0;
        state.round = "";
    } else if state.round == "asked" {
        // The disconnect ended it, not the server's silence.
        state.round = "";
    }
    state.listing = false;
    // Soon after every join: a bot that's kicked more often than every 10
    // minutes still lists.
    timer.after(random.between(10000, 30000), "list");
}

fn on_timer(name) {
    if name == "list" {
        timer.after(600000, "list");
        start();
    } else if name == "watchdog" {
        stop("it took longer than a minute");
    } else if name == "listed" {
        if menu.open {
            // The plugin left its confirm open.
            if state.final {
                menu.close();
            }
        } else {
            look();
        }
    } else if name == "price_taken" {
        if menu.pending {
            // Nobody knows yet: the click's answer is still to come.
            timer.after(3000, "price_taken");
        } else if state.listing && menu.open && menu.title == "Preis eingeben" {
            stop("the price was refused");
        }
    } else if name == "step" {
        step();
    } else if name == "leave" {
        leave();
    }
}

fn start() {
    if menu.open {
        return;
    }
    // A confirm that nobody has looked after yet, as before a disconnect.
    look();
    if state.listing || potion_slot() == () || !may_go_on() {
        return;
    }
    state.listing = true;
    state.price = ();
    state.done = ();
    state.named = ();
    state.slot = ();
    state.potions = potions();
    timer.after(60000, "watchdog");
    chat.send("auction");
}

fn stop(why) {
    give_up(why);
    leave();
}

fn give_up(why) {
    log.info(`Listing stopped: ${why}.`);
    state.listing = false;
    timer.cancel("watchdog");
}

// Closes the menu. The server puts a potion on the cursor back into the
// inventory then, but throws it on the ground if that's full: so the menu
// stays open until there's a free slot.
fn leave() {
    if !menu.open {
        return;
    }
    if menu.cursor == () || !turtle_master(menu.cursor) || has_room() {
        menu.close();
        return;
    }
    if !state.stuck {
        state.stuck = true;
        log.info("There's no free slot for the item on the cursor: the menu stays open until there is.");
    }
    timer.after(10000, "leave");
}

fn has_room() {
    for n in menu.player {
        if menu.slot(n).empty {
            return true;
        }
    }
    false
}

fn on_menu_open() {
    if state.round == "asked" {
        state.round = "opened";
    }
    state.stuck = false;
    if state.listing {
        later();
    } else {
        // It comes too late for the listing it was for.
        menu.close();
    }
}

fn on_click(result) {
    if result.reason == "unanswered" {
        no_answer();
        return;
    }
    if state.round != "silent" {
        state.round = "answered";
    }
    if state.listing {
        later();
    }
}

fn on_menu_close() {
    if state.final {
        // The potion may still be on its way.
        timer.after(3000, "listed");
    }
}

// What came of the last confirm, by the potions in the inventory.
fn look() {
    if !state.final {
        return;
    }
    state.final = false;
    state.listing = false;
    timer.cancel("watchdog");
    if potions() < state.potions {
        log.info(`Listed a potion for ${state.price}.`);
        return;
    }
    let slot = state.slot;
    state.left_out.push(slot);
    log.info(`The potion in slot ${slot} is still there: it may have been listed or not. That slot is left out until the bot is started again.`);
}

// Whether a new listing may begin. One whose clicks were all answered ends
// the count of those without an answer.
fn may_go_on() {
    if state.round == "answered" {
        state.silent = 0;
    } else if state.round == "asked" && state.silent > 0 {
        // After a click without an answer not even a menu came.
        no_word();
    }
    state.round = "asked";
    state.silent < 3
}

// A listing without an answer: three in a row are the last.
fn no_word() {
    state.silent += 1;
    if state.silent == 3 {
        log.info("Three listings in a row got no answer: it lists nothing more until the bot is started again.");
    }
}

// Nobody knows whether the click counted: nothing more is clicked here. What
// it left on the cursor may show only a moment later.
fn no_answer() {
    state.round = "silent";
    give_up("a click got no answer");
    timer.after(1000, "leave");
    no_word();
}

fn later() {
    timer.after(random.between(300, 900), "step");
}

// One step, by the screen that's open now.
fn step() {
    // Between two screens, or this screen's step is done: the next screen
    // says whether it worked.
    if !state.listing || !menu.open || state.done == menu.screen {
        return;
    }
    let title = menu.title;
    if state.final {
        // It was confirmed already, and once is all.
        menu.close();
    } else if title == "Auction House" {
        create();
    } else if title == "Create Listing" {
        select_potion();
    } else if title == "Confirm Item" {
        confirm_item();
    } else if title == "Preis eingeben" {
        enter_price();
    } else if title == "Confirm Listing" {
        confirm_listing();
    } else {
        stop(`an unexpected screen, ${title}`);
    }
}

// Clicks `slot` as this screen's step; one the hook was refused is tried
// again at the next step. Whether the click is on its way.
fn press(slot) {
    let pressed = menu.click(slot).ok;
    if pressed {
        state.done = menu.screen;
    } else {
        later();
    }
    pressed
}

// Whether `slot` holds `id` named `name`.
fn holds(slot, id, name) {
    slot.id == id && slot.name == name
}

fn create() {
    if state.price == () {
        state.price = middle_price();
        if state.price == () {
            stop("fewer than three potions listed by others");
            return;
        }
    }
    let button = menu.at(menu.rows - 1, 2);
    if !holds(button, "minecraft:emerald", "Create") {
        stop("no Create button where it belongs");
        return;
    }
    press(button);
}

fn select_potion() {
    // The bot's 36 slots are 9 to 44 in its inventory.
    let number = 9;
    for n in menu.player {
        let slot = menu.slot(n);
        if turtle_master(slot) && !state.left_out.contains(number) {
            state.slot = number;
            press(slot);
            return;
        }
        number += 1;
    }
    stop("no Turtle Master potion in the inventory");
}

fn confirm_item() {
    let button = menu.slot(11);
    if !turtle_master(menu.slot(13))
        || !holds(button, "minecraft:lime_stained_glass_pane", "Confirm")
    {
        stop("Confirm Item shows something else");
        return;
    }
    press(button);
}

// The anvil: first the price as its name, then its confirm.
fn enter_price() {
    if state.named != menu.screen {
        if menu.rename("price", #{ price: state.price }).ok {
            state.named = menu.screen;
        } else {
            stop(`the price ${state.price} is below the floor`);
        }
        return;
    }
    let button = menu.slot(2);
    if !holds(button, "minecraft:lime_dye", "Bestätigen") {
        stop("the anvil holds no confirm");
        return;
    }
    press(button);
    timer.after(3000, "price_taken");
}

fn confirm_listing() {
    let button = menu.slot(11);
    if menu.lore_number(13, "Price") != state.price
        || !holds(button, "minecraft:lime_stained_glass_pane", "Confirm")
    {
        stop("Confirm Listing shows another price");
        return;
    }
    if press(button) {
        state.final = true;
        // A look even if the plugin says nothing more.
        timer.after(10000, "listed");
    }
}

// The middle of the three cheapest Turtle Master potions others list.
fn middle_price() {
    let prices = [];
    for n in menu.slots {
        let slot = menu.slot(n);
        if slot.row < menu.rows - 1 && turtle_master(slot)
            && !menu.lore_has(slot, "Seller: " + bot.name)
        {
            let price = menu.lore_number(slot, "Price");
            if price != () {
                prices.push(price);
            }
        }
    }
    if prices.len() < 3 {
        return ();
    }
    prices.sort();
    prices[1].floor()
}

// The first slot with a Turtle Master potion that isn't left out.
fn potion_slot() {
    for n in inventory.slots {
        if turtle_master(inventory.slot(n)) && !state.left_out.contains(n) {
            return n;
        }
    }
    ()
}

// How many Turtle Master potions the bot carries.
fn potions() {
    let potions = 0;
    for n in inventory.slots {
        let slot = inventory.slot(n);
        if turtle_master(slot) {
            potions += slot.count;
        }
    }
    potions
}

fn turtle_master(slot) {
    slot.potion == "minecraft:turtle_master"
        || slot.potion == "minecraft:long_turtle_master"
        || slot.potion == "minecraft:strong_turtle_master"
}
