package afkfleet.translator;

import java.util.ArrayDeque;
import java.util.ArrayList;
import java.util.Deque;
import java.util.List;
import java.util.Map;
import java.util.concurrent.Future;
import java.util.function.Consumer;
import java.util.stream.Stream;

import com.viaversion.viaversion.api.minecraft.item.HashedItem;
import net.raphimc.viabedrock.protocol.model.BedrockItem;
import afkfleet.translator.Clicks.Move;
import afkfleet.translator.Screens.Place;
import afkfleet.translator.Screens.Saw;

/**
 * The bot's shift-clicks, one or a batch of them (ADR-0058). Bedrock has none for a menu: its client
 * names the slot a stack goes to, and Geyser clicks on the stack and then on that slot. In a menu
 * that cancels its clicks and moves the items itself, the second click lands on the stack the plugin
 * has just put there, and takes it out again. So the first click of the first stack goes out alone,
 * and what the server answers decides for this menu:
 *
 * <ul>
 * <li><b>The menu lets the stack go:</b> the rest goes as a Bedrock player's client sends it, from
 *     slot to slot, two clicks a stack, and no more of them in a tick than the agent said.
 * <li><b>It puts the stack back:</b> one click is the whole act, and the next stack's waits for its answer. Never do
 *     several go out as one request (ADR-0067).
 * </ul>
 *
 * A stack on the cursor that should lie in a slot by now is one whose second click the server refused. Then nothing
 * more goes out, the stack goes back to the bot's slots, and the bot never reads an "ok". Every batch ends with such a
 * look at the cursor, behind the server's answer.
 */
final class Shifts implements Consumer<Runnable> {
    /**
     * How long a batch sends its stacks. In a menu that puts each one back, a stack costs a round trip, so far from
     * the server they don't all go out in the time that the bot waits. Once it has stopped waiting, all it may do is
     * close the menu. So the batch ends a second sooner: two round trips, one for the last stack's answer and one
     * more if that stack lies on the cursor and has to be put down. With up to half a second each, the bot still
     * hears that the rest stayed.
     */
    private static final long SENDS_MS = Session.PATIENCE_MS - 1000;
    /** How often a stack is put back that turns up on the cursor again. */
    private static final int TRIES = 3;

    /** A shift-click: the slot, what the bot saw there, and what it expects. */
    private record One(int slot, Saw saw, Map<Integer, HashedItem> expected) {
    }

    /** A slot that a stack was taken from, and the stack. */
    private record Source(int slot, BedrockItem item) {
    }

    private final Session session;
    private final Menu menu;
    /** The bot's question behind it. */
    private final int ask;
    private final Deque<One> left = new ArrayDeque<>();
    private final List<Source> sources = new ArrayList<>();
    private Runnable done;
    private boolean over;
    /** It waits for the server's answer. */
    private boolean waits;
    /** Whatever went out has gone to a slot, as far as the plugin knows: the cursor is empty. */
    private boolean down;
    private int tries;
    private Future<?> stopping;
    private Future<?> leaving;

    private Shifts(final Session session, final Menu menu, final int ask) {
        this.session = session;
        this.menu = menu;
        this.ask = ask;
    }

    /** One more shift-click, behind those that came before it if nothing else came between. */
    static void add(final Session session, final Menu menu, final int slot, final int ask, final int heard, final Map<Integer, HashedItem> expected, final HashedItem carried) {
        final Saw saw = Screens.saw(session, menu, slot, heard);
        session.expects(menu, expected, carried, ask, heard);
        final boolean joins = session.last instanceof Shifts last && !last.over && last.menu == menu && last.ask == ask;
        final Shifts shifts = joins ? (Shifts) session.last : new Shifts(session, menu, ask);
        if (session.hasStopped(ask) || shifts.left.size() == menu.slots() + Screens.OWN) { // more than there are slots
            session.refuse(ask);
            return;
        }
        shifts.left.add(new One(slot, saw, expected));
        shifts.winds();
        if (!joins) {
            session.act(shifts);
        }
    }

    /** The clock starts again with each click. So does the bot's, behind the last one. */
    private void winds() {
        this.unwinds();
        this.stopping = this.session.later(SENDS_MS, () -> {
            if (!this.left.isEmpty()) {
                this.stop();
            }
        });
        this.leaving = this.session.later(Session.PATIENCE_MS, this::leaves); // the bot has stopped waiting: nothing goes out behind its back
    }

    private void unwinds() {
        if (this.leaving != null) {
            this.stopping.cancel(false);
            this.leaving.cancel(false);
        }
    }

