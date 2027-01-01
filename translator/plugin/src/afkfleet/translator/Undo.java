package afkfleet.translator;

import java.util.ArrayList;
import java.util.Iterator;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;

import net.raphimc.viabedrock.api.model.container.Container;
import net.raphimc.viabedrock.protocol.model.BedrockItem;

/**
 * The requests that Geyser hasn't answered yet, and what each slot held before them. The plugin's own copy of the slots
 * changes with a request, as a Bedrock client's does. Geyser may refuse it, and then the server never hears of it: so
 * every slot is put back, but for one that the server or a later request has changed since.
 */
final class Undo {
    /** So many are kept. Geyser answers each at once. */
    static final int KEPT = 128;

    /** A request's first and last act ({@link Answers}), and what it changed, in that order. */
    static final class Request {
        final int first;
        final int last;
        private final List<Touched> touched = new ArrayList<>();

        private Request(final int first, final int last) {
            this.first = first;
            this.last = last;
        }
    }

    private static final class Touched {
        private final Container container;
        private final int slot;
        private BedrockItem before;
        private final BedrockItem now;
        /** It was an item of the bot's in a menu. */
        private boolean bots;

        private Touched(final Container container, final int slot, final BedrockItem before, final BedrockItem now) {
            this.container = container;
            this.slot = slot;
            this.before = before;
            this.now = now;
        }
    }

    private final Map<Integer, Request> requests = new LinkedHashMap<>();
    private Request newest;

    /** A request with this number goes out. */
    void goes(final int number, final int first, final int last) {
        this.newest = new Request(first, last);
        this.requests.put(number, this.newest);
        if (this.requests.size() > KEPT) {
            final Iterator<Integer> oldest = this.requests.keySet().iterator();
            oldest.next();
            oldest.remove();
        }
    }

    /** The newest request leaves this in a slot, and `put` it there or only took some away. */
    void set(final Container container, final int slot, final BedrockItem item, final boolean put) {
        final Touched touched = new Touched(container, slot, container.getItem(slot), item);
        this.newest.touched.add(touched);
        container.setItem(slot, item);
        if (container instanceof Menu menu) {
            touched.bots = menu.holds(slot);
            menu.holds(slot, !item.isEmpty() && (put || touched.bots));
        }
    }

    int kept() {
        return this.requests.size();
    }

    /** Geyser has answered the request with this number. Null: there's none. */
    Request answered(final int number) {
        return this.requests.remove(number);
    }

    /** Geyser refused it: the last change is taken back first. */
    void back(final Request refused) {
        for (int i = refused.touched.size() - 1; i >= 0; i--) {
            final Touched touched = refused.touched.get(i);
            if (touched.container.getItem(touched.slot) == touched.now) {
                touched.container.setItem(touched.slot, touched.before);
                if (touched.container instanceof Menu menu) {
                    menu.holds(touched.slot, touched.bots);
                }
            }
            for (final Request later : this.requests.values()) {
                for (final Touched other : later.touched) {
                    if (other.container == touched.container && other.slot == touched.slot && other.before == touched.now) {
                        other.before = touched.before; // should that one be refused too
                        other.bots = touched.bots;
                    }
                }
            }
        }
    }

    /** From now on the server calls the stack by another number, and has so many of it. */
    void named(final Container container, final int slot, final int request, final int count, final int number) {
        for (final Request later : this.requests.values()) {
            for (final Touched touched : later.touched) {
                if (touched.container == container && touched.slot == slot && goesBy(touched.before, request)) {
                    touched.before = Clicks.with(touched.before, count, number);
                }
            }
        }
        if (goesBy(container.getItem(slot), request)) {
            container.setItem(slot, Clicks.with(container.getItem(slot), count, number));
        }
    }

    private static boolean goesBy(final BedrockItem item, final int number) {
        return !item.isEmpty() && item.netId() != null && item.netId() == number;
    }
}
