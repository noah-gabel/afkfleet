package afkfleet.translator;

import java.util.ArrayList;
import java.util.HexFormat;
import java.util.List;
import java.util.Map;
import java.util.TreeMap;
import java.util.UUID;
import java.util.concurrent.TimeUnit;
import java.util.function.Consumer;

import com.vdurmont.semver4j.Semver;
import com.viaversion.viaversion.api.connection.UserConnection;
import com.viaversion.viaversion.api.minecraft.BlockPosition;
import com.viaversion.viaversion.api.minecraft.item.HashedItem;
import com.viaversion.viaversion.api.minecraft.item.HashedStructuredItem;
import com.viaversion.viaversion.api.minecraft.item.Item;
import com.viaversion.viaversion.api.protocol.packet.Direction;
import com.viaversion.viaversion.api.protocol.packet.PacketWrapper;
import com.viaversion.viaversion.api.protocol.packet.State;
import com.viaversion.viaversion.api.type.Types;
import com.viaversion.viaversion.api.type.types.version.VersionedTypes;
import com.viaversion.viaversion.exception.CancelException;
import com.viaversion.viaversion.protocols.v26_2to26_3.packet.ServerboundPackets26_3;
import com.viaversion.viaversion.protocols.v26_3to26_4.packet.ClientboundPackets26_4;
import io.netty.buffer.ByteBuf;
import io.netty.channel.embedded.EmbeddedChannel;
import net.raphimc.viabedrock.api.model.entity.ClientPlayerEntity;
import net.raphimc.viabedrock.protocol.BedrockProtocol;
import net.raphimc.viabedrock.protocol.ClientboundBedrockPackets;
import net.raphimc.viabedrock.protocol.ServerboundBedrockPackets;
import net.raphimc.viabedrock.protocol.data.enums.Dimension;
import net.raphimc.viabedrock.protocol.data.enums.bedrock.generated.ContainerEnumName;
import net.raphimc.viabedrock.protocol.data.enums.bedrock.generated.ContainerType;
import net.raphimc.viabedrock.protocol.data.enums.bedrock.generated.GameType;
import net.raphimc.viabedrock.protocol.data.enums.bedrock.generated.ItemVersion;
import net.raphimc.viabedrock.protocol.data.enums.java.generated.PlayerActionAction;
import net.raphimc.viabedrock.protocol.model.BedrockItem;
import net.raphimc.viabedrock.protocol.model.FullContainerName;
import net.raphimc.viabedrock.protocol.model.ItemEntry;
import net.raphimc.viabedrock.protocol.model.PlayerAbilities;
import net.raphimc.viabedrock.protocol.rewriter.ItemRewriter;
import net.raphimc.viabedrock.protocol.storage.ChunkTracker;
import net.raphimc.viabedrock.protocol.storage.EntityTracker;
import net.raphimc.viabedrock.protocol.storage.GameSessionStorage;
import net.raphimc.viabedrock.protocol.storage.ResourcePackStorage;
import net.raphimc.viabedrock.protocol.types.BedrockTypes;

/**
 * A bot in a world of a made-up server's. The test is the server and the bot: it says what each of them sends, as the
 * bytes of the network, and reads what came of it, a line for each packet. Time stands still until {@link #passes}.
 */
final class Play {
    static final int MENU = 5;
    /** The numbers of the bot's own slots, as a Bedrock server counts them. */
    private static final int OWN = 0;
    private static final Map<Integer, String> KINDS = Map.of(7, "minecraft:diamond", 8, "minecraft:gold_ingot");
    private static ResourcePackStorage packs;

    /** So many items of a kind, and the number the server calls the stack by. 0: it has none, as Geyser's filler. */
    record Stack(int kind, int count, int number) {
        Stack with(final int count) {
            return new Stack(this.kind, count, this.number);
        }
    }

    final UserConnection user = Game.user(State.PLAY);
    final Session session;
    private final EmbeddedChannel channel = (EmbeddedChannel) this.user.getChannel();
    private final List<String> sent = new ArrayList<>();
    private final List<String> told = new ArrayList<>();
    private int stacks = 100;
    private int asked;

