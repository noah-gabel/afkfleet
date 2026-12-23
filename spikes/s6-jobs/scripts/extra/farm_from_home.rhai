// A farm that types /home when it joins, as on a server that puts every bot
// at its spawn. It says nothing about pauses.
fn on_join(first) {
    chat.send("home");
    hotbar.select(1);
    mouse.right.hold();
}
