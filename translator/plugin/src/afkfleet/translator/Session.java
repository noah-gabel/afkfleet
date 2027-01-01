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

    /** What the bot expects in a slot, which of its questions stands behind the click, and the last number it had heard by then. */
    record Expected(HashedItem item, int ask, int heard) {
    }

    private record Act(Consumer<Runnable> does, boolean question) {
    }

    final UserConnection user;
    /** The number of what the bot was told last of its menu: each content and each slot has a new one, as on a Java server. */
    int revision;
    /** The one of the last whole content, of each slot that was told alone since, and of each that was told something new. */
    private int whole;
    private final Map<Integer, Integer> alone = new HashMap<>();
    private final Map<Integer, Integer> differs = new HashMap<>();
    /** Requests are numbered -1, -3, -5…, as a Bedrock client's are. */
    int request = 1;
    /** What the bot expects of its clicks, by slot (-1: the cursor), until the question behind them is answered. */
    final Map<Integer, Expected> expected = new HashMap<>();
    /**
     * The bot's questions have numbers, in their order: of the last one, of the first and the last one behind a click
     * that has no answer, of the last one that was answered, and of the last one that the bot doesn't wait for any more,
     * answered or not.
     */
    int asks;
    private int firstClick;
    private int clicked;
    private int answered;
    private int expired;
    /** Those with a click that Geyser refused, or that couldn't be sent, until the bot is told. */
    private final TreeSet<Integer> refused = new TreeSet<>();
    /** The one in front of which a batch has stopped: no stack goes before it any more. */
    private int stopped;
    /** The slots of the open menu that aren't as the bot was told: it hears of them with the next answer, or before. */
    final Set<Integer> changed = new TreeSet<>();
    /** How many slots of its own the last menu had that the bot saw: behind them come the bot's. */
    int slots;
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
        this.whole = ++this.revision;
        this.changed.forEach(slot -> this.differs.put(slot, this.whole));
        this.changed.clear();
        this.alone.clear();
        return this.whole;
    }

    /** It's told of one slot alone, by this number. */
    int tells(final int slot) {
        this.alone.put(slot, ++this.revision);
        if (this.changed.remove(slot)) {
            this.differs.put(slot, this.revision);
        }
        return this.revision;
    }

    /** Whether the bot was told all that is new in a slot of its menu by the time that it had heard so much. */
    boolean knew(final int slot, final int heard) {
        return !this.changed.contains(slot) && this.differs.getOrDefault(slot, 0) <= heard;
    }

    /**
     * Whether the bot was told of a slot what it hadn't heard as it clicked. Then it shows that, and no longer what its
     * click makes of the slot. A Java server finds that out by the number too, and answers with the whole content.
     */
    boolean crossed(final int slot, final Expected expected) {
        return Math.max(this.whole, this.alone.getOrDefault(slot, 0)) > expected.heard();
    }

    /** A click in front of the bot's question with this number didn't become what it expects, or never went out. */
    void refuse(final int ask) {
        if (ask > this.expired) {
            this.refused.add(ask);
        }
    }

    /** Geyser refused something that nobody has sent. So nobody knows what is meant, and the next answer is a "no". */
    void refuseAny() {
        if (this.waits()) {
            this.refuse(this.expired + 1);
        }
    }

    /** The bot gets its answer to this question now, or waits for it no longer. Whether a click in front of it was refused. */
    boolean answers(final int ask, final boolean late) {
        this.expired = Math.max(this.expired, ask);
        if (!late) {
            this.answered = Math.max(this.answered, ask);
            this.firstClick = Math.max(this.firstClick, this.answered + 1);
        }
        final Set<Integer> mine = this.refused.headSet(ask, true);
        final boolean any = !mine.isEmpty();
        mine.clear();
        return any;
    }

    /** The bot has clicked, in front of its next question. */
    int clicks() {
        final int ask = this.asks + 1;
        this.firstClick = this.clicked > this.answered ? this.firstClick : ask;
        this.clicked = ask;
        return ask;
    }

    /** Whether this question, or one before it that has no answer either, stands behind a click. */
    boolean isClick(final int ask) {
        return this.clicked > this.answered && this.firstClick <= ask;
    }

    /** Whether the bot waits for the answer to a click. What the server shows meanwhile would be a "no" to it. */
    boolean waits() {
        return this.clicked > this.expired;
    }

    /** Nothing that the bot clicks goes out before this question any more. */
    void stops(final int ask) {
        this.stopped = ask;
        this.refuse(ask);
    }

    /** So it is, too, where the bot doesn't wait for the answer any more. */
    boolean hasStopped(final int ask) {
        return ask == this.stopped || ask <= this.expired;
    }

    /** The bot has another screen, or none: what it was told of the old one and expected there is over. */
    void newScreen() {
        this.expected.clear();
        this.changed.clear();
        this.alone.clear();
        this.differs.clear();
        this.clicked = 0;
        this.stopped = 0;
        this.refused.clear();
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
        this.own = false; // ViaBedrock has just told the bot all that it has
        this.newScreen();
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
