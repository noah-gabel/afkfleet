package afkfleet.translator;

/** The one byte a login is answered with (../protocol/README.md, A). */
enum Answer {
    TAKEN(0),
    /** Not readable, or a field outside its rule. */
    UNREADABLE(1),
    /** Another version of the message than this one. */
    VERSION(2),
    /** The private number and the token don't belong together, or the token isn't one. */
    MISMATCHED(3),
    FULL(4),
    /** The one-time key or the gate's port belongs to another login right now. */
    BUSY(5),
    /** ViaBedrock's makers list the server: it's known to ban who joins it this way. */
    LISTED(6);

    final int number;

    Answer(final int number) {
        this.number = number;
    }
}
