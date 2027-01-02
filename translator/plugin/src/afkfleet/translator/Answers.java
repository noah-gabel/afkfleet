package afkfleet.translator;

import java.util.ArrayDeque;
import java.util.Deque;
import java.util.Objects;
import java.util.concurrent.Future;

import com.viaversion.viaversion.api.protocol.packet.PacketWrapper;
import com.viaversion.viaversion.api.protocol.remapper.PacketHandler;
import com.viaversion.viaversion.api.type.Types;
import com.viaversion.viaversion.protocols.v26_3to26_4.packet.ClientboundPackets26_4;
import net.raphimc.viabedrock.protocol.BedrockProtocol;
import net.raphimc.viabedrock.protocol.ServerboundBedrockPackets;
import net.raphimc.viabedrock.protocol.data.ProtocolConstants;
import net.raphimc.viabedrock.protocol.data.enums.Dimension;
import net.raphimc.viabedrock.protocol.types.BedrockTypes;

/**
 * The bot's question behind each click, each close and each word of its (a slot, a line, a drop): "have you read it?",
 * which on Java is a request for its statistics (ADR-0036, R1). Geyser's own word for a click isn't the answer: it says
 * yes before the server has seen it. So the plugin asks the Java server itself, behind all that went out before, with
 * <b>the view distance</b> ({@link Question}). Geyser hands it on as the client's settings, a Paper server takes it in
 * its turn and names the new distance in the same tick, and Geyser passes that on. Nothing else in the bot's session
 * changes, and an open menu stays open. It's tried once after the join and after each change of the world, which
 * behind a proxy may be another server.
 *
 * <p><b>A server whose distance doesn't follow the client's never answers.</b> Nothing else is asked there: Geyser's
 * one other question (`/geyser statistics`) closes the very menu that the bot clicks in (ADR-0075, L14). So a click has
 * the server's own correction for its answer, which is the cursor, sent anew. Without one it has none while its menu is
 * open: it isn't confirmed, and the bot stops waiting by itself. Once the menu is closed, whoever closed it, every
 * question is answered: by then the click is over, and never an "ok". The distance is tried again from time to time.
 *
 * <p>Every act has a number, and every answer says for how many of them it stands. The bot counts one answer for each
 * time it asks, for as long as it's on, so each gets exactly one, and in their order.
 * An answer that isn't the server's comes only after the agent was told so ({@link Talk#answers}): it proves nothing.
 */
final class Answers {
    private static final int STATISTICS = 1;
    /** After the join, and after a change of the world: when the distance is tried. */
    private static final long JOINED_MS = 2000;
    private static final long MOVED_MS = 1000;
    /** So many worlds may come in a row, each less than that behind the last. A move behind a proxy is two of them. */
    private static final int WORLDS = 20;
    /** When the same is asked again with another distance: after 1 s, 2 s and 4 s. */
    private static final long[] AGAIN_MS = {1000, 1000, 2000};
    private static final long ASKED_MS = 4000;
    /** After so long the answer won't come any more: while it isn't known whether there ever is one, and later on. */
    private static final long TRIAL_MS = 5000;
    private static final long LOST_MS = 30_000;
    /** When the distance is tried again in the same world, and how long an open menu puts that off. */
    private static final long[] RETRY_MS = {30_000, 60_000, 120_000, 300_000};
    private static final long MENU_MS = 5000;
    /** So many of the bot's questions may wait one by one. */
    static final int OWED = 64;

    /** What waits until the server has answered for the first `behind` acts. `ask`: the bot's question, or 0 for the plugin's own. */
    private record Waiting(int behind, int ask, int times, Runnable then) {
    }

    private final Session session;
    /** How many acts went out, and for how many of them the server has answered. */
    private int sent;
    private int through;
    private final Deque<Waiting> waiting = new ArrayDeque<>();

    private final Question question = new Question();
    /** A distance is asked for, behind so many acts. */
    private boolean asked;
    private int askedBehind;
    private int questions;
    /** Whether the server answers with the distance; null until it's tried. */
    private Boolean answers;
    /** How many worlds came in a row, and the end of it. */
    private int worlds;
    private Future<?> arrival;
    /** The bot has just come into one: nothing is asked until the distance is tried. */
    private boolean moving;
    private int retries;
    private boolean soon;

