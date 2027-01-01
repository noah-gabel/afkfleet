package afkfleet.translator;

import java.util.ArrayList;
import java.util.List;
import java.util.Set;
import java.util.function.Supplier;

import com.viaversion.nbt.tag.CompoundTag;
import com.viaversion.nbt.tag.ListTag;
import com.viaversion.nbt.tag.StringTag;
import com.viaversion.nbt.tag.Tag;
import com.viaversion.viaversion.api.connection.UserConnection;
import com.viaversion.viaversion.api.minecraft.BlockPosition;
import com.viaversion.viaversion.api.minecraft.data.StructuredDataKey;
import com.viaversion.viaversion.api.minecraft.item.HashedItem;
import com.viaversion.viaversion.api.minecraft.item.Item;
import com.viaversion.viaversion.api.minecraft.item.data.PotionContents;
import com.viaversion.viaversion.api.minecraft.item.data.PotionEffect;
import com.viaversion.viaversion.api.protocol.packet.PacketWrapper;
import com.viaversion.viaversion.api.protocol.remapper.PacketHandler;
import com.viaversion.viaversion.api.type.Type;
import com.viaversion.viaversion.api.type.Types;
import com.viaversion.viaversion.api.type.types.version.VersionedTypes;
import com.viaversion.viaversion.libs.mcstructs.text.TextComponent;
import com.viaversion.viaversion.protocols.v26_3to26_4.packet.ClientboundPackets26_4;
import io.netty.buffer.ByteBuf;
import net.raphimc.viabedrock.api.model.container.Container;
import net.raphimc.viabedrock.api.util.PacketFactory;
import net.raphimc.viabedrock.api.util.TextUtil;
import net.raphimc.viabedrock.protocol.BedrockProtocol;
import net.raphimc.viabedrock.protocol.data.enums.bedrock.generated.ContainerEnumName;
import net.raphimc.viabedrock.protocol.data.enums.bedrock.generated.ContainerType;
import net.raphimc.viabedrock.protocol.model.BedrockItem;
import net.raphimc.viabedrock.protocol.model.FullContainerName;
import net.raphimc.viabedrock.protocol.rewriter.ItemRewriter;
import net.raphimc.viabedrock.protocol.storage.ChunkTracker;
import net.raphimc.viabedrock.protocol.storage.InventoryTracker;
import net.raphimc.viabedrock.protocol.types.BedrockTypes;
import net.raphimc.viabedrock.protocol.types.array.ArrayType;
import net.raphimc.viabedrock.protocol.types.primitive.UnsignedVarIntType;

/** What the bot sees of a menu: the server's own rows, and the bot's 36 slots behind them. */
final class Screens {
    static final int OWN = 36;
    static final int CURSOR = -1;
    /** In the bot's own inventory on Java the armour, the crafting and its result come first. */
    private static final int BEHIND_ARMOUR = 9;
    /** An item's lines, at most: a Java server sends no more. */
    private static final int LINES = 256;

    /** Bedrock's number of each potion, in the order of Java's (Geyser's `Potion` lists the pairs). */
    private static final int[] POTIONS = {0, 1, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 42, 37, 38, 39,
        19, 20, 21, 22, 23, 24, 25, 26, 27, 28, 29, 30, 31, 32, 33, 34, 35, 2, 40, 41, 43, 44, 45, 46};

    /** How many items a list has: each of them takes a byte at least, so never more than the bytes that are left. */
    private static final Type<Integer> COUNT = new UnsignedVarIntType() {
        @Override
        public Integer read(final ByteBuf from) {
            final int count = this.readPrimitive(from);
            if (count < 0 || count > from.readableBytes()) {
                throw new IllegalArgumentException("more items than there are");
            }
            return count;
        }
    };

    private Screens() {
    }

    /** A slot, in the container it belongs to and by the name a request gives it. */
    record Place(Container container, int slot, ContainerEnumName name) {
        BedrockItem item() {
            return this.container.getItem(this.slot);
        }
    }

    static Place cursor(final Menu menu) {
        return new Place(menu.cursor, 0, ContainerEnumName.CursorContainer);
    }

    /** The bot's slot number in an open menu. */
    static Place place(final InventoryTracker inventory, final Menu menu, final int slot) {
        return slot < menu.slots() ? new Place(menu, slot, ContainerEnumName.LevelEntityContainer) : own(inventory, slot - menu.slots());
    }