    Play() {
        this.channel.freezeTime();
        packs = packs == null ? new ResourcePackStorage(List.of()) : packs;
        this.user.put(packs);
        final GameSessionStorage game = this.user.get(GameSessionStorage.class);
        game.setBedrockVanillaVersion(new Semver("1.21.0", Semver.SemverType.LOOSE));
        game.setLevelGameType(GameType.Survival);
        game.setCommandsEnabled(true);
        this.user.put(new ChunkTracker(this.user, Dimension.OVERWORLD));
        this.user.put(new ItemRewriter(this.user, KINDS.entrySet().stream().map(kind -> new ItemEntry(kind.getValue(), kind.getKey(), false, ItemVersion.None, null)).toArray(ItemEntry[]::new)));
        final EntityTracker entities = new EntityTracker(this.user);
        this.user.put(entities);
        final ClientPlayerEntity bot = new ClientPlayerEntity(this.user, 1, new UUID(0, 1), new PlayerAbilities(1, (byte) 0, (byte) 0));
        bot.setGameType(GameType.Survival);
        entities.addEntity(bot);
        this.session = Session.of(this.user);
        this.sent();
        this.told();
    }

    /** At a server that answers with the view distance: it gives nine chunks now, and ten at most. */
    static Play answering() throws Exception {
        final Play play = new Play();
        play.sees(10);
        play.passes(2000);
        same(List.of("asks for 9"), play.sent());
        play.sees(9);
        same(List.of("tells 0201"), play.told());
        return play;
    }

    /** At one whose view distance doesn't follow the client's. */
    static Play silent() throws Exception {
        final Play play = new Play();
        play.sees(10);
        play.passes(7000);
        same(List.of("asks for 9", "asks for 8", "asks for 7", "asks for 6"), play.sent());
        same(List.of("tells 0202"), play.told());
        return play;
    }

    private static void same(final Object wanted, final Object got) {
        Tests.same(wanted, got);
    }

    Stack diamonds(final int count) {
        return new Stack(7, count, this.stacks++);
    }

    Stack gold(final int count) {
        return new Stack(8, count, this.stacks++);
    }

    /** Step by step, as a later timer may be set by an earlier one. */
    void passes(final int millis) {
        for (int left = millis; left > 0; left -= 10) {
            this.channel.advanceTimeBy(Math.min(left, 10), TimeUnit.MILLISECONDS);
            this.channel.runPendingTasks();
        }
    }

    // --- The server -------------------------------------------------------------------------------

    void sees(final int distance) throws Exception {
        this.from(ClientboundBedrockPackets.CHUNK_RADIUS_UPDATED, packet -> BedrockTypes.VAR_INT.write(packet, (int) Math.ceil((distance + 1) * Math.sqrt(2))));
    }

    /** It gives the distance that it was asked for last. */
    void follows() throws Exception {
        this.drain();
        this.sees(this.asked);
    }

    /** A chest's window, and what's in its slots. */
    void opens(final Map<Integer, Stack> items) throws Exception {
        this.opens(27, items);
    }

    void opens(final int slots, final Map<Integer, Stack> items) throws Exception {
        this.from(ClientboundBedrockPackets.CONTAINER_OPEN, packet -> {
            packet.writeByte(MENU).writeByte(ContainerType.CONTAINER.getValue());
            BedrockTypes.BLOCK_POSITION.write(packet, new BlockPosition(1, 2, 3));
            BedrockTypes.VAR_LONG.write(packet, -1L);
        });
        this.content(MENU, slots, items);
    }

    /** All of the menu, anew. */
    void shows(final Map<Integer, Stack> items) throws Exception {
        this.content(MENU, 27, items);
    }

    /** The menu with another number of slots, all empty. */
    void shows(final int slots) throws Exception {
        this.content(MENU, slots, Map.of());
    }

    /** The bot's own slots, with another number of them. */
    void gives(final int slots) throws Exception {
        this.content(OWN, slots, Map.of());
    }

