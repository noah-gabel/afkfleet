package afkfleet.translator;

import java.util.ArrayDeque;
import java.util.Deque;
import java.util.HashMap;
import java.util.Map;
import java.util.Set;
import java.util.TreeSet;
import java.util.concurrent.Future;
import java.util.concurrent.TimeUnit;
import java.util.function.Consumer;

import com.viaversion.viaversion.api.connection.StorableObject;
import com.viaversion.viaversion.api.connection.UserConnection;
import com.viaversion.viaversion.api.minecraft.item.HashedItem;
import io.netty.channel.Channel;
import net.raphimc.viabedrock.protocol.storage.InventoryTracker;

/**
 * What the plugin remembers of one connection. Everything here runs on the connection's own event
 * loop, one packet after the other.
 */
final class Session implements StorableObject {
    /**
     * How long the bot waits for a click's answer (`ClickGate::UNANSWERED_AFTER` in fleet-core). No act holds those
     * behind it for longer.
     */
    static final long PATIENCE_MS = 5000;
    private static final long TICK_MS = 50;
    private static final int NONE = -1;

    /** What the bot expects in a slot, which of its questions stands behind the click, and the last number it had heard by then. */
    record Expected(HashedItem item, int ask, int heard) {
    }

    private record Act(Consumer<Runnable> does, boolean question) {
    }

    final UserConnection user;
    /** The number of what the bot was told last of its menu: each content and each slot has a new one, as on a Java server. */
    int revision;
    /** The one of the last whole content, and of each slot that was told alone since. */
    private int whole;
    private final Map<Integer, Integer> alone = new HashMap<>();
    /** Requests are numbered -1, -3, -5…, as a Bedrock client's are. */
    int request = 1;
    /** What the bot expects of its clicks, by slot (-1: the cursor), until the question behind them is answered. */
    final Map<Integer, Expected> expected = new HashMap<>();
    /** How many questions the bot has asked. */
    int asks;
    /** The last act that Geyser refused, or behind which a click couldn't be sent, until the bot is told. */
    private int refused = NONE;
    /** The slots of the open menu that aren't as the bot was told: it hears of them with the next answer, or before. */
    final Set<Integer> changed = new TreeSet<>();
    /** Something of the bot's own was told with an open menu or not at all: once there's none it hears of all it has. */
    boolean own;
    /** The number that the bot named with its last click: so much it had heard by then. */
    int heard;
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
    final Requests requests = new Requests(this);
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

    /**
     * Runs it later on. Netty would keep a fault of it to itself, and the bot would play on with half of it done. So it
     * ends the connection, as one in a packet's handler does.
     */
    Future<?> later(final long millis, final Runnable what) {
        final Channel channel = this.user.getChannel();
        return channel.eventLoop().schedule(() -> {
            try {
                what.run();
            } catch (final Throwable fault) {
                this.broken();
                channel.pipeline().fireExceptionCaught(fault);
            }
        }, millis, TimeUnit.MILLISECONDS);
    }

    /** An act has ended by a fault. Nothing that waits goes out on top of it, until the connection is over. */
    private void broken() {
        this.acts.clear();
        this.last = null;
        this.batch = null;
        this.busy = false;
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
    void expects(final Menu menu, final Map<Integer, HashedItem> slots, final HashedItem carried, final int ask, final int heard) {
        slots.forEach((slot, item) -> {
            if (slot >= 0 && slot < menu.slots() + Screens.OWN) {
                this.expected.put(slot, new Expected(item, ask, heard));
            }
        });
        this.expected.put(Screens.CURSOR, new Expected(carried, ask, heard));
    }

    /** The bot is told a whole content now, by this number. */
    int tells() {
        this.changed.clear();
        this.alone.clear();
        this.whole = ++this.revision;
        return this.whole;
    }

    /** It's told of one slot alone, by this number. */
    int tells(final int slot) {
        this.changed.remove(slot);
        this.alone.put(slot, ++this.revision);
        return this.revision;
    }

    /**
     * Whether the bot was told of a slot what it hadn't heard as it clicked. Then it shows that, and no longer what its
     * click makes of the slot. A Java server finds that out by the number too, and answers with the whole content.
     */
    boolean crossed(final int slot, final Expected expected) {
        return Math.max(this.whole, this.alone.getOrDefault(slot, 0)) > expected.heard();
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
        this.alone.clear();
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
            try {
                this.acts.poll().does().accept(done);
            } catch (final RuntimeException | Error fault) {
                this.broken();
                throw fault;
            }
        }
    }
}
