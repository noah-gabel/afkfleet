// Spike S7, ADR-0075: a proxy moves the bot there and back, and this script goes on. Each way of
// being moved comes state.each times: while standing, by a /tpa of its own, and with a menu open that
// cancels its clicks or one that keeps a stack of its, each with and without a click on its way. After
// each move it opens a menu and picks a stack up, which has to read ok. moves.sh sets it all up and says
// "move me" to the server for the first way; the others ask for themselves.
fn ways() {
    ["stands", "tpa", "cancels", "cancels_click", "keeps", "keeps_click"]
}

fn on_join(first) {
    if first {
        state.round = 0;
        state.each = 10;
        state.joins = 0;
        state.worlds = 0;
        state.seen = "";
    }
    state.joins += 1;
    state.step = "rest";
    timer.after(3000, "next");
}

fn note(what) {
    state.seen += " " + what;
}

fn on_timer(name) {
    if name == "next" {
        if state.round == ways().len() * state.each {
            log.info("done");
            return;
        }
        state.way = ways()[state.round / state.each];
        state.seen = "";
        state.puts = 0;
        state.step = "before";
        timer.after(40000, "stuck");
        if state.way == "stands" {
            log.info("move me");
        } else if state.way == "tpa" {
            chat.send("tpa");
        } else {
            ask();
        }
    } else if name == "ask" {
        if !menu.open {
            note("no_menu");
            ask();
        }
    } else if name == "put" {
        // A stack into the menu that keeps it: one click picks it up, one puts it down.
        act(if state.puts == 0 { mine() } else { 0 });
    } else if name == "go" {
        if state.way.ends_with("_click") {
            chat.send("tpa_slow");
            timer.after(250, "press");
        } else {
            chat.send("tpa_now");
        }
    } else if name == "press" {
        act(mine());
    } else if name == "stuck" {
        note("STUCK in_" + state.step);
        over();
    } else if name == "look" {
        state.step = "after";
        ask();
    }
}

fn ask() {
    chat.send(if state.step == "before" && state.way.starts_with("cancels") { "cancels" } else { "keeps" });
    timer.after(5000, "ask");
}

fn act(slot) {
    let sent = menu.click(slot);
    note(if sent.ok { "click" } else { "click_" + sent.reason });
    if !sent.ok && sent.reason == "too_soon" {
        timer.after(250, if state.step == "before" && state.way.starts_with("keeps") && state.puts < 2 { "put" } else { "press" });
    }
}

// The first stack of the bot's own in the open screen.
fn mine() {
    for n in menu.player {
        if menu.slot(n).id == "minecraft:cobblestone" {
            return n;
        }
    }
    -1
}

fn on_menu_open() {
    note("open");
    timer.cancel("ask");
    timer.after(300, if state.step == "after" { "press" } else if state.way.starts_with("keeps") { "put" } else { "go" });
}

fn on_click(result) {
    note(if result.ok { "ok" } else { result.reason });
    if state.step == "after" {
        menu.close();
    } else if menu.open && state.way.starts_with("keeps") && state.puts < 2 {
        state.puts += 1;
        timer.after(300, if state.puts < 2 { "put" } else { "go" });
    }
}

fn on_menu_close() {
    note("closed");
    if state.step == "after" {
        over();
    }
}

// A standalone bot may say a line every three seconds, and a round has three.
fn over() {
    state.step = "rest";
    timer.cancel("stuck");
    log.info("round " + (state.round + 1) + " " + state.way + ":" + state.seen + " | joins " + state.joins + ", worlds " + state.worlds);
    state.round += 1;
    timer.after(6000, "next");
}

// Twice for one move into a world of the same kind.
fn on_world_change() {
    note("world");
    state.worlds += 1;
    timer.after(1500, "look");
}