    /** All of the bot's own slots: 0 to 8 are its hotbar. */
    void gives(final Map<Integer, Stack> items) throws Exception {
        this.content(OWN, 36, items);
    }

    private void content(final int id, final int size, final Map<Integer, Stack> items) throws Exception {
        this.from(ClientboundBedrockPackets.INVENTORY_CONTENT, packet -> {
            BedrockTypes.UNSIGNED_VAR_INT.write(packet, id);
            BedrockTypes.UNSIGNED_VAR_INT.write(packet, size);
            for (int slot = 0; slot < size; slot++) {
                item(packet, items.get(slot));
            }
            BedrockTypes.FULL_CONTAINER_NAME.write(packet, FullContainerName.EMPTY);
            item(packet, null);
        });
    }

    void menuSlot(final int slot, final Stack item) throws Exception {
        this.slot(MENU, slot, item);
    }

    void ownSlot(final int slot, final Stack item) throws Exception {
        this.slot(OWN, slot, item);
    }

    void cursor(final Stack item) throws Exception {
        this.slot(this.session.inventory().getHudContainer().containerId(), 0, item);
    }

    void slot(final int id, final int slot, final Stack item) throws Exception {
        this.from(ClientboundBedrockPackets.INVENTORY_SLOT, packet -> {
            BedrockTypes.UNSIGNED_VAR_INT.write(packet, id);
            BedrockTypes.UNSIGNED_VAR_INT.write(packet, slot);
            packet.writeBoolean(false).writeBoolean(false); // neither a container's name nor what it lies in
            item(packet, item);
        });
    }

    /** Geyser's own word on a request. */
    void accepts(final int request) throws Exception {
        this.responds(request, 0);
    }

    void refuses(final int request) throws Exception {
        this.responds(request, 1);
    }

    private void responds(final int request, final int result) throws Exception {
        this.from(ClientboundBedrockPackets.ITEM_STACK_RESPONSE, packet -> {
            BedrockTypes.UNSIGNED_VAR_INT.write(packet, 1);
            packet.writeByte(result);
            BedrockTypes.VAR_INT.write(packet, request);
            packet.writeBoolean(false);
        });
    }

    void closes() throws Exception {
        this.closes(ContainerType.CONTAINER);
    }

    /** Its yes to a request, with the new number of one stack that the request touched. */
    void names(final int request, final ContainerEnumName container, final int slot, final int count, final int number) throws Exception {
        this.from(ClientboundBedrockPackets.ITEM_STACK_RESPONSE, packet -> {
            BedrockTypes.UNSIGNED_VAR_INT.write(packet, 1);
            packet.writeByte(0);
            BedrockTypes.VAR_INT.write(packet, request);
            packet.writeBoolean(true);
            BedrockTypes.UNSIGNED_VAR_INT.write(packet, 1);
            BedrockTypes.FULL_CONTAINER_NAME.write(packet, new FullContainerName(container, null));
            BedrockTypes.UNSIGNED_VAR_INT.write(packet, 1);
            packet.writeByte(slot).writeByte(slot).writeByte(count).writeBoolean(true);
            BedrockTypes.VAR_INT.write(packet, number);
            Game.string(packet, "");
            packet.writeBoolean(false);
            BedrockTypes.VAR_INT.write(packet, 0);
        });
    }

    /** It closes a window of a kind that isn't open. */
    void closesAnother() throws Exception {
        this.closes(ContainerType.ANVIL);
    }

    private void closes(final ContainerType kind) throws Exception {
        this.from(ClientboundBedrockPackets.CONTAINER_CLOSE, packet -> packet.writeByte(MENU).writeByte(kind.getValue()).writeBoolean(true));
    }

    /** What Geyser sends back for the bot's own close. */
    void hasClosed() throws Exception {
        this.from(ClientboundBedrockPackets.CONTAINER_CLOSE, packet -> packet.writeByte(MENU).writeByte(ContainerType.NONE.getValue()).writeBoolean(false));
    }

