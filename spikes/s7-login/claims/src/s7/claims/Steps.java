package s7.claims;

import java.util.ArrayDeque;
import java.util.ArrayList;
import java.util.Deque;
import java.util.List;

/**
 * What happened up to the login, in words of this program's. A game makes about ten steps. Whoever makes more
 * without end gets no longer list for it: the first and the last ones are kept, as the login is among the last.
 */
final class Steps {
    private static final int FIRST = 40;
    private static final int LAST = 20;

    private final List<String> first = new ArrayList<>();
    private final Deque<String> last = new ArrayDeque<>();
    private String latest = "";
    private long left;

    /** One that only repeats the step before it isn't listed again. */
    void add(final String step) {
        if (step.equals(this.latest)) {
            return;
        }
        this.latest = step;
        if (this.first.size() < FIRST) {
            this.first.add(step);
            return;
        }
        if (this.last.size() == LAST) {
            this.last.removeFirst();
            this.left++;
        }
        this.last.addLast(step);
    }

    List<String> all() {
        final List<String> all = new ArrayList<>(this.first);
        if (this.left > 0) {
            all.add("(" + this.left + " steps more, left out here.)");
        }
        all.addAll(this.last);
        return List.copyOf(all);
    }
}
