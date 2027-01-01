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
    /** How long an act may hold the ones behind it: as long as the bot itself waits for an answer. */
    static final long PATIENCE_MS = 5000;

    final UserConnection user;
    /** The last content's number: a whole content has a new one. */
    int revision;
    /** Requests are numbered -1, -3, -5…, as a Bedrock client's are. */
    int request = 1;
    /** What the bot expects of its clicks, by slot (-1: the cursor), until the server shows it more. */
    final Map<Integer, HashedItem> expected = new HashMap<>();
    /** A click that couldn't be sent, or that Geyser refused, since the bot last saw its menu. */
    boolean refused;
    /** The bot's own slots came for an open menu, and the menu's content hasn't followed yet. */
    boolean ownDirty;
    /** The slots the server changed while an answer was still to come: the bot is told with it. */
    final Set<Integer> changed = new HashSet<>();
    /** The bot's acts, in its order: the next one starts when the one before is done. */
    private final Deque<Consumer<Runnable>> acts = new ArrayDeque<>();
    /** The one that came last. */
    Consumer<Runnable> last;
    /** How many clicks a tick may take, as the agent said last. 0: it said nothing of it. */
    int clicksATick;
    /** When the last group of shift-clicks went out, and when the last shift-click came in. */
    long groupSent;
    long shiftCame;
    private boolean busy;
    final Answers answers = new Answers(this);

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

    /** Puts an act at the queue's end. It gets a `done` to call, once or more often. */
    void act(final Consumer<Runnable> act) {
        this.last = act;
        this.acts.add(act);
        this.next();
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
            this.acts.poll().accept(done);
            if (!over[0]) {
                this.later(PATIENCE_MS, done);
            }
        }
    }
}