    void statistics() throws Exception {
        this.from(ClientboundBedrockPackets.MODAL_FORM_REQUEST, packet -> {
            BedrockTypes.UNSIGNED_VAR_INT.write(packet, 1);
            Game.string(packet, "{\"type\":\"form\",\"title\":\"\",\"content\":\"\",\"buttons\":["
                + "{\"text\":\"\",\"image\":{\"type\":\"path\",\"data\":\"textures/ui/World\"}},"
                + "{\"text\":\"\",\"image\":{\"type\":\"path\",\"data\":\"textures/items/iron_pickaxe\"}},"
                + "{\"text\":\"\",\"image\":{\"type\":\"path\",\"data\":\"textures/ui/wither_heart_flash\"}}]}");
        });
    }

    /** The bot is put into another kind of world: 0, 1 or 2. */
    void moves(final int world) throws Exception {
        this.from(ClientboundBedrockPackets.CHANGE_DIMENSION, packet -> {
            BedrockTypes.VAR_INT.write(packet, world);
            packet.writeFloatLE(0).writeFloatLE(64).writeFloatLE(0);
            packet.writeBoolean(false).writeBoolean(false); // neither a respawn nor a loading screen's number
        });
    }

    /** Any packet of a server's. What ViaBedrock makes of it goes on to the bot. */
    PacketWrapper from(final ClientboundBedrockPackets kind, final Consumer<ByteBuf> content) throws Exception {
        final PacketWrapper packet = Game.from(this.user, kind, content);
        this.drain();
        if (!packet.isCancelled() && kind != ClientboundBedrockPackets.CHUNK_RADIUS_UPDATED) {
            this.told.add(String.valueOf(packet.getPacketType()));
        }
        return packet;
    }

    private static void item(final ByteBuf to, final Stack item) {
        to.writeShortLE(item == null ? 0 : item.kind());
        to.writeShortLE(item == null ? 0 : item.count());
        BedrockTypes.UNSIGNED_VAR_INT.write(to, 0); // its data
        to.writeBoolean(item != null && item.number() != 0);
        if (item != null && item.number() != 0) {
            BedrockTypes.VAR_INT.write(to, item.number());
        }
        BedrockTypes.UNSIGNED_VAR_INT.write(to, 0); // its block
        BedrockTypes.UNSIGNED_VAR_INT.write(to, 2);
        to.writeShortLE(0); // no tag
    }

    // --- The bot ----------------------------------------------------------------------------------

    /** A click, what the bot expects in the slots it changes, and on the cursor. */
    void clicks(final int slot, final int button, final int mode, final Map<Integer, Stack> expected, final Stack carried) throws Exception {
        this.says(ServerboundPackets26_3.CONTAINER_CLICK, packet -> {
            packet.write(Types.VAR_INT, MENU);
            packet.write(Types.VAR_INT, 1);
            packet.write(Types.SHORT, (short) slot);
            packet.write(Types.BYTE, (byte) button);
            packet.write(Types.VAR_INT, mode);
            packet.write(Types.VAR_INT, expected.size());
            new TreeMap<>(expected).forEach((at, item) -> {
                packet.write(Types.SHORT, (short) (int) at);
                packet.write(Types.HASHED_ITEM, hashed(item));
            });
            packet.write(Types.HASHED_ITEM, hashed(carried));
        });
    }

    /** A left-click that takes the whole stack, or puts it down. */
    void takes(final int slot, final Stack item) throws Exception {
        this.clicks(slot, 0, 0, Map.of(slot, NOTHING), item);
    }

    void puts(final int slot, final Stack item) throws Exception {
        this.clicks(slot, 0, 0, Map.of(slot, item), NOTHING);
    }

    /** A shift-click, and where the bot sees the stack go. */
    void shifts(final int from, final int to, final Stack item) throws Exception {
        this.clicks(from, 0, 1, Map.of(from, NOTHING, to, item), NOTHING);
    }

    static final Stack NOTHING = new Stack(0, 0, 0);

