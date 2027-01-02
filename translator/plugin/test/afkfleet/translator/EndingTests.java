package afkfleet.translator;

import java.net.InetSocketAddress;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.TimeUnit;
import java.util.stream.Collectors;
import java.util.stream.Stream;

import com.google.common.net.HostAndPort;
import com.viaversion.nbt.tag.CompoundTag;
import com.viaversion.nbt.tag.ListTag;
import com.viaversion.nbt.tag.StringTag;
import com.viaversion.nbt.tag.Tag;
import com.viaversion.viaversion.api.Via;
import com.viaversion.viaversion.api.connection.UserConnection;
import com.viaversion.viaversion.api.minecraft.data.StructuredDataKey;
import com.viaversion.viaversion.api.minecraft.item.Item;
import com.viaversion.viaversion.api.minecraft.item.StructuredItem;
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
import net.lenni0451.lambdaevents.EventHandler;
import net.raphimc.netminecraft.constants.ConnectionState;
import net.raphimc.netminecraft.constants.IntendedState;
import net.raphimc.netminecraft.packet.impl.common.S2CDisconnectPacket;
import net.raphimc.netminecraft.packet.impl.login.S2CLoginDisconnectPacket;
import net.raphimc.viabedrock.api.util.TextUtil;
import net.raphimc.viabedrock.protocol.BedrockProtocol;
import net.raphimc.viabedrock.protocol.ClientboundBedrockPackets;
import net.raphimc.viabedrock.protocol.data.DataValues;
import net.raphimc.viabedrock.protocol.data.ProtocolConstants;
import net.raphimc.viabedrock.protocol.provider.NettyPipelineProvider;
import net.raphimc.viabedrock.protocol.provider.SkinProvider;
import net.raphimc.viabedrock.protocol.rewriter.ItemRewriter;
import net.raphimc.viabedrock.protocol.types.BedrockTypes;
import net.raphimc.viaproxy.ViaProxy;
import net.raphimc.viaproxy.plugins.events.FillPlayerDataEvent;
import net.raphimc.viaproxy.plugins.events.PreConnectEvent;
import net.raphimc.viaproxy.proxy.util.CloseAndReturn;

import static afkfleet.translator.Tests.same;
import static afkfleet.translator.Tests.test;

