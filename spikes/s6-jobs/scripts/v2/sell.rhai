// Sells the berries: opens the sell menu, puts every stack in, presses Sell.
// A background task, and a quick action too. It never touches the farm's
// button: it has the bot to itself from its start until it says it's done.
fn begin() {
    if inventory.count("minecraft:sweet_berries") == 0 {
        done();
        return;
    }
    state.pressed = false;
    chat.send("sell_menu");
}

fn on_timer(name) {
    switch name {
        "s6:run" => begin(), // would be fn on_run()
        "step" => step()
    }
}

fn on_menu_open() {
    if menu.title == "Sell Items" {
        later();
    } else {
        menu.close();
    }
}

fn on_click(result) {
    if menu.open {
        later();
    }
}

fn on_menu_close() {
    if state.pressed {
        done();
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
    state.pressed = true;
    act(menu.click(49));
}

fn act(result) {
    if !result.ok {
        later();
    }
}

fn done() {
    log.info("s6:done"); // would be task.done()
}
