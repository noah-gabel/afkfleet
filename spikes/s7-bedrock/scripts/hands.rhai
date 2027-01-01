// Spike S7: mines the block in front, picks it up, puts a block down and eats.
// hands.sh sets the place up: a pickaxe, bread and dirt in slots 1 to 3.
fn on_join(first) {
    if !first {
        return;
    }
    state.step = "mine";
    state.waited = 0;
    hotbar.select(1);
    look.at(0.0, 20.0);
    timer.every(500, "go");
}

fn on_timer(name) {
    let at = if bot.looking_at == () { "nothing" } else { bot.looking_at.id };
    let step = state.step;
    state.waited += 1;
    if state.waited > 40 {
        log.info(step + ": gave up, looking at " + at + ", food " + bot.food);
        next("done");
        return;
    }
    if step == "mine" {
        if at == "minecraft:stone" {
            if !mouse.left.held {
                let hold = mouse.left.hold();
                log.info("mine: hold ok=" + hold.ok + " with " + bot.held.id);
            }
        } else {
            mouse.left.release();
            log.info("mine: the stone is gone after " + state.waited + " looks, now looking at " + at);
            next("fetch");
        }
    } else if step == "fetch" {
        // The block's drop lies two blocks ahead.
        if state.waited == 1 {
            keys.forward.hold_for(400);
        } else if state.waited == 5 {
            hotbar.select(4);
        } else if state.waited == 6 {
            log.info("fetch: slot 4 holds " + if bot.held == () { "nothing" } else { bot.held.id + " x" + bot.held.count });
            hotbar.select(3);
            look.at(0.0, 60.0);
            next("place");
        }
    } else if step == "place" {
        if state.waited == 2 {
            log.info("place: " + bot.held.id + " x" + bot.held.count + " on " + at);
            mouse.right.tap();
        } else if state.waited == 4 {
            log.info("place: now looking at " + at + ", left " + bot.held.count);
            hotbar.select(2);
            look.at(0.0, 0.0);
            next("eat");
        }
    } else if step == "eat" {
        if state.waited == 2 {
            state.food = bot.food;
            log.info("eat: food " + bot.food + " with " + bot.held.id + " x" + bot.held.count);
            mouse.right.hold_until_used();
        } else if state.waited > 2 && bot.food > state.food && !mouse.right.held {
            log.info("eat: food " + bot.food + ", left " + bot.held.count);
            next("done");
        }
    } else {
        log.info("done");
        timer.cancel("go");
    }
}

fn next(step) {
    state.step = step;
    state.waited = 0;
}
