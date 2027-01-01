// A farm that sells: it farms by holding the right button with its farm's
// item in hotbar slot 1. 30 to 60 seconds after it joins, then every 5
// minutes, it opens the sell menu, sells its Turtle Master potions and drops
// its one kind of junk, never anything else, so it never drops a tool. It
// waits 300 to 900 ms before every click, then selects the farm's item again
// and farms on: a right button held with a potion in hand would drink it.
//
// A click without an answer ("unanswered") may have counted, or not. It's
// never repeated: the script closes the menu, farms on, and sells at the next
// try only what the server shows in the menu then. After three rounds in a
// row without an answer it sells no more until the bot is started again, and
// only farms.
fn junk() {
    "minecraft:rotten_flesh"
}

fn on_join(first) {
    if first {
        state.silent = 0;
        state.round = "";
    } else if state.round == "asked" {
        // The disconnect ended it, not the server's silence.
        state.round = "";
    }
    farm();
    // Soon after every join: a farm that's kicked more often than every 5
    // minutes still sells.
    timer.after(random.between(30000, 60000), "sell");
}

fn farm() {
    hotbar.select(1);
    mouse.right.hold();
}

fn on_timer(name) {
    if name == "sell" {
        timer.after(300000, "sell");
        if !menu.open && may_go_on() {
            mouse.right.release();
            chat.send("sell_menu");
            // It farms on if no menu comes.
            timer.after(10000, "farm");
        }
    } else if name == "farm" {
        if !menu.open {
            farm();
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
    if menu.title != "Sell Items" {
        log.info(`Closed a screen it didn't open: ${menu.title}`);
        menu.close();
        return;
    }
    if state.silent >= 3 {
        menu.close();
        return;
    }
    state.pressed = false;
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

fn on_menu_close() {
    farm();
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
        log.info("Three rounds in a row got no answer: it sells no more until the bot is started again, and farms on.");
    }
}

// Nobody knows whether the click counted: nothing more is clicked here. What
// it left on the cursor may show only a moment later.
fn no_answer() {
    state.round = "silent";
    timer.after(1000, "leave");
    no_word();
}

// Closes the menu. The server puts a stack on the cursor back into the
// inventory then, but throws it on the ground if that's full: so the menu
// stays open until there's a free slot.
fn leave() {
    if !menu.open {
        return;
    }
    if !carries() || has_room() {
        menu.close();
        return;
    }
    if !state.stuck {
        state.stuck = true;
        log.info("There's no free slot for the item on the cursor: the menu stays open until there is, and it doesn't farm.");
    }
    timer.after(10000, "leave");
}

// Whether the cursor holds a potion or junk, and not only a button's picture.
fn carries() {
    let on_it = menu.cursor;
    on_it != () && (turtle_master(on_it) || on_it.id == junk())
}

fn has_room() {
    for n in menu.player {
        if menu.slot(n).empty {
            return true;
        }
    }
    false
}

fn later() {
    timer.after(random.between(300, 900), "step");
}

// One step in the sell menu: a potion in, the junk out, then Sell, then the
// close.
fn step() {
    if !menu.open || menu.title != "Sell Items" {
        return;
    }
    let sell = menu.slot(49);
    if sell.id != "minecraft:emerald" || sell.name != "Sell" {
        menu.close();
        return;
    }
    if carries() {
        // The server put back a click and left its stack there.
        leave();
        return;
    }
    for n in menu.player {
        let slot = menu.slot(n);
        if turtle_master(slot) {
            act(menu.shift_click(slot));
            return;
        }
        if slot.id == junk() {
            act(menu.drop_stack(slot));
            return;
        }
    }
    if !state.pressed && holds_potions() {
        let pressed = menu.click(sell);
        state.pressed = pressed.ok;
        act(pressed);
        return;
    }
    menu.close();
}

// A click the hook was refused for is tried again at the next step.
fn act(result) {
    if !result.ok {
        later();
    }
}

// Whether a potion lies in the menu: only then is there something to sell.
fn holds_potions() {
    for n in menu.slots {
        if turtle_master(menu.slot(n)) {
            return true;
        }
    }
    false
}

fn turtle_master(slot) {
    slot.potion == "minecraft:turtle_master"
        || slot.potion == "minecraft:long_turtle_master"
        || slot.potion == "minecraft:strong_turtle_master"
}
