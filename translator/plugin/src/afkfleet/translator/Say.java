package afkfleet.translator;

/**
 * All the plugin ever prints: these sentences, each whole and as it stands. There's no way to add a text to one,
 * so no name, no address and nothing of a login can get into a log. The keeper knows them word for word
 * (keeper/src/lines.rs), counts them, and lets out no other line.
 */
enum Say {
    READY("the plugin is ready"),
    NOT_READY("the plugin can't get ready: nobody is let through"),
    REFUSED("a login was refused"),
    UNCLAIMED("nobody came for a login"),
    STRANGER("a connection without a login was refused"),
    BATCH("a server sent a batch that is too large or cut short"),
    USELESS("packets that a bot has no use for are dropped"),
    UNREADABLE("a packet that couldn't be read was dropped"),
    KICKED("a server put a bot off"),
    MOVED("a server sent a bot to another address");

    private final String words;

    Say(final String words) {
        this.words = words;
    }

    void say() {
        System.out.println("afkfleet: " + this.words);
    }
}