    /** How many acts had gone out when the open menu opened. */
    private int opened;
    /** Where the distance doesn't answer: what Geyser has given its own word on, and how far the server's corrections count. */
    private int handed;
    private int corrected;
    /** The acts that are clicks, as far as they have no answer: a correction is for the next of them, and never for a word. */
    private final Deque<Integer> clicks = new ArrayDeque<>();
    /** The last click went past the cursor (Q, a number key): the menu alone is its answer. */
    private boolean pastCursor;
    /** Geyser refused a request, and now sends the cursor and the menu from its own copy. */
    private boolean echoedCursor;
    private boolean echoedMenu;

    Answers(final Session session) {
        this.session = session;
    }

    /** The bot asks: to respawn, which stays ViaBedrock's, or for its statistics. */
    static PacketHandler command(final PacketHandler before) {
        return wrapper -> {
            if (wrapper.passthrough(Types.VAR_INT) != STATISTICS) {
                wrapper.resetReader();
                before.handle(wrapper);
                return;
            }
            wrapper.cancel();
            final Session session = Session.of(wrapper.user());
            final int ask = ++session.asks;
            session.later(Session.PATIENCE_MS, () -> Screens.late(session, ask));
            session.question(done -> {
                session.answers.owe(ask);
                done.run();
            });
        };
    }

    /** The bot selects a slot or says a line. */
    static PacketHandler word(final PacketHandler before) {
        return wrapper -> {
            Session.of(wrapper.user()).answers.said();
            before.handle(wrapper);
        };
    }

    /** A word goes out now, in front of every click that's still to go. */
    void said() {
        this.sent++;
    }

    /** The bot's question, which gets its answer once the server has read everything before it. */
    private void owe(final int ask) {
        final Runnable then = () -> this.answer(ask);
        final Waiting last = this.waiting.peekLast();
        if (last != null && last.ask() > 0 && this.waiting.size() >= OWED) {
            this.waiting.pollLast();
            this.waits(new Waiting(this.sent, ask, last.times() + 1, then));
        } else {
            this.waits(new Waiting(this.sent, ask, 1, then));
        }
    }

    private void answer(final int ask) {
        Screens.settle(this.session, ask);
        final PacketWrapper statistics = PacketWrapper.create(ClientboundPackets26_4.AWARD_STATS, this.session.user);
        statistics.write(Types.VAR_INT, 0); // none: the bot reads none of them
        statistics.send(BedrockProtocol.class);
        Screens.owed(this.session);
    }

    /** How much waits for an answer. */
    int waiting() {
        return this.waiting.size();
    }

    /** How many acts went out. */
    int sent() {
        return this.sent;
    }

    /** Runs `then` once the server has answered for all that was sent. Of those that ask for this only the last one waits. */
    void await(final Runnable then) {
        this.waiting.removeIf(one -> one.ask() == 0);
        this.waits(new Waiting(this.sent, 0, 1, then));
    }

    private void waits(final Waiting one) {
        this.waiting.add(one);
        this.through(this.through);
    }

    /** A request with so many clicks goes out. */
    void clicked(final int clicks, final boolean pastCursor) {
        this.pastCursor = pastCursor;
        for (int click = 0; click < clicks; click++) {
            this.clicks.add(++this.sent);
        }
    }

    /** The bot's own close goes out. Its question follows right behind, as behind a click. */
    void closed() {
        this.sent++;
    }

    /** The server has answered for the first `count` acts. What waits for more needs another question. */
    private void through(final int count) {
        this.through = Math.max(this.through, count);
        this.nextClick();
        while (!this.waiting.isEmpty() && this.waiting.peek().behind() <= this.through) {
            final Waiting one = this.waiting.poll();
            for (int time = 0; time < one.times(); time++) {
                one.then().run();
            }
        }
        this.ask();
    }

