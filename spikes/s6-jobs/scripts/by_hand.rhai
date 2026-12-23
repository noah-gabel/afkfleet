// One script that farms, sells every 5 minutes, pays out every 30 and eats
// when it's hungry, as a script has to be written today: it says itself who
// has the bot's hands (`state.busy`), lets go before it opens the sell menu,
// and farms again when each errand ends.
fn on_join(first) {
    state.busy = "";
    state.pressed = false;
    timer.after(30000, "west");
    timer.after(60000, "east");
    timer.every(600000, "report");
    timer.every(300000, "sell");
    timer.every(1800000, "pay");
    timer.every(10000, "hungry");
    farm();
    look.at(-90.0, 20.0);
}

fn on_respawn() {
    ended();
}

fn farm() {
    hotbar.select(1);
    mouse.right.hold();
}

// An errand is over, or was given up: the farm goes on.
fn ended() {
    state.busy = "";
    timer.cancel("late");
    timer.cancel("step");
    farm();
}

// Takes the bot for an errand, or tries again in two seconds.
fn take(errand) {
    if state.busy != "" || menu.open {
        timer.after(2000, errand + " again");
        return false;
    }
    state.busy = errand;
    timer.after(30000, "late");
    mouse.right.release();
    true
}

fn on_timer(name) {
    switch name {
        "west" => { timer.after(60000, "west"); if state.busy == "" { look.at(90.0, 20.0); } }
        "east" => { timer.after(60000, "east"); if state.busy == "" { look.at(-90.0, 20.0); } }
        "report" => log.info(`Farming: ${inventory.count("minecraft:sweet_berries")} berries carried.`),
        "sell" | "sell again" => sell(),
        "pay" | "pay again" => pay(),
        "hungry" | "eat again" => if bot.food < 10 { eat(); },
        "chewed" => if state.busy == "eat" { if bot.food < 16 { bite(); } else { ended(); } },
        "step" => step(),
        "late" => { if menu.open { menu.close(); } ended(); }
    }
}

fn eat() {
    if state.busy != "eat" && take("eat") {
        bite();
    }
}

fn bite() {
    hotbar.select(2);
    mouse.right.hold_until_used();
    timer.after(2000, "chewed");
}

fn pay() {
    if take("pay") {
        chat.send("balance");
        chat.expect("balance", 5000);
    }
}

fn on_chat(key, values) {
    if key == "paid" {
        ended();
        return;
    }
    let over = values.amount - 1000;
    if over < 1 {
        ended();
        return;
    }
    chat.send("pay", #{ amount: over });
    chat.expect("paid", 5000);
}

fn sell() {
    if inventory.count("minecraft:sweet_berries") > 0 && take("sell") {
        state.pressed = false;
        chat.send("sell_menu");
    }
}

fn on_menu_open() {
    if menu.title == "Sell Items" && state.busy == "sell" {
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
    if state.busy == "" || state.pressed {
        ended();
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
