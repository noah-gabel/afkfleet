package afkfleet.translator;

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
import afkfleet.translator.Screens.Place;

/**
 * The bot's clicks as the requests a Bedrock player's own client would send for them. Geyser makes
 * Java clicks of a request again, by rules of its own (`InventoryTranslator.translateRequest`), so
 * a click goes out only as a request that Geyser turns into that same click. What has none is
 * refused: the bot sees the menu unchanged, never an "ok".
 */
final class Clicks {
    static final int TAKE = 0;
    static final int PUT = 1;
    private static final int SWAP = 2;
    private static final int DROP = 3;

    /** Java's kinds of click: a mouse button, shift, a number key, Q. */
    static final int PICKUP = 0;
    private static final int QUICK_MOVE = 1;
    private static final int NUMBER_KEY = 2;
    private static final int THROW = 4;
    /** Java has no larger stack. */
    static final int STACK = 99;

    /** So many of a slot's items to another slot: one action of a request. */
    record Move(int action, int count, Place from, Place to) {
    }

    private Clicks() {
    }

    static PacketHandler click(final PacketHandler before) {
        return wrapper -> {
            wrapper.cancel();
            final Session session = Session.of(wrapper.user());
            final int ask = session.asks + 1;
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
            final Menu seen = session.menu();
            if (mode == QUICK_MOVE && seen != null && seen.javaContainerId() == id && slot >= 0 && slot < seen.slots() + Screens.OWN) {
                session.expects(seen, expected, carried, ask);
                Shifts.add(session, seen, slot, expected);
                return;
            }
            session.act(done -> {
                final Menu menu = session.menu();
                if (menu == null || menu.javaContainerId() != id || menu.rows == 0) {
                    done.run(); // gone meanwhile: a Java server drops such a click too
                    return;
                }
                session.expects(menu, expected, carried, ask);
                final Place cursor = Screens.cursor(menu);
                final int beside = Drops.beside(slot, mode, button, cursor.item().isEmpty() ? 0 : cursor.item().amount());
                final boolean sent = beside > 0 ? drop(session, beside, cursor)
                        : slot >= 0 && slot < menu.slots() + Screens.OWN && plain(session, menu, slot, mode, button, carried);
                if (!sent) {
                    session.refuse(session.answers.sent());
                }
                done.run();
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
                    session.answers.closed();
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
        final Place cursor = Screens.cursor(menu);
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
            return fits > 0 && here + fits <= STACK && move(session, PUT, fits, cursor, at);
        }
        if (mode == PICKUP && button == 1) {
            // Of a single item Geyser makes a left-click, which on a menu's button is another act.
            if (free) {
                return here > 1 && move(session, TAKE, here - here / 2, at, cursor);
            }
            return held > 1 && here < STACK && (empty || stacks(cursor.item(), at.item())) && move(session, PUT, 1, cursor, at);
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

    /** As Geyser compares them, all but the highest count. */
    static boolean stacks(final BedrockItem one, final BedrockItem other) {
        return one.identifier() == other.identifier() && one.data() == other.data()
                && one.blockRuntimeId() == other.blockRuntimeId() && Objects.equals(one.tag(), other.tag());
    }

    static boolean move(final Session session, final int action, final int count, final Place from, final Place to) {
        // Part of the cursor's stack is a right-click for each item, everything else one click.
        final boolean part = action == PUT && count < from.item().amount();
        move(session, List.of(new Move(action, count, from, to)), part ? count : 1);
        return true;
    }

    /**
     * One request of moves, and the same in ViaBedrock's own copy, so that the next click starts from
     * it. A stack that a request has touched goes by the request's number until the server names it.
     */
    static void move(final Session session, final List<Move> moves, final int clicks) {
        final PacketWrapper out = request(session, moves.size());
        for (final Move move : moves) {
            action(out, move.action());
            out.write(Types.BYTE, (byte) move.count());
            slot(out, move.from());
            slot(out, move.to());
        }
        send(session, out, clicks, false);
        for (final Move move : moves) {
            final BedrockItem source = move.from().item();
            final int before = move.to().item().isEmpty() ? 0 : move.to().item().amount();
            session.undo.set(move.to().container(), move.to().slot(), with(source, before + move.count(), session.request), true);
            session.undo.set(move.from().container(), move.from().slot(), with(source, source.amount() - move.count(), session.request), false);
        }
    }

    private static boolean swap(final Session session, final Place one, final Place other) {
        final PacketWrapper out = request(session, 1);
        action(out, SWAP);
        slot(out, one);
        slot(out, other);
        send(session, out, 1, one.name() != ContainerEnumName.CursorContainer);
        final BedrockItem first = one.item();
        session.undo.set(one.container(), one.slot(), with(other.item(), other.item().amount(), session.request), true);
        session.undo.set(other.container(), other.slot(), with(first, first.amount(), session.request), true);
        return true;
    }

    private static boolean drop(final Session session, final int count, final Place from) {
        final PacketWrapper out = request(session, 1);
        action(out, DROP);
        out.write(Types.BYTE, (byte) count);
        slot(out, from);
        out.write(Types.BOOLEAN, false); // randomly
        send(session, out, 1, from.name() != ContainerEnumName.CursorContainer);
        session.undo.set(from.container(), from.slot(), with(from.item(), from.item().amount() - count, session.request), false);
        return true;
    }

    private static PacketWrapper request(final Session session, final int actions) {
        session.request -= 2;
        final PacketWrapper out = PacketWrapper.create(ServerboundBedrockPackets.ITEM_STACK_REQUEST, session.user);
        out.write(BedrockTypes.UNSIGNED_VAR_INT, 1); // requests
        out.write(BedrockTypes.VAR_INT, session.request);
        out.write(BedrockTypes.UNSIGNED_VAR_INT, actions);
        return out;
    }

    private static void action(final PacketWrapper out, final int action) {
        out.write(BedrockTypes.UNSIGNED_VAR_INT, action);
        out.write(Types.BYTE, (byte) action);
    }

    private static void slot(final PacketWrapper out, final Place place) {
        final BedrockItem item = place.item();
        out.write(BedrockTypes.FULL_CONTAINER_NAME, new FullContainerName(place.name(), null));
        out.write(Types.BYTE, (byte) place.slot());
        out.write(BedrockTypes.INT_LE, item.isEmpty() || item.netId() == null ? 0 : item.netId());
    }

    private static void send(final Session session, final PacketWrapper out, final int clicks, final boolean pastCursor) {
        final int first = session.answers.sent() + 1;
        session.answers.clicked(clicks, pastCursor);
        session.undo.goes(session.request, first, session.answers.sent());
        out.write(BedrockTypes.UNSIGNED_VAR_INT, 0); // texts to filter
        out.write(BedrockTypes.INT_LE, -1); // and what they're for
        out.sendToServer(BedrockProtocol.class);
    }

    /**
     * The answer names the stacks the request touched, and from then on a Bedrock client calls them
     * by that name, and has as many of them as it says. Until then it calls them by the request's
     * number, as a stack does here that a later request has touched meanwhile.
     */
    private static void named(final Session session, final PacketWrapper answer, final int request) {
        final Menu menu = session.menu();
        for (int containers = answer.read(BedrockTypes.UNSIGNED_VAR_INT); containers > 0; containers--) {
            final Container container = switch (answer.read(BedrockTypes.FULL_CONTAINER_NAME).name()) {
                case HotbarContainer, InventoryContainer, CombinedHotbarAndInventoryContainer -> session.inventory().getInventoryContainer();
                case LevelEntityContainer -> menu;
                case CursorContainer -> menu == null ? null : menu.cursor;
                default -> null;
            };
            for (int slots = answer.read(BedrockTypes.UNSIGNED_VAR_INT); slots > 0; slots--) {
                final int slot = answer.read(Types.UNSIGNED_BYTE);
                answer.read(Types.UNSIGNED_BYTE); // the same again
                final int count = answer.read(Types.UNSIGNED_BYTE);
                final int number = answer.read(Types.BOOLEAN) ? answer.read(BedrockTypes.VAR_INT) : 0;
                answer.read(BedrockTypes.STRING); // its name, and that once more without foul words
                answer.read(BedrockTypes.OPTIONAL_STRING);
                answer.read(BedrockTypes.VAR_INT); // how worn it is
                if (container != null && slot < container.size()) {
                    session.undo.named(container, slot, request, count, number);
                }
            }
        }
    }

    static BedrockItem with(final BedrockItem item, final int amount, final Integer netId) {
        return item.isEmpty() || amount <= 0 ? BedrockItem.empty() : new BedrockItem(item.identifier(), item.data(), (byte) amount,
                item.tag(), item.canPlace(), item.canBreak(), item.blockingTicks(), item.blockRuntimeId(), netId);
    }

    /** Geyser's answers to requests. What a refused one has changed here is put back, and the bot hears no "ok". */
    static void answered(final PacketWrapper wrapper) {
        wrapper.cancel();
        final Session session = Session.of(wrapper.user());
        for (int answers = wrapper.read(BedrockTypes.UNSIGNED_VAR_INT); answers > 0; answers--) {
            final boolean refused = wrapper.read(Types.BYTE) != 0;
            final int number = wrapper.read(BedrockTypes.VAR_INT);
            final Undo.Request request = session.undo.answered(number);
            if (wrapper.read(Types.BOOLEAN)) {
                named(session, wrapper, number);
            }
            if (refused) {
                // One that isn't known any more: then any act may be the one.
                session.refuse(request == null ? session.answers.sent() : request.last);
            }
            if (refused && request != null) {
                session.undo.back(request);
            }
            if (request != null) {
                session.answers.taken(request, refused);
            }
            if (refused && session.batch != null) {
                session.batch.look();
            }
        }
    }
}
