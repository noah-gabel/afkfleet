package s2;

import java.util.ArrayList;
import java.util.List;
import java.util.Objects;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.atomic.AtomicBoolean;

import com.viaversion.nbt.tag.CompoundTag;
import com.viaversion.nbt.tag.ListTag;
import com.viaversion.nbt.tag.Tag;
import com.viaversion.viaversion.api.Via;
import com.viaversion.viaversion.api.connection.StorableObject;
import com.viaversion.viaversion.api.connection.UserConnection;
import com.viaversion.viaversion.api.minecraft.BlockPosition;
import com.viaversion.viaversion.api.minecraft.data.StructuredDataKey;
import com.viaversion.viaversion.api.minecraft.item.Item;
import com.viaversion.viaversion.api.protocol.packet.PacketWrapper;
import com.viaversion.viaversion.api.type.Types;
import com.viaversion.viaversion.api.type.types.version.VersionedTypes;
import com.viaversion.viaversion.protocols.v26_2to26_3.packet.ServerboundPackets26_3;
import com.viaversion.viaversion.protocols.v26_3to26_4.packet.ClientboundPackets26_4;
import net.lenni0451.lambdaevents.EventHandler;
import net.raphimc.viabedrock.api.model.container.ChestContainer;
import net.raphimc.viabedrock.api.model.container.Container;
import net.raphimc.viabedrock.api.util.PacketFactory;
import net.raphimc.viabedrock.api.util.TextUtil;
import net.raphimc.viabedrock.protocol.BedrockProtocol;
import net.raphimc.viabedrock.protocol.ClientboundBedrockPackets;
import net.raphimc.viabedrock.protocol.ServerboundBedrockPackets;
import net.raphimc.viabedrock.protocol.data.enums.bedrock.generated.ContainerEnumName;
import net.raphimc.viabedrock.protocol.data.enums.bedrock.generated.ContainerType;
import net.raphimc.viabedrock.protocol.model.BedrockItem;
import net.raphimc.viabedrock.protocol.model.FullContainerName;
import net.raphimc.viabedrock.protocol.rewriter.ItemRewriter;
import net.raphimc.viabedrock.protocol.storage.ChunkTracker;
import net.raphimc.viabedrock.protocol.storage.InventoryTracker;
import net.raphimc.viabedrock.protocol.types.BedrockTypes;
import net.raphimc.viaproxy.plugins.events.FillPlayerDataEvent;

/**
 * Spike S2, a prototype: what ViaBedrock 0.0.33 leaves out of menus, for chests alone. It answers
 * one question: once a click is translated, do Geyser and Paper carry it out?
 *
 * <ul>
 *   <li>a menu of two chests opens with 54 slots, and every menu shows the bot's own 36 too;
 *   <li>an item in a menu has its lore, which ViaBedrock leaves unread beside the name;
 *   <li>a left click and a shift-click go out as the request a Bedrock client sends for them, each
 *       at once, without waiting for the last one's answer;
 *   <li>the stats request fleet-mc sends behind a click gets its reply once every request is
 *       answered and {@link #SETTLE_MS} have passed. That time is a guess: only Geyser answers a
 *       request, and what the server takes back comes later, with nothing to tell it by.
 * </ul>
 */
public final class Clicks {
    /** Java's menu types of three and of six rows. */
    private static final int ROWS_3 = 2;
    private static final int ROWS_6 = 5;
    private static final int BOTS_SLOTS = 36;
    private static final long SETTLE_MS = 150;

    private final AtomicBoolean on = new AtomicBoolean();

    /** What a connection's clicks need to remember. */
    private static final class State implements StorableObject {
        /** The last content's number: a whole content has a new one. */
        private int revision;
        /** Requests are numbered -1, -3, -5…, as a Bedrock client's are. */
        private int request = 1;
        private int unanswered;
        private int barriers;
    }

    /** A slot as a request names it. */
    private record Place(Container container, int slot, ContainerEnumName name) {
        BedrockItem item() {
            return this.container.getItem(this.slot);
        }
    }

    private record Move(boolean take, int count, Place from, int fromId, Place to, int toId) {}

