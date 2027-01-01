package afkfleet.translator;

import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.HexFormat;
import java.util.List;
import java.util.TreeMap;
import java.util.concurrent.TimeUnit;

import com.viaversion.viaversion.api.connection.UserConnection;
import com.viaversion.viaversion.api.minecraft.BlockPosition;
import com.viaversion.viaversion.api.protocol.packet.Direction;
import com.viaversion.viaversion.api.protocol.packet.PacketWrapper;
import com.viaversion.viaversion.api.protocol.packet.State;
import com.viaversion.viaversion.api.type.Types;
import com.viaversion.viaversion.exception.CancelException;
import com.viaversion.viaversion.exception.InformativeException;
import com.viaversion.viaversion.protocols.v26_2to26_3.packet.ServerboundPackets26_3;
import com.viaversion.viaversion.protocols.v26_3to26_4.packet.ClientboundPackets26_4;
import io.netty.buffer.ByteBuf;
import io.netty.channel.embedded.EmbeddedChannel;
import net.raphimc.viabedrock.protocol.ClientboundBedrockPackets;
import net.raphimc.viabedrock.protocol.ServerboundBedrockPackets;
import net.raphimc.viabedrock.protocol.data.enums.bedrock.generated.ContainerType;
import net.raphimc.viabedrock.protocol.storage.ChannelStorage;
import net.raphimc.viabedrock.protocol.types.BedrockTypes;

import static afkfleet.translator.Tests.same;
import static afkfleet.translator.Tests.test;

/** The messages between the plugin and the agent (../protocol/README.md, E). */
final class TalkTests {
    private TalkTests() {
    }

    static void add(final Path protocol) {
        test("each message has the form of the protocol's file", () -> {
            final List<String> lines = Files.readAllLines(protocol.resolve("channel.hex"));
            final UserConnection user = Game.user(State.PLAY);
            Talk.closed(user, ContainerType.ANVIL);
            Talk.answers(user, true);
            final TreeMap<Integer, Long> counts = new TreeMap<>();
            counts.put(41, 1L << 40);
            counts.put(1, 7L);
            Talk.dropped(user, counts);
            Talk.moves(user);
            same(lines.subList(0, 4), List.of(heard(user), heard(user), heard(user), heard(user)));
            same(null, heard(user));
            same(5, lines.size());
            same(10, told(user, lines.get(4)));
        });
        test("the largest message is as large as the protocol says", () -> {
            final UserConnection user = Game.user(State.PLAY);
            final TreeMap<Integer, Long> counts = new TreeMap<>();
            for (int kind = 1; kind <= Talk.KINDS; kind++) {
                counts.put(kind, 1L);
            }
            Talk.dropped(user, counts);
            same(162, heard(user).length() / 2);
            for (final ContainerType kind : ContainerType.values()) {
                same(true, kind.name().matches("[A-Z_]{1,32}"));
            }
        });
        test("the clicks a tick are what the agent says, and at least a stack's two", () -> {
            final UserConnection user = Game.user(State.PLAY);
            same(0, Session.of(user).clicksATick);
            same(36, told(user, "0124"));
            same(2, told(user, "0101"));
            same(2, told(user, "0102"));
            same(0, told(user, "0100"));
        });
        test("a message to the plugin that isn't one is dropped", () -> {
            final UserConnection user = Game.user(State.PLAY);
            told(user, "0105");
            for (final String not : List.of("", "01", "0125", "01ff", "010700", "0207", "0007")) {
                same(5, told(user, not));
            }
        });
        test("other channels are still ViaBedrock's", () -> {
            final UserConnection user = Game.user(State.PLAY);
            says(user, "minecraft:register", "another:channel".getBytes());
            same(true, user.get(ChannelStorage.class).hasChannel("another:channel"));
        });
        test("a window that isn't a chest is told and closed", () -> {
            final UserConnection user = Game.user(State.PLAY);
            for (final ContainerType kind : List.of(ContainerType.ANVIL, ContainerType.HOPPER, ContainerType.CAULDRON)) {
                same(true, opened(user, kind).isCancelled());
                same("01" + HexFormat.of().formatHex(kind.name().getBytes()), heard(user));
                same(null, heard(user));
                final ByteBuf close = Game.toServer(user);
                same(ServerboundBedrockPackets.CONTAINER_CLOSE.getId(), Types.VAR_INT.readPrimitive(close));
                same(5, (int) close.readByte());
                same(null, Game.toServer(user));
            }
            for (final ContainerType kind : List.of(ContainerType.CONTAINER, ContainerType.INVENTORY)) {
                final UserConnection other = Game.user(State.PLAY);
                try {
                    opened(other, kind);
                } catch (final InformativeException noWorld) {
                    // It's past ours, and this server has no blocks.
                }
                same(null, heard(other));
            }
        });
        test("whether the server answers is told at each change", () -> {
            final UserConnection user = Game.user(State.PLAY);
            final EmbeddedChannel channel = (EmbeddedChannel) user.getChannel();
            channel.freezeTime();
            sees(user, 16); // Bedrock's number for ten chunks
            same(null, heard(user));
            passes(channel, 2);
            sees(user, 15); // nine, as it was asked
            same("0201", heard(user));
            Session.of(user).answers.ask();
            sees(user, 16);
            same(null, heard(user));
            Session.of(user).answers.worldChanged();
            same("0200", heard(user));
            passes(channel, 1);
            passes(channel, 5);
            same("0202", heard(user));
            same(null, heard(user));
        });
        test("no packet of a server's comes out on our channel", () -> {
            for (final State state : List.of(State.LOGIN, State.CONFIGURATION, State.PLAY)) {
                for (final ClientboundBedrockPackets kind : ClientboundBedrockPackets.values()) {
                    final UserConnection user = Game.user(state);
                    final List<ByteBuf> came = new ArrayList<>();
                    try {
                        final PacketWrapper packet = Game.from(user, kind, bytes -> {
                            for (int i = 0; i < 4; i++) {
                                Game.string(bytes, Talk.CHANNEL);
                            }
                        });
                        same(false, !packet.isCancelled() && String.valueOf(packet.getPacketType()).equals("CUSTOM_PAYLOAD"));
                    } catch (final AssertionError wrong) {
                        throw new AssertionError(kind + " in " + state);
                    } catch (final Throwable unread) {
                        // Nothing comes of it.
                    }
                    for (String one = heard(user); one != null; one = heard(user)) {
                        same(kind + " in " + state, one);
                    }
                }
            }
        });
    }

