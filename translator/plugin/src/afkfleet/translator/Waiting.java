package afkfleet.translator;

import java.net.InetAddress;
import java.security.MessageDigest;
import java.util.ArrayList;
import java.util.List;
import java.util.concurrent.TimeUnit;
import java.util.function.LongSupplier;

/** The logins whose bots haven't come yet, and those whose bots are on their way to the server. */
final class Waiting {
    /** From "taken" to the bot's own connection. */
    static final long LIFE = TimeUnit.SECONDS.toNanos(10);
    private static final int MOST = 32;

    private final LongSupplier clock;
    private final List<Entry> entries = new ArrayList<>();
    /** Their gates and keys aren't free yet. */
    private final List<Login> dialling = new ArrayList<>();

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
            busy |= share(entry.login, login);
        }
        for (final Login other : this.dialling) {
            busy |= share(other, login);
        }
        if (busy) {
            return Answer.BUSY;
        }
        this.entries.add(new Entry(login, this.clock.getAsLong()));
        return Answer.TAKEN;
    }

    private static boolean share(final Login one, final Login other) {
        return MessageDigest.isEqual(one.key, other.key) | one.gate.equals(other.gate);
    }

    /**
     * The login that was handed over with this key, from the address the bot comes from now, or null. It's taken out
     * in the same step, so no second bot ever gets it.
     *
     * @param key the key's hash. It's held against every login's, so the time it takes says nothing
     */
    synchronized Login claim(final byte[] key, final InetAddress from) {
        this.sweep();
        Entry found = null;
        for (final Entry entry : this.entries) {
            if (MessageDigest.isEqual(entry.login.key, key) & entry.login.gate.getAddress().equals(from)) {
                found = entry;
            }
        }
        if (found == null) {
            return null;
        }
        this.entries.remove(found);
        this.dialling.add(found.login);
        return found.login;
    }

    /** The login whose gate this is while its bot is on the way through it, or null. */
    synchronized Login at(final String address, final int port) {
        for (final Login login : this.dialling) {
            if (login.gate.getPort() == port && login.gate.getAddress().getHostAddress().equals(address)) {
                return login;
            }
        }
        return null;
    }

    /** The connection to the server stands or has failed: the gate's port is free for another login. */
    synchronized void release(final Login login) {
        this.dialling.remove(login);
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
