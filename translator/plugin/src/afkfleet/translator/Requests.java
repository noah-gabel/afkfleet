package afkfleet.translator;

import java.util.HashMap;
import java.util.HashSet;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.Objects;
import java.util.Set;
import java.util.function.IntPredicate;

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
 * at all, and falls away too.
 */
final class Requests {
    /** So many may be open, and then no more go out. Geyser answers each at once. */
    static final int KEPT = 128;

    /** A request, and its first and last act ({@link Answers}). */
    record Request(int number, int first, int last, List<Move> moves) {
        /** The same, as Geyser reads it in another menu: by the slots' numbers alone. It does nothing if one isn't there. */
        private Request in(final Session session, final Menu menu) {
            final int slots = menu.slots() + Screens.OWN;
            final boolean fits = this.moves.stream().flatMap(move -> move.places().stream()).allMatch(place -> !(place.container() instanceof Menu) || place.slot() < slots);
            return new Request(this.number, this.first, this.last, !fits ? List.of() : this.moves.stream()
                    .map(move -> new Move(move.action(), move.count(), in(session, menu, move.from()), move.to() == null ? null : in(session, menu, move.to()))).toList());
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

    /** What lies in a slot, and whether it's an item of the bot's in a menu. */
    private record Lies(BedrockItem item, boolean bots) {
        private Lies {
            bots &= !item.isEmpty();
        }
    }

    private final Session session;
    private final Map<Integer, Request> open = new LinkedHashMap<>();
    /** Those of them that should have been answered long ago: they're taken for refused, until Geyser says otherwise. */
    private final Set<Integer> late = new HashSet<>();
    /** Geyser's last word on each slot that an open request touches. */
    private final Map<Slot, Lies> words = new HashMap<>();

    Requests(final Session session) {
        this.session = session;
    }

    int kept() {
        return this.open.size();
    }

    /** Whether Geyser still has to answer for a slot. Until then nobody knows for sure what lies there. */
    boolean touches(final Place place) {
        return this.words.containsKey(new Slot(place));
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
        this.session.later(Session.PATIENCE_MS, () -> {
            if (this.open.containsKey(request.number()) && this.late.add(request.number())) {
                this.session.refuse(request.last());
                this.relay();
            }
        });
    }

    /**
     * The first content of a new menu comes. A request doesn't say which menu it's for: one that Geyser hadn't read
     * when it opened this one, it reads in this one.
     */
    void opens(final Menu menu) {
        this.words.keySet().removeIf(at -> at.container() != this.session.inventory().getInventoryContainer());
        this.open.replaceAll((number, request) -> request.in(this.session, menu));
        this.open.values().forEach(this::touch);
    }

    private void touch(final Request request) {
        touched(request).forEach(at -> this.words.putIfAbsent(at, now(at)));
    }

    /** Geyser says what lies in a slot. {@link #lay} puts it there. */
    void says(final Container container, final int slot, final BedrockItem item) {
        final Slot at = new Slot(container, slot);
        final Lies before = this.word(at);
        this.words.put(at, new Lies(item, before.bots() && Clicks.stacks(before.item(), item)));
    }

    /**
     * Geyser has answered the request with this number, and names what lies in the slots since, also in one that the
     * bot didn't think of. Null: no such request is open. Any before it gets no answer any more.
     */
    Request answered(final int number, final boolean refused, final List<Named> named) {
        final Request request = this.open.remove(number);
        if (request != null) {
            this.late.remove(number);
            this.fall(one -> one > number);
        }
        if (request != null && !refused) {
            final Map<Slot, Lies> before = new HashMap<>(this.words);
            does(request, this.words);
            final BedrockItem moved = request.moves().isEmpty() ? BedrockItem.empty() : before.get(new Slot(request.moves().get(0).from())).item();
            for (final Named one : named) {
                final Slot at = new Slot(one.container(), one.slot());
                final Lies now = this.word(at);
                // It names no kind: that of what should lie there, of what lay there, or of what was moved.
                final BedrockItem was = before.getOrDefault(at, now).item();
                final BedrockItem kind = !now.item().isEmpty() ? now.item() : !was.isEmpty() ? was : moved;
                if (kind.isEmpty() && one.count() > 0) {
                    throw new IllegalArgumentException("nobody knows what lies there");
                }
                this.words.put(at, new Lies(Clicks.with(kind, one.count(), one.number()), now.bots() || now.item().isEmpty()));
            }
        }
        this.lay();
        return request;
    }

    /** The server has answered for so many acts, and Geyser read them before it did. */
    void over(final int acts) {
        if (this.fall(one -> this.open.get(one).last() <= acts)) {
            this.relay();
        }
    }

    /** A request that gets no answer any more counts as refused: what lies in its slots is Geyser's last word. */
    private boolean fall(final IntPredicate which) {
        final List<Integer> never = this.open.keySet().stream().filter(which::test).toList();
        never.forEach(number -> {
            this.session.refuse(this.open.remove(number).last());
            this.late.remove(number);
        });
        return !never.isEmpty();
    }

    private void relay() {
        Screens.changes(this.session, () -> {
            this.lay();
            return null;
        });
    }

    /** Puts into the slots what lies there by now. */
    void lay() {
        final Map<Slot, Lies> slots = new HashMap<>(this.words);
        final Set<Slot> touched = new HashSet<>();
        for (final Request request : this.open.values()) {
            if (!this.late.contains(request.number())) {
                does(request, slots);
            }
            touched.addAll(touched(request));
        }
        slots.forEach((at, lies) -> {
            final BedrockItem there = at.container().getItem(at.slot());
            if (!same(there, lies.item()) || !Objects.equals(there.netId(), lies.item().netId())) {
                at.container().setItem(at.slot(), lies.item());
            }
            if (at.container() instanceof Menu menu) {
                menu.holds(at.slot(), lies.bots());
            }
        });
        this.words.keySet().retainAll(touched);
    }

    /** What the bot could tell apart. */
    static boolean same(final BedrockItem one, final BedrockItem other) {
        return one == other || (one.isEmpty() ? other.isEmpty() : one.amount() == other.amount() && Clicks.stacks(one, other));
    }

    private Lies word(final Slot at) {
        return this.words.getOrDefault(at, now(at));
    }

    private static Lies now(final Slot at) {
        return new Lies(at.container().getItem(at.slot()), at.container() instanceof Menu menu && menu.holds(at.slot()));
    }

    private static List<Slot> touched(final Request request) {
        return request.moves().stream().flatMap(move -> move.places().stream()).map(Slot::new).toList();
    }

    /** What a request makes of the slots. A stack that it touched goes by its number until Geyser names it. */
    private static void does(final Request request, final Map<Slot, Lies> slots) {
        for (final Move move : request.moves()) {
            final Slot from = new Slot(move.from());
            final Lies source = slots.get(from);
            final Slot to = move.to() == null ? null : new Slot(move.to());
            final BedrockItem there = to == null ? BedrockItem.empty() : slots.get(to).item();
            if (from.equals(to)) {
                continue;
            }
            if (move.action() == Clicks.SWAP) {
                slots.put(to, new Lies(Clicks.with(source.item(), source.item().amount(), request.number()), true));
                slots.put(from, new Lies(Clicks.with(there, there.amount(), request.number()), true));
                continue;
            }
            final int count = source.item().isEmpty() ? 0 : Math.min(move.count(), source.item().amount());
            if (count == 0 || !there.isEmpty() && !Clicks.stacks(source.item(), there)) {
                continue; // the server changed it meanwhile, and Geyser refuses
            }
            if (to != null) {
                slots.put(to, new Lies(Clicks.with(source.item(), (there.isEmpty() ? 0 : there.amount()) + count, request.number()), true));
            }
            slots.put(from, new Lies(Clicks.with(source.item(), source.item().amount() - count, request.number()), source.bots()));
        }
    }
}
