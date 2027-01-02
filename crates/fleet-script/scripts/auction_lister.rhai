// An auction lister: 10 to 30 seconds after it joins, then every 10
// minutes, with a Turtle Master potion in its hotbar, it reads the potions'
// prices on the auction house's first page, skips its own listings, and
// lists one potion at the middle of the three cheapest with
// "/ah sell {price}", confirming it on its screen once. Then it collects its
// expired listings. Where the server lists at once and asks nothing, it goes
// on once the potion has left the hotbar.
//
// Nothing is listed twice: the script remembers the confirm itself, not only
// its screen, until it has looked whether the potion left the hotbar. When it
// didn't, nobody knows whether it was listed, so that hotbar slot is left out
// until the bot is started again. After three rounds in a row without an
// answer ("unanswered"), or in which nothing came of the sell command, the
// script lists nothing more until then.
//
// The declared price's range starts at 100: that's the floor a bait listing
// can't push the price below. A price under it is refused (bad_value), and
// nothing is sent.
fn on_join(first) {
    if first {
        state.confirmed = false;
        state.left_out = [];
        state.silent = 0;
        state.round = "";
    } else if state.round == "asked" {
        // The disconnect ended it, not the server's silence.
        state.round = "";
    }
    state.task = "";
    state.done = ();
    state.on = "";
    // Soon after every join: a bot that's kicked more often than every 10
    // minutes still lists.
    timer.after(random.between(10000, 30000), "list");
}

fn on_timer(name) {
    if name == "list" {
        timer.after(600000, "list");
        // With no screen open, a listing that didn't finish 10 minutes ago
        // is over, but for a confirm nobody has looked after yet.
        if menu.open {
            return;
        }
        if state.confirmed {
            look();
        } else if potion_key() != () && may_go_on() {
            state.task = "prices";
            chat.send("auction");
        }
    } else if name == "listed" {
        if menu.open {
            // The plugin left its confirm open.
            if state.confirmed {
                leave();
            }
        } else if state.confirmed {
            look();
        } else if state.task == "listing" {
            if potions_at(state.key) < state.potions {
                // No screen asked, and the potion is gone: the server listed it.
                state.round = "answered";
                collect();
            } else {
                nothing_came();
            }
        }
    } else if name == "step" {
        step();
    } else if name == "leave" {
        leave();
    }
}

fn on_menu_open() {
    if state.round == "asked" {
        state.round = "opened";
    }
    state.on = menu.title;
    state.stuck = false;
    later();
}

fn on_click(result) {
    if result.reason == "unanswered" {
        no_answer();
        return;
    }
    if state.round != "silent" {
        state.round = "answered";
    }
    later();
}

fn on_menu_update() {
    later();
}

fn on_menu_close() {
    // Only a confirm moves on: the auction house, which it closes itself
    // before it lists, closes too.
    if state.confirmed {
        timer.after(3000, "listed");
    } else if state.task == "expired" && state.on == "Expired Listings" {
        state.task = "";
    }
}

// What came of the confirm, by the potion in the hotbar.
fn look() {
    state.confirmed = false;
    if potions_at(state.key) < state.potions {
        collect();
        return;
    }
    let key = state.key;
    state.left_out.push(key);
    state.task = "";
    log.info(`The potion in hotbar slot ${key} is still there: it may have been listed or not. That slot is left out until the bot is started again.`);
}

// Whether a new round may begin. One whose clicks were all answered ends the
// count of those without an answer.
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

// A round without an answer: three in a row are the last.
fn no_word() {
    state.silent += 1;
    if state.silent == 3 {
        log.info("Three rounds in a row got no answer: it lists nothing more until the bot is started again.");
    }
}

// The server refused the sell command, or it was never sent: where the server
// doesn't say that it has the potion's slot, the bot sends no line behind the
// selection, and this log says so.
fn nothing_came() {
    log.info(`Nothing came of the sell command: no screen opened, and the potion is still in hotbar slot ${state.key}.`);
    state.round = "silent";
    no_word();
}

// Nobody knows whether the click counted: nothing more is clicked here. What
// it left on the cursor may show only a moment later.
fn no_answer() {
    state.done = menu.screen;
    timer.after(1000, "leave");
    if state.round != "silent" {
        state.round = "silent";
        no_word();
    }
}

// Closes the menu. The server puts a potion on the cursor back into the
// inventory then, but throws it on the ground if that's full: so the menu
// stays open until there's a free slot. After a confirm it's only
// the button's picture.
fn leave() {
    if !menu.open {
        return;
    }
    if state.confirmed || menu.cursor == () || has_room() {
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

// Asks for the expired listings.
fn collect() {
    state.task = "expired";
    chat.send("expired");
}

fn later() {
    timer.after(random.between(300, 900), "step");
}

fn step() {
    if !menu.open || state.done == menu.screen {
        return;
    }
    if menu.cursor != () {
        // The last click left its stack there.
        leave();
        return;
    }
    let title = menu.title;
    if title == "Auction House" && state.task == "prices" {
        list();
    } else if title == "Confirm Listing" && state.task == "listing" && !state.confirmed {
        let button = menu.slot(11);
        if button.id == "minecraft:lime_stained_glass_pane" && button.name == "Confirm"
            && turtle_master(menu.slot(13))
        {
            // Once: the plugin lists and closes it.
            if menu.click(button).ok {
                state.done = menu.screen;
                state.confirmed = true;
                // A look even if the plugin says nothing more.
                timer.after(10000, "listed");
            } else {
                later();
            }
        } else {
            leave();
        }
    } else if title == "Expired Listings" && state.task == "expired" {
        for n in menu.slots {
            let slot = menu.slot(n);
            if slot.row < 5 && !slot.empty {
                menu.click(slot);
                return;
            }
        }
        leave();
    } else {
        log.info(`Closed a screen it didn't expect: ${title}`);
        state.task = "";
        leave();
    }
}

// Reads the price, closes the auction house and lists one potion.
fn list() {
    let price = middle_price();
    let key = potion_key();
    menu.close();
    if price == () || key == () {
        log.info("Fewer than three potions listed by others; nothing listed.");
        state.task = "";
        return;
    }
    // The command lists what's in the hand: nothing goes out if that isn't
    // the potion.
    let selected = hotbar.select(key);
    if !selected.ok {
        log.info(`The potion's slot couldn't be selected: ${selected.reason}`);
        state.task = "";
        return;
    }
    state.task = "listing";
    state.key = key;
    state.potions = potions_at(key);
    if !chat.send("sell", #{ price: price }).ok {
        log.info(`Not listed at ${price}: below the floor.`);
        state.task = "";
        return;
    }
    timer.after(10000, "listed");
}

// The middle of the three cheapest Turtle Master potions others list.
fn middle_price() {
    let prices = [];
    for n in menu.slots {
        let slot = menu.slot(n);
        if slot.row < 5 && turtle_master(slot) && !menu.lore_has(slot, "Seller: " + bot.name) {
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

// The number key of a hotbar slot that holds a Turtle Master potion and
// isn't left out.
fn potion_key() {
    for key in 1..10 {
        if turtle_master(inventory.hotbar(key)) && !state.left_out.contains(key) {
            return key;
        }
    }
    ()
}

// How many Turtle Master potions the hotbar slot of a number key holds.
fn potions_at(key) {
    let slot = inventory.hotbar(key);
    if turtle_master(slot) { slot.count } else { 0 }
}

fn turtle_master(slot) {
    slot.potion == "minecraft:turtle_master"
        || slot.potion == "minecraft:long_turtle_master"
        || slot.potion == "minecraft:strong_turtle_master"
}
