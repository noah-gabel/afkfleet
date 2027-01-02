package afkfleet.translator;

import java.util.HashMap;
import java.util.HashSet;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.Objects;
import java.util.Set;
import java.util.function.Predicate;

import net.raphimc.viabedrock.api.model.container.Container;
import net.raphimc.viabedrock.protocol.data.enums.bedrock.generated.ContainerEnumName;
import net.raphimc.viabedrock.protocol.model.BedrockItem;
import afkfleet.translator.Clicks.Move;
import afkfleet.translator.Screens.Place;

/**
 * The requests that Geyser hasn't answered yet, and what lies in the slots they touch. Geyser reads one after the other
 * and answers each before it says anything else. So what it says of a slot before the answer, it said without the
 * request. What lies in a slot is therefore Geyser's last word, and on top of it what every open request does, in their
 * order. One it refuses falls away, and the server never hears of it. One that it reads with no menu open gets no answer
 * at all, and falls away too: with the menu, or as soon as the server has answered for what came behind it.
 */
final class Requests {
    /** So many may be open, and then no more go out. Geyser answers each at once. */
    static final int KEPT = 128;

    /** A request, its first and last act ({@link Answers}), the bot's question behind it, and the stacks' numbers by which it named its slots. */
    record Request(int number, int first, int last, int ask, List<Move> moves, List<Integer> names) {
        Request(final int number, final int first, final int last, final int ask, final List<Move> moves) {
            this(number, first, last, ask, moves, moves.stream().flatMap(move -> move.places().stream()).map(place -> stack(place.item())).toList());
        }

        /**
         * Whether Geyser refuses it: a slot holds another stack than the one it was sent for. Of one that an earlier
         * request has touched it asks nothing.
         */
        private boolean late(final Map<Slot, BedrockItem> slots) {
            final List<Slot> at = touched(this);
            for (int place = 0; place < at.size(); place++) {
                if (this.names.get(place) >= 0 && this.names.get(place) != stack(slots.get(at.get(place)))) {
                    return true;
                }
            }
            return false;
        }

        /** The same, as Geyser reads it in another menu: by the slots' numbers alone. It does nothing if one isn't there. */
        private Request in(final Session session, final Menu menu) {
            final int slots = menu.slots() + Screens.OWN;
            final boolean fits = this.moves.stream().flatMap(move -> move.places().stream()).allMatch(place -> !(place.container() instanceof Menu) || place.slot() < slots);
            return new Request(this.number, this.first, this.last, this.ask, !fits ? List.of() : this.moves.stream()
                    .map(move -> new Move(move.action(), move.count(), in(session, menu, move.from()), move.to() == null ? null : in(session, menu, move.to()))).toList(), this.names);
        }

        private static Place in(final Session session, final Menu menu, final Place place) {
            return place.container() instanceof Menu ? Screens.place(session.inventory(), menu, place.slot())
                    : place.name() == ContainerEnumName.CursorContainer ? Screens.cursor(menu) : place;
        }
    }

    /** Geyser's word in an answer: so many lie in a slot now, and the stack goes by this number. */
    record Named(Container container, int slot, int count, int number) {
    }

    private record Slot(Container container, int slot) {
        private Slot(final Place place) {
            this(place.container(), place.slot());
        }
    }

    private final Session session;
    private final Map<Integer, Request> open = new LinkedHashMap<>();
    /**
     * Those of a menu that is gone. Most of them never get an answer. They lie on no slot and say no to nothing. But
     * where Geyser says yes to one after all, it did it in the menu that is open by then.
     */
    private final Map<Integer, Request> gone = new LinkedHashMap<>();
    /** Those of them that Geyser may still answer: by this number and later ones. */
    private int fresh;
    /** Geyser's last word on each slot that an open request touches. */
    private final Map<Slot, BedrockItem> words = new HashMap<>();

    Requests(final Session session) {
        this.session = session;
    }

    int kept() {
        return this.open.size();
    }

    /** Whether Geyser still has to answer for a slot. Until then nobody knows for sure what lies there. */
    boolean touches(final Place place) {
        final Slot at = new Slot(place);
        return this.words.containsKey(at) || this.gone.values().stream().anyMatch(request -> request.number() < this.fresh && touched(request).contains(at));
    }

    /** Whether no more may go out. */
    boolean full() {
        return this.open.size() == KEPT;
    }

    /** One goes out. */
    void goes(final Request request) {
        this.open.put(request.number(), request);
        this.touch(request);
        this.lay();
    }

    /**
     * The menu is gone, or the bot is at another server. What is still open was meant for the old one. After five
     * seconds Geyser won't answer it any more.
     */
    void drop() {
        if (this.open.isEmpty()) {
            return;
        }
        this.session.own = true; // the bot saw its clicks done
        this.gone.putAll(this.open);
        this.open.clear();
        while (this.gone.size() > KEPT) {
            this.gone.remove(this.gone.keySet().iterator().next());
        }
        this.lay();
        final int last = this.session.request;
        this.session.later(Session.PATIENCE_MS, () -> this.fresh = Math.min(this.fresh, last));
    }

    private void touch(final Request request) {
        touched(request).forEach(at -> this.words.putIfAbsent(at, now(at)));
    }