    /** One of the bot's own 36, as Java counts them: the hotbar comes last. */
    static Place own(final InventoryTracker inventory, final int slot) {
        return slot < 27
                ? new Place(inventory.getInventoryContainer(), slot + 9, ContainerEnumName.InventoryContainer)
                : new Place(inventory.getInventoryContainer(), slot - 27, ContainerEnumName.HotbarContainer);
    }

    /** All that the bot sees: the menu's slots if there's one, its own behind them, and the menu's cursor. */
    private static List<Place> places(final Session session) {
        final Menu menu = session.menu();
        final List<Place> places = new ArrayList<>();
        for (int slot = 0; menu != null && slot < menu.slots(); slot++) {
            places.add(place(session.inventory(), menu, slot));
        }
        for (int slot = 0; slot < OWN; slot++) {
            places.add(own(session.inventory(), slot));
        }
        if (menu != null) {
            places.add(cursor(menu));
        }
        return places;
    }

    /**
     * Whatever changes the slots: the server's word, or Geyser's answer to a request. What isn't as the bot was told by
     * then is noted ({@link Session#changed}), or told at once if there's no menu.
     */
    static <T> T changes(final Session session, final Supplier<T> what) {
        final Menu menu = session.menu();
        final List<Place> places = places(session);
        final List<BedrockItem> before = places.stream().map(Place::item).toList();
        final T result = what.get();
        for (int shown = 0; shown < places.size(); shown++) {
            final Place place = places.get(shown);
            if (Requests.same(before.get(shown), place.item())) {
                continue;
            }
            if (menu == null) {
                one(session, 0, BEHIND_ARMOUR + shown, session.revision, place);
                continue;
            }
            if (menu.rows > 0) {
                session.changed.add(shown == places.size() - 1 ? CURSOR : shown);
            }
            session.own |= place.container() == session.inventory().getInventoryContainer();
        }
        return result;
    }

    /** The server's word on a container's slots, from this one on. */
    private static void says(final Session session, final Container container, final int first, final BedrockItem... items) {
        changes(session, () -> {
            for (int item = 0; item < items.length; item++) {
                session.requests.says(container, first + item, items[item]);
            }
            session.requests.lay();
            return null;
        });
    }

    /**
     * A chest is kept back until its first content comes: only that tells how many rows there are. Every other
     * window is closed again and told to the agent, but for the bot's own inventory, which the server may open.
     */
    static PacketHandler open(final PacketHandler before) {
        return wrapper -> {
            final byte id = wrapper.passthrough(Types.BYTE);
            final ContainerType type = ContainerType.getByValue(wrapper.passthrough(Types.BYTE));
            final BlockPosition position = wrapper.passthrough(BedrockTypes.BLOCK_POSITION);
            final Session session = Session.of(wrapper.user());
            final InventoryTracker inventory = session.inventory();
            if (type != null && type != ContainerType.CONTAINER && type != ContainerType.INVENTORY && !inventory.isAnyScreenOpen()) {
                wrapper.cancel();
                PacketFactory.sendBedrockContainerClose(session.user, id, ContainerType.NONE);
                Talk.closed(session.user, type);
                return;
            }
            if (type != ContainerType.CONTAINER) {
                wrapper.resetReader();
                before.handle(wrapper);
                return;
            }
            wrapper.cancel();
            if (inventory.isContainerOpen()) {
                // As a Bedrock client says it: Geyser takes -1 for "not now" and opens it again.
                PacketFactory.sendBedrockContainerClose(session.user, (byte) -1, ContainerType.NONE);
                return;
            }
            final var block = session.user.get(ChunkTracker.class).getBlockEntity(position);
            final CompoundTag tag = block == null ? null : (CompoundTag) block.tag();
            final boolean pair = tag != null && tag.get("pairx") != null;
            inventory.setCurrentContainer(new Menu(session.user, id, title(tag), position, pair ? 54 : 27));
            session.newScreen();
            session.answers.screenChanged();
        };
    }

    /** What the server wrote on the chest. */
    static TextComponent title(final CompoundTag chest) {
        final Tag name = chest == null ? null : chest.get("CustomName");
        return Words.coloured(name == null ? "" : String.valueOf(name.getValue()));
    }