/** How a bot's connection ends (../protocol/README.md, C), through ViaBedrock's own table and ViaProxy's own classes. */
final class EndingTests {
    private static final List<State> STATES = List.of(State.LOGIN, State.CONFIGURATION, State.PLAY);
    private static final TextComponentCodec JAVA = ProtocolConstants.JAVA_TEXT_COMPONENT_SERIALIZER;
    /** The numbers as they're on the wire, apart from the plugin's own table: a new ViaBedrock that counts otherwise fails here. */
    private static final Map<Integer, String> NUMBERS = Map.ofEntries(
        Map.entry(43, "duplicate_login"), Map.entry(44, "duplicate_login"), Map.entry(88, "duplicate_login"),
        Map.entry(135, "banned"), Map.entry(45, "not_whitelisted"),
        Map.entry(8, "incompatible"), Map.entry(34, "incompatible"), Map.entry(35, "incompatible"), Map.entry(131, "incompatible"), Map.entry(132, "incompatible"),
        Map.entry(46, "unverified_username"), Map.entry(146, "unverified_username"),
        Map.entry(25, "server_full"), Map.entry(68, "server_shutdown"), Map.entry(57, "idling"));
    private static final Map<String, String> KEYS = Map.ofEntries(
        Map.entry("disconnectionScreen.loggedinOtherLocation", "duplicate_login"),
        Map.entry("disconnectionScreen.body.loggedInElsewhere", "duplicate_login"),
        Map.entry("disconnectionScreen.serverIdConflict", "duplicate_login"),
        Map.entry("disconnectionScreen.title.bannedByHost", "banned"),
        Map.entry("disconnectionScreen.body.needsHostUnblock", "banned"),
        Map.entry("disconnectionScreen.notAllowed", "not_whitelisted"),
        Map.entry("disconnectionScreen.outdatedClient", "incompatible"),
        Map.entry("disconnectionScreen.outdatedServer", "incompatible"),
        Map.entry("disconnectionScreen.title.versionMismatch", "incompatible"),
        Map.entry("disconnectionScreen.title.versionMismatchHost", "incompatible"),
        Map.entry("disconnectionScreen.title.versionOutOfDate", "incompatible"),
        Map.entry("disconnectionScreen.body.versionMismatchHost", "incompatible"),
        Map.entry("disconnectionScreen.body.versionNotSupported", "incompatible"),
        Map.entry("disconnectionScreen.body.gameOutOfDate", "incompatible"),
        Map.entry("disconnectionScreen.body.hostVersionOlder", "incompatible"),
        Map.entry("disconnectionScreen.editionMismatchEduToVanilla", "incompatible"),
        Map.entry("disconnectionScreen.editionMismatchVanillaToEdu", "incompatible"),
        Map.entry("disconnectionScreen.notAuthenticated", "unverified_username"),
        Map.entry("disconnectionScreen.serverFull", "server_full"),
        Map.entry("disconnectionScreen.serverFull.title", "server_full"),
        Map.entry("disconnectionScreen.title.worldFull", "server_full"),
        Map.entry("disconnectionScreen.body.idleTooLong", "idling"),
        Map.entry("disconnect.kicked", "kicked"));
    /** Java's own English, which Geyser makes of a key. */
    private static final Map<String, String> SENTENCES = Map.ofEntries(
        Map.entry("You logged in from another location", "duplicate_login"),
        Map.entry("You are banned from this server", "banned"),
        Map.entry("You are banned from this server.\nReason: Fly\nhacks\nYour ban will be removed on 1 May", "banned"),
        Map.entry("You have been IP banned from this server", "ip_banned"),
        Map.entry("Your IP address is banned from this server.\nReason: Bot", "ip_banned"),
        Map.entry("You are not white-listed on this server!", "not_whitelisted"),
        Map.entry("Incompatible client! Please use 26.4.1", "incompatible"),
        Map.entry("Failed to verify username!", "unverified_username"),
        Map.entry("The server is full!", "server_full"),
        Map.entry("Server closed", "server_shutdown"),
        Map.entry("You have been idle for too long!", "idling"),
        Map.entry("Kicked by an operator", "kicked"));
    /** The only reason after which fleet-core lets a Bedrock bot try again. */
    private static final String AGAIN = "server_shutdown";
    /** Those whose number doesn't say enough beside words that nobody knows. */
    private static final List<String> UNCLEAR = List.of("unverified_username", "server_full", AGAIN, "idling", "kicked");

    private EndingTests() {
    }

