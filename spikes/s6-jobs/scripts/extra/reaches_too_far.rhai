// A quick action that says it only chats, and then uses the bot's hands.
fn on_timer(name) {
    hotbar.select(5);
    mouse.left.tap();
    log.info("s6:done");
}
