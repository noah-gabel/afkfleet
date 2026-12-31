package afkfleet.translator;

import java.net.InetSocketAddress;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.stream.Collectors;
import java.util.stream.Stream;

import com.google.common.net.HostAndPort;
import com.viaversion.viaversion.api.Via;
import com.viaversion.viaversion.api.protocol.packet.PacketType;
import com.viaversion.viaversion.api.protocol.packet.PacketWrapper;
import com.viaversion.viaversion.api.protocol.packet.State;
import com.viaversion.viaversion.api.protocol.packet.mapping.PacketMappings;
import com.viaversion.viaversion.api.type.Types;
import com.viaversion.viaversion.libs.mcstructs.text.TextComponent;
import com.viaversion.viaversion.libs.mcstructs.text.components.TranslationComponent;
import com.viaversion.viaversion.libs.mcstructs.text.serializer.TextComponentCodec;
import com.viaversion.viaversion.protocols.base.ServerboundLoginPackets;
import com.viaversion.viaversion.protocols.v26_2to26_3.packet.ServerboundPackets26_3;
import com.viaversion.viaversion.protocols.v26_3to26_4.packet.ClientboundPackets26_4;
import io.netty.buffer.ByteBuf;
import io.netty.buffer.Unpooled;
import io.netty.channel.embedded.EmbeddedChannel;
import net.raphimc.netminecraft.constants.ConnectionState;
import net.raphimc.netminecraft.constants.IntendedState;
import net.raphimc.netminecraft.packet.impl.common.S2CDisconnectPacket;
import net.raphimc.netminecraft.packet.impl.login.S2CLoginDisconnectPacket;
import net.raphimc.viabedrock.protocol.BedrockProtocol;
import net.raphimc.viabedrock.protocol.ClientboundBedrockPackets;
import net.raphimc.viabedrock.protocol.data.ProtocolConstants;
import net.raphimc.viabedrock.protocol.provider.NettyPipelineProvider;
import net.raphimc.viabedrock.protocol.provider.SkinProvider;
import net.raphimc.viabedrock.protocol.types.BedrockTypes;
import net.raphimc.viaproxy.plugins.events.PreConnectEvent;
import net.raphimc.viaproxy.proxy.util.CloseAndReturn;

import static afkfleet.translator.Tests.same;
import static afkfleet.translator.Tests.test;

/** How a bot's connection ends (../protocol/README.md, C), through ViaBedrock's own table and ViaProxy's own classes. */
final class EndingTests {
    private static final List<State> STATES = List.of(State.LOGIN, State.CONFIGURATION, State.PLAY);
    private static final TextComponentCodec JAVA = ProtocolConstants.JAVA_TEXT_COMPONENT_SERIALIZER;

    private EndingTests() {
    }

    static void add() {
        kicks();
        transfers();
        viaProxys();
    }

    private static void kicks() {
        test("a server's words come inside our key, in every state", () -> {
            for (final State state : STATES) {
                same("afkfleet.kick<Come back tomorrow>", kicked(state, "Come back tomorrow"));
            }
        });
        test("a server can't write one of our texts", () -> {
            for (final State state : STATES) {
                for (final Ending ending : Ending.values()) {
                    same("afkfleet.kick<" + ending.words() + ">", kicked(state, ending.words()));
                }
                same("afkfleet.kick<afkfleet.moved>", kicked(state, "afkfleet.moved"));
            }
        });
        test("a kick without words is a kick", () -> {
            for (final State state : STATES) {
                same("afkfleet.kick<>", kicked(state, null));
            }
        });
        test("a text that Bedrock names by its key comes in English", () ->
            same("afkfleet.kick<Logged in from other location>", kicked(State.PLAY, "%disconnectionScreen.loggedinOtherLocation")));
        test("each known kick has its Java key", () -> {
            final Map<String, String> known = new LinkedHashMap<>();
            known.put("You are banned from this server", "banned");
            known.put("You have been IP banned from this server", "ip_banned");
            known.put("You are not white-listed on this server!", "not_whitelisted");
            known.put("You logged in from another location", "duplicate_login");
            known.put("Server closed", "server_shutdown");
            known.put("Kicked by an operator", "kicked");
            known.put("The server is full!", "server_full");
            known.put("You have been idle for too long!", "idling");
            known.put("Failed to verify username!", "unverified_username");
            for (final Map.Entry<String, String> kick : known.entrySet()) {
                same("multiplayer.disconnect." + kick.getValue(), kicked(State.PLAY, kick.getKey()));
                same("multiplayer.disconnect." + kick.getValue(), kicked(State.LOGIN, "§c" + kick.getKey()));
            }
            same("multiplayer.disconnect.banned.reason<Fly\nhacks>",
                kicked(State.PLAY, "You are banned from this server.\nReason: Fly\nhacks"));
            same("multiplayer.disconnect.banned_ip.reason<Bot>",
                kicked(State.PLAY, "Your IP address is banned from this server.\nReason: Bot"));
        });
        test("a kick prints nothing of its words", () -> {
            final String said = Tests.printed(() -> kicked(State.PLAY, "planted words"));
            same(true, said.contains("afkfleet: a server put a bot off"));
            same(false, said.contains("planted"));
        });
    }

