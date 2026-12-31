package afkfleet.translator;

/**
 * A login that isn't taken, and why. It carries neither a text nor a cause: what Java's key factory or a JSON reader
 * says of its input can hold a part of it.
 */
final class Refused extends Exception {
    private static final long serialVersionUID = 1L;

    final Answer answer;

    Refused(final Answer answer) {
        super(null, null, false, false);
        this.answer = answer;
    }
}