    /** At the first login: ViaVersion fills a protocol's table when it's first used. */
    @EventHandler
    public void onLogin(final FillPlayerDataEvent event) {
        if (!this.on.compareAndSet(false, true)) {
            return;
        }
        final BedrockProtocol protocol = Via.getManager().getProtocolManager().getProtocol(BedrockProtocol.class);
        protocol.replaceClientbound(ClientboundBedrockPackets.CONTAINER_OPEN, Clicks::open);
        protocol.replaceClientbound(ClientboundBedrockPackets.INVENTORY_CONTENT, Clicks::content);
        protocol.replaceClientbound(ClientboundBedrockPackets.INVENTORY_SLOT, Clicks::slot);
        protocol.registerClientbound(ClientboundBedrockPackets.ITEM_STACK_RESPONSE, null, Clicks::answered, true);
        protocol.replaceServerbound(ServerboundPackets26_3.CONTAINER_CLICK, Clicks::click);
        protocol.replaceServerbound(ServerboundPackets26_3.CLIENT_COMMAND, wrapper -> {
            wrapper.cancel();
            final State state = state(wrapper.user());
            state.barriers++;
            settle(wrapper.user(), state);
        });
        System.out.println("S2: the click prototype is on");
    }

    private static State state(final UserConnection user) {
        if (!user.has(State.class)) {
            user.put(new State());
        }
        return user.get(State.class);
    }

    // --- What the bot sees ----------------------------------------------------------------

    private static void open(final PacketWrapper wrapper) {
        final UserConnection user = wrapper.user();
        final byte id = wrapper.read(Types.BYTE);
        final ContainerType type = ContainerType.getByValue(wrapper.read(Types.BYTE));
        final BlockPosition position = wrapper.read(BedrockTypes.BLOCK_POSITION);
        wrapper.read(BedrockTypes.VAR_LONG); // the entity it belongs to
        final InventoryTracker tracker = user.get(InventoryTracker.class);
        if (type != ContainerType.CONTAINER || tracker.isAnyScreenOpen()) {
            wrapper.cancel();
            PacketFactory.sendBedrockContainerClose(user, id, ContainerType.NONE);
            return;
        }
        final var block = user.get(ChunkTracker.class).getBlockEntity(position);
        final boolean pair = block != null && block.tag().get("pairx") != null;
        final var name = block == null ? null : block.tag().get("CustomName");
        final var title = TextUtil.stringToTextComponent(name == null ? "Chest" : String.valueOf(name.getValue()));
        tracker.setCurrentContainer(new ChestContainer(user, id, title, position, pair ? 54 : 27));
        wrapper.write(Types.VAR_INT, (int) id);
        wrapper.write(Types.VAR_INT, pair ? ROWS_6 : ROWS_3);
        wrapper.write(Types.TAG, TextUtil.textComponentToNbt(title));
    }

    private static void content(final PacketWrapper wrapper) {
        final UserConnection user = wrapper.user();
        final ItemRewriter rewriter = user.get(ItemRewriter.class);
        final int id = wrapper.read(BedrockTypes.UNSIGNED_VAR_INT);
        final BedrockItem[] items = wrapper.read(rewriter.newItemArrayType());
        final FullContainerName name = wrapper.read(BedrockTypes.FULL_CONTAINER_NAME);
        final BedrockItem storage = wrapper.read(rewriter.newItemType());
        final InventoryTracker tracker = user.get(InventoryTracker.class);
        final Container container = tracker.getContainerClientbound((byte) id, name, storage);
        if (container == null || !container.setItems(items)) {
            wrapper.cancel();
        } else if (container instanceof ChestContainer) {
            whole(wrapper, container);
        } else {
            PacketFactory.writeJavaContainerSetContent(wrapper, container);
            if (container == tracker.getInventoryContainer() && tracker.getCurrentContainer() instanceof ChestContainer chest) {
                final PacketWrapper too = PacketWrapper.create(ClientboundPackets26_4.CONTAINER_SET_CONTENT, user);
                whole(too, chest);
                too.send(BedrockProtocol.class);
            }
        }
    }

    /** A menu's own slots and the bot's 36 behind them, as a Java server sends them. */
    private static void whole(final PacketWrapper wrapper, final Container chest) {
        final InventoryTracker tracker = wrapper.user().get(InventoryTracker.class);
        final Item[] items = new Item[chest.size() + BOTS_SLOTS];
        for (int index = 0; index < items.length; index++) {
            final Place place = place(tracker, chest, index);
            items[index] = item(place.container(), place.slot());
        }
        wrapper.write(Types.VAR_INT, (int) chest.javaContainerId());
        wrapper.write(Types.VAR_INT, ++state(wrapper.user()).revision);
        wrapper.write(VersionedTypes.V26_4.itemArray, items);
        wrapper.write(VersionedTypes.V26_4.item, tracker.getHudContainer().getJavaItem(0));
    }

    /** ViaBedrock's item, and the lore. */
    private static Item item(final Container container, final int slot) {
        final Item item = container.getJavaItem(slot);
        final CompoundTag tag = container.getItem(slot).tag();
        if (tag != null && tag.get("display") instanceof CompoundTag display && display.get("Lore") instanceof ListTag<?> lore) {
            final Tag[] lines = new Tag[lore.size()];
            for (int line = 0; line < lines.length; line++) {
                lines[line] = TextUtil.stringToNbt(String.valueOf(lore.get(line).getValue()));
            }
            item.dataContainer().set(StructuredDataKey.LORE, lines);
        }
        return item;
    }

