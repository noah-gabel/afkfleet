// Eats bread from slot 2 until the bot is nearly full. A background task
// that comes due when its food is low; its turn ends when it waits for
// nothing.
fn on_join(first) {
    bite();
}

fn on_timer(name) {
    if bot.food < 16 {
        bite();
    }
}

fn bite() {
    if inventory.hotbar(2).empty {
        log.info("There is no bread in slot 2.");
        return;
    }
    hotbar.select(2);
    mouse.right.hold_until_used();
    timer.after(2000, "chewed");
}
