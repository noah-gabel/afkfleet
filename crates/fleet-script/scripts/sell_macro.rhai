// Every minute, while it carries Turtle Master potions: opens the server's
// sell menu, moves every potion into it with a shift-click, presses Sell and
// closes it. Each step waits 300 to 900 ms, and each is judged by what the
// screen shows next, never by a click's fate alone: a plugin's button answers
// "rejected" though it did its work.
//
// A click without an answer ("unanswered") may have counted, or not. It's
// never repeated: the script closes the menu and opens it anew a minute
// later, and sells only what the server shows there. After three rounds in a
// row without an answer it sells no more until the bot is started again.
fn on_join(first) {
    if first {
        state.silent = 0;
        state.round = "";
        state.look = false;
    } else if state.round == "asked" {
        // The disconnect ended it, not the server's silence.
        state.round = "";
    }
    timer.every(60000, "sell");
}

fn on_timer(name) {
    if name == "sell" {
        // After a click without an answer the inventory may show what the
        // click would have done: the menu, opened anew, shows what's there.
        if !menu.open && (state.look || carries_potions()) && may_go_on() {
            chat.send("sell_menu");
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
    if menu.title == "Sell Items" && state.silent < 3 {
        state.pressed = false;
        state.stuck = false;
        later();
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
    later();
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
        log.info("Three rounds in a row got no answer: it sells no more until the bot is started again.");
    }
}

// Nobody knows whether the click counted: nothing more is clicked here. What
// it left on the cursor may show only a moment later.
fn no_answer() {
    state.round = "silent";
    state.look = true;
    timer.after(1000, "leave");
    no_word();
}

// Closes the menu. The server puts a potion on the cursor back into the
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
        log.info("There's no free slot for the item on the cursor: the menu stays open until there is.");
    }
    timer.after(10000, "leave");
}

// Whether the cursor holds a potion, and not only a button's picture.
fn carries() {
    let on_it = menu.cursor;
    on_it != () && turtle_master(on_it)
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

// One step in the sell menu: a potion in, then Sell, then the close.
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
    // The menu is there, and with it what the bot really carries.
    state.look = false;
    for n in menu.player {
        let slot = menu.slot(n);
        if turtle_master(slot) {
            act(menu.shift_click(slot));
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

fn turtle_master(slot) {
    slot.potion == "minecraft:turtle_master"
        || slot.potion == "minecraft:long_turtle_master"
        || slot.potion == "minecraft:strong_turtle_master"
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

fn carries_potions() {
    for n in inventory.slots {
        if turtle_master(inventory.slot(n)) {
            return true;
        }
    }
    false
}
