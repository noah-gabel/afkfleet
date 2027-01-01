package afkfleet.translator;

import java.util.ArrayDeque;
import java.util.Deque;
import java.util.Objects;
import java.util.UUID;
import java.util.concurrent.Future;
import java.util.function.Consumer;

import com.viaversion.viaversion.api.protocol.packet.PacketWrapper;
import com.viaversion.viaversion.api.protocol.remapper.PacketHandler;
import com.viaversion.viaversion.api.type.Types;
import com.viaversion.viaversion.protocols.v26_3to26_4.packet.ClientboundPackets26_4;
import net.raphimc.viabedrock.protocol.BedrockProtocol;
import net.raphimc.viabedrock.protocol.ServerboundBedrockPackets;
import net.raphimc.viabedrock.protocol.data.ProtocolConstants;
import net.raphimc.viabedrock.protocol.data.enums.Dimension;
import net.raphimc.viabedrock.protocol.data.enums.bedrock.generated.CommandOriginType;
import net.raphimc.viabedrock.protocol.data.enums.bedrock.generated.ModalFormCancelReason;
import net.raphimc.viabedrock.protocol.model.CommandOriginData;
import net.raphimc.viabedrock.protocol.types.BedrockTypes;

/**
 * The bot's question behind each click, each close and each word of its (a slot, a line, a drop): "have you read it?",
 * which on Java is a request for its statistics (ADR-0036, R1). Geyser's own word for a click isn't the answer: it says
 * yes before the server has seen it. The plugin has two questions that the Java server itself answers, behind all that
 * went out before:
 *
 * <ul>
 * <li><b>The view distance</b> ({@link Question}). Geyser hands it on as the client's settings, a Paper server takes
 *     it in its turn and names the new distance in the same tick, and Geyser passes that on. Nothing else in the bot's
 *     session changes, and an open menu stays open. It's tried once after the join and after each change of the world,
 *     which behind a proxy may be another server. One whose distance doesn't follow the client's never answers. It's
 *     tried again from time to time all the same.
 * <li><b>The statistics,</b> where the distance doesn't answer. `/geyser statistics` asks the Java server for them, and
 *     Geyser shows a form when they come. But Geyser closes an open menu before it shows a form. So behind a click
 *     they're asked for only when the server has said nothing about it for a second, and until then its own correction
 *     is taken for the answer: the cursor, sent anew. The bot then reads that its menu is gone, never an "ok".
 *     <b>With items of the bot's in the menu</b> closing it may sell them. So there the question is held until somebody
 *     closes the menu, and goes out right behind.
 * </ul>
 *
 * Every act has a number, and every answer says for how many of them it stands. The bot counts one answer for each time
 * it asks, for as long as it's on, so each gets exactly one, in their order, and never before the server has given it.
 */
final class Answers {
    private static final String COMMAND = "/geyser statistics";
    private static final int STATISTICS = 1;
    /** How long the server may say nothing about a click before it's asked for the statistics. */
    private static final long SILENCE_MS = 1000;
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
    /** By then the statistics won't come any more. */
    private static final long FORM_MS = 45_000;
    /** So many of their forms may be on the way, and so many of the bot's questions may wait one by one. */
    private static final int FORMS = 8;
    static final int OWED = 64;

    /** What waits until the server has answered for the first `behind` acts. `ask`: the bot's question, or 0 for the plugin's own. */
    private record Waiting(int behind, int ask, int times, Runnable then) {
    }

    /** The statistics were asked for behind so many acts. */
    private static final class Form {
        private int acts;
    }

    private final Session session;
    /** How many acts went out, and for how many of them the server has answered. */
    private int sent;
    private int through;
    private final Deque<Waiting> waiting = new ArrayDeque<>();
    /** The bot said something since its last question. */
    private boolean said;
    /** The last act that only a question answers: a close or a word. What the server does by itself says nothing of it. */
    private int sure;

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
    /** The bot has just come into one: nothing is asked until the distance is tried, as the statistics may close a menu. */
    private boolean moving;
    private int retries;
    private boolean soon;

    /** The forms that may still come, in their order, and the one that what's waiting now waits for. */
    private final Deque<Form> forms = new ArrayDeque<>();
    private Form form;
    /** The acts for which the server has a second to say something by itself. */
    private int silent;
    private boolean watches;

    /** For the statistics alone: what Geyser has given its own word on, and how far the server's corrections count. */
    private int handed;
    private int corrected;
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

