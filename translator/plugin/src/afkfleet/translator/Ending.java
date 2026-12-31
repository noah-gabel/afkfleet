package afkfleet.translator;

/**
 * The plugin's own words for a connection's end (../protocol/README.md, C). The agent tells them apart by the
 * whole text, and nothing is ever added to one: ViaProxy's own words name addresses and faults.
 */
enum Ending {
    /** The one-time key is unknown, was used, or its time is over. */
    NO_LOGIN("no login"),
    /** Our handlers aren't in their places, so a bot would play and log in without them. */
    NOT_READY("not ready"),
    /** The server was never reached. */
    NO_CONNECTION("no connection"),
    /** Something failed in here. */
    FAULT("fault");

    private final String words;

    Ending(final String words) {
        this.words = "afkfleet-translator: " + words;
    }

    String words() {
        return this.words;
    }
}
