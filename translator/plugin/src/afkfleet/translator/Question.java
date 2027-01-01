package afkfleet.translator;

import java.util.ArrayDeque;
import java.util.ArrayList;
import java.util.Deque;
import java.util.List;

/**
 * Which view distance the plugin asks for, and for how many of the bot's acts a distance that comes is the answer
 * ({@link Answers}). It sees no packet and no clock.
 *
 * <p>A reply carries no name, only a distance, and the server may give less than it was asked for. But it takes the
 * questions in their order, and each one is kept here until it's answered. So a distance that comes answers no more
 * than the first question it can belong to: the first of those that asked for as much or more. In doubt that's too few
 * acts, and the next question makes up for it. One case is left open: a server that by itself sets the very distance
 * it was asked for, while it's still busy with what the bot did.
 */
final class Question {
    /** What {@link #came} says where the distance answers for no acts: it's the one the bot had already. */
    static final int SAME = -1;
    /** The server changed it by itself. */
    static final int OWN = -2;
    /** It was asked for in a world that the bot has left. */
    static final int BEFORE = -3;

    /** What a Java client may ask for. */
    private static final int LEAST = 2;
    private static final int MOST = 32;
    /** So many unanswered ones are kept. By the next one the first is minutes old, and its server gone or silent. */
    static final int KEPT = 62;

    /** One question: the distance, and how many of the bot's acts went out before it. */
    private record Asked(int distance, int acts) {
    }

    /** What the server hasn't answered yet, in the order it was asked. */
    private final Deque<Asked> asked = new ArrayDeque<>();
    /** The distance the server gives now, and the most it gave by itself. 0: none yet. */
    private int now;
    private int most;
    private int last;
    private int acts;

    /** Whether there's another distance to ask for. */
    boolean can() {
        return this.most > LEAST;
    }

    /** Whether the server has named a distance. */
    boolean knows() {
        return this.now != 0;
    }

    /**
     * Asks whether the bot's first `acts` acts are done. Gives the distance to ask for: the largest that isn't out yet,
     * or else the one that was asked for longest ago. 0: the server gives no second one.
     */
    int ask(final int acts) {
        this.acts = acts;
        final int free = this.again();
        if (free != 0) {
            return free;
        }
        final List<Integer> out = new ArrayList<>();
        for (final Asked one : this.asked) {
            out.remove((Integer) one.distance());
            out.add(one.distance());
        }
        return this.asks(out.stream().filter(distance -> distance != this.now).findFirst().orElse(0));
    }

    /** Asks the same once more, with a distance that isn't out yet. 0: there's none, so it waits. */
    int again() {
        int free = 0;
        for (int distance = LEAST; distance <= this.most; distance++) {
            if (distance != this.now && !this.isAsked(distance) && (distance != this.last || free == 0)) {
                free = distance;
            }
        }
        return this.asks(free);
    }

    private int asks(final int distance) {
        if (distance != 0) {
            if (this.asked.size() == KEPT) {
                this.asked.poll();
            }
            this.asked.add(new Asked(distance, this.acts));
            this.last = distance;
        }
        return distance;
    }

    /** The server gives this distance now. How many acts that answers for, or why it's none. */
    int came(final int distance) {
        if (distance == this.now) {
            return SAME; // Geyser says the old one again when a question goes past it
        }
        this.now = distance;
        if (!this.isAsked(distance)) {
            this.most = Math.min(distance, MOST);
            return OWN;
        }
        Asked first;
        do {
            first = this.asked.poll();
        } while (first.distance() < distance);
        return first.acts();
    }

    /**
     * The bot is in another world, and maybe at another server. What was asked before answers for nothing any more, but
     * it may still come: a proxy tells the next server what the bot asked for last.
     */
    void world() {
        final List<Asked> before = List.copyOf(this.asked);
        this.asked.clear();
        before.forEach(one -> this.asked.add(new Asked(one.distance(), BEFORE)));
        if (this.last != 0 && !this.isAsked(this.last)) {
            this.asked.add(new Asked(this.last, BEFORE));
        }
    }

    private boolean isAsked(final int distance) {
        return this.asked.stream().anyMatch(one -> one.distance() == distance);
    }
}