    /**
     * Asks for what waits, if nothing is asked yet. Where nobody answers, no more is heard of what went out before the
     * open menu, or of anything once none is open: that counts as answered.
     */
    void ask() {
        if (this.moving) {
            return;
        }
        final int over = this.session.menu() == null ? this.sent : this.opened;
        if (this.byDistance()) {
            if (!this.waiting.isEmpty()) {
                this.askForDistance();
            }
        } else if (over > this.through) {
            this.know(false); // the agent knows first that this answer isn't the server's
            this.through(over);
        }
    }

    // --- What the server says by itself, which counts only where the distance doesn't answer -------

    /** Geyser took a request, or refused it: then the server never hears of its clicks. Null: nobody knows it any more. */
    void taken(final Requests.Request request, final boolean refused) {
        if (request != null) {
            this.handed = Math.max(this.handed, request.last());
        }
        if (refused) {
            this.echoedCursor = true;
            this.echoedMenu = true;
            if (request != null && !this.byDistance() && this.nextClick() == request.first()) {
                this.later(request.last());
            }
        }
    }

    /**
     * The cursor came anew: the server's word on one click, if a request with one had reached Geyser
     * by then. A menu that sends itself twice for one click is still taken for two answers.
     */
    void cursorCame() {
        if (this.echoedCursor) {
            this.echoedCursor = false;
        } else {
            this.oneCorrected();
        }
    }

    /** The server sent the menu, or a slot of it, anew. The cursor comes behind it, if it moved. */
    void menuCame() {
        if (this.echoedMenu) {
            this.echoedMenu = false;
        } else if (this.pastCursor) {
            this.pastCursor = false;
            this.oneCorrected();
        }
    }

    private void oneCorrected() {
        final int click = this.nextClick();
        if (!this.byDistance() && click != 0 && click <= this.handed && this.session.menu() != null) {
            this.later(click);
        }
    }

    /** The first click that neither the server nor Geyser has answered, or 0. */
    private int nextClick() {
        while (!this.clicks.isEmpty() && this.clicks.peek() <= Math.max(this.corrected, this.through)) {
            this.clicks.poll();
        }
        return this.clicks.isEmpty() ? 0 : this.clicks.peek();
    }

    /** A menu opens. What may still come for the last one isn't about this one. */
    void opens() {
        this.opened = this.sent;
        this.pastCursor = false;
        this.echoedCursor = false;
        this.echoedMenu = false;
        this.ask();
    }

    /** After the packet in hand, which the answer is about. */
    private void later(final int count) {
        this.corrected = count;
        this.session.later(0, () -> this.through(count));
    }

    // --- The view distance ------------------------------------------------------------------------

    /** Whether the server may still answer for a click: the distance does, as far as anybody knows. */
    boolean byDistance() {
        return this.answers != Boolean.FALSE && (this.question.can() || !this.question.knows());
    }

    /** One question at a time; what goes out behind it gets one of its own when it's answered. */
    private void askForDistance() {
        if (this.asked) {
            return;
        }
        this.asked = true;
        this.askedBehind = this.sent;
        this.send(this.question.ask(this.sent));
        this.askAgain(++this.questions, 0);
    }

    private void askAgain(final int question, final int time) {
        final boolean last = time == AGAIN_MS.length;
        this.session.later(last ? (this.answers == null ? TRIAL_MS : LOST_MS) - ASKED_MS : AGAIN_MS[time], () -> {
            if (!this.asked || question != this.questions) {
                return;
            }
            if (!last) {
                this.send(this.question.again());
                this.askAgain(question, time + 1);
                return;
            }
            this.asked = false;
            this.know(false);
            this.tryLater(0);
            this.ask();
        });
    }

    /** The first question in a world, which nothing of the bot's waits for. */
    private void tryFirst() {
        if (this.answers == null) {
            if (this.question.can()) {
                this.askForDistance();
            } else {
                this.know(false);
            }
        }
        this.ask();
    }

    /** Asks for the distance again later on, in case the server answers after all. */
    private void tryLater(final int time) {
        final int retry = ++this.retries;
        this.session.later(RETRY_MS[Math.min(time, RETRY_MS.length - 1)], () -> this.tryAgain(retry, time));
    }

