package afkfleet.translator;

import java.util.List;

import com.viaversion.viaversion.api.protocol.packet.State;
import com.viaversion.viaversion.api.protocol.packet.mapping.PacketMapping;
import com.viaversion.viaversion.api.protocol.packet.mapping.PacketMappings;
import com.viaversion.viaversion.api.protocol.remapper.PacketHandler;
import io.netty.buffer.ByteBuf;
import io.netty.channel.embedded.EmbeddedChannel;
import net.raphimc.netminecraft.constants.ConnectionState;
import net.raphimc.viabedrock.protocol.ClientboundBedrockPackets;
import net.raphimc.viabedrock.protocol.data.ProtocolConstants;
import net.raphimc.viabedrock.protocol.types.BedrockTypes;
import net.raphimc.viaproxy.proxy.util.CloseAndReturn;

import static afkfleet.translator.Tests.same;
import static afkfleet.translator.Tests.test;

/** The packets that are dropped before they're read, and that the agent hears how many there were. */
final class UnreadTests {
    /** As the protocol has them (../protocol/README.md, E). */
    private static final List<ClientboundBedrockPackets> USELESS = List.of(
        ClientboundBedrockPackets.PLAY_SOUND, ClientboundBedrockPackets.STOP_SOUND, ClientboundBedrockPackets.LEVEL_SOUND_EVENT,
        ClientboundBedrockPackets.SPAWN_PARTICLE_EFFECT, ClientboundBedrockPackets.LEVEL_EVENT_GENERIC,
        ClientboundBedrockPackets.PLAYER_SKIN, ClientboundBedrockPackets.ADD_PAINTING);

    private UnreadTests() {
    }

    static void add() {
        test("each kind on the list is dropped and nothing of it is read", () -> {
            final Play play = new Play();
            for (final ClientboundBedrockPackets kind : USELESS) {
                final ByteBuf[] bytes = new ByteBuf[1];
                same(true, play.from(kind, packet -> bytes[0] = packet.writeByte(0xff)).isCancelled());
                same(kind + " 0", kind + " " + bytes[0].readerIndex());
            }
            same(List.of(), play.told());
        });
        test("every other kind keeps its handler", () -> {
            final PacketHandler before = wrapper -> { };
            final PacketMappings table = PacketMappings.arrayMappings();
            for (final ClientboundBedrockPackets kind : ClientboundBedrockPackets.values()) {
                table.addMapping(State.PLAY, kind.getId(), PacketMapping.of(kind.getId(), before));
            }
            Unread.drop(table);
            for (final ClientboundBedrockPackets kind : ClientboundBedrockPackets.values()) {
                same(kind + " " + !USELESS.contains(kind), kind + " " + (table.mappedPacket(State.PLAY, kind.getId()).handler() == before));
            }
        });
        test("a kind that nothing was registered for is dropped too", () -> {
            final PacketMappings table = PacketMappings.arrayMappings();
            Unread.drop(table);
            for (final ClientboundBedrockPackets kind : USELESS) {
                same(kind + " true", kind + " " + (table.mappedPacket(State.PLAY, kind.getId()) != null));
            }
        });
        test("each kind has its own count", () -> {
            final Play play = new Play();
            for (int kind = 0; kind < USELESS.size(); kind++) {
                for (int times = 0; times < 10 + kind; times++) {
                    drop(play, USELESS.get(kind));
                }
            }
            play.passes(60_000);
            same(List.of("tells 0307" + "010000000a" + "020000000b" + "030000000c" + "040000000d" + "050000000e" + "060000000f" + "0700000010"), play.told());
        });
        test("the counts are told once a minute at most, and at the end", () -> {
            final Play play = new Play();
            for (int second = 0; second < 150; second++) {
                drop(play, ClientboundBedrockPackets.PLAY_SOUND);
                play.passes(1000);
            }
            same(List.of("tells 0301010000003c", "tells 0301010000003c"), play.told());
            kick(play);
            same(List.of("tells 0301010000001e", "DISCONNECT"), play.told());
            play.passes(120_000);
            same(List.of(), play.told());
        });
        test("a transfer and an ending of the proxy's own tell the last counts too", () -> {
            final Play moved = new Play();
            drop(moved, ClientboundBedrockPackets.PLAYER_SKIN);
            moved.from(ClientboundBedrockPackets.TRANSFER, packet -> {
                Game.string(packet, "mc.example.com");
                packet.writeShortLE(19132).writeBoolean(false);
            });
            same(List.of("tells 03010600000001", "DISCONNECT"), moved.told());
            final Play broken = new Play();
            drop(broken, ClientboundBedrockPackets.PLAYER_SKIN);
            final BotConnection connection = new BotConnection(new EmbeddedChannel(), LoginTests.login(1), null);
            connection.setClientVersion(ProtocolConstants.JAVA_VERSION);
            connection.setC2pConnectionState(ConnectionState.PLAY);
            connection.setUserConnection(broken.user);
            try {
                connection.kickClient("a fault");
            } catch (final CloseAndReturn over) {
                // As ViaProxy has it: nothing after this is done.
            }
            same(List.of("tells 03010600000001"), broken.told());
        });
        test("a minute without any tells nothing, and outside the game nobody is told", () -> {
            final Play play = new Play();
            play.passes(200_000);
            same(List.of(), play.told());
            drop(play, ClientboundBedrockPackets.STOP_SOUND);
            play.user.getProtocolInfo().setState(State.CONFIGURATION);
            play.passes(60_000);
            same(List.of(), play.told());
            play.user.getProtocolInfo().setState(State.PLAY);
            drop(play, ClientboundBedrockPackets.STOP_SOUND);
            play.passes(60_000);
            same(List.of("tells 03010200000002"), play.told());
        });
        test("the log gets one line for a kind, however many of it come", () -> {
            final Play play = new Play();
            final String said = Tests.printed(() -> {
                for (int times = 0; times < 1000; times++) {
                    drop(play, ClientboundBedrockPackets.PLAY_SOUND);
                    drop(play, ClientboundBedrockPackets.STOP_SOUND);
                }
                play.passes(120_000);
            });
            same(2L, said.lines().filter(line -> line.contains("has no use for")).count());
        });
    }

    private static void drop(final Play play, final ClientboundBedrockPackets kind) throws Exception {
        play.from(kind, packet -> { });
    }

    private static void kick(final Play play) throws Exception {
        play.from(ClientboundBedrockPackets.DISCONNECT, packet -> {
            BedrockTypes.VAR_INT.write(packet, 0);
            BedrockTypes.UNSIGNED_VAR_INT.write(packet, 1); // without words
        });
    }
}
