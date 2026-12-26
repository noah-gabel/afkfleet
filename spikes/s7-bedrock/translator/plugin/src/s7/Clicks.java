package s7;

import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import java.util.Objects;
import java.util.TreeMap;

import com.viaversion.viaversion.api.minecraft.item.HashedItem;
import com.viaversion.viaversion.api.protocol.packet.PacketWrapper;
import com.viaversion.viaversion.api.protocol.remapper.PacketHandler;
import com.viaversion.viaversion.api.type.Types;
import net.raphimc.viabedrock.api.model.container.Container;
import net.raphimc.viabedrock.api.util.PacketFactory;
import net.raphimc.viabedrock.protocol.BedrockProtocol;
import net.raphimc.viabedrock.protocol.ServerboundBedrockPackets;
import net.raphimc.viabedrock.protocol.data.enums.bedrock.generated.ContainerEnumName;
import net.raphimc.viabedrock.protocol.data.enums.bedrock.generated.ContainerType;
import net.raphimc.viabedrock.protocol.model.BedrockItem;
import net.raphimc.viabedrock.protocol.model.FullContainerName;
import net.raphimc.viabedrock.protocol.storage.InventoryTracker;
import net.raphimc.viabedrock.protocol.types.BedrockTypes;
import s7.Screens.Place;

/**
 * The bot's clicks as the requests a Bedrock player's own client would send for them. Geyser makes
 * Java clicks of a request again, by rules of its own (`InventoryTranslator.translateRequest`), so
 * a click goes out only as a request that Geyser turns into that same click. What has none is
 * refused: the bot sees the menu unchanged, never an "ok".
 */
final class Clicks {
    private static final int TAKE = 0;
    private static final int PUT = 1;
    private static final int SWAP = 2;
    private static final int DROP = 3;

    /** Java's kinds of click: a mouse button, shift, a number key, Q. */
    private static final int PICKUP = 0;
    private static final int QUICK_MOVE = 1;
    private static final int NUMBER_KEY = 2;
    private static final int THROW = 4;

    /** How a shift-click in a menu that takes the stack back goes on: S7 measures all three. */
    private static final String SHIFT = Objects.requireNonNullElse(System.getenv("S7_SHIFT"), "single");

    private Clicks() {
    }

    static PacketHandler click(final PacketHandler before) {
        return wrapper -> {
            wrapper.cancel();
            final Session session = Session.of(wrapper.user());
            final int id = wrapper.read(Types.VAR_INT);
            wrapper.read(Types.VAR_INT); // the content's number
            final int slot = wrapper.read(Types.SHORT);
            final int button = wrapper.read(Types.BYTE);
            final int mode = wrapper.read(Types.VAR_INT);
            // What the bot expects of it, in the order of the slots.
            final Map<Integer, HashedItem> expected = new TreeMap<>();
            for (int left = wrapper.read(Types.VAR_INT); left > 0; left--) {
                expected.put((int) wrapper.read(Types.SHORT), wrapper.read(Types.HASHED_ITEM));
            }
            final HashedItem carried = wrapper.read(Types.HASHED_ITEM);
            session.act(done -> {
                final Menu menu = session.menu();
                if (menu == null || menu.javaContainerId() != id || menu.rows == 0) {
                    done.run(); // gone meanwhile: a Java server drops such a click too
                    return;
                }
                session.expected.putAll(expected);
                session.expected.put(Screens.CURSOR, carried);
                Plugin.log("click slot=" + slot + " mode=" + mode + " button=" + button);
                if (slot < 0 || slot >= menu.slots() + Screens.OWN) {
                    session.refused = true;
                    done.run();
                } else if (mode == QUICK_MOVE) {
                    shift(session, menu, slot, expected, done);
                } else {
                    session.refused |= !plain(session, menu, slot, mode, button, carried);
                    done.run();
                }
            });
        };
    }

    static PacketHandler close(final PacketHandler before) {
        return wrapper -> {
            wrapper.cancel();
            final byte id = (byte) (int) wrapper.read(Types.VAR_INT);
            final Session session = Session.of(wrapper.user());
            session.act(done -> {
                final Container container = session.inventory().getContainerServerbound(id);
                if (container != null && session.inventory().getPendingCloseContainer() == null) {
                    session.inventory().markPendingClose(container);
                    session.answers.sent(false);
                    PacketFactory.sendBedrockContainerClose(session.user, container.containerId(), ContainerType.NONE);
                    session.answers.ask();
                }
                done.run();
            });
        };
    }