    private static void transfers() {
        test("a transfer ends the connection and names its address", () ->
            same("afkfleet.moved<other.example.com><19134>", moved("Other.Example.com", 19134, false)));
        test("one with the reload flag too", () ->
            same("afkfleet.moved<192.0.2.20><19132>", moved("192.0.2.20", 19132, true)));
        test("an address that isn't one is left out", () -> {
            for (final String address : List.of("", "a b", "mc.example.com:19132", "https://mc.example.com", "[2001:db8::1]", "mc.example.com/x", "-a.example.com",
                "a..example.com", "1.2.3", "0x7f000001", "300.1.1.1", "a".repeat(64) + ".example.com", "a.".repeat(127), "m\u00fcnchen.example.com", "\u212aelvin.example.com", "afkfleet-translator: fault")) {
                same("afkfleet.moved", moved(address, 19132, false));
            }
            same("afkfleet.moved", moved("mc.example.com", 0, false));
        });
        test("an IPv6 address is one", () ->
            same("afkfleet.moved<2001:db8::20><19132>", moved("2001:DB8::20", 19132, false)));
        test("a transfer prints nothing of its address", () -> {
            final String said = Tests.printed(() -> moved("planted.example.com", 19132, false));
            same(true, said.contains("afkfleet: a server sent a bot to another address"));
            same(false, said.contains("planted"));
        });
    }

    private static void viaProxys() {
        test("ViaProxy's own endings are our fixed texts", () -> {
            for (final ConnectionState state : List.of(ConnectionState.LOGIN, ConnectionState.CONFIGURATION, ConnectionState.PLAY)) {
                same("afkfleet-translator: no connection", ended(state, false));
                same("afkfleet-translator: fault", ended(state, true));
            }
        });
        test("every inside the plugin uses is where it was", () -> {
            final PacketMappings down = Handlers.table(Game.protocol(), "clientboundMappings");
            for (final ClientboundBedrockPackets kind : List.of(ClientboundBedrockPackets.CONTAINER_OPEN, ClientboundBedrockPackets.CONTAINER_CLOSE,
                ClientboundBedrockPackets.INVENTORY_CONTENT, ClientboundBedrockPackets.INVENTORY_SLOT, ClientboundBedrockPackets.ITEM_STACK_RESPONSE,
                ClientboundBedrockPackets.MODAL_FORM_REQUEST, ClientboundBedrockPackets.CHANGE_DIMENSION, ClientboundBedrockPackets.CHUNK_RADIUS_UPDATED,
                ClientboundBedrockPackets.DISCONNECT, ClientboundBedrockPackets.TRANSFER, ClientboundBedrockPackets.NETWORK_SETTINGS,
                ClientboundBedrockPackets.SERVER_TO_CLIENT_HANDSHAKE)) {
                ours(down, kind);
            }
            for (final ClientboundBedrockPackets kind : Sounds.ALL) {
                ours(down, kind);
            }
            final PacketMappings up = Handlers.table(Game.protocol(), "serverboundMappings");
            for (final ServerboundPackets26_3 kind : List.of(ServerboundPackets26_3.CONTAINER_CLICK, ServerboundPackets26_3.CONTAINER_CLOSE,
                ServerboundPackets26_3.CLIENT_COMMAND, ServerboundPackets26_3.PLAYER_ACTION)) {
                ours(up, kind);
            }
            ours(up, ServerboundLoginPackets.HELLO);
            ours(Via.getManager().getProviders().get(NettyPipelineProvider.class));
            ours(Via.getManager().getProviders().get(SkinProvider.class));
        });
        test("a place that is gone is a fault, never passed over", () -> {
            String fault = "none";
            try {
                Handlers.put(new BedrockProtocol()); // nothing was put into its tables yet
            } catch (final IllegalStateException gone) {
                fault = gone.getMessage();
            }
            same("ViaBedrock has no handler for CONTAINER_OPEN", fault);
        });
        test("without our handlers nothing is let through", () -> {
            final PreConnectEvent event = new PreConnectEvent(new InetSocketAddress("127.0.0.1", 1), ProtocolConstants.JAVA_VERSION, ProtocolConstants.JAVA_VERSION,
                HostAndPort.fromParts("mc.example.com", 25568), IntendedState.LOGIN, new EmbeddedChannel());
            new Door(new Waiting(System::nanoTime), null).onBot(event); // it never saw ViaProxy start
            same(true, event.isCancelled());
            same("afkfleet-translator: not ready", event.getCancelMessage());
        });
    }

