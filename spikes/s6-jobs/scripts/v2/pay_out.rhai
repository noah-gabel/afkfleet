// Pays what's above 1,000 to the main account: asks for the balance, pays,
// and waits for the server to say so. A background task.
fn on_timer(name) {
    // "s6:run", its one timer: would be fn on_run()
    chat.send("balance");
    chat.expect("balance", 5000);
}

fn on_chat(key, values) {
    if key == "paid" {
        done();
        return;
    }
    let over = values.amount - 1000;
    if over < 1 {
        done();
        return;
    }
    chat.send("pay", #{ amount: over });
    chat.expect("paid", 5000);
}

fn done() {
    log.info("s6:done"); // would be task.done()
}
