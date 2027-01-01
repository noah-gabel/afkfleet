package afkfleet.translator;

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
import afkfleet.translator.Requests.Named;
import afkfleet.translator.Requests.Request;
import afkfleet.translator.Screens.Place;
import afkfleet.translator.Screens.Saw;

/**
 * The bot's clicks as the requests a Bedrock player's own client would send for them. Geyser makes
 * Java clicks of a request again, by rules of its own (`InventoryTranslator.translateRequest`), so
 * a click goes out only as a request that Geyser turns into that same click. What has none is
 * refused: the bot sees the menu unchanged, never an "ok".
 */
final class Clicks {
    static final int TAKE = 0;
    static final int PUT = 1;
    static final int SWAP = 2;
    static final int DROP = 3;

    /** Java's kinds of click: a mouse button, shift, a number key, Q. */
    static final int PICKUP = 0;
    private static final int QUICK_MOVE = 1;
    private static final int NUMBER_KEY = 2;
    private static final int THROW = 4;
    /** Java has no larger stack. */
    static final int STACK = 99;

    /** So many of a slot's items to another slot, or to the ground if there's none: one action of a request. */
    record Move(int action, int count, Place from, Place to) {
        List<Place> places() {
            return this.to == null ? List.of(this.from) : List.of(this.from, this.to);
        }
    }

    private Clicks() {
    }