    void said() {
        this.said = true;
    }

    /** The bot's question, which gets its answer once the server has read everything before it. */
    private void owe(final int ask) {
        if (this.said) {
            this.said = false;
            this.sure = ++this.sent;
        }
        final int behind = this.sent;
        final Runnable then = () -> this.answer(behind, ask);
        final Waiting last = this.waiting.peekLast();
        if (last != null && last.ask() > 0 && this.waiting.size() >= OWED) {
            this.waiting.pollLast();
            this.waits(new Waiting(behind, ask, last.times() + 1, then));
        } else {
            this.waits(new Waiting(behind, ask, 1, then));
        }
    }

    private void answer(final int behind, final int ask) {
        final boolean more = Screens.settle(this.session, behind, ask);
        final PacketWrapper statistics = PacketWrapper.create(ClientboundPackets26_4.AWARD_STATS, this.session.user);
        statistics.write(Types.VAR_INT, 0); // none: the bot reads none of them
        statistics.send(BedrockProtocol.class);
        if (more) {
            Screens.all(this.session);
        }
    }

    /** How much waits for an answer. */
    int waiting() {
        return this.waiting.size();
    }

    /** How many acts went out. */
    int sent() {
        return this.sent;
    }

    /**
     * Whether what the server shows waits for an answer: one that is to come while the menu is open. Between two stacks
     * of a batch the server may have answered for all that went out, but the bot shows the whole batch as done.
     */
    boolean keepsBack() {
        return (this.open() || !this.session.expected.isEmpty()) && !this.held();
    }

    /** Whether the question is held until the menu is closed. */
    boolean held() {
        final Menu menu = this.session.menu();
        return this.open() && !this.byDistance() && menu != null && menu.holds();
    }

    /** Whether something went out that the server hasn't answered for. */
    boolean open() {
        return this.through < this.sent;
    }

    /**
     * Runs `then` once the server has answered for all that was sent. Where only the statistics are left, asking would
     * close the menu: there a second without a word of the server's is enough, and `then` is told that it's no answer.
     */
    void await(final Consumer<Boolean> then) {
        final boolean[] ran = new boolean[1];
        final boolean full = this.waiting.size() >= OWED;
        if (!full) {
            this.waits(new Waiting(this.sent, 0, 1, () -> {
                if (!ran[0]) {
                    ran[0] = true;
                    then.accept(true);
                }
            }));
        }
        if (!ran[0] && (full || !this.byDistance())) {
            this.session.later(SILENCE_MS, () -> {
                if (!ran[0]) {
                    ran[0] = true;
                    then.accept(false);
                }
            });
        }
    }

    private void waits(final Waiting one) {
        this.waiting.add(one);
        this.through(this.through);
    }

    /** A request with so many clicks goes out. */
    void clicked(final int clicks, final boolean pastCursor) {
        this.pastCursor = pastCursor;
        this.sent += clicks;
    }

    /** The bot's own close goes out. Its question follows right behind, as behind a click. */
    void closed() {
        this.sure = ++this.sent;
    }

    /** The server has answered for the first `count` acts. What waits for more needs another question. */
    private void through(final int count) {
        this.through = Math.max(this.through, count);
        while (!this.waiting.isEmpty() && this.waiting.peek().behind() <= this.through) {
            final Waiting one = this.waiting.poll();
            for (int time = 0; time < one.times(); time++) {
                one.then().run();
            }
        }
        this.ask();
    }

    /** Asks for what waits, if nothing is asked yet. */
    void ask() {
        if (this.waiting.isEmpty() || this.moving) {
            return;
        }
        if (this.byDistance()) {
            this.askForDistance();
            return;
        }
        final Waiting bots = this.waiting.stream().filter(one -> one.ask() > 0).findFirst().orElse(null);
        if (bots == null) {
            return;
        }
        if (this.session.menu() == null) {
            this.askForStatistics();
        } else if (this.held()) {
            if (!this.session.changed.isEmpty()) {
                Screens.all(this.session); // kept back until now
            }
            if (!this.watches) {
                this.watches = true;
                this.session.later(SILENCE_MS, () -> {
                    this.watches = false;
                    this.ask(); // ViaBedrock closes a menu by itself when the bot is too far away
                });
            }
        } else if (this.silent != bots.behind()) {
            final int behind = bots.behind();
            this.silent = behind;
            this.session.later(SILENCE_MS, () -> {
                if (this.silent != behind) {
                    return;
                }
                this.silent = 0;
                if (!this.byDistance() && !this.held() && this.through < behind) {
                    this.askForStatistics();
                } else {
                    this.ask();
                }
            });
        }
    }

