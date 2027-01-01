package afkfleet.translator;

import java.util.List;
import java.util.Set;
import java.util.function.Consumer;
import java.util.stream.Stream;

import com.viaversion.viaversion.api.protocol.packet.State;
import com.viaversion.viaversion.api.protocol.packet.mapping.PacketMapping;
import com.viaversion.viaversion.api.protocol.packet.mapping.PacketMappings;
import com.viaversion.viaversion.api.protocol.remapper.PacketHandler;
import com.viaversion.viaversion.exception.InformativeException;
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

    private static final List<ClientboundBedrockPackets> UNREADABLE = List.of(
        ClientboundBedrockPackets.ADD_ENTITY, ClientboundBedrockPackets.ADD_PLAYER, ClientboundBedrockPackets.ADD_ITEM_ENTITY,
        ClientboundBedrockPackets.SET_ENTITY_DATA, ClientboundBedrockPackets.MOB_EQUIPMENT, ClientboundBedrockPackets.MOB_ARMOR_EQUIPMENT,
        ClientboundBedrockPackets.ANIMATE, ClientboundBedrockPackets.BOSS_EVENT, ClientboundBedrockPackets.LEVEL_EVENT);

    private UnreadTests() {
    }

    static void add() {
        useless();
        unreadable();
        itself();
    }

    private static void useless() {
        test("every packet with a sound is on the list", () ->
            same(List.of(), Stream.of(ClientboundBedrockPackets.values()).filter(kind -> kind.name().contains("SOUND") && !Unread.USELESS.containsKey(kind)).toList()));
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

    /** Of each of the nine kinds one that ends where its content should begin. */
    private static void unreadable() {
        test("each of the nine kinds that can't be read is dropped and counted", () -> {
            final Play play = new Play();
            final StringBuilder counts = new StringBuilder("tells 0309");
            for (int kind = 0; kind < UNREADABLE.size(); kind++) {
                same(UNREADABLE.get(kind) + " true", UNREADABLE.get(kind) + " " + play.from(UNREADABLE.get(kind), packet -> { }).isCancelled());
                counts.append(String.format("%02x00000001", 33 + kind));
            }
            same(Set.copyOf(UNREADABLE), Unread.UNREADABLE.keySet());
            play.passes(60_000);
            same(List.of(counts.toString()), play.told());
        });
        test("any other kind that can't be read ends the connection", () -> {
            for (final ClientboundBedrockPackets kind : List.of(ClientboundBedrockPackets.INVENTORY_SLOT, ClientboundBedrockPackets.CONTAINER_OPEN,
                ClientboundBedrockPackets.CHANGE_DIMENSION, ClientboundBedrockPackets.MOVE_ENTITY_ABSOLUTE, ClientboundBedrockPackets.MOVE_ENTITY_DELTA,
                ClientboundBedrockPackets.ITEM_STACK_RESPONSE, ClientboundBedrockPackets.TEXT, ClientboundBedrockPackets.REMOVE_ENTITY)) {
                String fault = "none";
                try {
                    new Play().from(kind, packet -> { });
                } catch (final InformativeException unread) {
                    fault = "a fault";
                }
                same(kind + " a fault", kind + " " + fault);
            }
        });
        test("one of the nine that can be read is ViaBedrock's as before", () -> {
            final Play play = new Play();
            play.from(ClientboundBedrockPackets.ADD_ENTITY, packet -> CartsTests.added(packet, 7, "minecraft:cow", 64));
            same(List.of("ADD_ENTITY"), play.told().subList(0, 1));
            play.passes(60_000);
            same(List.of(), play.told().stream().filter(line -> line.startsWith("tells")).toList());
        });
        test("nothing of an unreadable packet is printed, and the log gets one line for a kind", () -> {
            final Play play = new Play();
            final String said = Tests.printed(() -> {
                for (int times = 0; times < 100; times++) {
                    play.from(ClientboundBedrockPackets.ADD_ENTITY, packet -> {
                        packet.writeByte(14).writeByte(7);
                        Game.string(packet, "planted:words");
                    });
                }
            });
            // The log puts a word of its own before each line.
            same(List.of("afkfleet: a packet that couldn't be read was dropped"), said.lines().map(line -> line.substring(Math.max(0, line.indexOf("afkfleet:")))).toList());
        });
    }

    /** The bot's own two numbers are 1 here, and nothing else may go by one of them: its moves would be that one's. */
    private static void itself() {
        for (final ClientboundBedrockPackets kind : List.of(ClientboundBedrockPackets.ADD_ENTITY, ClientboundBedrockPackets.ADD_ITEM_ENTITY, ClientboundBedrockPackets.ADD_PLAYER)) {
            test(kind + " under one of the bot's own numbers ends the connection", () -> {
                same("nothing", outcome(new Play(), kind, packet -> comes(kind, packet, 7, 8)));
                same("a fault", outcome(new Play(), kind, packet -> comes(kind, packet, 1, 8)));
                same("a fault", outcome(new Play(), kind, packet -> comes(kind, packet, 7, 1)));
            });
        }
        test("of the kinds that say something of what is there, one on the bot itself that can't be read ends the connection", () -> {
            for (final ClientboundBedrockPackets kind : List.of(ClientboundBedrockPackets.SET_ENTITY_DATA, ClientboundBedrockPackets.MOB_EQUIPMENT,
                ClientboundBedrockPackets.MOB_ARMOR_EQUIPMENT, ClientboundBedrockPackets.ANIMATE)) {
                for (final long number : new long[] {1, 7}) {
                    same(kind + " on " + number + ": " + (number == 1 ? "a fault" : "dropped"), kind + " on " + number + ": " + outcome(new Play(), kind, packet -> {
                        if (kind == ClientboundBedrockPackets.ANIMATE) {
                            packet.writeByte(1);
                        }
                        BedrockTypes.UNSIGNED_VAR_LONG.write(packet, number);
                    }));
                }
            }
        });
    }

    /** "a fault" that ends the connection, "dropped" and counted, or "nothing" of either. */
    private static String outcome(final Play play, final ClientboundBedrockPackets kind, final Consumer<ByteBuf> content) throws Exception {
        try {
            play.from(kind, content);
        } catch (final InformativeException unread) {
            return "a fault";
        }
        play.told();
        play.passes(60_000);
        return play.told().stream().anyMatch(line -> line.startsWith("tells 03")) ? "dropped" : "nothing";
    }

    /** Something new in the world, whole: by its unique number, and by the one it has in this world. */
    private static void comes(final ClientboundBedrockPackets kind, final ByteBuf packet, final long unique, final long number) {
        switch (kind) {
            case ADD_ENTITY -> CartsTests.added(packet, unique, number, "minecraft:cow", 64);
            case ADD_ITEM_ENTITY -> {
                BedrockTypes.VAR_LONG.write(packet, unique);
                BedrockTypes.UNSIGNED_VAR_LONG.write(packet, number);
                Play.item(packet, new Play.Stack(7, 1, 100));
                packet.writeZero(6 * Float.BYTES); // where it is and how it moves
                packet.writeByte(0); // data
                packet.writeBoolean(false); // not from fishing
            }
            default -> {
                packet.writeZero(16); // the account's number
                Game.string(packet, "AfkBot2");
                BedrockTypes.UNSIGNED_VAR_LONG.write(packet, number);
                Game.string(packet, "");
                packet.writeZero(9 * Float.BYTES); // where, how it moves, how it's turned
                Play.item(packet, null);
                BedrockTypes.VAR_INT.write(packet, 0); // its game mode
                packet.writeByte(0); // data
                packet.writeByte(0).writeByte(0); // properties
                packet.writeLongLE(unique).writeByte(0).writeByte(0).writeByte(0); // what it may do
                packet.writeByte(0); // links
                packet.writeBoolean(false); // rides no blocks
                Game.string(packet, "");
                packet.writeIntLE(0);
            }
        }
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
