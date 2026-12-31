package afkfleet.translator;

import java.security.MessageDigest;
import java.util.ArrayList;
import java.util.List;
import java.util.concurrent.TimeUnit;
import java.util.function.LongSupplier;

/** The logins whose bots haven't come yet. */
final class Waiting {
    /** From "taken" to the bot's own connection. */
    static final long LIFE = TimeUnit.SECONDS.toNanos(10);
    private static final int MOST = 32;

    private final LongSupplier clock;
    private final List<Entry> entries = new ArrayList<>();

    /** @param clock nanoseconds that only go forward */
    Waiting(final LongSupplier clock) {
        this.clock = clock;
    }

    private record Entry(Login login, long since) {
    }

    synchronized Answer add(final Login login) {
        this.sweep();
        if (this.entries.size() >= MOST) {
            return Answer.FULL;
        }
        boolean busy = false;
        for (final Entry entry : this.entries) {
            busy |= MessageDigest.isEqual(entry.login.key, login.key) | entry.login.gate.equals(login.gate);
        }
        if (busy) {
            return Answer.BUSY;
        }
        this.entries.add(new Entry(login, this.clock.getAsLong()));
        return Answer.TAKEN;
    }

    /** Lets go of every login whose time is over. */
    synchronized void sweep() {
        final long now = this.clock.getAsLong();
        this.entries.removeIf(entry -> {
            final boolean over = now - entry.since >= LIFE;
            if (over) {
                Say.UNCLAIMED.say();
            }
            return over;
        });
    }

    synchronized int size() {
        return this.entries.size();
    }
}