    private static HashedItem hashed(final Stack item) {
        return item.count() == 0 ? HashedStructuredItem.empty()
            : new HashedStructuredItem(BedrockProtocol.MAPPINGS.getJavaItems().get(KINDS.get(item.kind())), item.count());
    }

    /** The question behind each act of the bot's. */
    void asks() throws Exception {
        this.says(ServerboundPackets26_3.CLIENT_COMMAND, packet -> packet.write(Types.VAR_INT, 1));
    }

    void leaves() throws Exception {
        this.says(ServerboundPackets26_3.CONTAINER_CLOSE, packet -> packet.write(Types.VAR_INT, MENU));
    }

    void selects(final int slot) throws Exception {
        this.says(ServerboundPackets26_3.SET_CARRIED_ITEM, packet -> packet.write(Types.SHORT, (short) slot));
    }

    void line(final String command) throws Exception {
        this.says(ServerboundPackets26_3.CHAT_COMMAND, packet -> packet.write(Types.STRING, command));
    }

    void drops(final PlayerActionAction key) throws Exception {
        this.says(ServerboundPackets26_3.PLAYER_ACTION, packet -> {
            packet.write(Types.VAR_INT, key.ordinal());
            packet.write(Types.BLOCK_POSITION1_14, new BlockPosition(0, 0, 0));
            packet.write(Types.UNSIGNED_BYTE, (short) 0);
            packet.write(Types.VAR_INT, 0);
        });
    }

    /** What the agent tells the plugin. */
    void tells(final String message) throws Exception {
        this.says(ServerboundPackets26_3.CUSTOM_PAYLOAD, packet -> {
            packet.write(Types.STRING, Talk.CHANNEL);
            packet.write(Types.SERVERBOUND_CUSTOM_PAYLOAD_DATA, HexFormat.of().parseHex(message));
        });
    }

    private void says(final ServerboundPackets26_3 kind, final Consumer<PacketWrapper> content) throws Exception {
        final PacketWrapper packet = PacketWrapper.create(kind, this.user);
        content.accept(packet);
        packet.resetReader();
        try {
            Game.protocol().transform(Direction.SERVERBOUND, State.PLAY, packet);
        } catch (final CancelException dropped) {
            packet.cancel();
        }
        this.drain();
        if (!packet.isCancelled()) {
            this.sent.add(packet.getPacketType() == ServerboundBedrockPackets.COMMAND_REQUEST ? packet.get(BedrockTypes.STRING, 0) : String.valueOf(packet.getPacketType()));
        }
    }

    // --- What came of it --------------------------------------------------------------------------

    /** What went to the server since the last look. */
    List<String> sent() {
        this.drain();
        final List<String> sent = List.copyOf(this.sent);
        this.sent.clear();
        return sent;
    }

    /** What the bot heard since the last look. */
    List<String> told() {
        this.drain();
        final List<String> told = List.copyOf(this.told);
        this.told.clear();
        return told;
    }

    /** What the plugin takes the open menu to hold: "0:64#100 30:5#101 cursor:1#102", with each stack's number. */
    String held() {
        final Menu menu = this.session.menu();
        final List<String> held = new ArrayList<>();
        for (int slot = 0; slot < menu.slots() + Screens.OWN; slot++) {
            held(held, String.valueOf(slot), Screens.place(this.session.inventory(), menu, slot).item());
        }
        held(held, "cursor", menu.cursor.getItem(0));
        return String.join(" ", held);
    }

    private static void held(final List<String> held, final String name, final BedrockItem item) {
        if (!item.isEmpty()) {
            held.add(name + ":" + item.amount() + "#" + item.netId());
        }
    }

    /** How many of the bot's questions were answered since the last look. */
    int answers() {
        return (int) this.told().stream().filter("answer"::equals).count();
    }