    @Override
    public void accept(final Runnable done) {
        this.done = done;
        if (this.over || this.session.hasStopped(this.ask)) {
            this.end();
            return;
        }
        this.session.batch = this;
        this.session.later(2, this::go); // the rest of the tick's clicks is on its way
    }

    /** It's over, whatever was still to go. */
    void leaves() {
        if (!this.over) {
            this.session.stops(this.ask);
            this.end();
        }
    }

    /** How many stacks are still to go. */
    int left() {
        return this.left.size();
    }

    private void end() {
        this.left.clear();
        this.over = true;
        this.unwinds();
        if (this.done != null) { // or else its turn is still to come
            this.session.batch = null;
            this.done.run();
        }
    }

    /** Goes on, if it can. */
    void go() {
        if (this.over || this.waits || this.done == null) {
            return;
        }
        if (this.session.menu() != this.menu) {
            this.end();
        } else if (this.left.isEmpty()) {
            this.finish();
        } else if (!this.session.resting) {
            if (!this.menu.cursor.getItem(0).isEmpty()) {
                this.stop();
            } else if (this.lets(this.left.peek())) {
                this.slotToSlot();
            } else {
                this.first();
            }
        }
    }

    /**
     * Whether the menu is known to let a stack go from this one's side: out of it, or into it. Where the server doesn't
     * answer, each stack waits for a word of its own.
     */
    private boolean lets(final One one) {
        return this.session.answers.byDistance() && (one.slot() < this.menu.slots() ? this.menu.letsOut : this.menu.letsIn);
    }

    /** Whether a slot still holds the very stack that the bot saw there as it clicked. If not, it stays, and the bot is told. */
    private boolean holds(final One one) {
        final boolean holds = one.saw().still(this.session);
        if (!holds) {
            this.session.refuse(this.ask);
        }
        return holds && !one.saw().place().item().isEmpty();
    }

    /** Runs `then` once the server has answered, if the menu is still there by then. Without an answer the batch ends by its clock. */
    private void await(final Runnable then) {
        this.waits = true;
        this.session.answers.await(() -> {
            this.waits = false;
            if (!this.over && this.session.menu() == this.menu) {
                then.run();
            } else {
                this.go();
            }
        });
    }

    /** The server, or Geyser, said something of the cursor. */
    void look() {
        if (this.down && !this.menu.cursor.getItem(0).isEmpty()) {
            this.stop();
        }
    }

    /** A stack wasn't put down, or nobody knows. The rest stays where it is, and the bot is told. */
    private void stop() {
        this.session.stops(this.ask);
        this.left.clear();
        this.go();
    }

    /** The one click that shows what the menu does. */
    private void first() {
        final Place from = Screens.place(this.session.inventory(), this.menu, this.left.peek().slot());
        final Place cursor = Screens.cursor(this.menu);
        if (this.session.requests.touches(from) || this.session.requests.touches(cursor) || this.session.requests.full()) {
            this.session.rest(); // Geyser answers soon
            return;
        }
        final One one = this.left.poll();
        final BedrockItem stack = from.item();
        if (!this.holds(one)) {
            this.go();
            return;
        }
        final List<Move> puts = this.moves(one, from, cursor);
        this.sources.add(new Source(one.slot(), stack));
        this.down = false;
        Clicks.move(this.session, this.ask, Clicks.TAKE, stack.amount(), from, cursor);
        this.session.rest();
        this.await(() -> {
            if (!cursor.item().isEmpty() && !Clicks.stacks(stack, cursor.item())) {
                this.stop(); // the server has put something else there
                return;
            }
            if (!cursor.item().isEmpty()) {
                if (one.slot() < this.menu.slots()) {
                    this.menu.letsOut = true;
                } else {
                    this.menu.letsIn = true;
                }
                this.putDown(cursor, puts, from);
                this.session.rest();
                if (!this.session.answers.byDistance()) { // the next one goes once the server has said that this one is down
                    this.down = true;
                    this.await(this::go);
                    return;
                }
            }
            this.down = true;
            this.go();
        });
    }

    /**
     * Puts the cursor's stack down where the bot sees it go, and what has no room there back where it was, but nothing
     * onto another item that the server has put there meanwhile. All of it in one request: between two the server could
     * change what the cursor holds.
     */
    private void putDown(final Place cursor, final List<Move> puts, final Place from) {
        final List<Move> moves = new ArrayList<>();
        int left = cursor.item().amount();
        for (final Move put : Stream.concat(puts.stream(), Stream.of(new Move(Clicks.PUT, left, cursor, from))).toList()) {
            final BedrockItem there = put.to().item();
            final int count = Math.min(put.count(), left);
            if (count > 0 && (there.isEmpty() || Clicks.stacks(cursor.item(), there))) {
                moves.add(new Move(Clicks.PUT, count, cursor, put.to()));
                left -= count;
            }
        }
        if (!moves.isEmpty()) {
            // Geyser makes a right-click for each item, unless it's the whole stack.
            final int all = cursor.item().amount();
            Clicks.request(this.session, this.ask, moves, moves.stream().mapToInt(move -> move.count() == all ? 1 : move.count()).sum(), false);
        }
    }