    /** What Geyser sends back for the bot's own close isn't a close of the server's. */
    static PacketHandler close(final PacketHandler before) {
        return wrapper -> {
            wrapper.passthrough(Types.BYTE);
            wrapper.passthrough(Types.BYTE);
            final boolean servers = wrapper.passthrough(Types.BOOLEAN);
            final Menu menu = Session.of(wrapper.user()).menu();
            final boolean unseen = menu != null && menu.rows == 0;
            final boolean held = Session.of(wrapper.user()).answers.held();
            wrapper.resetReader();
            before.handle(wrapper);
            if (!servers || unseen) {
                wrapper.cancel();
            }
            if (menu != null && Session.of(wrapper.user()).menu() != menu) {
                over(Session.of(wrapper.user()), held);
            }
        };
    }

    /** The open menu is closed, and not by the bot. */
    private static void over(final Session session, final boolean held) {
        session.answers.menuClosed(held);
        session.later(0, () -> {
            if (session.own && session.menu() == null && !session.answers.keepsBack()) {
                all(session); // or else with the answer that is still to come
            }
        });
    }

    static PacketHandler content(final PacketHandler before) {
        return wrapper -> {
            final Session session = Session.of(wrapper.user());
            final ItemRewriter rewriter = session.user.get(ItemRewriter.class);
            final int id = wrapper.passthrough(BedrockTypes.UNSIGNED_VAR_INT);
            // ViaBedrock gets the same list, already read.
            final BedrockItem[] items = wrapper.passthrough(new ArrayType<>(rewriter.newItemType(), COUNT));
            final InventoryTracker inventory = session.inventory();
            final Menu menu = session.menu();
            final boolean own = (byte) id == inventory.getInventoryContainer().containerId();
            if (own && items.length != OWN) {
                throw new IllegalArgumentException("not the bot's slots"); // and nobody would know what it has
            }
            if (own && menu != null) {
                wrapper.cancel();
                says(session, inventory.getInventoryContainer(), 0, items);
                // Geyser sends the menu's own content next; if it doesn't, the bot gets both now.
                session.later(20, () -> {
                    if (!session.changed.isEmpty() && session.menu() == menu && !session.answers.keepsBack()) {
                        whole(session, menu);
                    }
                });
            } else if (menu != null && (byte) id == menu.containerId()) {
                wrapper.cancel();
                if (items.length != menu.size()) {
                    shut(session, menu);
                    return;
                }
                final boolean first = menu.rows == 0;
                if (first) {
                    menu.rows = rows(items);
                    session.requests.opens(menu);
                }
                says(session, menu, 0, items);
                show(session, menu, first);
                session.answers.menuCame();
            } else if (own && session.requests.kept() > 0) {
                wrapper.cancel(); // the menu is gone, and Geyser still has to answer for clicks in it
                says(session, inventory.getInventoryContainer(), 0, items);
                all(session);
            } else {
                wrapper.resetReader();
                before.handle(wrapper);
                if (menu != null) {
                    // The armour or the offhand, for which ViaBedrock sends the bot all of its own slots.
                    // In a batch they're older than what the bot knows. It hears of them once the menu is closed.
                    wrapper.cancel();
                    session.own = true;
                }
            }
        };
    }

    /** The server's content doesn't fit its window, so nobody knows what is in it: it's closed on both sides. */
    private static void shut(final Session session, final Menu menu) {
        final boolean held = session.answers.held();
        session.inventory().markPendingClose(menu);
        if (menu.rows > 0) {
            PacketFactory.sendJavaContainerClose(session.user, menu.javaContainerId());
        } else {
            Talk.closed(session.user, menu.type());
        }
        PacketFactory.sendBedrockContainerClose(session.user, menu.containerId(), ContainerType.NONE);
        over(session, held);
    }

    /**
     * While an answer is still to come, what the server shows is kept back and told with it
     * ({@link #settle}): only then is it known whether it's what the bot expects, or a "no".
     */
    private static void show(final Session session, final Menu menu, final boolean first) {
        if (first) {
            final PacketWrapper open = PacketWrapper.create(ClientboundPackets26_4.OPEN_SCREEN, session.user);
            open.write(Types.VAR_INT, (int) menu.javaContainerId());
            open.write(Types.VAR_INT, menu.rows - 1); // Java's first six menu types: one to six rows
            open.write(Types.TAG, TextUtil.textComponentToNbt(menu.title()));
            open.send(BedrockProtocol.class);
        } else if (session.answers.keepsBack()) {
            return;
        }
        whole(session, menu);
    }