    /** A click that is one request, or false: Geyser has no request that ends in this very click. */
    private static boolean plain(final Session session, final Menu menu, final int slot, final int mode, final int button, final HashedItem carried) {
        final InventoryTracker inventory = session.inventory();
        final Place at = Screens.place(inventory, menu, slot);
        final Place cursor = Screens.cursor(inventory);
        final int here = at.item().amount();
        final int held = cursor.item().amount();
        final boolean empty = at.item().isEmpty();
        final boolean free = cursor.item().isEmpty();
        if (mode == PICKUP && button == 0) {
            if (free) {
                return !empty && move(session, TAKE, here, at, cursor);
            }
            if (!empty && !stacks(cursor.item(), at.item())) {
                return swap(session, cursor, at);
            }
            // The bot knows how high the item stacks. A part of the stack is as many right-clicks.
            final int fits = held - (carried == null || carried.isEmpty() ? 0 : carried.amount());
            return fits > 0 && move(session, PUT, fits, cursor, at);
        }
        if (mode == PICKUP && button == 1) {
            // Of a single item Geyser makes a left-click, which on a menu's button is another act.
            if (free) {
                return here > 1 && move(session, TAKE, here - here / 2, at, cursor);
            }
            return held > 1 && (empty || stacks(cursor.item(), at.item())) && move(session, PUT, 1, cursor, at);
        }
        if (mode == NUMBER_KEY && button >= 0 && button < 9) {
            final Place key = Screens.place(inventory, menu, menu.slots() + 27 + button);
            return !(key.container() == at.container() && key.slot() == at.slot()) && swap(session, at, key);
        }
        if (mode == THROW && free && !empty) {
            return drop(session, button == 1 ? here : 1, at);
        }
        return false;
    }

    /**
     * A shift-click. Bedrock has none for a menu: its client names the slot a stack goes to, and
     * Geyser clicks on the stack and then on that slot. In a menu that cancels its clicks and moves
     * the items itself, the second one lands on the stack the plugin has just put there. So only
     * the first click goes out here, and what the server says decides: a stack put back means
     * that click was the whole act; a stack on the cursor is put where Java would have moved it.
     */
    private static void shift(final Session session, final Menu menu, final int slot, final Map<Integer, HashedItem> expected, final Runnable done) {
        final InventoryTracker inventory = session.inventory();
        final Place from = Screens.place(inventory, menu, slot);
        final Place cursor = Screens.cursor(inventory);
        final int whole = from.item().amount();
        if (whole == 0 || !cursor.item().isEmpty()) {
            session.refused = true;
            done.run();
            return;
        }
        final List<Place> targets = new ArrayList<>();
        final List<Integer> counts = new ArrayList<>();
        boolean merges = false;
        int left = whole;
        for (final var change : expected.entrySet()) {
            final HashedItem after = change.getValue();
            if (change.getKey() == slot || after == null || after.isEmpty()) {
                continue;
            }
            final Place to = Screens.place(inventory, menu, change.getKey());
            final int more = after.amount() - to.item().amount();
            if (more > 0 && more <= left && (to.item().isEmpty() || stacks(from.item(), to.item()))) {
                targets.add(to);
                counts.add(more);
                merges |= !to.item().isEmpty();
                left -= more;
            }
        }
        final Runnable put = () -> {
            for (int n = 0; n < targets.size() && !cursor.item().isEmpty(); n++) {
                move(session, PUT, Math.min(counts.get(n), cursor.item().amount()), cursor, targets.get(n));
            }
            if (!cursor.item().isEmpty()) {
                move(session, PUT, cursor.item().amount(), cursor, from); // what had no room
            }
        };
        move(session, TAKE, whole, from, cursor);
        if (SHIFT.equals("naive") || (menu.lets && !merges)) {
            put.run();
            done.run();
            return;
        }
        if (menu.cancels && SHIFT.equals("pair")) {
            move(session, PUT, whole, cursor, from); // back onto the bot's own slot, without waiting
            done.run();
            return;
        }
        session.answers.putBack(back -> {
            if (session.menu() == menu) {
                menu.cancels = back && cursor.item().isEmpty();
                menu.lets = !menu.cancels;
                Plugin.log(menu.cancels ? "the menu put the stack back" : "the menu lets the stack go");
                put.run();
            }
            done.run();
        });
    }