    static void add() {
        kicks();
        transfers();
        faults();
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
        test("a text that Bedrock names by its key comes in English", () -> {
            same("afkfleet.kick<Server sent broken packet.>", kicked(State.PLAY, "%disconnectionScreen.badPacket"));
            same("afkfleet.kick<Server sent broken packet.>", kicked(State.PLAY, "disconnectionScreen.badPacket"));
            same("afkfleet.kick<disconnectionScreen.noSuchKey>", kicked(State.PLAY, "disconnectionScreen.noSuchKey"));
        });
        test("Bedrock's number for a reason is Java's key for it, and no other number is", () -> {
            for (int number = -2; number < 300; number++) {
                final String key = NUMBERS.get(number);
                for (final State state : STATES) {
                    same(key == null ? "afkfleet.kick<>" : "multiplayer.disconnect." + key, kicked(state, number, null));
                }
                same(key == null || UNCLEAR.contains(key) ? "afkfleet.kick<Come back tomorrow>" : "multiplayer.disconnect." + key,
                    kicked(State.PLAY, number, "Come back tomorrow"));
            }
        });
        test("Bedrock's key for a reason, and its English, are Java's key for it", () -> {
            final Map<String, String> english = BedrockProtocol.MAPPINGS.getBedrockResourcePacks().get(DataValues.VANILLA_RESOURCE_PACK_KEY).content().getLang("texts/en_US.lang");
            for (final Map.Entry<String, String> kick : KEYS.entrySet()) {
                same(true, english.containsKey(kick.getKey()));
                for (final String words : List.of(kick.getKey(), "%" + kick.getKey(), "§c%" + kick.getKey(), english.get(kick.getKey()))) {
                    for (final State state : STATES) {
                        same("multiplayer.disconnect." + kick.getValue(), kicked(state, words));
                    }
                }
            }
        });
        test("Java's own words for a reason are its key, and nothing of them goes along", () -> {
            for (final Map.Entry<String, String> kick : SENTENCES.entrySet()) {
                same("multiplayer.disconnect." + kick.getValue(), kicked(State.PLAY, kick.getKey()));
                same("multiplayer.disconnect." + kick.getValue(), kicked(State.LOGIN, "§c" + kick.getKey()));
            }
        });
        test("somebody else's login is one, whichever of the three names it", () -> {
            final List<String> named = named("duplicate_login");
            for (final State state : STATES) {
                for (int number = -2; number < 300; number++) {
                    for (final String words : named) {
                        same("multiplayer.disconnect.duplicate_login", kicked(state, number, words));
                    }
                }
                for (final int number : List.of(43, 44, 88)) {
                    for (final Map<String, String> others : List.of(KEYS, SENTENCES)) {
                        for (final String words : others.keySet()) {
                            same("multiplayer.disconnect.duplicate_login", kicked(state, number, words));
                        }
                    }
                }
            }
        });
        test("and also where a proxy put a sentence of its own around it", () -> {
            for (final String words : named("duplicate_login")) {
                same("multiplayer.disconnect.duplicate_login", kicked(State.PLAY, "§cThe lobby put you off: §7" + words + "\nSee you"));
            }
            for (final String words : named("banned")) {
                same("afkfleet.kick<The lobby put you off: " + words + ">", kicked(State.PLAY, "The lobby put you off: " + words));
            }
        });
        test("a shutdown is one only if the words say nothing else", () -> {
            for (final State state : STATES) {
                for (final String closed : Stream.concat(Stream.of((String) null, ""), named(AGAIN).stream()).toList()) {
                    same("multiplayer.disconnect.server_shutdown", kicked(state, 68, closed));
                }
                for (final Map<String, String> others : List.of(KEYS, SENTENCES)) {
                    for (final Map.Entry<String, String> other : others.entrySet()) {
                        same("multiplayer.disconnect." + other.getValue(), kicked(state, 68, other.getKey()));
                    }
                }
                same("afkfleet.kick<You were too slow>", kicked(state, 68, "You were too slow"));
                same("afkfleet.kick<Server closed for you>", kicked(state, 68, "Server closed for you"));
            }
        });
        test("words that nobody knows are kept beside a full server, an idle bot and any kick", () -> {
            for (final State state : STATES) {
                for (final int number : List.of(25, 57, 0)) {
                    same("afkfleet.kick<Come back tomorrow>", kicked(state, number, "Come back tomorrow"));
                }
            }
        });
        test("where the number and the words disagree, the clear one counts, and never a shutdown", () -> {
            for (final Map.Entry<Integer, String> number : NUMBERS.entrySet()) {
                for (final String said : List.of("banned", "ip_banned", "not_whitelisted", "incompatible", "unverified_username", "server_full", "server_shutdown", "idling", "kicked")) {
                    final String is = number.getValue();
                    final String right = AGAIN.equals(is) || UNCLEAR.contains(is) && !UNCLEAR.contains(said) ? said : is;
                    for (final String words : named(said)) {
                        same("multiplayer.disconnect." + right, kicked(State.PLAY, number.getKey(), words));
                    }
                }
            }
        });
        test("a login that the server refuses by its status is a kick, in every state", () -> {
            final Map<Integer, String> known = Map.of(1, "multiplayer.disconnect.incompatible", 2, "multiplayer.disconnect.incompatible",
                4, "afkfleet.kick<Unable to connect to the world. Please check your join code and try again.>",
                5, "multiplayer.disconnect.incompatible", 6, "multiplayer.disconnect.incompatible", 7, "multiplayer.disconnect.server_full",
                8, "afkfleet.kick<The server is not in Editor Mode. Failed to connect.>", 9, "afkfleet.kick<The server is in Editor Mode. Failed to connect.>");
            for (final State state : STATES) {
                for (final Map.Entry<Integer, String> status : known.entrySet()) {
                    same(status.getValue(), text(state, Game.from(Game.user(state), ClientboundBedrockPackets.PLAY_STATUS, packet -> packet.writeInt(status.getKey()))));
                }
            }
            same(true, Tests.printed(() -> Game.from(Game.user(State.LOGIN), ClientboundBedrockPackets.PLAY_STATUS, packet -> packet.writeInt(1)))
                .contains("afkfleet: a server put a bot off"));
            same(false, Tests.printed(() -> Game.from(Game.user(State.CONFIGURATION), ClientboundBedrockPackets.PLAY_STATUS, packet -> packet.writeInt(0)))
                .contains("afkfleet: a server put a bot off"));
        });
        test("a kick's words are as many as fleet-core keeps, and no character is cut in two", () -> {
            for (final State state : STATES) {
                for (final String letter : List.of("a", "\u00fc", "\u0001", "\0", "\ud83d\ude00")) {
                    same("afkfleet.kick<" + letter.repeat(1024) + ">", kicked(state, letter.repeat(1024)));
                    same("afkfleet.kick<" + letter.repeat(1024) + ">", kicked(state, letter.repeat(1025)));
                    same("afkfleet.kick<" + letter.repeat(1024) + ">", kicked(state, letter.repeat(100_000)));
                }
                same("afkfleet.kick<" + "a".repeat(1024) + ">", kicked(state, "§c§la".repeat(1024)));
                same("afkfleet.kick<" + "a.".repeat(512) + ">", kicked(state, "a.".repeat(100_000) + "a")); // the form of a key
            }
            same("multiplayer.disconnect.duplicate_login", kicked(State.PLAY, "a".repeat(100_000) + "You logged in from another location"));
        });
        test("the words on a chest and on an item in it are cut too", () -> {
            final String words = "\ud83d\ude00".repeat(100_000);
            final CompoundTag chest = new CompoundTag();
            chest.putString("CustomName", words);
            same(words.substring(0, 2048), onTheWire(TextUtil.textComponentToNbt(Screens.title(chest))));
            same("", onTheWire(TextUtil.textComponentToNbt(Screens.title(new CompoundTag()))));
            same("", onTheWire(TextUtil.textComponentToNbt(Screens.title(null))));
            final CompoundTag tag = new CompoundTag();
            final CompoundTag display = new CompoundTag();
            final ListTag<StringTag> lore = new ListTag<>(StringTag.class);
            for (int line = 0; line < 300; line++) {
                lore.add(new StringTag(line + words));
            }
            display.putString("Name", words);
            display.put("Lore", lore);
            tag.put("display", display);
            final Item item = new StructuredItem(1, 1, ProtocolConstants.createStructuredDataContainer());
            Screens.words(item, tag);
            same(words.substring(0, 2048), onTheWire(item.dataContainer().get(StructuredDataKey.CUSTOM_NAME)));
            final Tag[] lines = item.dataContainer().get(StructuredDataKey.LORE);
            same(256, lines.length);
            same("7" + words.substring(0, 2046), onTheWire(lines[7]));
            final Item plain = new StructuredItem(1, 1, ProtocolConstants.createStructuredDataContainer());
            Screens.words(plain, null);
            Screens.words(plain, new CompoundTag());
            same(null, plain.dataContainer().get(StructuredDataKey.LORE));
        });
        test("a kick prints nothing of its words", () -> {
            final String said = Tests.printed(() -> kicked(State.PLAY, "planted words"));
            same(true, said.contains("afkfleet: a server put a bot off"));
            same(false, said.contains("planted"));
        });
    }