    static PacketHandler click(final PacketHandler before) {
        return wrapper -> {
            wrapper.cancel();
            final Session session = Session.of(wrapper.user());
            final int ask = session.clicks();
            final int id = wrapper.read(Types.VAR_INT);
            final int heard = wrapper.read(Types.VAR_INT); // the number of what the bot was told last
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
            if (seen == null || seen.javaContainerId() != id || seen.rows == 0 || heard < seen.first) {
                session.own = true; // that menu is gone: a Java server drops such a click too
                session.refuse(ask);
                return;
            }
            session.heard = heard;
            if (mode == QUICK_MOVE && slot >= 0 && slot < seen.slots() + Screens.OWN) {
                Shifts.add(session, seen, slot, ask, heard, expected, carried);
                return;
            }
            final Saw at = Screens.saw(session, seen, slot, heard);
            final Saw held = Screens.saw(session, seen, Screens.CURSOR, heard);
            final boolean key = mode == NUMBER_KEY && button >= 0 && button < 9;
            final Saw other = key ? Screens.saw(session, seen, seen.slots() + 27 + button, heard) : at;
            session.expects(seen, expected, carried, ask, heard);
            session.act(done -> {
                final Menu menu = session.menu();
                if (menu != seen) {
                    session.own = true; // gone meanwhile
                    done.run();
                    return;
                }
                final Place cursor = Screens.cursor(menu);
                final int beside = Drops.beside(slot, mode, button, cursor.item().isEmpty() ? 0 : cursor.item().amount());
                // Nor does one go out if the bot saw something else there.
                final boolean sees = !session.hasStopped(ask) && held.still(session) && (beside > 0 || slot >= 0 && at.still(session) && other.still(session));
                final boolean sent = sees && (beside > 0 ? !session.requests.touches(cursor) && drop(session, ask, beside, cursor) : plain(session, menu, ask, slot, mode, button, carried));
                if (!sent) {
                    session.refuse(ask);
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
                // What the bot was told of a menu after it had closed it, it never took in.
                session.own |= session.revision > session.heard;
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
    private static boolean plain(final Session session, final Menu menu, final int ask, final int slot, final int mode, final int button, final HashedItem carried) {
        final InventoryTracker inventory = session.inventory();
        final Place at = Screens.place(inventory, menu, slot);
        final Place cursor = Screens.cursor(menu);
        final int here = at.item().amount();
        final int held = cursor.item().amount();
        final boolean empty = at.item().isEmpty();
        final boolean free = cursor.item().isEmpty();
        if (session.requests.touches(at) || session.requests.touches(cursor)) {
            return false; // it could hit another item than the bot sees
        }
        if (mode == PICKUP && button == 0) {
            if (free) {
                return !empty && move(session, ask, TAKE, here, at, cursor);
            }
            if (!empty && !stacks(cursor.item(), at.item())) {
                return request(session, ask, List.of(new Move(SWAP, 0, cursor, at)), 1, false);
            }
            // The bot knows how high the item stacks. A part of the stack is as many right-clicks.
            final int fits = held - (carried == null || carried.isEmpty() ? 0 : carried.amount());
            return fits > 0 && here + fits <= STACK && move(session, ask, PUT, fits, cursor, at);
        }
        if (mode == PICKUP && button == 1) {
            // Of a single item Geyser makes a left-click, which on a menu's button is another act.
            if (free) {
                return here > 1 && move(session, ask, TAKE, here - here / 2, at, cursor);
            }
            return held > 1 && here < STACK && (empty || stacks(cursor.item(), at.item())) && move(session, ask, PUT, 1, cursor, at);
        }
        if (mode == NUMBER_KEY && button >= 0 && button < 9) {
            final int key = menu.slots() + 27 + button;
            final Place other = Screens.place(inventory, menu, key);
            return key != slot && !session.requests.touches(other) && request(session, ask, List.of(new Move(SWAP, 0, at, other)), 1, true);
        }
        if (mode == THROW && free && !empty) {
            return drop(session, ask, button == 1 ? here : 1, at);
        }
        return false;
    }

    /** As Geyser compares them, all but the highest count. */
    static boolean stacks(final BedrockItem one, final BedrockItem other) {
        return one.identifier() == other.identifier() && one.data() == other.data()
                && one.blockRuntimeId() == other.blockRuntimeId() && Objects.equals(one.tag(), other.tag());
    }

    static boolean move(final Session session, final int ask, final int action, final int count, final Place from, final Place to) {
        // Part of the cursor's stack is a right-click for each item, everything else one click.
        final boolean part = action == PUT && count < from.item().amount();
        return request(session, ask, List.of(new Move(action, count, from, to)), part ? count : 1, false);
    }

    private static boolean drop(final Session session, final int ask, final int count, final Place from) {
        return request(session, ask, List.of(new Move(DROP, count, from, null)), 1, from.name() != ContainerEnumName.CursorContainer);
    }

    /**
     * One request, as so many clicks. The plugin's own copy of the slots changes with it, so that the next click starts
     * from it. False: there are too many that Geyser hasn't answered.
     *
     * @param ask the bot's question behind it
     */
    static boolean request(final Session session, final int ask, final List<Move> moves, final int clicks, final boolean pastCursor) {
        if (session.requests.full()) {
            return false;
        }
        session.request -= 2;
        final PacketWrapper out = PacketWrapper.create(ServerboundBedrockPackets.ITEM_STACK_REQUEST, session.user);
        out.write(BedrockTypes.UNSIGNED_VAR_INT, 1); // requests
        out.write(BedrockTypes.VAR_INT, session.request);
        out.write(BedrockTypes.UNSIGNED_VAR_INT, moves.size());
        for (final Move move : moves) {
            out.write(BedrockTypes.UNSIGNED_VAR_INT, move.action());
            out.write(Types.BYTE, (byte) move.action());
            if (move.action() != SWAP) {
                out.write(Types.BYTE, (byte) move.count());
            }
            move.places().forEach(place -> slot(out, place));
            if (move.action() == DROP) {
                out.write(Types.BOOLEAN, false); // randomly
            }
        }
        out.write(BedrockTypes.UNSIGNED_VAR_INT, 0); // texts to filter
        out.write(BedrockTypes.INT_LE, -1); // and what they're for
        final int first = session.answers.sent() + 1;
        session.answers.clicked(clicks, pastCursor);
        session.requests.goes(new Request(session.request, first, session.answers.sent(), ask, moves));
        out.sendToServer(BedrockProtocol.class);
        return true;
    }

    private static void slot(final PacketWrapper out, final Place place) {
        out.write(BedrockTypes.FULL_CONTAINER_NAME, new FullContainerName(place.name(), null));
        out.write(Types.BYTE, (byte) place.slot());
        out.write(BedrockTypes.INT_LE, Requests.stack(place.item()));
    }

    /** What the answer says of the slots that the request touched, in the menu that is open by then. */
    private static List<Named> named(final Session session, final PacketWrapper answer) {
        final Menu menu = session.menu();
        final boolean told = menu != null && menu.rows == 0; // Geyser tells all anew with a new menu's first content
        final List<Named> named = new ArrayList<>();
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
                if (container != null && !told && slot < container.size()) {
                    named.add(new Named(container, slot, count, number));
                }
            }
        }
        return named;
    }

    static BedrockItem with(final BedrockItem item, final int amount, final Integer netId) {
        return item.isEmpty() || amount <= 0 ? BedrockItem.empty() : new BedrockItem(item.identifier(), item.data(), (byte) amount,
                item.tag(), item.canPlace(), item.canBreak(), item.blockingTicks(), item.blockRuntimeId(), netId);
    }

    /** Geyser's answers to requests. A refused one has changed nothing, and the bot hears no "ok". */
    static void answered(final PacketWrapper wrapper) {
        wrapper.cancel();
        final Session session = Session.of(wrapper.user());
        for (int answers = wrapper.read(BedrockTypes.UNSIGNED_VAR_INT); answers > 0; answers--) {
            final boolean refused = wrapper.read(Types.BYTE) != 0;
            final int number = wrapper.read(BedrockTypes.VAR_INT);
            final List<Named> named = wrapper.read(Types.BOOLEAN) ? named(session, wrapper) : List.of();
            final Request request = Screens.changes(session, () -> session.requests.answered(number, refused, named));
            if (refused && request != null) {
                session.refuse(request.ask());
            } else if (refused && (number < session.request || number >= 0)) {
                session.refuseAny();
            }
            session.answers.taken(request, refused);
            if (refused && session.batch != null) {
                session.batch.look();
            }
            Screens.owed(session);
        }
    }
}
