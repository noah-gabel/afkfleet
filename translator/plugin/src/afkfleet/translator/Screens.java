package afkfleet.translator;

import java.util.Objects;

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
import com.viaversion.viaversion.api.type.Types;
import com.viaversion.viaversion.api.type.types.version.VersionedTypes;
import com.viaversion.viaversion.libs.mcstructs.text.TextComponent;
import com.viaversion.viaversion.protocols.v26_3to26_4.packet.ClientboundPackets26_4;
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

/** What the bot sees of a menu: the server's own rows, and the bot's 36 slots behind them. */
final class Screens {
    static final int OWN = 36;
    static final int CURSOR = -1;
    /** An item's lines, at most: a Java server sends no more. */
    private static final int LINES = 256;

    /** Bedrock's number of each potion, in the order of Java's (Geyser's `Potion` lists the pairs). */
    private static final int[] POTIONS = {0, 1, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 42, 37, 38, 39,
        19, 20, 21, 22, 23, 24, 25, 26, 27, 28, 29, 30, 31, 32, 33, 34, 35, 2, 40, 41, 43, 44, 45, 46};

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
        final int own = slot - menu.slots();
        if (own < 0) {
            return new Place(menu, slot, ContainerEnumName.LevelEntityContainer);
        }
        return own < 27
                ? new Place(inventory.getInventoryContainer(), own + 9, ContainerEnumName.InventoryContainer)
                : new Place(inventory.getInventoryContainer(), own - 27, ContainerEnumName.HotbarContainer);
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
                Session.of(wrapper.user()).answers.menuClosed(held);
            }
        };
    }

    static PacketHandler content(final PacketHandler before) {
        return wrapper -> {
            final Session session = Session.of(wrapper.user());
            final ItemRewriter rewriter = session.user.get(ItemRewriter.class);
            final int id = wrapper.passthrough(BedrockTypes.UNSIGNED_VAR_INT);
            final BedrockItem[] items = wrapper.passthrough(rewriter.newItemArrayType());
            final InventoryTracker inventory = session.inventory();
            final Menu menu = session.menu();
            final boolean own = (byte) id == inventory.getInventoryContainer().containerId();
            if (own && items.length != OWN) {
                throw new IllegalArgumentException("not the bot's slots"); // and nobody would know what it has
            }
            if (own && menu != null) {
                wrapper.cancel();
                final BedrockItem[] mine = inventory.getInventoryContainer().getItems();
                inventory.getInventoryContainer().setItems(items);
                for (int slot = 0; slot < OWN; slot++) {
                    changed(session, menu, mine[slot], items[slot], own(menu, slot));
                }
                // Geyser sends the menu's own content next; if it doesn't, the bot gets both now.
                session.ownDirty = true;
                session.later(20, () -> {
                    if (session.ownDirty && session.menu() == menu && menu.rows > 0 && !session.answers.keepsBack()) {
                        whole(session, menu);
                    }
                });
            } else if (menu != null && (byte) id == menu.containerId()) {
                wrapper.cancel();
                if (items.length != menu.size()) {
                    shut(session, menu);
                    return;
                }
                final BedrockItem[] old = menu.getItems();
                for (int slot = 0; slot < items.length; slot++) {
                    menu.isNow(slot, items[slot]);
                }
                for (int slot = 0; slot < menu.slots(); slot++) {
                    changed(session, menu, old[slot], items[slot], slot);
                }
                show(session, menu, items);
                session.answers.menuCame();
            } else {
                wrapper.resetReader();
                before.handle(wrapper);
                if (menu != null) {
                    // The armour or the offhand, for which ViaBedrock sends the bot all of its own slots.
                    // In a batch they're older than what the bot knows. The menu's close brings them all.
                    wrapper.cancel();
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
        session.answers.menuClosed(held);
    }

    /**
     * While an answer is still to come, what the server shows is kept back and told with it
     * ({@link #settle}): only then is it known whether it's what the bot expects, or a "no".
     */
    private static void changed(final Session session, final Menu menu, final BedrockItem old, final BedrockItem now, final int slot) {
        if (menu.rows > 0 && session.answers.keepsBack() && (old.identifier() != now.identifier() || old.data() != now.data()
                || old.amount() != now.amount() || !Objects.equals(old.tag(), now.tag()))) {
            session.changed.add(slot);
        }
    }

    /** The bot's number for one of its own slots, in an open menu. */
    private static int own(final Menu menu, final int slot) {
        return menu.slots() + (slot < 9 ? slot + 27 : slot - 9);
    }

    private static void show(final Session session, final Menu menu, final BedrockItem[] items) {
        if (menu.rows == 0) {
            menu.rows = rows(items);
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
            if (menu != null && (container == menu || own)) {
                wrapper.cancel();
                if (slot < 0 || slot >= container.size()) {
                    return;
                }
                final BedrockItem old = container.getItem(slot);
                if (!(own ? container.setItem(slot, item) : menu.isNow(slot, item)) || menu.rows == 0 || (!own && slot >= menu.slots())) {
                    return;
                }
                final int shown = own ? own(menu, slot) : slot;
                if (session.answers.keepsBack()) {
                    changed(session, menu, old, item, shown);
                    session.answers.menuCame();
                    return;
                }
                one(session, menu.javaContainerId(), shown, container, slot);
                session.answers.menuCame();
                return;
            }
            if (menu != null && container == inventory.getHudContainer() && slot == 0) {
                wrapper.cancel();
                menu.cursor.setItem(0, item);
                if (menu.rows > 0 && !session.answers.keepsBack()) {
                    final PacketWrapper out = PacketWrapper.create(ClientboundPackets26_4.SET_CURSOR_ITEM, session.user);
                    out.write(VersionedTypes.V26_4.item, item(session.user, menu.cursor, 0));
                    out.send(BedrockProtocol.class);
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

    /** One slot of the hotbar as it is, with a menu open or without. */
    static void hand(final Session session, final int slot) {
        final Container own = session.inventory().getInventoryContainer();
        final Menu menu = session.menu();
        if (menu != null && menu.rows > 0) {
            one(session, menu.javaContainerId(), own(menu, slot), own, slot);
        } else {
            one(session, 0, OWN + slot, own, slot); // Java's hotbar is behind the armour, the crafting and the rest
        }
    }

    private static void one(final Session session, final int id, final int shown, final Container container, final int slot) {
        final PacketWrapper out = PacketWrapper.create(ClientboundPackets26_4.CONTAINER_SET_SLOT, session.user);
        out.write(Types.VAR_INT, id);
        out.write(Types.VAR_INT, session.revision);
        out.write(Types.SHORT, (short) shown);
        out.write(VersionedTypes.V26_4.item, item(session.user, container, slot));
        out.send(BedrockProtocol.class);
    }

    /** A menu's own slots, the bot's 36 behind them and the cursor, as a Java server sends them. */
    static void whole(final Session session, final Menu menu) {
        final InventoryTracker inventory = session.inventory();
        final Item[] items = new Item[menu.slots() + OWN];
        for (int index = 0; index < items.length; index++) {
            final Place place = place(inventory, menu, index);
            items[index] = item(session.user, place.container(), place.slot());
        }
        session.ownDirty = false;
        session.changed.clear();
        final PacketWrapper out = PacketWrapper.create(ClientboundPackets26_4.CONTAINER_SET_CONTENT, session.user);
        out.write(Types.VAR_INT, (int) menu.javaContainerId());
        out.write(Types.VAR_INT, ++session.revision);
        out.write(VersionedTypes.V26_4.itemArray, items);
        out.write(VersionedTypes.V26_4.item, item(session.user, menu.cursor, 0));
        out.send(BedrockProtocol.class);
    }

    /**
     * Before the answer to the bot's question number `ask`, behind `behind` acts: a click that never
     * reached the server, or that ended otherwise than the bot expects, is told by the menu's whole
     * content, which is how a Java server says no. What the bot expects of a later click waits for
     * that one's own question. Gives whether there is more to tell behind the answer: what else the
     * server changed.
     */
    static boolean settle(final Session session, final int behind, final int ask) {
        final Menu menu = session.menu();
        if (menu == null || menu.rows == 0) {
            session.newScreen();
            return false;
        }
        boolean met = !session.refused(behind);
        for (final var left = session.expected.entrySet().iterator(); left.hasNext();) {
            final var expected = left.next();
            if (expected.getValue().ask() <= ask) {
                final int slot = expected.getKey();
                final Place place = slot == CURSOR ? cursor(menu) : place(session.inventory(), menu, slot);
                met &= same(expected.getValue().item(), item(session.user, place.container(), place.slot()));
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
