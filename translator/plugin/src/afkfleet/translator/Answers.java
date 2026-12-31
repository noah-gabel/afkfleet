package afkfleet.translator;

import java.util.ArrayDeque;
import java.util.Deque;
import java.util.Objects;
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

    private final Session session;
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
    }

    /** Whether something went out that the server hasn't answered for. */
    boolean open() {
        return this.through < this.sent;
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
        return this.most > 2 && this.answers != Boolean.FALSE;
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
                this.askForDistance(this.lower);
            }
        });
        this.session.later(this.answers == null ? TRIAL_MS : LOST_MS, () -> {
            if (this.asked && question == this.questions) {
                this.know(false);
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
        this.asked = false;
        this.wanted = 0;
        this.lower = 0;
        this.know(null);
        final int world = ++this.worlds;
        this.session.later(AGAIN_MS, () -> {
            if (world == this.worlds) {
                this.ask();
            }
        });
    }

    /** The agent is told of every change. */
    private void know(final Boolean answers) {
        if (!Objects.equals(this.answers, answers)) {
            this.answers = answers;
            Talk.answers(this.session.user, answers);
        }
    }

    private void askForDistance(final int distance) {
        this.last = distance;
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
        final boolean first = this.distance == 0;
        this.distance = now;
        if (this.asked && (now == this.wanted || now == this.lower)) {
            this.wanted = 0;
            this.know(true);
            this.asked = false;
            this.through(this.askedBehind);
            return;
        }
        if (now == this.last) {
            return; // a late answer, or what a proxy told the next server for the bot
        }
        this.most = now; // the server's own doing: a question that is out may never be answered now
        if (first) {
            this.session.later(TRIAL_AFTER_MS, this::ask);
        } else if (this.wanted != 0 && this.asked) {
            this.asked = false;
            this.ask();
        }
    }

    private void askForStatistics() {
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
