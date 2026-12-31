package afkfleet.translator;

import java.util.ArrayDeque;
import java.util.Deque;
import java.util.UUID;

import com.viaversion.viaversion.api.protocol.packet.PacketWrapper;
import com.viaversion.viaversion.api.protocol.remapper.PacketHandler;
import com.viaversion.viaversion.api.type.Types;
import com.viaversion.viaversion.protocols.v26_3to26_4.packet.ClientboundPackets26_4;
import net.raphimc.viabedrock.protocol.BedrockProtocol;
import net.raphimc.viabedrock.protocol.ServerboundBedrockPackets;
import net.raphimc.viabedrock.protocol.data.ProtocolConstants;
import net.raphimc.viabedrock.protocol.data.enums.bedrock.generated.CommandOriginType;
import net.raphimc.viabedrock.protocol.data.enums.bedrock.generated.ModalFormCancelReason;
import net.raphimc.viabedrock.protocol.model.CommandOriginData;
import net.raphimc.viabedrock.protocol.types.BedrockTypes;

/**
 * The bot's question behind each click and each close, "have you done it?", which on Java is a
 * request for its statistics (ADR-0036, R1). Geyser's own word for a click isn't the answer: it
 * says yes before the server has seen it. The plugin has two questions that the Java server itself
 * answers, behind all that went out before:
 *
 * <ul>
 * <li><b>The view distance.</b> The plugin asks for one chunk less than the bot has, or for the full
 *     distance again. Geyser hands that on as the client's settings, a Paper server takes it in its
 *     turn and names the new distance in the same tick, and Geyser passes that on. Nothing else in
 *     the bot's session changes, and an open menu stays open. It's tried once after the join and
 *     after each change of the world, which behind a proxy may be another server: one whose
 *     distance doesn't follow the client's never answers.
 * <li><b>The statistics,</b> where the distance doesn't answer. `/geyser statistics` asks the Java
 *     server for them, and Geyser shows a form when they come. But Geyser closes an open menu before
 *     it shows a form. So behind a click they're asked for only when the server has said nothing
 *     about it for a second, and until then its own correction is taken for the answer: the cursor,
 *     sent anew. The bot then reads that its menu is gone, never an "ok".
 * </ul>
 */
final class Answers {
    private static final String COMMAND = "/geyser statistics";
    private static final int STATISTICS = 1;
    /** `S7_ASK=statistics` plays a server that doesn't answer the first question. */
    private static final boolean BY_DISTANCE = !"statistics".equals(System.getenv("S7_ASK"));
    /** `S7_WAIT=none`: a click goes out though those before it have no answer yet ({@link #own}). */
    private static final boolean WAITS = !"none".equals(System.getenv("S7_WAIT"));
    /** How long the server may say nothing about a click before it's asked for the statistics. */
    private static final long SILENCE_MS = 1000;
    /** After the join: when the distance is tried, and how long the server may take. */
    private static final long TRIAL_AFTER_MS = 2000;
    private static final long TRIAL_MS = 5000;
    /** After so long without an answer the plugin asks for one chunk less than the bot has now. */
    private static final long AGAIN_MS = 1000;
    /** Later on: after so long the answer won't come any more. */
    private static final long LOST_MS = 30000;

    /** Something that waits until the server has answered for the first `behind` acts. */
    private record Waiting(int behind, Runnable then) {
    }

    /** One of several questions that are out: the distance it asks for, and whether the bot waits for it. */
    private record Question(int distance, int behind, boolean bots) {
    }

    private final Session session;
    private final Deque<Question> out = new ArrayDeque<>();
    /** The clicks up to this one went out on a menu that a "no" has changed since: they read "no" too. */
    private int spoilt;
    private long heard;
    private boolean watched;
    /** What goes on when a distance is free for another question. */
    private Runnable held;
    /** How many clicks and closes went out, and for how many of them the server has answered. */
    private int sent;
    private int through;
    private final Deque<Waiting> waiting = new ArrayDeque<>();
    /** A question is out, behind so many acts. */
    private boolean asked;
    private int askedBehind;
    private int questions;

    /** The distance the server gives the bot now, the most it gave, and the one asked for. 0: none. */
    private int distance;
    private int most;
    private int wanted;
    /** The one asked for behind it, when no answer came, and the last one asked for at all. 0: none. */
    private int lower;
    private int last;
    /** How many worlds the bot was in. */
    private int worlds;
    /** Whether the server answers with the distance; null until it's tried. */
    private Boolean answers;