    /** Geyser says what lies in a slot. {@link #lay} puts it there. */
    void says(final Container container, final int slot, final BedrockItem item) {
        this.words.put(new Slot(container, slot), item);
    }

    /**
     * Geyser has answered the request with this number, and names what lies in the slots since, also in one that the
     * bot didn't think of. Any before it gets no answer any more. Null: it isn't open, so the answer is none to a click
     * that the bot waits for.
     */
    Request answered(final int number, final boolean refused, final List<Named> named) {
        final Request request = this.open.remove(number);
        final Request old = this.gone.remove(number);
        if (request == null && old == null) {
            return null;
        }
        this.fall(one -> one.number() > number);
        final Request done = request != null ? request : this.now(old);
        if (done != null && !refused) {
            this.touch(done);
            final Map<Slot, BedrockItem> before = new HashMap<>(this.words);
            does(done, this.words);
            final BedrockItem moved = done.moves().isEmpty() ? BedrockItem.empty() : before.get(new Slot(done.moves().get(0).from()));
            for (final Named one : named) {
                final Slot at = new Slot(one.container(), one.slot());
                final BedrockItem now = this.word(at);
                // It names no kind: that of what should lie there, of what lay there, or of what was moved.
                final BedrockItem was = before.getOrDefault(at, now);
                final BedrockItem kind = !now.isEmpty() ? now : !was.isEmpty() ? was : moved;
                if (kind.isEmpty() && one.count() > 0) {
                    throw new IllegalArgumentException("nobody knows what lies there");
                }
                this.words.put(at, Clicks.with(kind, one.count(), one.number()));
            }
        }
        this.lay();
        return request;
    }

    /** What an old one is in the menu that is open now. Null: that one's first content is still to come, and tells it all. */
    private Request now(final Request old) {
        final Menu menu = this.session.menu();
        return menu == null ? old : menu.rows == 0 ? null : old.in(this.session, menu);
    }

    /** The server has answered for so many acts, and Geyser read them before it did. */
    void over(final int acts) {
        if (this.fall(one -> one.last() <= acts)) {
            Screens.changes(this.session, () -> {
                this.lay();
                return null;
            });
        }
    }

    /** A request that gets no answer any more counts as refused: what lies in its slots is Geyser's last word. */
    private boolean fall(final Predicate<Request> which) {
        this.gone.values().removeIf(which);
        return this.open.values().removeIf(one -> {
            final boolean never = which.test(one);
            if (never) {
                this.session.refuse(one.ask());
            }
            return never;
        });
    }

    /** Puts into the slots what lies there by now. */
    void lay() {
        final Map<Slot, BedrockItem> slots = new HashMap<>(this.words);
        final Set<Slot> touched = new HashSet<>();
        for (final Request request : this.open.values()) {
            if (!request.late(slots)) {
                does(request, slots);
            }
            touched.addAll(touched(request));
        }
        slots.forEach((at, item) -> {
            final BedrockItem there = at.container().getItem(at.slot());
            if (!same(there, item) || !Objects.equals(there.netId(), item.netId())) {
                at.container().setItem(at.slot(), item);
            }
        });
        this.words.keySet().retainAll(touched);
    }

    /** What the bot could tell apart. */
    static boolean same(final BedrockItem one, final BedrockItem other) {
        return one == other || (one.isEmpty() ? other.isEmpty() : one.amount() == other.amount() && Clicks.stacks(one, other));
    }

    private BedrockItem word(final Slot at) {
        return this.words.getOrDefault(at, now(at));
    }

    /** The number by which a request names a stack: 0 for none. */
    static int stack(final BedrockItem item) {
        return item.isEmpty() || item.netId() == null ? 0 : item.netId();
    }

    private static BedrockItem now(final Slot at) {
        return at.container().getItem(at.slot());
    }

    private static List<Slot> touched(final Request request) {
        return request.moves().stream().flatMap(move -> move.places().stream()).map(Slot::new).toList();
    }

    /** What a request makes of the slots. A stack that it touched goes by its number until Geyser names it. */
    private static void does(final Request request, final Map<Slot, BedrockItem> slots) {
        for (final Move move : request.moves()) {
            final Slot from = new Slot(move.from());
            final BedrockItem source = slots.get(from);
            final Slot to = move.to() == null ? null : new Slot(move.to());
            final BedrockItem there = to == null ? BedrockItem.empty() : slots.get(to);
            if (from.equals(to)) {
                continue;
            }
            if (move.action() == Clicks.SWAP) {
                slots.put(to, Clicks.with(source, source.amount(), request.number()));
                slots.put(from, Clicks.with(there, there.amount(), request.number()));
                continue;
            }
            final int count = source.isEmpty() ? 0 : Math.min(move.count(), source.amount());
            if (count == 0 || !there.isEmpty() && !Clicks.stacks(source, there)) {
                continue; // the server changed it meanwhile, and Geyser refuses
            }
            if (to != null) {
                slots.put(to, Clicks.with(source, (there.isEmpty() ? 0 : there.amount()) + count, request.number()));
            }
            slots.put(from, Clicks.with(source, source.amount() - count, request.number()));
        }
    }
}