    private static void slot(final PacketWrapper wrapper) {
        final UserConnection user = wrapper.user();
        final ItemRewriter rewriter = user.get(ItemRewriter.class);
        final int id = wrapper.read(BedrockTypes.UNSIGNED_VAR_INT);
        final int slot = wrapper.read(BedrockTypes.UNSIGNED_VAR_INT);
        final FullContainerName name = wrapper.read(BedrockTypes.OPTIONAL_FULL_CONTAINER_NAME);
        final BedrockItem storage = wrapper.read(rewriter.optionalNewItemType());
        final BedrockItem item = wrapper.read(rewriter.newItemType());
        final InventoryTracker tracker = user.get(InventoryTracker.class);
        final Container container = tracker.getContainerClientbound((byte) id, name, storage);
        if (container == null || !container.setItem(slot, item)) {
            wrapper.cancel();
            return;
        }
        if (container.type() == ContainerType.HUD && slot == 0) {
            wrapper.setPacketType(ClientboundPackets26_4.SET_CURSOR_ITEM);
        } else {
            wrapper.write(Types.VAR_INT, (int) container.javaContainerId());
            wrapper.write(Types.VAR_INT, state(user).revision);
            wrapper.write(Types.SHORT, (short) container.javaSlot(slot));
        }
        wrapper.write(VersionedTypes.V26_4.item, item(container, slot));
        if (container == tracker.getInventoryContainer() && tracker.getCurrentContainer() instanceof ChestContainer chest) {
            final PacketWrapper too = PacketWrapper.create(ClientboundPackets26_4.CONTAINER_SET_SLOT, user);
            too.write(Types.VAR_INT, (int) chest.javaContainerId());
            too.write(Types.VAR_INT, state(user).revision);
            too.write(Types.SHORT, (short) (chest.size() + (slot < 9 ? slot + 27 : slot - 9)));
            too.write(VersionedTypes.V26_4.item, item(container, slot));
            too.send(BedrockProtocol.class);
        }
    }

    // --- What the bot does ----------------------------------------------------------------

    private static void click(final PacketWrapper wrapper) {
        wrapper.cancel();
        final UserConnection user = wrapper.user();
        final int id = wrapper.read(Types.VAR_INT);
        wrapper.read(Types.VAR_INT); // the content's number
        final int slot = wrapper.read(Types.SHORT);
        final int button = wrapper.read(Types.BYTE);
        final int mode = wrapper.read(Types.VAR_INT);
        final InventoryTracker tracker = user.get(InventoryTracker.class);
        if (!(tracker.getCurrentContainer() instanceof ChestContainer chest) || chest.javaContainerId() != id
                || slot < 0 || slot >= chest.size() + BOTS_SLOTS || button != 0) {
            return;
        }
        final Place clicked = place(tracker, chest, slot);
        final Place cursor = new Place(tracker.getHudContainer(), 0, ContainerEnumName.CursorContainer);
        final State state = state(user);
        state.request -= 2;
        final List<Move> moves = new ArrayList<>();
        if (mode == 1) {
            quickMove(tracker, chest, slot, clicked, state.request, moves);
        } else if (mode == 0 && cursor.item().isEmpty() && !clicked.item().isEmpty()) {
            move(true, clicked.item().amount(), clicked, cursor, state.request, moves);
        } else if (mode == 0 && !cursor.item().isEmpty() && (clicked.item().isEmpty() || stacks(cursor.item(), clicked.item()))) {
            move(false, cursor.item().amount(), cursor, clicked, state.request, moves);
        }
        if (!moves.isEmpty()) {
            state.unanswered++;
            request(user, state.request, moves);
        }
    }

    private static Place place(final InventoryTracker tracker, final Container chest, final int slot) {
        final int own = slot - chest.size();
        if (own < 0) {
            return new Place(chest, slot, ContainerEnumName.LevelEntityContainer);
        }
        return own < 27
                ? new Place(tracker.getInventoryContainer(), own + 9, ContainerEnumName.InventoryContainer)
                : new Place(tracker.getInventoryContainer(), own - 27, ContainerEnumName.HotbarContainer);
    }

