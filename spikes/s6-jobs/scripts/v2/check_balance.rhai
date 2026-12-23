// Asks for the balance and shows it to whoever clicked. A quick action.
fn on_timer(name) {
    // "s6:run", its one timer: would be fn on_run()
    chat.send("balance");
    chat.expect("balance", 5000);
}

fn on_chat(key, values) {
    log.info(`The balance is ${values.amount}.`);
    log.info("s6:done"); // would be task.done()
}