    private static void ours(final PacketMappings table, final PacketType kind) {
        ours(table.mappedPacket(kind.state(), kind.getId()).handler());
    }

    private static void ours(final Object inside) {
        same("afkfleet.translator", inside.getClass().getPackageName());
    }

    /** What the bot gets when a server puts it off with these words, read back from the packet's bytes: the key and its texts. */
    private static String kicked(final State state, final String words) throws Exception {
        return text(state, Game.from(Game.user(state), ClientboundBedrockPackets.DISCONNECT, packet -> {
            BedrockTypes.VAR_INT.writePrimitive(packet, 0);
            BedrockTypes.UNSIGNED_VAR_INT.writePrimitive(packet, words == null ? 1 : 0);
            if (words != null) {
                Game.string(packet, words);
                Game.string(packet, "");
            }
        }));
    }

    private static String moved(final String address, final int port, final boolean reload) throws Exception {
        return text(State.PLAY, Game.from(Game.user(State.PLAY), ClientboundBedrockPackets.TRANSFER, packet -> {
            Game.string(packet, address);
            packet.writeShortLE(port);
            packet.writeBoolean(reload);
            packet.writeBytes(new byte[] {0, 0, 7, 7, 7}); // what follows is never read, so it may be anything
        }));
    }

    private static String text(final State state, final PacketWrapper packet) throws Exception {
        same(false, packet.isCancelled());
        same(state, packet.getPacketType().state());
        same("DISCONNECT", packet.getPacketType().getName().replace("LOGIN_", ""));
        same(state == State.PLAY, packet.getPacketType() == ClientboundPackets26_4.DISCONNECT);
        final ByteBuf bytes = Unpooled.buffer();
        packet.writeToBuffer(bytes);
        same(packet.getId(), Types.VAR_INT.readPrimitive(bytes));
        final TextComponent text = state == State.LOGIN
            ? JAVA.deserialize(Types.COMPONENT.read(bytes))
            : JAVA.deserialize(Types.TAG.read(bytes));
        same(0, bytes.readableBytes());
        final TranslationComponent key = (TranslationComponent) text;
        return key.getKey() + Stream.of(key.getArgs()).map(word -> "<" + (word instanceof TextComponent words ? words.asSingleString() : word) + ">").collect(Collectors.joining());
    }

    /** The text the bot gets when ViaProxy ends its connection by a fault, before or after the server was reached. */
    private static String ended(final ConnectionState state, final boolean reached) throws Exception {
        final EmbeddedChannel bot = new EmbeddedChannel();
        final BotConnection connection = new BotConnection(bot, LoginTests.login(1), null);
        connection.setClientVersion(ProtocolConstants.JAVA_VERSION);
        connection.setC2pConnectionState(state);
        connection.reached(reached);
        final String said = Tests.printed(() -> {
            try {
                connection.kickClient("§cConnect failed: ConnectException\n§cplanted.example.com");
                throw new AssertionError("it went on");
            } catch (final CloseAndReturn over) {
                // As ViaProxy has it: nothing after this is done.
            }
        });
        same(false, said.contains("planted"));
        same(false, bot.isOpen());
        final Object packet = bot.readOutbound();
        same(null, bot.readOutbound());
        return packet instanceof S2CLoginDisconnectPacket login ? login.reason.asSingleString() : ((S2CDisconnectPacket) packet).reason.asSingleString();
    }
}
