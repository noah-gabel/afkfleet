package s7.claims;

/** What can go wrong. Its name is all that is ever said about a login that couldn't be read. */
enum Fault {
    /** The listener couldn't start. */
    START,
    /** Nobody sent a login in time. */
    NOBODY,
    /** Bytes that aren't Bedrock's packets. */
    RUBBISH,
    /** A login whose parts are shorter than they say. */
    LENGTHS,
    /** The part with the login's tokens isn't an object of JSON. */
    ENVELOPE,
    /** The client data isn't a token of three parts. */
    TOKEN,
    /** A token's claims aren't an object of JSON, or are nested without end. */
    CLAIMS,
    /** The rig's made-up login in a real run. */
    MADE_UP,
    /** A login that isn't the rig's in a run of the rig. */
    NOT_MADE_UP,
    /** The folder for the report is of the other kind, or can't be written to. */
    PLACE,
    /** The finished report held a value of the login, so it wasn't written. */
    VALUE,
    /** A fault of the listener's own. */
    INSIDE;

    Broken broken() {
        return new Broken(this);
    }

    /** Carries the kind and nothing else: no words, no cause, no stack. */
    static final class Broken extends Exception {
        private static final long serialVersionUID = 1L;
        final Fault fault;

        private Broken(final Fault fault) {
            super(null, null, false, false);
            this.fault = fault;
        }
    }
}