    private void tryAgain(final int retry, final int time) {
        if (retry != this.retries || this.answers != Boolean.FALSE || !this.question.can()) {
            return;
        }
        if (this.session.menu() != null) {
            this.session.later(MENU_MS, () -> this.tryAgain(retry, time));
            return;
        }
        this.send(this.question.ask(this.sent));
        this.tryLater(time + 1);
    }

    /**
     * The bot is put into another world: on the same server, or behind a proxy on another one, which look the same.
     * The agent hears of it before anything of the new world. An address to go to isn't in this packet, but in one of
     * its own ({@link Transfers}), which ends the connection.
     */
    static PacketHandler world(final PacketHandler before) {
        return wrapper -> {
            final Session session = Session.of(wrapper.user());
            final int world = wrapper.passthrough(BedrockTypes.VAR_INT);
            if (world < 0 || world >= Dimension.values().length) {
                throw new IllegalArgumentException("no such world");
            }
            if (++session.answers.worlds > WORLDS) {
                throw new IllegalArgumentException("no end of worlds"); // each costs the bot some ten packets
            }
            wrapper.resetReader();
            Talk.moves(session.user);
            session.requests.drop(); // ViaBedrock tells the bot now what lies in its slots
            if (session.inventory().getCurrentContainer() == null) {
                session.inventory().setCurrentContainerClosed(false); // one whose close is on its way is over by now, too
            }
            before.handle(wrapper);
            session.answers.worldChanged();
            session.leaves();
        };
    }

    /**
     * What is out may never be answered: the server it went to is gone, or the proxy dropped it. So
     * it's asked anew, and what the old world still says counts for nothing. By then the bot's menu
     * has ended with the old world, and the answer can't be an "ok" any more.
     */
    void worldChanged() {
        this.asked = false;
        this.question.world();
        this.know(null);
        this.moving = true;
        if (this.arrival != null) {
            this.arrival.cancel(false);
        }
        this.arrival = this.session.later(MOVED_MS, () -> {
            this.worlds = 0;
            this.moving = false;
            this.tryFirst();
        });
    }

    /** The agent is told of every change. */
    private void know(final Boolean answers) {
        if (!Objects.equals(this.answers, answers)) {
            this.answers = answers;
            Talk.answers(this.session.user, answers);
        }
    }

    private void send(final int distance) {
        if (distance != 0) {
            final PacketWrapper out = PacketWrapper.create(ServerboundBedrockPackets.REQUEST_CHUNK_RADIUS, this.session.user);
            out.write(BedrockTypes.VAR_INT, distance);
            out.write(Types.BYTE, ProtocolConstants.BEDROCK_REQUEST_CHUNK_RADIUS_MAX_RADIUS);
            out.sendToServer(BedrockProtocol.class);
        }
    }

    static PacketHandler radius(final PacketHandler before) {
        return wrapper -> {
            final int radius = wrapper.passthrough(BedrockTypes.VAR_INT);
            wrapper.resetReader();
            before.handle(wrapper);
            // Geyser makes a circle of Java's square: (distance + 1) × √2, rounded up.
            Session.of(wrapper.user()).answers.distanceIs((int) (radius / Math.sqrt(2)) - 1);
        };
    }

    private void distanceIs(final int now) {
        final boolean first = !this.question.knows();
        final int acts = this.question.came(now);
        if (acts >= 0) {
            this.know(true);
            this.asked &= acts < this.askedBehind;
            this.session.requests.over(acts);
            this.through(acts);
        } else if (acts == Question.OWN) {
            if (first) {
                this.session.later(JOINED_MS, this::tryFirst);
            } else if (!this.question.can()) {
                this.asked = false;
                this.know(false);
                this.ask();
            } else if (this.asked) {
                this.send(this.question.again());
            } else if (this.answers == Boolean.FALSE && !this.soon) {
                this.soon = true;
                final int retry = ++this.retries;
                this.session.later(MOVED_MS, () -> {
                    this.soon = false;
                    this.tryAgain(retry, 0);
                });
            }
        }
    }
}
