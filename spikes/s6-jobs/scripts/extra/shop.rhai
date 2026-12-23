// A main job that lives in a menu: it opens it, stays in it, and opens it
// again two seconds after it closed. It never comes to a safe point.
fn on_join(first) {
    chat.send("sell_menu");
}

fn on_menu_open() {
    state.opened = true;
}

fn on_menu_close() {
    timer.after(2000, "again");
}

fn on_timer(name) {
    if name == "again" || name == "s6:resume" {
        chat.send("sell_menu");
    }
}