    /**
     * As many whole stacks as a tick has clicks for, and one at least. But never onto a stack that Geyser hasn't
     * answered for yet: it couldn't tell it from another item that the server has put there meanwhile.
     */
    private void slotToSlot() {
        int spent = 0;
        boolean early = false;
        while (!this.left.isEmpty() && this.lets(this.left.peek())) {
            final One one = this.left.peek();
            final Place from = Screens.place(this.session.inventory(), this.menu, one.slot());
            final List<Move> moves = this.moves(one, from, from);
            early = this.session.requests.full() || this.session.requests.touches(from) || moves.stream().anyMatch(move -> this.session.requests.touches(move.to()));
            if (early) {
                break;
            }
            if (!this.holds(one)) {
                this.left.poll();
                continue;
            }
            int clicks = 0;
            int stack = from.item().amount();
            for (final Move move : moves) {
                clicks += clicks(stack, move.count());
                stack -= move.count();
            }
            if (spent > 0 && spent + clicks > this.session.clicksATick) {
                break;
            }
            this.left.poll();
            if (!moves.isEmpty()) {
                this.sources.add(new Source(one.slot(), from.item()));
                Clicks.request(this.session, this.ask, moves, clicks, false);
                spent += clicks;
            }
        }
        this.down = true;
        if (spent > 0 || early) {
            this.session.rest();
        }
        this.go();
    }

    /** How many clicks Geyser makes of a move from one slot to another (its `transferSlot`). */
    private static int clicks(final int stack, final int count) {
        final int half = stack - stack / 2;
        final int holding = count < stack && count <= half ? half : stack;
        return count > holding / 2 ? 2 + holding - count : 2 + count;
    }

    /** All of it is out, or the rest stays. */
    private void finish() {
        if (this.sources.isEmpty()) {
            this.end(); // nothing went out, so nothing is to come of it
            return;
        }
        this.await(() -> {
            final Place cursor = Screens.cursor(this.menu);
            if (!this.left.isEmpty()) {
                this.go(); // more came meanwhile
                return;
            }
            if (!cursor.item().isEmpty()) {
                this.session.stops(this.ask);
            }
            final Place to = cursor.item().isEmpty() || this.tries++ == TRIES ? null : this.room(cursor.item());
            if (to == null) {
                this.end();
                return;
            }
            Clicks.move(this.session, this.ask, Clicks.PUT, cursor.item().amount(), cursor, to);
            this.finish();
        });
    }

    /** Where a stack goes that wasn't put down: where the last one of its kind came from, or the bot's first free slot. */
    private Place room(final BedrockItem item) {
        for (int i = this.sources.size() - 1; i >= 0; i--) {
            final Place from = Screens.place(this.session.inventory(), this.menu, this.sources.get(i).slot());
            if (from.item().isEmpty() && Clicks.stacks(this.sources.get(i).item(), item)) {
                return from;
            }
        }
        for (int slot = this.menu.slots(); slot < this.menu.slots() + Screens.OWN; slot++) {
            final Place own = Screens.place(this.session.inventory(), this.menu, slot);
            if (own.item().isEmpty()) {
                return own;
            }
        }
        return null;
    }

    /** Where the bot sees the stack go: a Java client works that out and says it with the click. None, if there's no stack. */
    private List<Move> moves(final One one, final Place from, final Place source) {
        final List<Move> moves = new ArrayList<>();
        final int kind = from.container().getJavaItem(from.slot()).identifier();
        int left = from.item().isEmpty() ? 0 : from.item().amount();
        for (final var change : one.expected().entrySet()) {
            final HashedItem after = change.getValue();
            final int slot = change.getKey();
            if (slot == one.slot() || slot < 0 || slot >= this.menu.slots() + Screens.OWN || after == null || after.isEmpty() || after.identifier() != kind || after.amount() > Clicks.STACK) {
                continue;
            }
            final Place to = Screens.place(this.session.inventory(), this.menu, slot);
            final int more = after.amount() - (to.item().isEmpty() ? 0 : to.item().amount());
            if (more > 0 && more <= left && (to.item().isEmpty() || Clicks.stacks(from.item(), to.item()))) {
                moves.add(new Move(Clicks.PUT, more, source, to));
                left -= more;
            }
        }
        return moves;
    }
}
