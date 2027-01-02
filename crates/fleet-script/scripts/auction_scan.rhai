// Every 30 seconds: opens the auction house and buys the cheapest diamond
// listed for 1,500 or less, on its Confirm Purchase screen. A purchase is
// judged by what follows it, never by a click's fate: the plugin answers
// every button "rejected" though it acted, so the diamonds in the inventory
// say what was bought. When the listing picked is gone before its click, no
// Confirm Purchase opens: it logs the miss and closes, and never clicks
// another listing in its place.
//
// Nothing is bought twice. Only the listing picked is confirmed, and once:
// the script remembers the confirm itself, not only its screen, until it has
// looked at the diamonds. When none came, nobody knows whether the listing
// was bought, so it's left out until the bot is started again. After three
// rounds in a row without an answer ("unanswered") the script buys nothing
// more until then.
fn on_join(first) {
    if first {
        state.bought = 0;
        state.left_out = [];
        state.silent = 0;
        state.round = "";
        state.wanted = ();
    } else if state.round == "asked" {
        // The disconnect ended it, not the server's silence.
        state.round = "";
    }
    // A listing it picked and didn't try to buy is over with its screen.
    if !tried() {
        state.wanted = ();
    }
    timer.every(30000, "scan");
}

fn on_timer(name) {
    if name == "scan" {
        if !menu.open {
            look(true);
            if may_go_on() {
                chat.send("auction");
            }
        }
    } else if name == "pick" {
        pick();
    } else if name == "confirm" {
        confirm();
    } else if name == "no_confirm" {
        no_confirm();
    } else if name == "look" {
        if menu.open && tried() {
            // The plugin left its screen open.
            menu.close();
        } else {
            look(true);
        }
    }
}

fn on_menu_open() {
    if state.round == "asked" {
        state.round = "opened";
    }
    if menu.title == "Auction House" && !tried() && state.silent < 3 {
        later("pick");
    } else if menu.title == "Confirm Purchase" && !tried() {
        later("confirm");
    } else {
        menu.close();
    }
}

fn on_menu_close() {
    look(false);
    if tried() {
        // The diamond may still be on its way.
        timer.after(3000, "look");
    }
}

fn on_click(result) {
    if result.reason == "unanswered" {
        no_answer();
    } else if state.round != "silent" {
        state.round = "answered";
    }
}

// Whether a purchase was tried and nobody has looked yet what came of it.
fn tried() {
    state.wanted != () && state.wanted.tried
}

// What came of the purchase, by the diamonds in the inventory. Without a new
// one it may still come, until it's the last look.
fn look(last) {
    if !tried() {
        return;
    }
    let wanted = state.wanted;
    let now = inventory.count("minecraft:diamond");
    if now > wanted.before {
        state.bought += 1;
        state.wanted = ();
        log.info(`Bought ${now - wanted.before} diamonds for ${wanted.price}.`);
    } else if last {
        state.wanted = ();
        leave_out(wanted);
    }
}

fn leave_out(wanted) {
    let name = name_of(wanted.price, wanted.seller);
    state.left_out.push(name);
    log.info(`No diamond came for the listing for ${wanted.price}: it may have been bought or not. It's left out until the bot is started again.`);
    if state.left_out.len() == 10 {
        log.info("Ten listings are left out: it buys nothing more until the bot is started again.");
    }
}

// What a listing left out is remembered by: its price and its seller's line,
// cut short, since the state holds only so much text.
fn name_of(price, seller) {
    `${price} ${seller}`.sub_string(0, 60)
}

// Whether a new round may begin. One whose clicks were all answered ends the
// count of those without an answer.
fn may_go_on() {
    if state.round == "answered" {
        state.silent = 0;
    } else if state.round == "asked" && state.silent > 0 {
        // After a click without an answer not even a menu came.
        no_word();
    }
    state.round = "asked";
    state.silent < 3 && state.left_out.len() < 10
}

// A round without an answer: three in a row are the last.
fn no_word() {
    state.silent += 1;
    if state.silent == 3 {
        log.info("Three rounds in a row got no answer: it buys nothing more until the bot is started again.");
    }
}

// Nobody knows whether the click counted: nothing more is clicked here, and
// what it was for counts as tried.
fn no_answer() {
    state.round = "silent";
    if state.wanted != () {
        state.wanted.tried = true;
    }
    if menu.open {
        menu.close();
    }
    no_word();
}

fn later(name) {
    timer.after(random.between(300, 900), name);
}

// On the auction house: the cheapest diamond within the budget.
fn pick() {
    if !menu.open || menu.title != "Auction House" {
        return;
    }
    let best = ();
    let price = 0.0;
    for n in menu.slots {
        let slot = menu.slot(n);
        if slot.id != "minecraft:diamond" || slot.row > 4 {
            continue;
        }
        let asked = menu.lore_number(slot, "Price");
        if asked == () || asked > 1500 {
            continue;
        }
        if (best == () || asked < price) && !is_left_out(asked, seller_of(slot)) {
            best = slot;
            price = asked;
        }
    }
    if best == () {
        menu.close();
        return;
    }
    state.wanted = #{
        price: price,
        seller: seller_of(best),
        before: inventory.count("minecraft:diamond"),
        tried: false
    };
    if menu.click(best).ok {
        // Confirm Purchase opens on the plugin's next tick, or never.
        timer.after(3000, "no_confirm");
    } else {
        state.wanted = ();
        menu.close();
    }
}

fn is_left_out(price, seller) {
    let name = name_of(price, seller);
    state.left_out.contains(name)
}

// Still on the auction house 3 seconds after the click: the listing picked
// was gone, and the plugin may have drawn another in its slot.
fn no_confirm() {
    if menu.pending {
        // Nobody knows yet: the click's answer is still to come.
        timer.after(3000, "no_confirm");
        return;
    }
    if state.wanted != () && !tried() && menu.open && menu.title == "Auction House" {
        log.info(`The listing for ${state.wanted.price} was gone before the click; nothing bought.`);
        state.wanted = ();
        menu.close();
    }
}

// On Confirm Purchase: confirms only the listing picked, once.
fn confirm() {
    if !menu.open || menu.title != "Confirm Purchase" || tried() {
        return;
    }
    let button = menu.slot(11);
    // A confirm it no longer waits for is no listing picked.
    let same = state.wanted != ()
        && menu.slot(13).id == "minecraft:diamond"
        && menu.lore_number(13, "Price") == state.wanted.price
        && menu.lore_has(13, state.wanted.seller);
    if !same || button.id != "minecraft:lime_stained_glass_pane" || button.name != "Confirm" {
        log.info("Not the listing picked; nothing bought.");
        state.wanted = ();
        menu.close();
        return;
    }
    if menu.click(button).ok {
        state.wanted.tried = true;
        // A look even if the plugin says nothing more.
        timer.after(10000, "look");
    } else {
        later("confirm");
    }
}

// A listing's seller line, as its lore holds it.
fn seller_of(slot) {
    for line in slot.lore {
        if line.starts_with("Seller: ") {
            return line;
        }
    }
    "Seller: "
}
