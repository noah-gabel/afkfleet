// Spike S7: three rounds of a sell macro on the menu that lets a stack go and keeps it until the
// button: open it, move each stack with two left-clicks, one to pick it up and one to put it down,
// press the button, close. A round starts with 36 stacks, and the menu takes 27.
fn on_join(first) {
    if first {
        state.round = 0;
        timer.after(2000, "open");
    }
}

fn on_timer(name) {
    if name == "open" {
        state.round += 1;
        state.step = "fill";
        state.clicks = 0;
        chat.send("open");
    } else if name == "step" && menu.open {
        step();
    }
}

fn on_menu_open() {
    if menu.title == "Sell Items" {
        timer.after(300, "step");
    }
}

fn on_click(result) {
    state.clicks += 1;
    if state.step == "fill" && !result.ok {
        log.info("click " + state.clicks + ": " + result.reason);
    }
    step();
}

// By what the screen shows: a stack on the cursor goes to the next free slot of the first three
// rows, and with an empty cursor the next stack of the bot's is picked up.
fn step() {
    if state.step == "fill" {
        let free = ();
        for n in 0..27 {
            if free == () && menu.slot(n).empty {
                free = n;
            }
        }
        if menu.cursor != () {
            menu.click(free);
            return;
        }
        if free != () {
            for n in menu.player {
                if menu.slot(n).id == "minecraft:cobblestone" {
                    menu.click(n);
                    return;
                }
            }
        }
        state.step = "confirm";
        log.info("round " + state.round + " full after " + state.clicks + " clicks");
        menu.click(35);
        return;
    }
    log.info("round " + state.round + " done");
    menu.close();
    if state.round < 3 {
        timer.after(3000, "open");
    } else {
        log.info("done");
    }
}