    /** The next message on our channel that went to the bot, in hex, or null. */
    private static String heard(final UserConnection user) {
        for (ByteBuf packet; (packet = Game.toBot(user)) != null;) {
            if (Types.VAR_INT.readPrimitive(packet) == ClientboundPackets26_4.CUSTOM_PAYLOAD.getId() && Types.STRING.read(packet).equals(Talk.CHANNEL)) {
                final byte[] message = new byte[packet.readableBytes()];
                packet.readBytes(message);
                return HexFormat.of().formatHex(message);
            }
        }
        return null;
    }

    /** What the plugin takes for the clicks a tick, once the agent said this. */
    private static int told(final UserConnection user, final String message) throws Exception {
        says(user, Talk.CHANNEL, HexFormat.of().parseHex(message));
        return Session.of(user).clicksATick;
    }

    private static void says(final UserConnection user, final String channel, final byte[] message) throws Exception {
        final PacketWrapper packet = PacketWrapper.create(ServerboundPackets26_3.CUSTOM_PAYLOAD, user);
        packet.write(Types.STRING, channel);
        packet.write(Types.SERVERBOUND_CUSTOM_PAYLOAD_DATA, message);
        packet.resetReader();
        try {
            Game.protocol().transform(Direction.SERVERBOUND, State.PLAY, packet);
        } catch (final CancelException dropped) {
            packet.cancel();
        }
        same(true, packet.isCancelled());
        same(null, Game.toServer(user));
    }

    private static PacketWrapper opened(final UserConnection user, final ContainerType kind) throws Exception {
        return Game.from(user, ClientboundBedrockPackets.CONTAINER_OPEN, bytes -> {
            bytes.writeByte(5).writeByte(kind.getValue());
            BedrockTypes.BLOCK_POSITION.write(bytes, new BlockPosition(1, 2, 3));
            BedrockTypes.VAR_LONG.write(bytes, -1L);
        });
    }

    /** The server says how far the bot sees now. */
    private static void sees(final UserConnection user, final int radius) throws Exception {
        final PacketWrapper packet = PacketWrapper.create(ClientboundBedrockPackets.CHUNK_RADIUS_UPDATED, user);
        packet.write(BedrockTypes.VAR_INT, radius);
        packet.resetReader();
        Answers.radius(wrapper -> { }).handle(packet);
    }

    private static void passes(final EmbeddedChannel channel, final int seconds) {
        channel.advanceTimeBy(seconds, TimeUnit.SECONDS);
        channel.runPendingTasks();
    }
}
