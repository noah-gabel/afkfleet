// Asks for the balance and shows it to whoever clicked. A quick action whose
// turn ends when it waits for nothing.
fn on_join(first) {
    chat.send("balance");
    chat.expect("balance", 5000);
}

fn on_chat(key, values) {
    log.info(`The balance is ${values.amount}.`);
}
