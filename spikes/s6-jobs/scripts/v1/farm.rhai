// The berry farm, a main job, written for a pause that looks like a short
// disconnect: on_join runs at every resume, and every timer starts over. It
// holds the right button with the shears in slot 1, looks at each of its two
// rows in turn, half a minute each, and writes a line every ten minutes.
fn on_join(first) {
    timer.after(30000, "west");
    timer.after(60000, "east");
    timer.every(600000, "report");
    farm();
    look.at(-90.0, 20.0);
}

fn on_respawn() {
    farm();
}

fn farm() {
    hotbar.select(1);
    mouse.right.hold();
}

fn on_timer(name) {
    switch name {
        "west" => { timer.after(60000, "west"); look.at(90.0, 20.0); }
        "east" => { timer.after(60000, "east"); look.at(-90.0, 20.0); }
        "report" => log.info(`Farming: ${inventory.count("minecraft:sweet_berries")} berries carried.`)
    }
}