    /** As Geyser compares them, all but the highest count. */
    private static boolean stacks(final BedrockItem one, final BedrockItem other) {
        return one.identifier() == other.identifier() && one.data() == other.data()
                && one.blockRuntimeId() == other.blockRuntimeId() && Objects.equals(one.tag(), other.tag());
    }

    /**
     * One move, and the same in ViaBedrock's own copy, so that the next click starts from it. A
     * stack that a request has touched goes by the request's number until the server names it.
     */
    private static boolean move(final Session session, final int action, final int count, final Place from, final Place to) {
        final PacketWrapper out = request(session, action);
        out.write(Types.BYTE, (byte) count);
        slot(out, from);
        slot(out, to);
        send(session, out, false);
        final BedrockItem source = from.item();
        final int before = to.item().isEmpty() ? 0 : to.item().amount();
        to.container().setItem(to.slot(), with(source, before + count, session.request));
        from.container().setItem(from.slot(), with(source, source.amount() - count, session.request));
        return true;
    }

    private static boolean swap(final Session session, final Place one, final Place other) {
        final PacketWrapper out = request(session, SWAP);
        slot(out, one);
        slot(out, other);
        send(session, out, one.name() != ContainerEnumName.CursorContainer);
        final BedrockItem first = one.item();
        one.container().setItem(one.slot(), with(other.item(), other.item().amount(), session.request));
        other.container().setItem(other.slot(), with(first, first.amount(), session.request));
        return true;
    }

    private static boolean drop(final Session session, final int count, final Place from) {
        final PacketWrapper out = request(session, DROP);
        out.write(Types.BYTE, (byte) count);
        slot(out, from);
        out.write(Types.BOOLEAN, false); // randomly
        send(session, out, true);
        from.container().setItem(from.slot(), with(from.item(), from.item().amount() - count, session.request));
        return true;
    }

    private static PacketWrapper request(final Session session, final int action) {
        session.request -= 2;
        Plugin.log("request " + session.request + " action " + action);
        final PacketWrapper out = PacketWrapper.create(ServerboundBedrockPackets.ITEM_STACK_REQUEST, session.user);
        out.write(BedrockTypes.UNSIGNED_VAR_INT, 1); // requests
        out.write(BedrockTypes.VAR_INT, session.request);
        out.write(BedrockTypes.UNSIGNED_VAR_INT, 1); // actions
        out.write(BedrockTypes.UNSIGNED_VAR_INT, action);
        out.write(Types.BYTE, (byte) action);
        return out;
    }

    private static void slot(final PacketWrapper out, final Place place) {
        final BedrockItem item = place.item();
        out.write(BedrockTypes.FULL_CONTAINER_NAME, new FullContainerName(place.name(), null));
        out.write(Types.BYTE, (byte) place.slot());
        out.write(BedrockTypes.INT_LE, item.isEmpty() || item.netId() == null ? 0 : item.netId());
    }

    private static void send(final Session session, final PacketWrapper out, final boolean pastCursor) {
        session.answers.sent(pastCursor);
        out.write(BedrockTypes.UNSIGNED_VAR_INT, 0); // texts to filter
        out.write(BedrockTypes.INT_LE, -1); // and what they're for
        out.sendToServer(BedrockProtocol.class);
    }

    private static BedrockItem with(final BedrockItem item, final int amount, final int netId) {
        return item.isEmpty() || amount <= 0 ? BedrockItem.empty() : new BedrockItem(item.identifier(), item.data(), (byte) amount,
                item.tag(), item.canPlace(), item.canBreak(), item.blockingTicks(), item.blockRuntimeId(), netId);
    }

    /** One answer a packet, as one request went out in each. Of a refused one the bot hears no "ok". */
    static void answered(final PacketWrapper wrapper) {
        wrapper.cancel();
        wrapper.read(BedrockTypes.UNSIGNED_VAR_INT); // answers
        final int result = wrapper.read(Types.BYTE);
        final Session session = Session.of(wrapper.user());
        if (result != 0) {
            session.refused = true;
            System.out.println("S7: Geyser refused a request, result " + result);
            session.answers.answered();
        }
    }
}
