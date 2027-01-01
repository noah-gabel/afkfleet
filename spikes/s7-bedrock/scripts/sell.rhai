// Spike S7: three rounds of a real sell macro on the menu that cancels every click and moves the
// stacks itself: open it, move every stack in with one batch, confirm, close.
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
    if menu.title == "Quick Sell" {
        timer.after(300, "step");
    }
}

// Judged by what the screen shows next, as the reference says, and the fate only written down.
fn on_click(result) {
    log.info(state.step + ": ok=" + result.ok + " reason=" + result.reason);
    timer.after(300, "step");
}

fn step() {
    let first = ();
    let mine = 0;
    for n in menu.player {
        if menu.slot(n).id == "minecraft:cobblestone" {
            if first == () {
                first = n;
            }
            mine += 1;
        }
    }
    if first != () && state.step == "fill" {
        menu.shift_click_all(first, 10);
        return;
    }
    if state.step == "fill" {
        state.step = "confirm";
        menu.click(49);
        return;
    }
    log.info("round " + state.round + " done, " + mine + " stacks left");
    menu.close();
    if state.round < 3 {
        timer.after(3000, "open");
    } else {
        log.info("done");
    }
}
