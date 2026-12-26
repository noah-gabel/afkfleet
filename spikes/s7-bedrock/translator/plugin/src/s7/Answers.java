package s7;

import java.util.ArrayDeque;
import java.util.ArrayList;
import java.util.Deque;
import java.util.List;
import java.util.Objects;
import java.util.UUID;
import java.util.function.Consumer;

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
 * says yes before the server has seen it. The server's answer is one of these:
 *
 * <ul>
 * <li><b>A correction.</b> For a click it puts back, the server sends the menu anew and the cursor
 *     with it. So does a menu whose plugin cancels its clicks, as nearly every server menu's does.
 * <li><b>Another screen, or none.</b>
 * <li><b>The statistics.</b> `/geyser statistics` asks the Java server for them, behind all that
 *     went out before, and Geyser shows a form when they come. They prove a click as they do on
 *     Java, but they cost the menu: Geyser closes one that's open before it shows a form. So
 *     they're asked for behind a close, and behind a click only when the server has said nothing
 *     about it for a while. The bot then reads that its menu is gone, never an "ok".
 * </ul>
 */
final class Answers {
    private static final String COMMAND = "/geyser statistics";
    private static final int STATISTICS = 1;
    /**
     * What the plugin does on that silence: `ask`, as above; `wait`, so that the bot reads
     * "unanswered" and keeps its menu; or `assume`, which tells the bot yes without a proof. That
     * last one isn't honest: S7 uses it to show what fleet-mc would do with a fate of its own for it.
     */
    private static final String SILENCE = Objects.requireNonNullElse(System.getenv("S7_SILENCE"), "ask");
    /** How long the server may say nothing about a click before it's asked. */
    static final long SILENCE_MS = 1000;

    private final Session session;
    /** Sent, and not yet answered by the server. */
    private int open;
    /** The last click went past the cursor (Q, a number key): the menu alone is its answer. */
    private boolean pastCursor;
    /** All that was ever sent, and how much of it went out before the last question. */
    private int sent;
    private int askedBehind;
    private boolean asked;
    private final Deque<Runnable> waiting = new ArrayDeque<>();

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
            session.act(done -> session.answers.await(() -> {
                Screens.settle(session);
                final PacketWrapper statistics = PacketWrapper.create(ClientboundPackets26_4.AWARD_STATS, session.user);
                statistics.write(Types.VAR_INT, 0); // none: the bot reads none of them
                statistics.send(BedrockProtocol.class);
                done.run();
            }));
        };
    }

    /** Runs `then` once the server has answered for all that was sent, however late that is. */
    void await(final Runnable then) {
        this.waiting.add(then);
        this.look();
        if (this.open > 0) {
            final int behind = this.sent;
            this.session.later(SILENCE_MS, () -> {
                if (this.open == 0 || this.sent != behind || SILENCE.equals("wait")) {
                    return;
                }
                Plugin.log("no word on the last " + this.open + ": " + SILENCE);
                if (SILENCE.equals("assume")) {
                    this.all();
                } else {
                    this.ask();
                }
            });
        }
    }

    /** Tells `then` whether the server puts the last click back, or says nothing for a while. */
    void putBack(final Consumer<Boolean> then) {
        final boolean[] told = new boolean[1];
        this.waiting.add(() -> {
            if (!told[0]) {
                told[0] = true;
                then.accept(true);
            }
        });
        this.look();
        this.session.later(SILENCE_MS, () -> {
            if (!told[0]) {
                told[0] = true;
                then.accept(false);
            }
        });
    }

    /** A click or a close goes out. */
    void sent(final boolean pastCursor) {
        this.pastCursor = pastCursor;
        this.sent++;
        this.open++;
    }

    /** One of them is answered: by the server, or by Geyser, which never handed it on. */
    void answered() {
        this.open = Math.max(0, this.open - 1);
        // After the packet in hand, which the answer is about.
        this.session.later(0, this::look);
    }

    /** The server sent the menu, or a slot of it, anew. The cursor comes behind it, if it moved. */
    void menuCame() {
        if (this.pastCursor && this.open > 0) {
            this.pastCursor = false;
            this.answered();
        }
    }

    /** All of them are: another screen, none any more, or the statistics. */
    void all() {
        this.open = 0;
        this.session.later(0, this::look);
    }

    private void look() {
        if (this.open == 0) {
            final List<Runnable> now = new ArrayList<>(this.waiting);
            this.waiting.clear();
            now.forEach(Runnable::run);
        }
    }

    /** Asks for the statistics, one question at a time: Geyser shows one form for two. */
    void ask() {
        if (this.asked) {
            return;
        }
        this.asked = true;
        this.askedBehind = this.sent;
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
            final int id = wrapper.passthrough(BedrockTypes.UNSIGNED_VAR_INT);
            final String form = wrapper.passthrough(BedrockTypes.STRING);
            if (!session.answers.asked || !isStatistics(form)) {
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
            session.answers.asked = false;
            if (session.answers.sent == session.answers.askedBehind) {
                session.answers.all();
            } else {
                session.answers.ask(); // more went out since, for which this is no answer
            }
        };
    }

    /** By the pictures on its buttons, which are the same in every language. */
    private static boolean isStatistics(final String form) {
        return form.contains("textures/ui/World") && form.contains("textures/items/iron_pickaxe")
                && form.contains("textures/ui/wither_heart_flash");
    }
}
