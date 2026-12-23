// The sale as anyone would write it first, for V1: it asks for the menu and
// keeps no timer while it waits for it. V1 takes that for "finished".
fn on_join(first) {
    chat.send("sell_menu");
}

fn on_menu_open() {
    timer.after(500, "step");
}

fn on_timer(name) {
    menu.click(49);
}
