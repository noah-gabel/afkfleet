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
    /** So many slots are told one by one. */
    private static final int ALONE = 9;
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
            if (session.menu() != null && session.menu().containerId() == id) {
                return; // Geyser took a "not now" for this one that was meant for another, and now sends all of it anew
            }
            if (inventory.isContainerOpen()) {
                // As a Bedrock client says it: Geyser takes -1 for "not now" and opens it again.
                PacketFactory.sendBedrockContainerClose(session.user, (byte) -1, ContainerType.NONE);
                return;
            }
            final var block = session.user.get(ChunkTracker.class).getBlockEntity(position);
            final CompoundTag tag = block == null ? null : (CompoundTag) block.tag();
            final boolean pair = tag != null && tag.get("pairx") != null;
            inventory.setCurrentContainer(new Menu(session.user, id, title(tag), position, pair ? 54 : 27));
            session.requests.drop();
            session.newScreen();
            session.answers.opens();
        };
    }

    /** What the server wrote on the chest. */
    static TextComponent title(final CompoundTag chest) {
        final Tag name = chest == null ? null : chest.get("CustomName");
        return Words.coloured(name == null ? "" : String.valueOf(name.getValue()));
    }

    /**
     * What Geyser sends back for the bot's own close, or for one of ViaBedrock's, isn't a close of the server's. Either
     * way the menu is over by then, and Geyser has read all that went out before.
     */
    static PacketHandler close(final PacketHandler before) {
        return wrapper -> {
            wrapper.passthrough(Types.BYTE);
            wrapper.passthrough(Types.BYTE);
            final boolean servers = wrapper.passthrough(Types.BOOLEAN);
            final Session session = Session.of(wrapper.user());
            final boolean unseen = session.menu() != null && session.menu().rows == 0;
            wrapper.resetReader();
            before.handle(wrapper);
            if (!servers || unseen) {
                wrapper.cancel();
            }
            if (session.menu() == null) {
                over(session);
            }
        };
    }

    /** No menu is open any more. */
    private static void over(final Session session) {
        session.requests.drop();
        session.own |= !session.expected.isEmpty();
        session.later(0, () -> {
            session.answers.ask();
            owed(session);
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
                session.later(20, () -> owed(session)); // Geyser sends the menu's own content next, if it doesn't the bot gets this now
            } else if (menu != null && (byte) id == menu.containerId()) {
                wrapper.cancel();
                if (items.length != menu.size()) {
                    shut(session, menu);
                    return;
                }
                final boolean first = menu.rows == 0;
                if (first) {
                    menu.rows = rows(items);
                }
                says(session, menu, 0, items);
                if (first) {
                    show(session, menu);
                } else {
                    owed(session);
                }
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
        session.inventory().markPendingClose(menu);
        if (menu.rows > 0) {
            PacketFactory.sendJavaContainerClose(session.user, menu.javaContainerId());
        } else {
            Talk.closed(session.user, menu.type());
        }
        PacketFactory.sendBedrockContainerClose(session.user, menu.containerId(), ContainerType.NONE);
        over(session);
    }

    /** The bot's side opens the menu, with its first content. */
    private static void show(final Session session, final Menu menu) {
        final PacketWrapper open = PacketWrapper.create(ClientboundPackets26_4.OPEN_SCREEN, session.user);
        open.write(Types.VAR_INT, (int) menu.javaContainerId());
        open.write(Types.VAR_INT, menu.rows - 1); // Java's first six menu types: one to six rows
        open.write(Types.TAG, TextUtil.textComponentToNbt(menu.title()));
        open.send(BedrockProtocol.class);
        for (int slot = 0; session.own && slot < OWN; slot++) {
            session.changed.add(menu.slots() + slot); // what it hadn't heard of them is news in here
        }
        whole(session, menu);
        menu.first = session.revision;
        session.slots = menu.slots();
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
                owed(session);
                if (menu != null && menu.rows > 0 && (own || slot < menu.slots())) {
                    session.answers.menuCame();
                }
                return;
            }
            if (menu != null && container == inventory.getHudContainer() && slot == 0) {
                wrapper.cancel();
                says(session, menu.cursor, 0, item);
                owed(session);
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
     * Tells the bot what it doesn't know yet, if it may hear of it now. While it waits for the answer to a click, it
     * would take that for a "no". So it hears of it with the answer ({@link #settle}), or once it waits no longer. Where
     * the server doesn't answer, no click reads "ok", and everything is told as it comes. A slot goes alone, as on a Java
     * server. But the cursor's own packet has no number, so nobody could say whether a click was made before it: the
     * whole content goes instead, and also where so much has changed that the menu was drawn anew.
     */
    static void owed(final Session session) {
        final Menu menu = session.menu();
        if (menu == null) {
            if (session.own) {
                all(session);
            }
        } else if (menu.rows > 0 && !(session.waits() && session.answers.byDistance())) {
            if (session.changed.contains(CURSOR) || session.changed.size() > ALONE) {
                whole(session, menu);
            } else {
                List.copyOf(session.changed).forEach(shown -> one(session, menu, shown));
            }
        }
    }

    /**
     * What the bot saw in a slot as it clicked, by the number that it had heard: what it expects of its clicks before, or
     * else what it was told. With neither of them nobody knows.
     */
    record Saw(Place place, int shown, int heard, HashedItem expected, BedrockItem told) {
        /** Whether that is what lies there now, in the same menu. */
        boolean still(final Session session) {
            return this.told != null ? Requests.same(this.told, this.place.item())
                    : this.expected != null && session.knew(this.shown, this.heard) && same(this.expected, item(session.user, this.place.container(), this.place.slot()));
        }
    }

    /** In one of the slots of the bot's menu, or on its cursor. */
    static Saw saw(final Session session, final Menu menu, final int slot, final int heard) {
        if (slot < CURSOR || slot >= menu.slots() + OWN) {
            return new Saw(null, slot, heard, null, null);
        }
        return saw(session, slot == CURSOR ? cursor(menu) : place(session.inventory(), menu, slot), slot, heard);
    }

    /** In one of its own 36, in a menu or right behind one. */
    static Saw saw(final Session session, final int own) {
        final Place place = own(session.inventory(), own);
        if (session.slots < 0) {
            return new Saw(place, own, session.heard, null, session.own ? null : place.item());
        }
        return session.menu() == null && !session.own ? new Saw(place, own, session.heard, null, place.item()) : saw(session, place, session.slots + own, session.heard);
    }

    private static Saw saw(final Session session, final Place place, final int slot, final int heard) {
        final Session.Expected expected = session.expected.get(slot);
        final boolean known = session.knew(slot, heard) && (expected == null || !session.crossed(slot, expected));
        return new Saw(place, slot, heard, known && expected != null ? expected.item() : null, known && expected == null ? place.item() : null);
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

    /** Without a menu: all that the bot has. */
    private static void all(final Session session) {
        session.own = false;
        session.newScreen();
        PacketFactory.sendJavaContainerSetContent(session.user, session.inventory().getInventoryContainer());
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
     * Before the answer to the bot's question with this number: a click that never reached the server, that ended
     * otherwise than the bot expects, or that the bot made before it heard what it was told of the slot, is told by the
     * menu's whole content, which is how a Java server says no. What the bot expects of a later click waits for that
     * one's own question. Where the server doesn't answer by itself, its correction is the answer, so it's always a "no".
     */
    static void settle(final Session session, final int ask) {
        final Menu menu = session.menu();
        final boolean corrected = session.isClick(ask) && !session.answers.byDistance();
        final boolean refused = session.answers(ask, false);
        final boolean met = judge(session, ask);
        if (menu == null) {
            if (refused) {
                all(session); // one in the bot's own inventory, for which there is no request
            }
        } else if (menu.rows > 0 && (refused || !met || corrected)) {
            whole(session, menu);
        }
    }

    /** The bot doesn't wait for the answer to this question any more, and looks at what there is now. */
    static void late(final Session session, final int ask) {
        final Menu menu = session.menu();
        final boolean refused = session.answers(ask, true);
        if (!(judge(session, ask) && !refused) && menu != null && menu.rows > 0) {
            whole(session, menu);
        }
        owed(session);
    }

    /**
     * What the clicks in front of a question made of their slots, as far as anybody knows. Whether all of it is as the
     * bot expects, and so as it shows it. What isn't is still to be told.
     */
    private static boolean judge(final Session session, final int ask) {
        final Menu menu = session.menu();
        boolean met = true;
        for (final var left = session.expected.entrySet().iterator(); left.hasNext();) {
            final var expected = left.next();
            if (expected.getValue().ask() > ask) {
                continue;
            }
            left.remove();
            if (menu == null) {
                session.own = true;
                continue;
            }
            final int slot = expected.getKey();
            final Place place = slot == CURSOR ? cursor(menu) : place(session.inventory(), menu, slot);
            if (!session.crossed(slot, expected.getValue()) && same(expected.getValue().item(), item(session.user, place.container(), place.slot()))) {
                session.changed.remove(slot);
            } else {
                session.changed.add(slot);
                met = false;
            }
        }
        return met;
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
