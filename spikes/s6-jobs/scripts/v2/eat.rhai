// Eats bread from slot 2 until the bot is nearly full. A background task
// that comes due when its food is low.
fn on_timer(name) {
    switch name {
        "s6:run" => bite(), // would be fn on_run()
        "chewed" => if bot.food < 16 { bite(); } else { done(); }
    }
}

fn bite() {
    if inventory.hotbar(2).empty {
        log.info("s6:failed There is no bread in slot 2."); // would be task.fail("…")
        return;
    }
    hotbar.select(2);
    mouse.right.hold_until_used();
    timer.after(2000, "chewed");
}

fn done() {
    log.info("s6:done"); // would be task.done()
}
