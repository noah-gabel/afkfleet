// Sells the berries: opens the sell menu, puts every stack in, presses Sell.
// A background task, and a quick action too, written for a runtime that has
// no word for "I'm finished": the turn ends when the script waits for
// nothing. So it must keep a timer running while it waits for the menu.
fn on_join(first) {
    if inventory.count("minecraft:sweet_berries") == 0 {
        return;
    }
    chat.send("sell_menu");
    timer.after(10000, "waiting");
}

fn on_timer(name) {
    if name == "step" {
        step();
    }
}

fn on_menu_open() {
    timer.cancel("waiting");
    if menu.title == "Sell Items" {
        later();
    } else {
        menu.close();
        timer.after(10000, "waiting");
    }
}

fn on_click(result) {
    if menu.open {
        later();
    }
}

fn later() {
    timer.after(random.between(300, 900), "step");
}

// One step in the menu: a stack in, then Sell. The server closes it.
fn step() {
    if !menu.open {
        return;
    }
    for n in menu.player {
        let slot = menu.slot(n);
        if slot.id == "minecraft:sweet_berries" {
            act(menu.shift_click(slot));
            return;
        }
    }
    act(menu.click(49));
}

fn act(result) {
    if !result.ok {
        later();
    }
}