    /** Where Java's shift-click puts a stack: onto the like ones first, then on one empty slot. */
    private static void quickMove(final InventoryTracker tracker, final Container chest, final int slot,
            final Place from, final int request, final List<Move> moves) {
        final List<Place> targets = new ArrayList<>();
        if (slot >= chest.size()) {
            for (int to = 0; to < chest.size(); to++) {
                targets.add(place(tracker, chest, to));
            }
        } else {
            for (int to = chest.size() + BOTS_SLOTS - 1; to >= chest.size(); to--) {
                targets.add(place(tracker, chest, to));
            }
        }
        for (final Place to : targets) {
            if (!from.item().isEmpty() && !to.item().isEmpty() && stacks(from.item(), to.item())) {
                final int room = 64 - to.item().amount();
                if (room > 0) {
                    move(false, Math.min(room, from.item().amount()), from, to, request, moves);
                }
            }
        }
        for (final Place to : targets) {
            if (!from.item().isEmpty() && to.item().isEmpty()) {
                move(false, from.item().amount(), from, to, request, moves);
            }
        }
    }

    /** Blocks alone are put together: how high another item stacks isn't known here. */
    private static boolean stacks(final BedrockItem one, final BedrockItem other) {
        return one.blockRuntimeId() != 0 && one.identifier() == other.identifier() && one.data() == other.data()
                && one.blockRuntimeId() == other.blockRuntimeId() && Objects.equals(one.tag(), other.tag());
    }

    /**
     * One move, and the same in ViaBedrock's own copy, so that the next click starts from it. A
     * stack that a request has touched goes by the request's number until the server names it.
     */
    private static void move(final boolean take, final int count, final Place from, final Place to,
            final int request, final List<Move> moves) {
        final BedrockItem source = from.item();
        final BedrockItem target = to.item();
        moves.add(new Move(take, count, from, netId(source), to, netId(target)));
        to.container().setItem(to.slot(), with(source, (target.isEmpty() ? 0 : target.amount()) + count, request));
        from.container().setItem(from.slot(), with(source, source.amount() - count, request));
    }

    private static int netId(final BedrockItem item) {
        return item.isEmpty() || item.netId() == null ? 0 : item.netId();
    }

    private static BedrockItem with(final BedrockItem item, final int amount, final int netId) {
        return amount <= 0 ? BedrockItem.empty() : new BedrockItem(item.identifier(), item.data(), (byte) amount,
                item.tag(), item.canPlace(), item.canBreak(), item.blockingTicks(), item.blockRuntimeId(), netId);
    }

    private static void request(final UserConnection user, final int request, final List<Move> moves) {
        final PacketWrapper out = PacketWrapper.create(ServerboundBedrockPackets.ITEM_STACK_REQUEST, user);
        out.write(BedrockTypes.UNSIGNED_VAR_INT, 1); // requests
        out.write(BedrockTypes.VAR_INT, request);
        out.write(BedrockTypes.UNSIGNED_VAR_INT, moves.size());
        for (final Move move : moves) {
            final int action = move.take() ? 0 : 1;
            out.write(BedrockTypes.UNSIGNED_VAR_INT, action);
            out.write(Types.BYTE, (byte) action);
            out.write(Types.BYTE, (byte) move.count());
            slot(out, move.from(), move.fromId());
            slot(out, move.to(), move.toId());
        }
        out.write(BedrockTypes.UNSIGNED_VAR_INT, 0); // texts to filter
        out.write(BedrockTypes.INT_LE, -1); // and what they're for
        out.sendToServer(BedrockProtocol.class);
    }

    private static void slot(final PacketWrapper out, final Place place, final int netId) {
        out.write(BedrockTypes.FULL_CONTAINER_NAME, new FullContainerName(place.name(), null));
        out.write(Types.BYTE, (byte) place.slot());
        out.write(BedrockTypes.INT_LE, netId);
    }

    /** One answer a packet, as one request went out in each. What it refuses, Geyser sends anew. */
    private static void answered(final PacketWrapper wrapper) {
        final State state = state(wrapper.user());
        final int answers = wrapper.read(BedrockTypes.UNSIGNED_VAR_INT);
        final int result = wrapper.read(Types.BYTE);
        final int request = wrapper.read(BedrockTypes.VAR_INT);
        wrapper.cancel();
        if (result != 0) {
            System.out.println("S2: request " + request + " was refused, result " + result);
        }
        state.unanswered = Math.max(0, state.unanswered - answers);
        settle(wrapper.user(), state);
    }

    private static void settle(final UserConnection user, final State state) {
        if (state.unanswered > 0 || state.barriers == 0) {
            return;
        }
        final int due = state.barriers;
        state.barriers = 0;
        user.getChannel().eventLoop().schedule(() -> {
            for (int n = 0; n < due; n++) {
                final PacketWrapper stats = PacketWrapper.create(ClientboundPackets26_4.AWARD_STATS, user);
                stats.write(Types.VAR_INT, 0);
                stats.send(BedrockProtocol.class);
            }
        }, SETTLE_MS, TimeUnit.MILLISECONDS);
    }
}