    // --- What the server says by itself, which counts only where the distance doesn't answer -------

    /** Geyser took a request, or refused it: then the server never hears of its clicks. */
    void taken(final Requests.Request request, final boolean refused) {
        this.handed = Math.max(this.handed, request.last());
        if (refused) {
            this.echoedCursor = true;
            this.echoedMenu = true;
            if (this.byItself() && this.corrected() == request.first() - 1) {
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
        if (this.byItself() && this.corrected() < this.handed && this.session.menu() != null) {
            this.later(this.corrected() + 1);
        }
    }

    /** The menu is closed, and not by the bot. What was held for it is asked now. */
    void menuClosed(final boolean held) {
        if (held) {
            this.ask();
        } else {
            this.screenChanged();
        }
    }

    /** Another screen, or none any more: the clicks in the old one are over. */
    void screenChanged() {
        if (this.byItself()) {
            this.later(this.sent);
        }
    }

    /** Whether what the server does by itself is an answer: never to a close or a word, and never to a click that's held. */
    private boolean byItself() {
        return !this.byDistance() && !this.held() && this.sure <= this.through;
    }

    private int corrected() {
        return Math.max(this.corrected, this.through);
    }

    /** After the packet in hand, which the answer is about. */
    private void later(final int count) {
        this.corrected = count;
        this.session.later(0, () -> this.through(count));
    }

    // --- The view distance ------------------------------------------------------------------------

    private boolean byDistance() {
        return this.question.can() && this.answers != Boolean.FALSE;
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
        this.forms.forEach(old -> old.acts = 0);
        this.form = null;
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

    // --- The statistics ---------------------------------------------------------------------------

    private void askForStatistics() {
        if (this.moving || this.form != null || this.forms.size() == FORMS) {
            return;
        }
        final Form asked = new Form();
        asked.acts = this.sent;
        this.form = asked;
        this.forms.add(asked);
        this.session.later(FORM_MS, () -> {
            this.forms.remove(asked);
            this.form = this.form == asked ? null : this.form;
            this.ask();
        });
        final PacketWrapper out = PacketWrapper.create(ServerboundBedrockPackets.COMMAND_REQUEST, this.session.user);
        out.write(BedrockTypes.STRING, COMMAND);
        out.write(BedrockTypes.COMMAND_ORIGIN_DATA, new CommandOriginData(CommandOriginType.Player, UUID.randomUUID(), ""));
        out.write(Types.BOOLEAN, false); // is internal
        out.write(BedrockTypes.STRING, ProtocolConstants.BEDROCK_COMMAND_VERSION);
        out.sendToServer(BedrockProtocol.class);
    }

    /**
     * The statistics' form is closed at once and never shown; every other form is ViaBedrock's. Of two that are due
     * Geyser may show one alone, so each counts for the older one.
     */
    static PacketHandler form(final PacketHandler before) {
        return wrapper -> {
            final Session session = Session.of(wrapper.user());
            final Answers answers = session.answers;
            final int id = wrapper.passthrough(BedrockTypes.UNSIGNED_VAR_INT);
            final String form = wrapper.passthrough(BedrockTypes.STRING);
            if (answers.forms.isEmpty() || !isStatistics(form)) {
                wrapper.resetReader();
                before.handle(wrapper);
                return;
            }
            wrapper.cancel();
            final PacketWrapper closed = PacketWrapper.create(ServerboundBedrockPackets.MODAL_FORM_RESPONSE, session.user);
            closed.write(BedrockTypes.UNSIGNED_VAR_INT, id);
            closed.write(Types.BOOLEAN, false); // has a response
            closed.write(Types.BOOLEAN, true); // has a reason for none
            closed.write(Types.BYTE, (byte) ModalFormCancelReason.UserClosed.getValue());
            closed.sendToServer(BedrockProtocol.class);
            answers.form = null;
            final int acts = answers.forms.poll().acts;
            session.requests.over(acts);
            answers.through(acts);
        };
    }

    /** By the pictures on its buttons, which are the same in every language. */
    private static boolean isStatistics(final String form) {
        return form.contains("textures/ui/World") && form.contains("textures/items/iron_pickaxe")
                && form.contains("textures/ui/wither_heart_flash");
    }
}