    private static void transfers() {
        test("a transfer ends the connection and names its address, in every state", () -> {
            for (final State state : STATES) {
                same("afkfleet.moved<other.example.com><19134>", moved(state, "Other.Example.com", 19134, false));
            }
        });
        test("one with the reload flag too", () -> {
            for (final State state : STATES) {
                same("afkfleet.moved<192.0.2.20><19132>", moved(state, "192.0.2.20", 19132, true));
            }
        });
        test("before the world it lets nothing else through: the bot hears its end alone", () -> {
            for (final State state : STATES) {
                final UserConnection user = Game.user(state);
                Game.from(user, ClientboundBedrockPackets.TRANSFER, packet -> transfer(packet, "mc.example.com", 19132, false));
                same(null, Game.toBot(user));
                same(null, Game.toServer(user));
                same(state, user.getProtocolInfo().getServerState());
            }
        });
        test("an address that isn't one is left out", () -> {
            for (final String address : List.of("", "a b", "mc.example.com:19132", "https://mc.example.com", "[2001:db8::1]", "mc.example.com/x", "-a.example.com",
                "a..example.com", "1.2.3", "0x7f000001", "300.1.1.1", "a".repeat(64) + ".example.com", "a.".repeat(127), "m\u00fcnchen.example.com", "\u212aelvin.example.com", "afkfleet-translator: fault")) {
                for (final State state : STATES) {
                    same("afkfleet.moved", moved(state, address, 19132, false));
                }
            }
            for (final State state : STATES) {
                same("afkfleet.moved", moved(state, "mc.example.com", 0, false));
            }
        });
        test("an IPv6 address is one", () -> {
            for (final State state : STATES) {
                same("afkfleet.moved<2001:db8::20><19132>", moved(state, "2001:DB8::20", 19132, false));
            }
        });
        test("a transfer prints nothing of its address", () -> {
            for (final State state : STATES) {
                final String said = Tests.printed(() -> moved(state, "planted.example.com", 19132, false));
                same(true, said.contains("afkfleet: a server sent a bot to another address"));
                same(false, said.contains("planted"));
            }
        });
    }

