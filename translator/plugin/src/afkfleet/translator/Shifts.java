package afkfleet.translator;

import java.util.ArrayDeque;
import java.util.ArrayList;
import java.util.Deque;
import java.util.List;
import java.util.Map;
import java.util.Objects;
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
 * <li><b>It puts the stack back:</b> one click is the whole act. The clicks of a group go out
 *     together, without waiting for each answer, as one request that takes each stack in turn.
 *     Geyser checks all of it before it clicks once: every stack is the one the bot saw, and the
 *     cursor is empty. No Bedrock client sends such a request. A plugin on the server sees
 *     left-clicks as from any other, but they come closer together than a player's, and by Geyser's
 *     code their packets name a stack too large as the result (S7.md says what a server could tell
 *     it by). Should the menu let the stacks go after all, each click only puts one stack
 *     of a kind on another in the bot's own slots, and the last one is put back ({@link #tidy}).
 * </ul>
 *
 * The server gets no more clicks in a tick's time than the bot sent in one, but for a single stack
 * that takes two. The plugin can only go by when the bot's clicks come: a build should be told.
 */
final class Shifts implements Consumer<Runnable> {
    /** `group` is all of the above; `single` waits for each answer; `naive` never sends one click alone. */
    private static final String SHIFT = Objects.requireNonNullElse(System.getenv("S7_SHIFT"), "group");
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
    private long started;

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
        this.started = System.currentTimeMillis();
        this.session.later(2, this::go); // the rest of the group is on its way
    }

    private void go() {
        final long now = System.currentTimeMillis();
        final boolean late = now - this.started > Session.PATIENCE_MS;
        if (late || this.session.menu() != this.menu) {
            this.session.refused |= late; // the bot has stopped waiting: nothing goes out behind its back
            this.left.clear();
        }
        if (this.left.isEmpty()) {
            this.over = true;
            this.done.run();
            return;
        }
        final long wait = this.session.groupSent + TICK_MS - now;
        if (wait > 0) {
            this.session.later(wait, this::go);
            return;
        }
        if (this.menu.cancels && this.menu.odd) {
            this.session.answers.await(() -> {
                this.menu.odd = false;
                this.go();
            });
        } else if (this.menu.cancels) {
            this.together();
        } else if (this.menu.lets || SHIFT.equals("naive")) {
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
            this.session.refused = true;
            this.go();
            return;
        }
        final List<Move> puts = this.moves(one, cursor);
        Clicks.move(this.session, List.of(new Move(Clicks.TAKE, from.item().amount(), from, cursor)), 1);
        this.session.groupSent = System.currentTimeMillis();
        this.session.answers.await(() -> {
            if (this.session.menu() == this.menu) {
                this.menu.cancels = cursor.item().isEmpty() && !SHIFT.equals("single");
                this.menu.lets = !cursor.item().isEmpty();
                Plugin.log(cursor.item().isEmpty() ? "the menu put the stack back" : "the menu lets the stack go");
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

    /** One group, one request. An even number leaves the cursor empty for Geyser too, whatever comes back when. */
    private void together() {
        final Place cursor = Screens.cursor(this.menu);
        if (!cursor.item().isEmpty()) {
            // The menu cancels no more. Geyser would now make two clicks of each: the rest stays here.
            this.session.refused = true;
            this.left.clear();
            this.go();
            return;
        }
        int count = Math.min(this.limit(), this.left.size());
        count -= count > 1 ? count % 2 : 0;
        final List<Move> takes = new ArrayList<>();
        for (int n = 0; n < count; n++) {
            final One one = this.left.poll();
            final Place from = this.from(one);
            if (from != null) {
                takes.add(new Move(Clicks.TAKE, from.item().amount(), from, cursor));
                this.menu.groupFrom = takes.size() == 1 ? one.slot() : this.menu.groupFrom;
            }
        }
        this.menu.odd = takes.size() % 2 == 1;
        if (!takes.isEmpty()) {
            Plugin.log("a group of " + takes.size());
            Clicks.request(this.session, takes, takes.size());
        }
        this.sent();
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

    /** Behind a batch: a stack that a menu left on the cursor after all goes back to the bot's slots. */
    static void tidy(final Session session, final Runnable then) {
        final Menu menu = session.menu();
        if (menu == null || menu.groupFrom < 0 || menu.cursor.getItem(0).isEmpty()) {
            if (menu != null) {
                menu.groupFrom = -1;
            }
            then.run();
            return;
        }
        Plugin.log("the menu cancels no more: the stack goes back");
        final Place cursor = Screens.cursor(menu);
        Place to = Screens.place(session.inventory(), menu, menu.groupFrom);
        for (int slot = menu.slots(); !to.item().isEmpty() && slot < menu.slots() + Screens.OWN; slot++) {
            to = Screens.place(session.inventory(), menu, slot);
        }
        menu.groupFrom = -1;
        menu.cancels = false;
        session.refused = true;
        if (to.item().isEmpty()) {
            Clicks.move(session, List.of(new Move(Clicks.PUT, cursor.item().amount(), cursor, to)), 1);
        }
        session.answers.await(then);
    }
}
