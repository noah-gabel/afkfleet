package afkfleet.translator;

import java.util.ArrayDeque;
import java.util.Deque;
import java.util.HashMap;
import java.util.HashSet;
import java.util.Map;
import java.util.Set;
import java.util.concurrent.TimeUnit;
import java.util.function.Consumer;

import com.viaversion.viaversion.api.connection.StorableObject;
import com.viaversion.viaversion.api.connection.UserConnection;
import com.viaversion.viaversion.api.minecraft.item.HashedItem;
import net.raphimc.viabedrock.protocol.storage.InventoryTracker;

/**
 * What the plugin remembers of one connection. Everything here runs on the connection's own event
 * loop, one packet after the other.
 */
final class Session implements StorableObject {
    /** How long a batch may hold the acts behind it: as long as the bot itself waits for an answer. */
    static final long PATIENCE_MS = 5000;
    private static final long TICK_MS = 50;
    private static final int NONE = -1;

    /** What the bot expects in a slot, and which of its questions stands behind the click. */
    record Expected(HashedItem item, int ask) {
    }

    private record Act(Consumer<Runnable> does, boolean question) {
    }

    final UserConnection user;
    /** The last content's number: a whole content has a new one. */
    int revision;
    /** Requests are numbered -1, -3, -5…, as a Bedrock client's are. */
    int request = 1;
    /** What the bot expects of its clicks, by slot (-1: the cursor), until the question behind them is answered. */
    final Map<Integer, Expected> expected = new HashMap<>();
    /** How many questions the bot has asked. */
    int asks;
    /** The last act that Geyser refused, or behind which a click couldn't be sent, until the bot is told. */
    private int refused = NONE;
    /** The bot's own slots came for an open menu, and the menu's content hasn't followed yet. */
    boolean ownDirty;
    /** The slots the server changed while an answer was still to come: the bot is told with it. */
    final Set<Integer> changed = new HashSet<>();
    /** The bot's acts, in its order: the next one starts when the one before is done. */
    private final Deque<Act> acts = new ArrayDeque<>();
    /** The one that came last. */
    Consumer<Runnable> last;
    /** How many clicks a tick may take, as the agent said last. 0: it said nothing of it. */
    int clicksATick;
    /** The batch of shift-clicks that's at work, or null, and whether it has to wait for the next tick. */
    Shifts batch;
    boolean resting;
    private int rests;
    private boolean busy;
    final Answers answers = new Answers(this);
    final Undo undo = new Undo();
    final Unread unread = new Unread(this);

    private Session(final UserConnection user) {
        this.user = user;
    }

    static Session of(final UserConnection user) {
        if (!user.has(Session.class)) {
            user.put(new Session(user));
        }
        return user.get(Session.class);
    }

    InventoryTracker inventory() {
        return this.user.get(InventoryTracker.class);
    }

    /** The open menu, or null. */
    Menu menu() {
        return this.inventory().getCurrentContainer() instanceof Menu menu ? menu : null;
    }

    void later(final long millis, final Runnable what) {
        this.user.getChannel().eventLoop().schedule(what, millis, TimeUnit.MILLISECONDS);
    }

    /** A tick's clicks are out: a batch goes on in the next one. */
    void rest() {
        this.resting = true;
        final int rest = ++this.rests;
        this.later(TICK_MS, () -> {
            if (rest == this.rests) {
                this.resting = false;
                if (this.batch != null) {
                    this.batch.go();
                }
            }
        });
    }

    /** What the bot expects of a click. The question behind it is the one that comes next. */
    void expects(final Menu menu, final Map<Integer, HashedItem> slots, final HashedItem carried, final int ask) {
        slots.forEach((slot, item) -> {
            if (slot >= 0 && slot < menu.slots() + Screens.OWN) {
                this.expected.put(slot, new Expected(item, ask));
            }
        });
        this.expected.put(Screens.CURSOR, new Expected(carried, ask));
    }

    /** A click of the bot's didn't become what it expects: the act with this number, or what would have come behind it. */
    void refuse(final int act) {
        this.refused = Math.max(this.refused, act);
    }

    /** Whether any click was refused that the bot wasn't told of. The answer behind `behind` acts tells it. */
    boolean refused(final int behind) {
        final boolean refused = this.refused != NONE;
        this.refused = this.refused <= behind ? NONE : this.refused;
        return refused;
    }

    /** The bot has another screen: what it expected of the old one is over. */
    void newScreen() {
        this.expected.clear();
        this.changed.clear();
        this.refused = NONE;
    }

    /** Puts an act at the queue's end. It calls its `done` within {@link #PATIENCE_MS}, once or more often. */
    void act(final Consumer<Runnable> act) {
        this.act(new Act(act, false));
    }

    /** One of the bot's questions, which gets its answer whatever becomes of the acts before it. */
    void question(final Consumer<Runnable> question) {
        this.act(new Act(question, true));
    }

    private void act(final Act act) {
        this.last = act.does();
        this.acts.add(act);
        this.next();
    }

    /** The bot is put into another world, maybe on another server. What still waits was meant for this one, and never goes out. */
    void leaves() {
        this.acts.removeIf(act -> !act.question());
        this.last = null;
        if (this.batch != null) {
            this.batch.leaves();
        }
    }

    private void next() {
        while (!this.busy && !this.acts.isEmpty()) {
            this.busy = true;
            final boolean[] over = new boolean[1];
            final Runnable done = () -> {
                if (!over[0]) {
                    over[0] = true;
                    this.busy = false;
                    this.next();
                }
            };
            this.acts.poll().does().accept(done);
        }
    }
}