    private static void faults() {
        test("a fault in what was put off ends the connection as one in a packet does", () -> {
            try (Server server = new Server(); Gate gate = new Gate()) {
                server.behind(gate);
                final CompletableFuture<UserConnection> user = new CompletableFuture<>();
                final Listener listener = new Listener(user);
                ViaProxy.EVENT_MANAGER.register(listener);
                try {
                    final CompletableFuture<String> bot = GateTests.joins(gate.hand());
                    server.login();
                    final Session session = Session.of(user.get(20, TimeUnit.SECONDS));
                    session.later(0, () -> {
                        throw new IllegalStateException("planted words");
                    });
                    same("afkfleet-translator: fault", bot.get(20, TimeUnit.SECONDS));
                } finally {
                    ViaProxy.EVENT_MANAGER.unregister(listener);
                }
            }
        });
        test("... also where it's an item of a noted content that ViaBedrock can't turn into one of Java's", () -> {
            final Play play = Play.answering();
            play.opens(Map.of());
            play.told();
            play.gives(Map.of(3, play.gold(1)));
            play.user.remove(ItemRewriter.class);
            same(false, play.broke());
            play.passes(20);
            same(List.of(), play.told());
            same(true, play.broke());
        });
        test("an act with a fault doesn't hold the next ones for good", () -> {
            final Play play = Play.answering();
            final List<String> done = new ArrayList<>();
            String fault = "none";
            try {
                play.session.act(over -> {
                    throw new IllegalStateException("the act");
                });
            } catch (final IllegalStateException thrown) {
                fault = thrown.getMessage();
            }
            same("the act", fault);
            play.session.act(over -> done.add("the next one"));
            same(List.of("the next one"), done);
            play.session.later(10, () -> {
                throw new IllegalStateException("what it has put off");
            });
            play.session.act(over -> done.add("one that waits"));
            play.passes(10);
            same(true, play.broke());
            play.session.act(over -> done.add("one behind it"));
            same(List.of("the next one", "one behind it"), done); // what waited isn't done on top of half a one
        });
    }

