// Spike S7: the macro of fill.rhai with one action for all stacks, one stack a game tick. The fate
// comes for all of them together, so nothing waits for an answer but the end.
fn on_join(first) {
    if first {
        state.round = 0;
        timer.after(2000, "open");
    }
}

fn on_timer(name) {
    if name == "open" && inventory.count("minecraft:cobblestone") < 2304 {
        timer.after(250, "open"); // the round's stock isn't there yet
    } else if name == "open" {
        state.round += 1;
        state.step = "fill";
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
    log.info(state.step + ": ok=" + result.ok + " reason=" + result.reason);
    timer.after(300, "step");
}

// By what the screen shows: while a stack of the bot's and a free slot are left, another batch.
fn step() {
    let free = false;
    for n in 0..27 {
        free = free || menu.slot(n).empty;
    }
    if state.step == "fill" && free {
        for n in menu.player {
            if menu.slot(n).id == "minecraft:cobblestone" {
                menu.shift_click_all(n, 1);
                return;
            }
        }
    }
    if state.step == "fill" {
        state.step = "confirm";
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
