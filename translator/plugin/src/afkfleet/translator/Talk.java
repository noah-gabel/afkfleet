package afkfleet.translator;

import java.nio.charset.StandardCharsets;
import java.util.SortedMap;
import java.util.function.Consumer;

import com.viaversion.viaversion.api.connection.UserConnection;
import com.viaversion.viaversion.api.protocol.packet.PacketWrapper;
import com.viaversion.viaversion.api.protocol.remapper.PacketHandler;
import com.viaversion.viaversion.api.type.Types;
import com.viaversion.viaversion.protocols.v26_3to26_4.packet.ClientboundPackets26_4;
import io.netty.buffer.ByteBuf;
import io.netty.buffer.Unpooled;
import net.raphimc.viabedrock.protocol.BedrockProtocol;
import net.raphimc.viabedrock.protocol.data.enums.bedrock.generated.ContainerType;

/**
 * What the plugin and the agent tell each other inside a bot's own connection (../protocol/README.md, E): plugin
 * messages, on a channel of ours. No text of a server's is in one, and no packet of a server's becomes one.
 */
final class Talk {
    static final String CHANNEL = "afkfleet:translator";
    /** So many kinds of packets in one message, at most. */
    static final int KINDS = 32;
    private static final long LARGEST = 0xffffffffL;
    /** A tick's clicks, at most, and at least: a stack that goes from slot to slot takes two. */
    private static final int MOST = 36;
    private static final int LEAST = 2;

    private Talk() {
    }

    /** The server opened a window that isn't a chest, or one whose content doesn't fit it, and it was closed again. */
    static void closed(final UserConnection user, final ContainerType kind) {
        tell(user, out -> out.writeByte(1).writeCharSequence(kind.name(), StandardCharsets.US_ASCII));
    }

    /** Whether the server answers the question behind a click. Null: not known yet. */
    static void answers(final UserConnection user, final Boolean answers) {
        tell(user, out -> out.writeByte(2).writeByte(answers == null ? 0 : answers ? 1 : 2));
    }

    /** How many packets were dropped since the last such message, by their kinds' numbers. */
    static void dropped(final UserConnection user, final SortedMap<Integer, Long> counts) {
        if (counts.isEmpty() || counts.size() > KINDS) {
            throw new IllegalArgumentException("not one message's kinds");
        }
        tell(user, out -> {
            out.writeByte(3).writeByte(counts.size());
            counts.forEach((kind, count) -> out.writeByte(kind).writeInt((int) Math.min(count, LARGEST)));
        });
    }

    /** The bot is about to be put into another world, maybe on another server. */
    static void moves(final UserConnection user) {
        tell(user, out -> out.writeByte(4));
    }

    private static void tell(final UserConnection user, final Consumer<ByteBuf> message) {
        final ByteBuf bytes = Unpooled.buffer();
        message.accept(bytes);
        final byte[] whole = new byte[bytes.readableBytes()];
        bytes.readBytes(whole);
        final PacketWrapper out = PacketWrapper.create(ClientboundPackets26_4.CUSTOM_PAYLOAD, user);
        out.write(Types.STRING, CHANNEL);
        out.write(Types.REMAINING_BYTES, whole);
        out.send(BedrockProtocol.class);
    }

    /** What the agent tells: how many clicks a tick may take. Anything else on the channel is dropped. */
    static PacketHandler told(final PacketHandler before) {
        return wrapper -> {
            if (!wrapper.passthrough(Types.STRING).equals(CHANNEL)) {
                wrapper.resetReader();
                before.handle(wrapper);
                return;
            }
            wrapper.cancel();
            final byte[] message = wrapper.read(Types.SERVERBOUND_CUSTOM_PAYLOAD_DATA);
            if (message.length == 2 && message[0] == 1 && message[1] >= 0 && message[1] <= MOST) {
                Session.of(wrapper.user()).clicksATick = message[1] == 0 ? 0 : Math.max(message[1], LEAST);
            }
        };
    }
}