    /** Hears which connection a bot's hello came on. */
    private record Listener(CompletableFuture<UserConnection> user) {
        @EventHandler
        public void onHello(final FillPlayerDataEvent event) {
            this.user.complete(event.getProxyConnection().getUserConnection());
        }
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
                ClientboundBedrockPackets.CHANGE_DIMENSION, ClientboundBedrockPackets.CHUNK_RADIUS_UPDATED,
                ClientboundBedrockPackets.DISCONNECT, ClientboundBedrockPackets.PLAY_STATUS, ClientboundBedrockPackets.TRANSFER, ClientboundBedrockPackets.NETWORK_SETTINGS,
                ClientboundBedrockPackets.SERVER_TO_CLIENT_HANDSHAKE, ClientboundBedrockPackets.ADD_ENTITY, ClientboundBedrockPackets.MOVE_ENTITY_ABSOLUTE, ClientboundBedrockPackets.MOVE_ENTITY_DELTA)) {
                ours(down, kind);
            }
            for (final ClientboundBedrockPackets kind : Unread.USELESS.keySet()) {
                ours(down, kind);
            }
            for (final ClientboundBedrockPackets kind : Unread.UNREADABLE.keySet()) {
                ours(down, kind);
            }
            final PacketMappings up = Handlers.table(Game.protocol(), "serverboundMappings");
            for (final ServerboundPackets26_3 kind : List.of(ServerboundPackets26_3.CONTAINER_CLICK, ServerboundPackets26_3.CONTAINER_CLOSE,
                ServerboundPackets26_3.CLIENT_COMMAND, ServerboundPackets26_3.PLAYER_ACTION, ServerboundPackets26_3.SET_CARRIED_ITEM,
                ServerboundPackets26_3.CHAT, ServerboundPackets26_3.CHAT_COMMAND, ServerboundPackets26_3.CHAT_COMMAND_SIGNED, ServerboundPackets26_3.CUSTOM_PAYLOAD)) {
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

    /** All the keys and sentences that stand for a reason. */
    private static List<String> named(final String reason) {
        return Stream.of(KEYS, SENTENCES).flatMap(all -> all.entrySet().stream()).filter(one -> one.getValue().equals(reason)).map(Map.Entry::getKey).toList();
    }

    /** What the bot gets when a server puts it off with these words, read back from the packet's bytes: the key and its texts. */
    private static String kicked(final State state, final String words) throws Exception {
        return kicked(state, 0, words);
    }

    private static String kicked(final State state, final int number, final String words) throws Exception {
        return text(state, Game.from(Game.user(state), ClientboundBedrockPackets.DISCONNECT, packet -> {
            BedrockTypes.VAR_INT.writePrimitive(packet, number);
            BedrockTypes.UNSIGNED_VAR_INT.writePrimitive(packet, words == null ? 1 : 0);
            if (words != null) {
                Game.string(packet, words);
                Game.string(packet, "");
            }
        }));
    }

    private static String moved(final State state, final String address, final int port, final boolean reload) throws Exception {
        return text(state, Game.from(Game.user(state), ClientboundBedrockPackets.TRANSFER, packet -> transfer(packet, address, port, reload)));
    }

    private static void transfer(final ByteBuf packet, final String address, final int port, final boolean reload) {
        Game.string(packet, address);
        packet.writeShortLE(port);
        packet.writeBoolean(reload);
        packet.writeBytes(new byte[] {0, 0, 7, 7, 7}); // what follows is never read, so it may be anything
    }

    /** A text as it goes to the bot, and as the bot reads it. */
    private static String onTheWire(final Tag text) {
        final ByteBuf bytes = Unpooled.buffer();
        Types.TAG.write(bytes, text);
        return JAVA.deserialize(Types.TAG.read(bytes)).asSingleString();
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
