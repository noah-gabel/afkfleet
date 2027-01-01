package afkfleet.translator;

import java.util.ArrayDeque;
import java.util.ArrayList;
import java.util.Deque;
import java.util.List;
import java.util.Map;
import java.util.TreeMap;
import java.util.function.Consumer;

import com.viaversion.viaversion.api.minecraft.item.HashedItem;
import afkfleet.translator.Clicks.Move;
import afkfleet.translator.Screens.Place;

/**
 * The bot's shift-clicks, one or a batch of them (ADR-0058). Bedrock has none for a menu: its client
 * names the slot a stack goes to, and Geyser clicks on the stack and then on that slot. In a menu
 * that cancels its clicks and moves the items itself, the second click lands on the stack the plugin
 * has just put there, and takes it out again. So the first click of the first stack goes out alone,
 * and what the server answers decides for this menu:
 *
 * <ul>
 * <li><b>The menu lets the stack go:</b> the rest goes as a Bedrock player's client sends it, from
 *     slot to slot, two clicks a stack.
 * <li><b>It puts the stack back:</b> one click is the whole act, and the next stack's waits for its answer. Never do
 *     several go out as one request (ADR-0067).
 * </ul>
 *
 * The server gets no more clicks in a tick's time than the bot sent in one, but for a single stack
 * that takes two. The plugin can only go by when the bot's clicks come: a build should be told.
 */
final class Shifts implements Consumer<Runnable> {
    /** The bot sends its groups a tick apart; what comes closer together is one. */
    private static final long TICK_MS = 50;
    private static final long APART_MS = 20;

    private record One(int slot, Map<Integer, HashedItem> expected) {
    }

    private final Session session;
    private final Menu menu;
    private final Deque<One> left = new ArrayDeque<>();
    /**
     * The clicks of the bot's group that came last, and how often each size came before it. The
     * bot's groups are all of one size but the last one. When this program stands still for a
     * moment, two come as one, or one comes torn in two.
     */
    private int group;
    private final TreeMap<Integer, Integer> sizes = new TreeMap<>();
    private Runnable done;
    private boolean over;

    private Shifts(final Session session, final Menu menu) {
        this.session = session;
        this.menu = menu;
    }

    /** One more shift-click, behind those that came before it if nothing else came between. */
    static void add(final Session session, final Menu menu, final int slot, final Map<Integer, HashedItem> expected) {
        final long now = System.currentTimeMillis();
        final boolean joins = session.last instanceof Shifts last && !last.over && last.menu == menu;
        final Shifts shifts = joins ? (Shifts) session.last : new Shifts(session, menu);
        if (now - session.shiftCame >= APART_MS && shifts.group > 0) {
            shifts.sizes.merge(shifts.group, 1, Integer::sum);
            shifts.group = 0;
        }
        shifts.group++;
        shifts.left.add(new One(slot, expected));
        session.shiftCame = now;
        if (!joins) {
            session.act(shifts);
        }
    }

    @Override
    public void accept(final Runnable done) {
        this.done = done;
        this.session.later(2, this::go); // the rest of the group is on its way
        this.session.later(Session.PATIENCE_MS, () -> {
            if (!this.over) { // the bot has stopped waiting: nothing goes out behind its back
                this.session.refuse(this.session.answers.sent());
                this.end();
            }
        });
    }

    private void end() {
        this.left.clear();
        this.over = true;
        this.done.run();
    }

    private void go() {
        if (this.over) {
            return;
        }
        if (this.left.isEmpty() || this.session.menu() != this.menu) {
            this.end();
            return;
        }
        final long now = System.currentTimeMillis();
        final long wait = this.session.groupSent + TICK_MS - now;
        if (wait > 0) {
            this.session.later(wait, this::go);
            return;
        }
        if (this.menu.lets) {
            this.slotToSlot();
        } else {
            this.first();
        }
    }

    /** How many clicks may go out together: the size that came most often, and of two such the smaller. */
    private int limit() {
        int limit = this.group;
        int most = 0;
        for (final Map.Entry<Integer, Integer> size : this.sizes.entrySet()) {
            if (size.getValue() > most) {
                limit = size.getKey();
                most = size.getValue();
            }
        }
        return limit;
    }

    private void sent() {
        this.session.groupSent = System.currentTimeMillis();
        this.session.later(1, this::go);
    }

    /** The one click that shows what the menu does. */
    private void first() {
        final One one = this.left.poll();
        final Place from = this.from(one);
        final Place cursor = Screens.cursor(this.menu);
        if (from == null || !cursor.item().isEmpty()) {
            this.session.refuse(this.session.answers.sent());
            this.go();
            return;
        }
        final List<Move> puts = this.moves(one, cursor);
        Clicks.move(this.session, List.of(new Move(Clicks.TAKE, from.item().amount(), from, cursor)), 1);
        this.session.groupSent = System.currentTimeMillis();
        this.session.answers.await(() -> {
            if (!this.over && this.session.menu() == this.menu) {
                this.menu.lets = !cursor.item().isEmpty();
                for (final Move put : puts) {
                    if (!cursor.item().isEmpty()) {
                        final int count = Math.min(put.count(), cursor.item().amount());
                        Clicks.move(this.session, List.of(new Move(Clicks.PUT, count, cursor, put.to())), 1);
                    }
                }
                if (!cursor.item().isEmpty()) { // what had no room
                    Clicks.move(this.session, List.of(new Move(Clicks.PUT, cursor.item().amount(), cursor, from)), 1);
                }
            }
            this.go();
        });
    }

    /** As many whole stacks as the bot's own group had clicks for, and one at least. */
    private void slotToSlot() {
        int spent = 0;
        while (!this.left.isEmpty()) {
            final One one = this.left.peek();
            final Place from = this.from(one);
            final List<Move> moves = from == null ? List.of() : this.moves(one, from);
            int clicks = 0;
            int stack = from == null ? 0 : from.item().amount();
            for (final Move move : moves) {
                clicks += clicks(stack, move.count());
                stack -= move.count();
            }
            if (spent > 0 && spent + clicks > this.limit()) {
                break;
            }
            this.left.poll();
            if (!moves.isEmpty()) {
                Clicks.move(this.session, moves, clicks);
                spent += clicks;
            }
        }
        this.sent();
    }

    /** How many clicks Geyser makes of a move from one slot to another (its `transferSlot`). */
    private static int clicks(final int stack, final int count) {
        final int half = stack - stack / 2;
        final int holding = count < stack && count <= half ? half : stack;
        return count > holding / 2 ? 2 + holding - count : 2 + count;
    }

    private Place from(final One one) {
        final Place from = Screens.place(this.session.inventory(), this.menu, one.slot());
        return from.item().isEmpty() ? null : from;
    }

    /** Where the bot sees the stack go: a Java client works that out and says it with the click. */
    private List<Move> moves(final One one, final Place source) {
        final Place from = Screens.place(this.session.inventory(), this.menu, one.slot());
        final List<Move> moves = new ArrayList<>();
        int left = from.item().amount();
        for (final var change : one.expected().entrySet()) {
            final HashedItem after = change.getValue();
            if (change.getKey() == one.slot() || after == null || after.isEmpty()) {
                continue;
            }
            final Place to = Screens.place(this.session.inventory(), this.menu, change.getKey());
            final int more = after.amount() - (to.item().isEmpty() ? 0 : to.item().amount());
            if (more > 0 && more <= left && (to.item().isEmpty() || Clicks.stacks(from.item(), to.item()))) {
                moves.add(new Move(Clicks.PUT, more, source, to));
                left -= more;
            }
        }
        return moves;
    }
}