    /**
     * How many rows the server's menu has. Geyser fills up what its chest has too many, always whole
     * rows and always one item, and that item alone has no stack number of its own: every item the
     * server put there has one, so nothing a server shows can be taken for it.
     */
    private static int rows(final BedrockItem[] items) {
        int slots = items.length;
        while (slots > 9 && !items[slots - 1].isEmpty() && items[slots - 1].netId() == null) {
            slots--;
        }
        return (slots + 8) / 9;
    }

    static PacketHandler slot(final PacketHandler before) {
        return wrapper -> {
            final Session session = Session.of(wrapper.user());
            final ItemRewriter rewriter = session.user.get(ItemRewriter.class);
            final int id = wrapper.passthrough(BedrockTypes.UNSIGNED_VAR_INT);
            final int slot = wrapper.passthrough(BedrockTypes.UNSIGNED_VAR_INT);
            final FullContainerName name = wrapper.passthrough(BedrockTypes.OPTIONAL_FULL_CONTAINER_NAME);
            final BedrockItem storage = wrapper.passthrough(rewriter.optionalNewItemType());
            final BedrockItem item = wrapper.passthrough(rewriter.newItemType());
            final InventoryTracker inventory = session.inventory();
            final Container container = inventory.getContainerClientbound((byte) id, name, storage);
            final Menu menu = session.menu();
            final boolean own = container == inventory.getInventoryContainer();
            if (menu != null && container == menu || own && (menu != null || session.requests.kept() > 0)) {
                wrapper.cancel();
                if (slot < 0 || slot >= container.size()) {
                    return;
                }
                says(session, container, slot, item);
                if (menu != null && menu.rows > 0 && (own || slot < menu.slots())) {
                    tell(session, menu, own ? menu.slots() + (slot < 9 ? slot + 27 : slot - 9) : slot);
                    session.answers.menuCame();
                }
                return;
            }
            if (menu != null && container == inventory.getHudContainer() && slot == 0) {
                wrapper.cancel();
                says(session, menu.cursor, 0, item);
                if (menu.rows > 0) {
                    tell(session, menu, CURSOR);
                }
                session.answers.cursorCame();
                if (session.batch != null) {
                    session.batch.look();
                }
                return;
            }
            wrapper.resetReader();
            before.handle(wrapper);
        };
    }

    /**
     * Tells the bot of the slot that the server named, if it may hear of it now and doesn't know it. The cursor's own
     * packet has no number, so nobody could say whether a click was made before it: the whole content goes instead. But
     * where the bot's question is held no click reads "ok" any more, and everything is told as it comes.
     */
    private static void tell(final Session session, final Menu menu, final int shown) {
        if (session.answers.held()) {
            if (shown == CURSOR) {
                session.tells(CURSOR);
                final PacketWrapper out = PacketWrapper.create(ClientboundPackets26_4.SET_CURSOR_ITEM, session.user);
                out.write(VersionedTypes.V26_4.item, item(session.user, menu.cursor, 0));
                out.send(BedrockProtocol.class);
            } else {
                one(session, menu, shown);
            }
        } else if (!session.changed.isEmpty() && !session.answers.keepsBack()) {
            if (shown != CURSOR && session.changed.equals(Set.of(shown))) {
                one(session, menu, shown);
            } else {
                whole(session, menu);
            }
        }
    }

    /** One slot of the hotbar as it is, with a menu open or without. */
    static void hand(final Session session, final int slot) {
        final Menu menu = session.menu();
        if (menu != null && menu.rows > 0) {
            one(session, menu, menu.slots() + 27 + slot);
        } else {
            one(session, 0, BEHIND_ARMOUR + 27 + slot, session.revision, own(session.inventory(), 27 + slot));
        }
    }

    private static void one(final Session session, final Menu menu, final int shown) {
        one(session, menu.javaContainerId(), shown, session.tells(shown), place(session.inventory(), menu, shown));
    }

    private static void one(final Session session, final int window, final int shown, final int number, final Place place) {
        final PacketWrapper out = PacketWrapper.create(ClientboundPackets26_4.CONTAINER_SET_SLOT, session.user);
        out.write(Types.VAR_INT, window);
        out.write(Types.VAR_INT, number);
        out.write(Types.SHORT, (short) shown);
        out.write(VersionedTypes.V26_4.item, item(session.user, place.container(), place.slot()));
        out.send(BedrockProtocol.class);
    }