    private void drain() {
        for (ByteBuf packet; (packet = Game.toServer(this.user)) != null;) {
            final ServerboundBedrockPackets kind = ServerboundBedrockPackets.getPacket(Types.VAR_INT.readPrimitive(packet));
            switch (kind) {
                case REQUEST_CHUNK_RADIUS -> {
                    this.asked = BedrockTypes.VAR_INT.read(packet);
                    this.sent.add("asks for " + this.asked);
                }
                case COMMAND_REQUEST -> this.sent.add(BedrockTypes.STRING.read(packet));
                case ITEM_STACK_REQUEST -> this.sent.add(request(packet));
                case INVENTORY_TRANSACTION -> this.sent.add("drops");
                case MODAL_FORM_RESPONSE -> this.sent.add("closes the form");
                case CONTAINER_CLOSE -> this.sent.add("closes " + packet.readByte());
                case MOB_EQUIPMENT, INTERACT, LOADING_SCREEN -> {
                    // ViaBedrock's own, beside what the plugin does.
                }
                default -> this.sent.add(kind.name());
            }
        }
        for (ByteBuf packet; (packet = Game.toBot(this.user)) != null;) {
            final ClientboundPackets26_4 kind = ClientboundPackets26_4.values()[Types.VAR_INT.readPrimitive(packet)];
            switch (kind) {
                case AWARD_STATS -> this.told.add("answer");
                case CONTAINER_SET_CONTENT -> this.told.add(content(packet));
                case CONTAINER_SET_SLOT -> {
                    Types.VAR_INT.readPrimitive(packet);
                    Types.VAR_INT.readPrimitive(packet);
                    this.told.add("slot " + packet.readShort() + ":" + count(VersionedTypes.V26_4.item.read(packet)));
                }
                case SET_CURSOR_ITEM -> this.told.add("cursor:" + count(VersionedTypes.V26_4.item.read(packet)));
                case CUSTOM_PAYLOAD -> {
                    if (Types.STRING.read(packet).equals(Talk.CHANNEL)) {
                        final byte[] message = new byte[packet.readableBytes()];
                        packet.readBytes(message);
                        this.told.add("tells " + HexFormat.of().formatHex(message));
                    }
                }
                default -> this.told.add(kind.name());
            }
        }
    }

    /** "-3: take 64 menu 0 > cursor 0", and a comma between two actions. */
    private static String request(final ByteBuf packet) {
        BedrockTypes.UNSIGNED_VAR_INT.read(packet); // requests
        final int number = BedrockTypes.VAR_INT.read(packet);
        final List<String> actions = new ArrayList<>();
        for (int left = BedrockTypes.UNSIGNED_VAR_INT.read(packet); left > 0; left--) {
            BedrockTypes.UNSIGNED_VAR_INT.read(packet);
            final int action = packet.readByte();
            final String count = action == 2 ? "" : " " + packet.readByte();
            final String from = place(packet);
            actions.add(List.of("take", "put", "swap", "drop").get(action) + count + " " + from + (action == 3 ? "" : " > " + place(packet)));
            if (action == 3) {
                packet.readBoolean();
            }
        }
        return number + ": " + String.join(", ", actions);
    }

    private static String place(final ByteBuf packet) {
        final String name = switch (BedrockTypes.FULL_CONTAINER_NAME.read(packet).name()) {
            case LevelEntityContainer -> "menu ";
            case CursorContainer -> "cursor ";
            case HotbarContainer, InventoryContainer -> "own ";
            default -> "? ";
        };
        final int slot = packet.readByte();
        packet.readIntLE(); // the stack's number
        return name + slot;
    }

    /** "all 0:64 30:5 cursor:1", without what's empty. */
    private static String content(final ByteBuf packet) {
        Types.VAR_INT.readPrimitive(packet);
        Types.VAR_INT.readPrimitive(packet);
        final StringBuilder all = new StringBuilder("all");
        final Item[] items = VersionedTypes.V26_4.itemArray.read(packet);
        for (int slot = 0; slot < items.length; slot++) {
            all.append(items[slot].isEmpty() ? "" : " " + slot + ":" + items[slot].amount());
        }
        final Item cursor = VersionedTypes.V26_4.item.read(packet);
        return all.append(cursor.isEmpty() ? "" : " cursor:" + cursor.amount()).toString();
    }

    private static int count(final Item item) {
        return item.isEmpty() ? 0 : item.amount();
    }
}
