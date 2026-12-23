// Pays what's above 1,000 to the main account: asks for the balance, pays,
// and waits for the server to say so. A background task whose turn ends when
// it waits for nothing.
fn on_join(first) {
    chat.send("balance");
    chat.expect("balance", 5000);
}

fn on_chat(key, values) {
    if key == "paid" {
        return;
    }
    let over = values.amount - 1000;
    if over >= 1 {
        chat.send("pay", #{ amount: over });
        chat.expect("paid", 5000);
    }
}