    /** All that the bot may not have heard of: the menu's whole content, or without a menu that of its own inventory. */
    static void all(final Session session) {
        final Menu menu = session.menu();
        if (menu == null) {
            session.own = false;
            PacketFactory.sendJavaContainerSetContent(session.user, session.inventory().getInventoryContainer());
        } else if (menu.rows > 0) {
            whole(session, menu);
        }
    }

    /** A menu's own slots, the bot's 36 behind them and the cursor, as a Java server sends them. */
    private static void whole(final Session session, final Menu menu) {
        final InventoryTracker inventory = session.inventory();
        final Item[] items = new Item[menu.slots() + OWN];
        for (int index = 0; index < items.length; index++) {
            final Place place = place(inventory, menu, index);
            items[index] = item(session.user, place.container(), place.slot());
        }
        final PacketWrapper out = PacketWrapper.create(ClientboundPackets26_4.CONTAINER_SET_CONTENT, session.user);
        out.write(Types.VAR_INT, (int) menu.javaContainerId());
        out.write(Types.VAR_INT, session.tells());
        out.write(VersionedTypes.V26_4.itemArray, items);
        out.write(VersionedTypes.V26_4.item, item(session.user, menu.cursor, 0));
        out.send(BedrockProtocol.class);
    }

    /**
     * Before the answer to the bot's question number `ask`, behind `behind` acts: a click that never
     * reached the server, that ended otherwise than the bot expects, or that the bot made before it heard what it was
     * told of the slot, is told by the menu's whole content, which is how a Java server says no. What the bot expects of
     * a later click waits for that one's own question. Gives whether there is more to tell behind the answer: what else
     * the server changed, and what the bot has after a click in a menu that is gone.
     */
    static boolean settle(final Session session, final int behind, final int ask) {
        final Menu menu = session.menu();
        if (menu == null || menu.rows == 0) {
            final boolean more = menu == null && (session.own || !session.expected.isEmpty());
            session.newScreen();
            return more;
        }
        boolean met = !session.refused(behind);
        for (final var left = session.expected.entrySet().iterator(); left.hasNext();) {
            final var expected = left.next();
            if (expected.getValue().ask() <= ask) {
                final int slot = expected.getKey();
                final Place place = slot == CURSOR ? cursor(menu) : place(session.inventory(), menu, slot);
                met &= !session.crossed(slot, expected.getValue()) && same(expected.getValue().item(), item(session.user, place.container(), place.slot()));
                session.changed.remove(slot);
                left.remove();
            }
        }
        if (!met) {
            whole(session, menu);
        }
        return !session.changed.isEmpty();
    }

    private static boolean same(final HashedItem expected, final Item item) {
        final boolean none = expected == null || expected.isEmpty();
        return none ? item.isEmpty() : expected.identifier() == item.identifier() && expected.amount() == item.amount();
    }

    /** ViaBedrock's item, and what it leaves out: the lore, and which potion it is. */
    private static Item item(final UserConnection user, final Container container, final int slot) {
        final Item item = container.getJavaItem(slot);
        final BedrockItem bedrock = container.getItem(slot);
        if (bedrock.isEmpty()) {
            return item;
        }
        words(item, bedrock.tag());
        final String id = user.get(ItemRewriter.class).getItems().inverse().get(bedrock.identifier());
        if (id != null && id.endsWith("potion")) {
            final int potion = potion(bedrock.data());
            if (potion >= 0) {
                item.dataContainer().set(StructuredDataKey.POTION_CONTENTS1_21_2, new PotionContents(potion, null, new PotionEffect[0]));
            }
        }
        return item;
    }

    /** The server's words on an item: its name, which ViaBedrock has whole, and the lore, which it leaves out. */
    static void words(final Item item, final CompoundTag tag) {
        if (tag == null || !(tag.get("display") instanceof CompoundTag display)) {
            return;
        }
        if (display.get("Name") instanceof StringTag name) {
            item.dataContainer().set(StructuredDataKey.CUSTOM_NAME, TextUtil.textComponentToNbt(Words.coloured(name.getValue())));
        }
        if (display.get("Lore") instanceof ListTag<?> lore) {
            item.dataContainer().set(StructuredDataKey.LORE, lore.stream().limit(LINES)
                    .map(line -> TextUtil.textComponentToNbt(Words.coloured(String.valueOf(line.getValue())))).toArray(Tag[]::new));
        }
    }

    private static int potion(final int bedrock) {
        for (int java = 0; java < POTIONS.length; java++) {
            if (POTIONS[java] == bedrock) {
                return java;
            }
        }
        return -1;
    }
}