    /** For the statistics alone: the clicks of each request Geyser hasn't answered yet, and of those it has. */
    private final Deque<Integer> requests = new ArrayDeque<>();
    private int handed;
    /** The last click went past the cursor (Q, a number key): the menu alone is its answer. */
    private boolean pastCursor;
    /** The bot's last close: nothing the server does by itself says that it has read it. */
    private int closedAt;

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
            if (!WAITS && session.answers.answers == Boolean.TRUE) {
                session.act(done -> {
                    session.answers.own(true);
                    session.answers.held = done;
                    session.answers.room();
                });
                return;
            }
            session.act(done -> session.answers.await(() -> Shifts.tidy(session, () -> {
                final boolean more = Screens.settle(session);
                answer(session);
                if (more) {
                    Screens.whole(session, session.menu());
                }
                done.run();
            })));
        };
    }

    private static void answer(final Session session) {
        final PacketWrapper statistics = PacketWrapper.create(ClientboundPackets26_4.AWARD_STATS, session.user);
        statistics.write(Types.VAR_INT, 0); // none: the bot reads none of them
        statistics.send(BedrockProtocol.class);
        Plugin.log("the bot has its answer");
    }

    /**
     * A question behind this click alone, while others are out. A Paper server answers once a tick
     * and names only the last distance it was asked for. So each question that is out asks for a
     * distance of its own, none of them the one the bot has: then each answer belongs to one
     * question, and to all before it. When no distance is left, the next click waits. Where two
     * clicks share a tick of the server's, it can't be told which of them a "no" was for: both
     * read it.
     */
    private void own(final boolean bots) {
        if (this.session.refused) {
            this.spoilt = this.sent;
            this.session.refused = false;
        }
        final int free = this.free();
        final int next = free > 0 ? free : this.distance > 2 ? this.distance - 1 : this.most;
        this.out.add(new Question(next, this.sent, bots));
        this.askForDistance(next);
        this.heard = System.currentTimeMillis();
        if (!this.watched) {
            this.watched = true;
            this.session.later(SILENCE_MS, this::watch);
        }
    }

    /**
     * The server says otherwise of a slot than the clicks that are out would leave it. The plugin
     * can't tell which of them that is about, and those behind it went out on what was no longer
     * so: none of them reads "ok".
     */
    void no() {
        if (!this.out.isEmpty()) {
            this.spoilt = this.sent;
        }
    }

    /** The highest distance that no question is out for, so that the bot's view changes little; 0: none. */
    private int free() {
        for (int distance = this.most; distance >= 2; distance--) {
            final int each = distance;
            if (each != this.distance && this.out.stream().noneMatch(question -> question.distance() == each)) {
                return each;
            }
        }
        return 0;
    }

    private void room() {
        if (this.held != null && this.free() > 0) {
            final Runnable next = this.held;
            this.held = null;
            next.run();
        }
    }

    /** The server shows less far than was asked for, or a question was lost: then once more. */
    private void watch() {
        this.watched = false;
        if (this.out.isEmpty()) {
            return;
        }
        final long left = this.heard + SILENCE_MS - System.currentTimeMillis();
        if (left <= 0) {
            Plugin.log("no answer to " + this.out.size() + " questions: once more");
            this.own(false);
        } else {
            this.watched = true;
            this.session.later(left, this::watch);
        }
    }

    /** The answer to the first question that asked for `now`, and with it to all before that one. */
    private boolean owned(final int now) {
        if (this.out.stream().noneMatch(question -> question.distance() == now)) {
            return false;
        }
        this.distance = now;
        this.heard = System.currentTimeMillis();
        int fates = 0;
        for (Question question = null; question == null || question.distance() != now; ) {
            question = this.out.poll();
            this.through = Math.max(this.through, question.behind());
            if (!question.bots()) {
                continue;
            }
            fates++;
            if (this.out.isEmpty() && !Screens.met(this.session)) {
                this.spoilt = this.sent;
            }
            if (question.behind() <= this.spoilt && this.session.menu() != null) {
                Screens.whole(this.session, this.session.menu());
            }
            answer(this.session);
        }
        Plugin.log("one answer for " + fates + " clicks, distance " + now);
        this.room();
        return true;
    }

    /** Whether something went out that the server hasn't answered for. */
    boolean open() {
        return this.through < this.sent;
    }

    /** A close went out. Where each click has a question of its own, the bot's own behind it is enough. */
    void closed() {
        if (WAITS || this.answers != Boolean.TRUE) {
            this.ask();
        }
    }

    /** Runs `then` once the server has answered for all that was sent, however late that is. */
    void await(final Runnable then) {
        if (!this.open()) {
            then.run();
            return;
        }
        final int behind = this.sent;
        this.waiting.add(new Waiting(behind, then));
        if (this.byDistance()) {
            this.ask();
        } else {
            this.session.later(SILENCE_MS, () -> {
                if (this.through < behind) {
                    this.ask();
                }
            });
        }
    }

    /** A request with so many clicks goes out, or a close, with none. */
    void sent(final int clicks, final boolean pastCursor) {
        this.pastCursor = pastCursor;
        this.sent += Math.max(1, clicks);
        if (clicks > 0) {
            this.requests.add(clicks);
        } else {
            this.closedAt = this.sent;
        }
    }

    /** The server has answered for the first `count` acts. */
    private void through(final int count) {
        this.through = Math.max(this.through, count);
        this.handed = Math.max(this.handed, this.through);
        while (!this.waiting.isEmpty() && this.waiting.peek().behind() <= this.through) {
            this.waiting.poll().then().run();
        }
        if (!this.waiting.isEmpty() && this.byDistance()) {
            this.ask(); // for what went out since
        }
    }

    // --- What the server says by itself, which counts only where the distance doesn't answer -------

    /** Geyser took a request, or refused it: then the server never hears of its clicks. */
    void taken(final boolean refused) {
        final Integer clicks = this.requests.poll();
        this.handed += clicks == null ? 0 : clicks;
        if (refused && !this.byDistance()) {
            this.later(this.through + (clicks == null ? 1 : clicks));
        }
    }

    /**
     * The cursor came anew: the server's word on one click, if a request with one had reached Geyser
     * by then. A menu that sends itself twice for one click is still taken for two answers, and
     * after a close the cursor is Geyser's alone.
     */
    void cursorCame() {
        if (!this.byDistance() && this.through < Math.min(this.handed, this.sent) && this.session.menu() != null) {
            this.later(this.through + 1);
        }
    }

    /** The server sent the menu, or a slot of it, anew. The cursor comes behind it, if it moved. */
    void menuCame() {
        if (this.pastCursor) {
            this.pastCursor = false;
            this.cursorCame();
        }
    }

    /** Another screen, or none any more. */
    void screenChanged() {
        if (!this.byDistance() && this.closedAt <= this.through) {
            this.later(this.sent);
        }
    }

    /** After the packet in hand, which the answer is about. */
    private void later(final int count) {
        final int now = Math.min(count, this.sent);
        this.through = Math.max(this.through, now);
        this.session.later(0, () -> this.through(now));
    }

    // --- The questions ----------------------------------------------------------------------------

    private boolean byDistance() {
        return BY_DISTANCE && this.most > 2 && this.answers != Boolean.FALSE;
    }

    /** One question at a time; what goes out behind it gets one of its own when it's answered. */
    void ask() {
        if (this.asked) {
            return;
        }
        this.asked = true;
        this.askedBehind = this.sent;
        if (!this.byDistance()) {
            this.askForStatistics();
            return;
        }
        this.wanted = this.distance == this.most ? this.most - 1 : this.most;
        this.lower = 0;
        this.askForDistance(this.wanted);
        final int question = ++this.questions;
        // The server may let the bot see less far by now, or a change of servers swallowed it.
        this.session.later(AGAIN_MS, () -> {
            if (this.asked && question == this.questions && this.distance > 2) {
                this.lower = this.distance - 1;
                Plugin.log("no answer to distance " + this.wanted + ": distance " + this.lower);
                this.askForDistance(this.lower);
            }
        });
        this.session.later(this.answers == null ? TRIAL_MS : LOST_MS, () -> {
            if (this.asked && question == this.questions) {
                Plugin.log("the distance doesn't answer: the statistics from now on");
                this.answers = false;
                this.asked = false;
                this.wanted = 0;
                this.lower = 0;
                if (this.open()) {
                    this.ask();
                }
            }
        });
    }

    /** The bot is in another world, and behind a proxy maybe on another server. */
    static PacketHandler world(final PacketHandler before) {
        return wrapper -> {
            final Answers answers = Session.of(wrapper.user()).answers;
            before.handle(wrapper);
            answers.worldChanged();
        };
    }

    /**
     * What is out may never be answered: the server it went to is gone, or the proxy dropped it. The
     * bot counts one answer for each time it asks, for as long as it's on, so each still gets one.
     * By then its menu has ended with the old world, and the answer can't be an "ok" any more.
     */
    void worldChanged() {
        this.out.stream().filter(Question::bots)
                .forEach(question -> this.waiting.add(new Waiting(question.behind(), () -> answer(this.session))));
        this.out.clear();
        this.room();
        this.asked = false;
        this.wanted = 0;
        this.lower = 0;
        this.answers = null;
        final int world = ++this.worlds;
        this.session.later(AGAIN_MS, () -> {
            if (world == this.worlds) {
                this.ask();
            }
        });
    }

    private void askForDistance(final int distance) {
        this.last = distance;
        Plugin.log("asks for distance " + distance);
        final PacketWrapper out = PacketWrapper.create(ServerboundBedrockPackets.REQUEST_CHUNK_RADIUS, this.session.user);
        out.write(BedrockTypes.VAR_INT, distance);
        out.write(Types.BYTE, ProtocolConstants.BEDROCK_REQUEST_CHUNK_RADIUS_MAX_RADIUS);
        out.sendToServer(BedrockProtocol.class);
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
        if (now == this.distance) {
            return; // Geyser says the old one again when a question goes past it: no answer
        }
        if (!this.out.isEmpty() && this.owned(now)) {
            return;
        }
        final boolean first = this.distance == 0;
        this.distance = now;
        if (this.asked && (now == this.wanted || now == this.lower)) {
            this.wanted = 0;
            this.answers = true;
            this.asked = false;
            Plugin.log("the server answers for " + this.askedBehind + " of " + this.sent + ", distance " + now);
            this.through(this.askedBehind);
            return;
        }
        if (now == this.last) {
            Plugin.log("the distance is " + now + ", as it was asked for before");
            return; // a late answer, or what a proxy told the next server for the bot
        }
        this.most = now; // the server's own doing: a question that is out may never be answered now
        Plugin.log("the distance is " + now);
        if (first) {
            this.session.later(TRIAL_AFTER_MS, this::ask);
        } else if (this.wanted != 0 && this.asked) {
            this.asked = false;
            this.ask();
        }
    }

    private void askForStatistics() {
        Plugin.log("asks for the statistics");
        final PacketWrapper out = PacketWrapper.create(ServerboundBedrockPackets.COMMAND_REQUEST, this.session.user);
        out.write(BedrockTypes.STRING, COMMAND);
        out.write(BedrockTypes.COMMAND_ORIGIN_DATA, new CommandOriginData(CommandOriginType.Player, UUID.randomUUID(), ""));
        out.write(Types.BOOLEAN, false); // is internal
        out.write(BedrockTypes.STRING, ProtocolConstants.BEDROCK_COMMAND_VERSION);
        out.sendToServer(BedrockProtocol.class);
    }

    /** The statistics' form is closed at once and never shown; every other form is ViaBedrock's. */
    static PacketHandler form(final PacketHandler before) {
        return wrapper -> {
            final Session session = Session.of(wrapper.user());
            final Answers answers = session.answers;
            final int id = wrapper.passthrough(BedrockTypes.UNSIGNED_VAR_INT);
            final String form = wrapper.passthrough(BedrockTypes.STRING);
            if (!answers.asked || answers.byDistance() || !isStatistics(form)) {
                wrapper.resetReader();
                before.handle(wrapper);
                return;
            }
            wrapper.cancel();
            Plugin.log("the statistics came");
            final PacketWrapper closed = PacketWrapper.create(ServerboundBedrockPackets.MODAL_FORM_RESPONSE, session.user);
            closed.write(BedrockTypes.UNSIGNED_VAR_INT, id);
            closed.write(Types.BOOLEAN, false); // has a response
            closed.write(Types.BOOLEAN, true); // has a reason for none
            closed.write(Types.BYTE, (byte) ModalFormCancelReason.UserClosed.getValue());
            closed.sendToServer(BedrockProtocol.class);
            answers.asked = false;
            answers.through(answers.askedBehind);
            if (!answers.waiting.isEmpty()) {
                answers.ask(); // more went out since, for which this is no answer
            }
        };
    }

    /** By the pictures on its buttons, which are the same in every language. */
    private static boolean isStatistics(final String form) {
        return form.contains("textures/ui/World") && form.contains("textures/items/iron_pickaxe")
                && form.contains("textures/ui/wither_heart_flash");
    }
}
