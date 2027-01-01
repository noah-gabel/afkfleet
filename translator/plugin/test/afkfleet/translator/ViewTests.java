package afkfleet.translator;

import java.util.ArrayDeque;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Deque;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.Random;
import java.util.TreeMap;
import java.util.TreeSet;

import com.viaversion.viaversion.api.minecraft.BlockPosition;
import com.viaversion.viaversion.exception.InformativeException;
import net.raphimc.viabedrock.protocol.data.enums.bedrock.generated.ContainerEnumName;
import afkfleet.translator.Clicks.Move;
import afkfleet.translator.Play.Asked;
import afkfleet.translator.Play.Close;
import afkfleet.translator.Play.Heard;
import afkfleet.translator.Play.Named;
import afkfleet.translator.Play.Spot;
import afkfleet.translator.Play.Stack;
import afkfleet.translator.Play.Step;
import afkfleet.translator.Screens.Place;

import static afkfleet.translator.Play.NOTHING;
import static afkfleet.translator.Tests.same;
import static afkfleet.translator.Tests.test;

/**
 * What the bot sees of a menu, against what lies there. After any word of the server's it's that word, and on top of it
 * only what was clicked later and has no answer yet. Packets are on their way all the time: the bot clicks before it
 * has heard what it was told, and the server says something before it has read the click.
 */
final class ViewTests {
    /** So many made-up evenings of each kind: the same ones each time. */
    private static final int SEEDS = 200;
    private static final int MENU = 27;
    private static final int CURSOR = MENU + Screens.OWN;
    /** The bot's side has no room for a window yet: Geyser tries again. */
    private static final String NOT_NOW = "not now";

    /** What came of it: clicks made with something still to be heard, and words of the server's with a request still to be read. */
    private static int steps;
    private static int early;
    private static int late;

    private ViewTests() {
    }

    static void add() {
        told();
        crossed();
        gone();
        for (final Ways ways : Ways.values()) {
            for (int kind = 0; kind < 4; kind++) {
                final boolean waits = kind % 2 == 0;
                final boolean silent = kind > 1;
                test("in a menu that " + ways.what + " the bot ends up seeing what lies there, " + (waits ? "one act at a time" : "whenever it clicks")
                    + (silent ? ", at a server that answers by its statistics alone" : ""), () -> {
                    steps = early = late = 0;
                    for (int seed = 0; seed < SEEDS; seed++) {
                        new World(ways, waits, false, silent, seed).plays(15);
                    }
                    same(true, steps > 200 * SEEDS && early > 10 * SEEDS && late > 3 * SEEDS); // or it tries nothing of it
                });
            }
        }
        for (final Ways ways : List.of(Ways.DOES_IT, Ways.MOVES_IT_ITSELF)) {
            test("in one that " + ways.what + " and does nothing by itself, no click is refused", () -> {
                for (int seed = 0; seed < SEEDS; seed++) {
                    new World(ways, true, true, false, seed).plays(15);
                }
            });
        }
    }

    private static void told() {
        test("what the server shows between two stacks of a batch waits for the batch's end", () -> {
            final Play play = Play.answering();
            final Map<Integer, Stack> own = new HashMap<>(Map.of(9, play.diamonds(64), 10, play.diamonds(63), 11, play.diamonds(62)));
            final Map<Integer, Stack> menu = new HashMap<>();
            final Map<Integer, Stack> all = Map.copyOf(own);
            play.gives(own);
            play.opens(menu);
            play.told();
            for (int stack = 0; stack < 3; stack++) {
                play.shifts(27 + stack, stack, all.get(9 + stack));
            }
            play.asks();
            for (int stack = 0; stack < 3; stack++) {
                play.passes(50);
                same(List.of(), play.told());
                menu.put(stack, own.remove(9 + stack)); // it cancels the click, and moves the stack itself
                play.gives(own);
                play.shows(menu);
                play.cursor(null);
                play.follows();
            }
            play.passes(200);
            play.follows();
            same(List.of("answer"), play.told()); // it's as the bot saw it all the time
        });
        test("the bot is told of a slot by a number of its own, and not again of what it knows", () -> {
            final Play play = Play.answering();
            final Stack stack = play.gold(5);
            play.opens(Map.of(3, stack));
            play.told();
            final int number = play.number;
            play.menuSlot(3, stack);
            play.cursor(null);
            play.ownSlot(0, null);
            same(List.of(), play.told());
            play.menuSlot(3, stack.with(6));
            same(List.of("slot 3:6"), play.told());
            same(number + 1, play.number);
            play.cursor(stack); // which has no number of its own, so the whole content goes
            same(List.of("all 3:6 cursor:5"), play.told());
            same(number + 2, play.number);
        });
        test("a click on what the bot hadn't heard of yet is answered with the whole content", () -> {
            for (final String what : List.of("the slot", "the same again", "the cursor", "its own slot", "the whole menu", "another slot")) {
                final Play play = Play.answering();
                final Stack stack = play.diamonds(64);
                play.gives(Map.of(0, play.gold(1)));
                play.opens(Map.of(0, stack, 5, play.gold(3)));
                final int number = play.number;
                switch (what) {
                    case "the slot" -> play.menuSlot(0, stack.with(7));
                    case "the same again" -> {
                        play.menuSlot(0, stack.with(7));
                        play.menuSlot(0, stack);
                    }
                    case "the cursor" -> {
                        play.cursor(play.gold(1));
                        play.cursor(null);
                    }
                    case "its own slot" -> play.ownSlot(2, play.gold(9));
                    case "the whole menu" -> play.shows(Map.of(0, stack, 5, play.gold(4)));
                    default -> play.menuSlot(5, play.gold(4));
                }
                play.told();
                play.clicks(Play.MENU, number, 0, 2, 2, Map.of(0, NOTHING, 56, stack), NOTHING);
                play.asks();
                play.follows();
                final List<String> told = play.told();
                same(what + (what.equals("another slot") ? " 1 answer" : " 2 answer"), what + " " + told.size() + " " + told.get(told.size() - 1));
            }
        });
    }

    private static void crossed() {
        test("what the server showed before Geyser read the click is not what the click left", () -> {
            final Play play = Play.answering();
            final Stack stack = play.diamonds(64);
            play.opens(Map.of(0, stack));
            play.told();
            play.late = true;
            play.takes(0, stack);
            play.asks();
            play.shows(Map.of(0, stack, 8, play.gold(1))); // it was on its way
            play.cursor(null);
            same(true, play.held().endsWith("cursor:64#-1"));
            play.names(-1, List.of(new Named(ContainerEnumName.LevelEntityContainer, 0, 0, 0), new Named(ContainerEnumName.CursorContainer, 0, 64, stack.number())));
            play.follows();
            same(List.of("answer", "all 8:1 cursor:64"), play.told());
            same(true, play.held().endsWith("cursor:64#" + stack.number()));
        });
        test("a click finds as many as the server had put there by then", () -> {
            final Play play = Play.answering();
            final Stack stack = play.diamonds(64);
            play.opens(Map.of(0, stack));
            play.told();
            play.late = true;
            play.takes(0, stack);
            play.asks();
            play.menuSlot(0, stack.with(20));
            play.names(-1, List.of(new Named(ContainerEnumName.LevelEntityContainer, 0, 0, 0), new Named(ContainerEnumName.CursorContainer, 0, 20, stack.number())));
            play.follows();
            same(List.of("all cursor:20", "answer"), play.told());
        });
        test("what had no room any more lies where Geyser says, also on the cursor", () -> {
            final Play play = Play.answering();
            play.gives(Map.of(9, play.diamonds(1), 10, play.diamonds(50)));
            play.opens(Map.of(5, play.diamonds(4)));
            play.shifts(27, 0, play.diamonds(1));
            play.asks();
            play.passes(10);
            play.follows();
            play.passes(100);
            play.follows();
            play.sent();
            play.told();
            play.shifts(28, 5, play.diamonds(54));
            play.asks();
            play.passes(10);
            same("-5: put 50 own 10 > menu 5", play.sent().get(0));
            play.late = true;
            play.menuSlot(5, play.diamonds(44));
            play.names(-5, List.of(new Named(ContainerEnumName.InventoryContainer, 10, 0, 0), new Named(ContainerEnumName.LevelEntityContainer, 5, 64, 900),
                new Named(ContainerEnumName.CursorContainer, 0, 30, 901)));
            same("0:1#-3 5:64#900 cursor:30#901", play.held());
            play.passes(100);
            play.follows();
            same("-7: put 30 cursor 0 > own 10", play.sent().stream().filter(line -> line.startsWith("-")).findFirst().orElse("none"));
            play.accepts(-7);
            play.follows();
            same(List.of("all 0:1 5:64 28:30", "answer"), play.told());
        });
        test("the first stack of a batch is put down in one request, whatever it goes onto", () -> {
            final Play play = Play.answering();
            play.gives(Map.of(9, play.diamonds(64)));
            play.opens(Map.of(0, play.diamonds(50)));
            play.clicks(27, 0, 1, Map.of(27, NOTHING, 0, play.diamonds(64), 1, play.diamonds(50)), NOTHING);
            play.asks();
            play.passes(10);
            play.follows();
            same(List.of("-3: put 14 cursor 0 > menu 0, put 50 cursor 0 > menu 1"), play.sent().stream().filter(line -> line.startsWith("-3")).toList());
        });
        test("a click that Geyser reads in the next menu counts there", () -> {
            for (final boolean shown : new boolean[] {true, false}) {
                final Play play = Play.answering();
                play.gives(Map.of(0, play.diamonds(60)));
                play.opens(Map.of());
                play.late = true;
                play.clicks(4, 0, 2, Map.of(4, play.diamonds(60), 54, NOTHING), NOTHING);
                play.asks();
                play.closes();
                play.menu++;
                play.told();
                final List<Named> named = List.of(new Named(ContainerEnumName.LevelEntityContainer, 4, 60, 900), new Named(ContainerEnumName.HotbarContainer, 0, 3, 901));
                if (shown) {
                    play.opens(Map.of(4, play.gold(3), 5, play.gold(4)));
                    play.names(-1, named);
                } else { // it has read it before it shows the menu
                    play.window();
                    play.names(-1, named);
                    play.gives(Map.of(0, play.gold(3)));
                    play.shows(Map.of(4, play.diamonds(60), 5, play.gold(4)));
                }
                play.follows();
                final List<String> told = play.told();
                same("answer", told.get(told.size() - 1));
                same("all 4:60 5:4 54:3", told.stream().filter(line -> line.startsWith("all")).reduce("", (before, last) -> last));
                same("4:60 5:4 54:3", play.held().replaceAll("#[0-9]+", ""));
            }
        });
        test("in a next menu with fewer slots a click counts where Geyser reads it, or nowhere", () -> {
            final Play play = Play.answering();
            play.gives(Map.of(1, play.diamonds(60), 10, play.gold(5), 11, play.diamonds(64), 12, play.diamonds(63)));
            play.opens(Map.of());
            play.late = true;
            play.clicks(10, 1, 2, Map.of(), NOTHING);
            final var inventory = play.session.inventory();
            final Menu wide = new Menu(play.user, (byte) 9, null, new BlockPosition(1, 2, 3), 54);
            play.session.requests.goes(new Requests.Request(-1001, 0, 0, List.of(new Move(Clicks.PUT, 64, Screens.own(inventory, 2), new Place(wide, 11, ContainerEnumName.LevelEntityContainer)))));
            play.session.requests.goes(new Requests.Request(-1003, 0, 0, List.of(new Move(Clicks.PUT, 63, Screens.own(inventory, 3), new Place(wide, 50, ContainerEnumName.LevelEntityContainer)))));
            play.closes();
            play.menu++;
            final Map<Integer, Stack> row = new HashMap<>();
            for (int slot = 9; slot < 27; slot++) {
                row.put(slot, new Stack(8, 1, 0)); // Geyser's filler
            }
            play.opens(row);
            // Nine slots of its own, so the tenth and those behind it are the bot's: a swap of two, a stack onto itself, and one that isn't there.
            same("10:60 11:64 12:63 37:5", play.held().replaceAll("#-?[0-9]+", ""));
            same(List.of(7, 8), List.of(Screens.own(inventory, 1).item().identifier(), Screens.own(inventory, 28).item().identifier()));
        });
        test("an answer that names an item nobody knows ends the connection", () -> {
            final Play play = Play.answering();
            play.gives(Map.of(0, play.diamonds(60)));
            play.opens(Map.of());
            play.late = true;
            play.clicks(4, 0, 2, Map.of(), NOTHING);
            boolean ended = false;
            try {
                play.names(-1, ContainerEnumName.LevelEntityContainer, 9, 5, 900);
            } catch (final InformativeException unknown) {
                ended = true;
            }
            same(true, ended);
        });
        test("a click that Geyser answers after more than five seconds is no ok, and counts all the same", () -> {
            final Play play = Play.answering();
            final Stack stack = play.diamonds(64);
            play.opens(Map.of(0, stack));
            play.told();
            play.late = true;
            play.takes(0, stack);
            play.asks();
            play.passes(5000);
            same("0:64#" + stack.number(), play.held());
            play.accepts(-1);
            same("cursor:64#-1", play.held());
            play.follows();
            same(List.of("all cursor:64", "answer"), play.told());
        });
        test("a stack goes onto no other item that the server has put there meanwhile", () -> {
            final Play play = Play.answering();
            final Stack stack = play.diamonds(64);
            play.gives(Map.of(9, stack));
            play.opens(Map.of());
            play.told();
            play.shifts(27, 0, stack);
            play.asks();
            play.passes(10);
            play.menuSlot(0, play.gold(1));
            play.sent();
            play.follows();
            same(List.of("-3: put 64 cursor 0 > own 9"), play.sent().stream().filter(line -> line.startsWith("-")).toList());
            play.passes(100);
            play.follows();
            same(List.of("all 0:1 27:64", "answer"), play.told());
        });
        test("a stack goes onto another one only once Geyser has answered for that", () -> {
            final Play play = Play.answering();
            play.tells("0124");
            play.gives(Map.of(9, play.diamonds(1), 10, play.diamonds(2), 11, play.diamonds(3)));
            play.opens(Map.of());
            play.told();
            play.shifts(27, 0, play.diamonds(1));
            play.shifts(28, 0, play.diamonds(3));
            play.shifts(29, 0, play.diamonds(6));
            play.asks();
            play.passes(10);
            play.follows();
            play.late = true;
            play.sent();
            play.passes(1000);
            same(List.of(), play.sent().stream().filter(line -> line.startsWith("-")).toList());
            play.accepts(-3);
            play.passes(50);
            same(List.of("-5: put 2 own 10 > menu 0"), play.sent().stream().filter(line -> line.startsWith("-")).toList());
            play.late = false;
            play.passes(100);
            play.follows();
            same(List.of("answer"), play.told());
        });
    }

    private static void gone() {
        test("a click that Geyser never read, as its menu was closed, leaves the bot what it had", () -> {
            final Play play = Play.answering();
            final Stack stack = play.diamonds(64);
            play.gives(Map.of(9, stack, 0, play.gold(2)));
            play.opens(Map.of());
            play.told();
            play.late = true;
            play.clicks(27, 0, 0, Map.of(27, NOTHING), stack);
            play.asks();
            play.closes();
            play.follows();
            play.passes(10);
            same(List.of("CONTAINER_CLOSE", "slot 9:64", "answer", "own 9:64 36:2"), play.told());
        });
        test("what was kept back of the bot's own slots is told although the menu is gone", () -> {
            final Play play = Play.answering();
            final Stack stack = play.diamonds(64);
            play.opens(Map.of(0, stack));
            play.told();
            play.takes(0, stack);
            play.asks();
            play.ownSlot(3, play.gold(7));
            play.closes();
            same(List.of("CONTAINER_CLOSE"), play.told());
            play.passes(10);
            same(List.of(), play.told());
            play.follows();
            same(List.of("answer", "own 39:7"), play.told());
        });
        test("what the bot was told of a menu that it had closed by then is told again", () -> {
            final Play play = Play.answering();
            play.opens(Map.of());
            play.told();
            play.ownSlot(3, play.gold(7)); // on its way as the bot closes it
            play.leaves();
            play.asks();
            play.hasClosed();
            play.follows();
            same(List.of("slot 57:7", "answer", "own 39:7"), play.told());
        });
        test("what the bot wears is told once the menu is closed", () -> {
            final Play play = Play.answering();
            play.opens(Map.of());
            play.told();
            play.content(119, 1, Map.of(0, play.gold(1))); // the offhand
            same(List.of(), play.told());
            play.closes();
            play.passes(10);
            same(List.of("CONTAINER_CLOSE", "own 45:1"), play.told());
        });
    }

    /** What a made-up menu does with a click that Geyser has made in it. */
    private enum Ways {
        DOES_IT("does what is clicked"),
        CANCELS("cancels each click"),
        TAKES_IT("cancels it and takes the bot's stack"),
        MOVES_IT_ITSELF("cancels it and moves the stack itself"),
        TICKS("does it and changes a slot each time"),
        ANY("does any of that");

        private final String what;

        Ways(final String what) {
            this.what = what;
        }
    }

    /**
     * A bot, the plugin and a server, with Geyser in it, each with what it knows. What one of them says lies in a queue
     * until the next one reads it, which may be long after. The slots are counted as the bot sees them: the menu's 27,
     * its own 36, the cursor.
     */
    private static final class World {
        private final Ways ways;
        private final boolean waits;
        /** The server changes nothing by itself. */
        private final boolean quiet;
        /** Its view distance doesn't follow the client's: only the statistics say what it has read, and they close the menu. */
        private final boolean silent;
        private final Random random;
        private final int seed;
        private final Play play;
        private final List<String> log = new ArrayList<>();

        /** What truly lies there, and what the plugin has sent and the server not read yet. */
        private Stack[] here = new Stack[CURSOR + 1];
        private final Deque<Object> toServer = new ArrayDeque<>();
        private int stacks = 1000;
        /** A menu is open at the Java server, and it's shown: Geyser does that once the bot's side has closed the last one. */
        private boolean open;
        private boolean shown;
        private boolean closing;
        private int tries;
        /** The statistics came, which are shown by then too. */
        private int forms;

        /** What the bot sees, by {@link Play#code}, and what the plugin has told it and it hasn't read yet. */
        private final int[] view = new int[CURSOR + 1];
        private final Deque<Heard> toBot = new ArrayDeque<>();
        private int window;
        private int number;
        private int asks;
        private int contents;

        private World(final Ways ways, final boolean waits, final boolean quiet, final boolean silent, final int seed) throws Exception {
            this.play = silent ? Play.silent() : Play.answering();
            this.ways = ways;
            this.waits = waits;
            this.quiet = quiet;
            this.silent = silent;
            this.seed = seed;
            this.random = new Random(seed * 31L + ways.ordinal());
            this.play.late = true;
            this.play.server = this.toServer::add;
            this.play.bot = this.toBot::add;
        }

        private void plays(final int rounds) throws Exception {
            try {
                for (int round = 0; round < rounds; round++) {
                    this.log.clear();
                    if (!this.open) {
                        this.opens();
                    }
                    if (this.quiet) {
                        this.rests();
                    }
                    final int read = this.contents;
                    final int steps = 1 + this.random.nextInt(30);
                    for (int step = 0; step < steps; step++) {
                        this.step();
                    }
                    this.rests();
                    if (this.quiet) {
                        same("no content", this.contents == read || !this.open ? "no content" : this.contents - read + " contents");
                    }
                    if (this.open && this.random.nextInt(3) == 0) {
                        if (this.random.nextBoolean()) {
                            this.leaves();
                        } else {
                            this.closes();
                        }
                        this.rests();
                    }
                }
            } catch (final Throwable fault) {
                throw new AssertionError("seed " + this.seed + ": " + fault + "\n" + String.join("\n", this.log), fault);
            }
        }

        private void step() throws Exception {
            steps++;
            switch (this.random.nextInt(this.quiet ? 7 : 9)) {
                case 0, 1, 2 -> this.clicks();
                case 3, 4 -> this.reads();
                case 5 -> this.hears();
                case 6 -> this.passes(10 * (1 + this.random.nextInt(8)));
                default -> this.says();
            }
            if (!this.quiet && this.window != 0 && this.random.nextInt(60) == 0) {
                this.leaves();
            }
        }

        /** Until nothing is on its way any more. Then everyone has to know the same. */
        private void rests() throws Exception {
            for (int quiet = 0, time = 0; quiet < (this.silent ? 120 : 5); time++) { // 6 s, as nobody may say when a request is over
                final boolean still = this.toServer.isEmpty() && this.toBot.isEmpty() && this.asks == 0;
                quiet = still ? quiet + 1 : 0;
                while (!this.toServer.isEmpty()) {
                    this.reads();
                }
                this.passes(50);
                while (!this.toBot.isEmpty()) {
                    this.hears();
                }
                if (this.silent && time == 60 && quiet == 0 && this.window != 0) {
                    this.leaves(); // while it has items of the bot's in it, the question waits for that
                }
                if (time == 1000) {
                    throw new AssertionError(this.asks + " questions without an answer");
                }
            }
            final int first = this.open ? 0 : MENU;
            final int last = this.open ? CURSOR + 1 : CURSOR;
            final String lies = show(this.codes(), first, last);
            same("the bot sees" + lies, "the bot sees" + show(this.view, first, last));
            final int[] plugins = new int[CURSOR + 1];
            final Menu menu = this.play.session.menu();
            for (int slot = first; slot < last; slot++) {
                final var item = (slot == CURSOR ? Screens.cursor(menu) : slot < MENU ? Screens.place(this.play.session.inventory(), menu, slot)
                    : Screens.own(this.play.session.inventory(), slot - MENU)).item();
                plugins[slot] = item.isEmpty() ? 0 : item.identifier() * 100 + item.amount();
            }
            same("the plugin has" + lies, "the plugin has" + show(plugins, first, last));
            same(0, this.silent ? 0 : this.play.session.requests.kept());
            same(this.open, this.window != 0);
            this.play.sent();
            this.play.told();
        }

        private int[] codes() {
            return Arrays.stream(this.here).mapToInt(Play::code).toArray();
        }

        private static String show(final int[] codes, final int first, final int last) {
            final StringBuilder shown = new StringBuilder();
            for (int slot = first; slot < last; slot++) {
                shown.append(codes[slot] == 0 ? "" : " " + slot + ":" + codes[slot]);
            }
            return shown.toString();
        }

        private void passes(final int millis) {
            this.log.add(millis + " ms");
            this.play.passes(millis);
        }

        // --- The server -----------------------------------------------------------------------------

        private Stack any() {
            return switch (this.random.nextInt(4)) {
                case 0 -> null;
                case 1 -> new Stack(7, 64, this.stacks++);
                case 2 -> new Stack(7, 1 + this.random.nextInt(64), this.stacks++);
                default -> new Stack(8, 1 + this.random.nextInt(64), this.stacks++);
            };
        }

        /** As Geyser does it, a stack keeps its number while its kind stays. */
        private void put(final int slot, final Stack item) {
            final Stack old = this.here[slot];
            this.here[slot] = item == null || item.count() == 0 ? null
                : new Stack(item.kind(), item.count(), old != null && old.kind() == item.kind() ? old.number() : this.stacks++);
        }

        private Map<Integer, Stack> menus() {
            final Map<Integer, Stack> items = new HashMap<>();
            for (int slot = 0; slot < MENU; slot++) {
                if (this.here[slot] != null) {
                    items.put(slot, this.here[slot]);
                }
            }
            return items;
        }

        private static int bedrock(final int slot) {
            return slot - MENU < 27 ? slot - MENU + 9 : slot - MENU - 27;
        }

        private Map<Integer, Stack> own() {
            final Map<Integer, Stack> items = new HashMap<>();
            for (int slot = MENU; slot < CURSOR; slot++) {
                if (this.here[slot] != null) {
                    items.put(bedrock(slot), this.here[slot]);
                }
            }
            return items;
        }

        private void opens() throws Exception {
            for (int slot = 0; slot <= CURSOR; slot++) {
                if (slot < MENU ? this.random.nextInt(3) == 0 : slot < CURSOR && this.random.nextInt(4) == 0) {
                    this.put(slot, this.any());
                } else if (slot < MENU || slot == CURSOR) {
                    this.here[slot] = null;
                }
            }
            this.play.menu = this.play.menu % 100 + 1;
            this.open = true;
            this.log.add("server: opens " + this.play.menu + show(this.codes(), 0, CURSOR));
            this.shown = false;
            this.tries = 0;
            if (!this.closing) {
                this.shows();
            }
        }

        private void shows() throws Exception {
            this.log.add("server: shows it");
            this.shown = true;
            this.play.window();
            this.redraws();
        }

        private void closes() throws Exception {
            this.log.add("server: closes");
            if (this.shown) {
                this.closing = this.play.session.inventory().getPendingCloseContainer() == null || this.closing;
                this.play.cursor(null);
                this.play.closes();
            } else {
                this.play.gives(this.own());
            }
            this.closed();
        }

        /** The bot's side closes a window, or says that it's closed. Geyser says the same back. */
        private void reads(final Close close) throws Exception {
            this.log.add("server: reads the close of " + close.window());
            this.play.hasClosed(close.window());
            if (close.window() < 0 && this.open) {
                if (++this.tries == 7) {
                    this.closed(); // Geyser gives up
                } else {
                    this.toServer.add(NOT_NOW);
                }
                return;
            }
            this.closing = false;
            if (this.open && this.shown && close.window() == this.play.menu) {
                this.closed();
            } else if (this.open && !this.shown) {
                this.shows();
            }
            this.forms();
        }

        private void forms() throws Exception {
            for (; this.forms > 0 && !this.closing; this.forms--) {
                this.log.add("server: shows the statistics");
                this.play.statistics();
            }
        }

        /** What lay on the cursor goes back to the bot. */
        private void closed() throws Exception {
            this.open = false;
            this.shown = false;
            final Stack carried = this.here[CURSOR];
            this.here[CURSOR] = null;
            for (int slot = MENU; carried != null && slot < CURSOR; slot++) {
                if (this.here[slot] == null) {
                    this.put(slot, carried);
                    this.play.ownSlot(bedrock(slot), this.here[slot]);
                    break;
                }
            }
        }

        private void redraws() throws Exception {
            if (!this.shown) {
                return; // all of it comes with the window
            }
            this.play.gives(this.own());
            this.play.shows(this.menus());
            this.play.cursor(this.here[CURSOR]);
        }

        private void tells(final int slot) throws Exception {
            if (!this.shown) {
                return;
            }
            if (slot == CURSOR) {
                this.play.cursor(this.here[slot]);
            } else if (slot < MENU) {
                this.play.menuSlot(slot, this.here[slot]);
            } else {
                this.play.ownSlot(bedrock(slot), this.here[slot]);
            }
        }

        /** Something of its own. */
        private void says() throws Exception {
            if (!this.open) {
                return;
            }
            late += this.toServer.stream().anyMatch(Asked.class::isInstance) ? 1 : 0;
            switch (this.random.nextInt(8)) {
                case 0 -> {
                    this.log.add("server: shows all again");
                    this.redraws();
                }
                case 1 -> {
                    this.log.add("server: gives the bot's own again");
                    if (this.shown) {
                        this.play.gives(this.own());
                    }
                }
                case 2 -> {
                    final int slot = this.random.nextInt(CURSOR + 1);
                    this.log.add("server: says " + slot + " again");
                    this.tells(slot);
                }
                case 3 -> {
                    if (this.random.nextInt(4) == 0) {
                        this.closes();
                        if (this.random.nextBoolean()) {
                            this.opens();
                        }
                    }
                }
                default -> {
                    final int slot = this.random.nextInt(6) == 0 ? CURSOR : this.random.nextInt(CURSOR);
                    final Stack old = this.here[slot];
                    this.put(slot, old != null && this.random.nextBoolean() ? old.with(1 + this.random.nextInt(64)) : this.any());
                    this.log.add("server: " + slot + " is " + this.here[slot]);
                    this.tells(slot);
                }
            }
        }

        /** The next of what the plugin has sent. */
        private void reads() throws Exception {
            final Object next = this.toServer.poll();
            if (next instanceof Integer distance) {
                if (!this.silent) {
                    this.log.add("server: gives " + distance);
                    this.play.sees(distance);
                }
            } else if (next instanceof Asked asked && this.open) {
                this.does(asked);
            } else if (next instanceof Close close) {
                this.reads(close);
            } else if (next == NOT_NOW && this.open) {
                this.shows();
            } else if (next instanceof String && next != NOT_NOW) {
                if (this.open) {
                    this.closes(); // Geyser does, before it shows a form
                }
                this.forms++;
                this.forms();
            }
        }

        private int at(final Spot spot) {
            return switch (spot.container()) {
                case "menu" -> spot.slot();
                case "own" -> MENU + (spot.slot() < 9 ? spot.slot() + 27 : spot.slot() - 9);
                default -> CURSOR;
            };
        }

        private boolean knows(final Spot spot) {
            final Stack there = this.here[this.at(spot)];
            return spot.number() < 0 || spot.number() == (there == null ? 0 : there.number());
        }

        private void does(final Asked asked) throws Exception {
            final Stack[] before = this.here.clone();
            final TreeSet<Integer> touched = new TreeSet<>(List.of(CURSOR));
            boolean taken = true;
            for (final Step step : asked.steps()) {
                taken &= this.knows(step.from()) && (step.to() == null || this.knows(step.to())) && this.does(step, touched);
            }
            if (!taken) {
                this.here = before;
                this.log.add("server: refuses " + asked);
                this.play.refuses(asked.number());
                this.redraws();
                return;
            }
            final List<Named> named = new ArrayList<>();
            for (final int slot : touched) {
                final Stack now = this.here[slot];
                final ContainerEnumName container = slot == CURSOR ? ContainerEnumName.CursorContainer : slot < MENU ? ContainerEnumName.LevelEntityContainer
                    : slot < MENU + 27 ? ContainerEnumName.InventoryContainer : ContainerEnumName.HotbarContainer;
                named.add(new Named(container, slot == CURSOR ? 0 : slot < MENU ? slot : bedrock(slot), now == null ? 0 : now.count(), now == null ? 0 : now.number()));
            }
            this.log.add("server: does " + asked + " " + named);
            this.play.names(asked.number(), named);
            this.java(asked, before);
        }

        /** One step as Geyser clicks it. */
        private boolean does(final Step step, final TreeSet<Integer> touched) {
            final int from = this.at(step.from());
            final Stack source = this.here[from];
            touched.add(from);
            if (step.to() == null) {
                if (source == null || step.count() > source.count()) {
                    return false;
                }
                this.put(from, source.with(source.count() - step.count()));
                return true;
            }
            final int to = this.at(step.to());
            final Stack there = this.here[to];
            touched.add(to);
            if (step.action().equals("swap")) {
                this.put(to, source);
                this.put(from, there);
                return true;
            }
            if (source == null) {
                return true;
            }
            if (there != null && there.kind() != source.kind()) {
                throw new AssertionError("a click onto another item: " + step);
            }
            final int count = Math.min(step.count(), source.count());
            final int fits = Math.min(count, 64 - (there == null ? 0 : there.count()));
            this.put(to, source.with((there == null ? 0 : there.count()) + fits));
            if (from == CURSOR || to == CURSOR) {
                this.put(from, source.with(source.count() - fits));
            } else {
                // What has no room stays on the cursor. One that carries something lays it into a free slot meanwhile.
                int rest = CURSOR;
                for (int slot = CURSOR - 1; slot >= MENU && this.here[CURSOR] != null && rest == CURSOR; slot--) {
                    rest = this.here[slot] == null ? slot : rest;
                }
                if (this.here[rest] != null) {
                    return false;
                }
                touched.add(rest);
                this.put(from, source.with(source.count() - count));
                this.put(rest, source.with(count - fits));
            }
            return true;
        }

        /** What the Java server and its menu make of it, right behind Geyser's answer. */
        private void java(final Asked asked, final Stack[] before) throws Exception {
            final Ways way = this.ways == Ways.ANY ? Ways.values()[this.random.nextInt(Ways.ANY.ordinal())] : this.ways;
            final int from = this.at(asked.steps().get(0).from());
            final Stack stack = before[from];
            switch (way) {
                case DOES_IT -> {
                }
                case TICKS -> {
                    final int slot = this.random.nextInt(MENU);
                    this.put(slot, this.any());
                    this.log.add("server: ticks, " + slot + " is " + this.here[slot]);
                    this.tells(slot);
                }
                case CANCELS -> {
                    this.back(before);
                    this.redraws();
                }
                case TAKES_IT -> {
                    this.back(before);
                    if (from >= MENU && from < CURSOR) {
                        this.put(from, null);
                    }
                    this.redraws();
                }
                case MOVES_IT_ITSELF -> {
                    if (from < MENU || from == CURSOR || stack == null) {
                        return; // and everything else it lets happen
                    }
                    this.back(before);
                    Stack left = stack;
                    for (final boolean empty : new boolean[] {false, true}) {
                        for (int slot = 0; left != null && slot < MENU; slot++) {
                            final Stack there = this.here[slot];
                            if (empty ? there == null : there != null && there.kind() == left.kind() && there.count() < 64) {
                                final int more = Math.min(left.count(), 64 - (there == null ? 0 : there.count()));
                                this.put(slot, left.with(more + (there == null ? 0 : there.count())));
                                left = left.count() == more ? null : left.with(left.count() - more);
                            }
                        }
                    }
                    this.put(from, left);
                    this.redraws();
                }
                default -> throw new IllegalStateException();
            }
        }

        private void back(final Stack[] before) {
            for (int slot = 0; slot <= CURSOR; slot++) {
                this.put(slot, before[slot]);
            }
        }

        // --- The bot --------------------------------------------------------------------------------

        private void hears() {
            final Heard heard = this.toBot.poll();
            if (heard == null) {
                return;
            }
            this.log.add("bot: hears " + heard.kind() + " of " + heard.window() + " #" + heard.number() + " " + heard.slot()
                + (heard.items().length == 0 ? "" : heard.items().length == 1 ? ":" + heard.items()[0] : show(heard.items(), 0, heard.items().length)));
            switch (heard.kind()) {
                case AWARD_STATS -> this.asks--;
                case OPEN_SCREEN -> {
                    this.window = heard.window();
                    this.number = 0;
                }
                case CONTAINER_CLOSE -> this.window = 0;
                case SET_CURSOR_ITEM -> this.view[CURSOR] = heard.items()[0];
                case CONTAINER_SET_SLOT -> {
                    if (heard.window() == 0) {
                        this.view[MENU + heard.slot() - 9] = heard.items()[0];
                    } else if (heard.window() == this.window) {
                        this.view[heard.slot()] = heard.items()[0];
                        this.number = heard.number();
                    }
                }
                case CONTAINER_SET_CONTENT -> {
                    if (heard.window() == 0) {
                        System.arraycopy(heard.items(), 9, this.view, MENU, Screens.OWN);
                    } else if (heard.window() == this.window) {
                        System.arraycopy(heard.items(), 0, this.view, 0, CURSOR + 1);
                        this.number = heard.number();
                        this.contents++;
                    }
                }
                default -> {
                }
            }
        }

        private void leaves() throws Exception {
            this.log.add("bot: leaves");
            this.play.leaves(this.window);
            this.window = 0;
            this.asks();
        }

        private void asks() throws Exception {
            this.asks++;
            this.play.asks();
        }

        private void clicks() throws Exception {
            if (this.window == 0 || this.waits && this.asks > 0) {
                return;
            }
            final int slot = this.random.nextInt(CURSOR);
            final int there = this.view[slot];
            final int held = this.view[CURSOR];
            final int fits = there == 0 ? 64 : 64 - there % 100;
            final int kind = this.quiet && this.ways == Ways.MOVES_IT_ITSELF ? 6 : this.random.nextInt(8);
            if (this.quiet && held > 0 && kind > 4) {
                return; // with a stack on the cursor the plugin moves no other one
            }
            switch (kind) {
                case 0, 1 -> { // the left button
                    if (held == 0 && there > 0) {
                        this.click(slot, 0, 0, Map.of(slot, 0, CURSOR, there));
                    } else if (held > 0 && there > 0 && there / 100 != held / 100) {
                        this.click(slot, 0, 0, Map.of(slot, held, CURSOR, there));
                    } else if (held > 0 && fits > 0) {
                        final int more = Math.min(fits, held % 100);
                        this.click(slot, 0, 0, Map.of(slot, held / 100 * 100 + there % 100 + more, CURSOR, less(held, more)));
                    }
                }
                case 2 -> { // the right one
                    if (held == 0 && there % 100 > 1) {
                        final int half = there % 100 - there % 100 / 2;
                        this.click(slot, 1, 0, Map.of(slot, less(there, half), CURSOR, there / 100 * 100 + half));
                    } else if (held % 100 > 1 && fits > 0 && (there == 0 || there / 100 == held / 100)) {
                        this.click(slot, 1, 0, Map.of(slot, held / 100 * 100 + there % 100 + 1, CURSOR, less(held, 1)));
                    }
                }
                case 3 -> { // a number key
                    final int key = this.random.nextInt(9);
                    final int other = MENU + 27 + key;
                    if (slot != other && (there > 0 || this.view[other] > 0)) {
                        this.click(slot, key, 2, Map.of(slot, this.view[other], other, there));
                    }
                }
                case 4 -> { // Q, or beside the menu
                    if (held == 0 && there > 0) {
                        this.click(slot, 0, 4, Map.of(slot, less(there, 1)));
                    } else if (held > 0) {
                        this.click(-999, 0, 0, Map.of(CURSOR, 0));
                    }
                }
                case 5 -> this.shift(slot);
                default -> { // the bot's stacks, one after the other, not all in one tick
                    boolean any = false;
                    for (int own = MENU; own < CURSOR; own++) {
                        if (this.view[own] > 0 && this.random.nextInt(3) > 0) {
                            any |= this.shifted(own);
                            if (this.random.nextInt(4) == 0) {
                                this.passes(10 * this.random.nextInt(8));
                            }
                            if (!this.quiet && this.random.nextInt(6) == 0) {
                                this.reads();
                            }
                        }
                    }
                    if (any) {
                        this.asks();
                    }
                }
            }
        }

        private static int less(final int code, final int count) {
            return code % 100 == count ? 0 : code - count;
        }

        private void click(final int slot, final int button, final int mode, final Map<Integer, Integer> sees) throws Exception {
            this.sees(slot, button, mode, sees);
            this.asks();
        }

        private void shift(final int slot) throws Exception {
            if (this.shifted(slot)) {
                this.asks();
            }
        }

        /** Where a Java client sees the stack go: onto others of its kind first. */
        private boolean shifted(final int slot) throws Exception {
            final Map<Integer, Integer> sees = new HashMap<>();
            final int first = slot < MENU ? MENU : 0;
            final int last = slot < MENU ? CURSOR : MENU;
            int left = this.view[slot];
            for (final boolean empty : new boolean[] {false, true}) {
                for (int to = first; left > 0 && to < last; to++) {
                    final int there = this.view[to];
                    if (empty ? there == 0 : there > 0 && there / 100 == left / 100 && there % 100 < 64) {
                        final int more = Math.min(left % 100, 64 - there % 100);
                        sees.put(to, left / 100 * 100 + there % 100 + more);
                        left = less(left, more);
                    }
                }
            }
            if (sees.isEmpty()) {
                return false;
            }
            sees.put(slot, left);
            this.sees(slot, 0, 1, sees);
            return true;
        }

        /** The bot clicks, and shows at once what it makes of it. */
        private void sees(final int slot, final int button, final int mode, final Map<Integer, Integer> sees) throws Exception {
            early += this.toBot.isEmpty() ? 0 : 1;
            this.log.add("bot: clicks " + slot + " " + button + " " + mode + " #" + this.number + " of " + this.window + " " + new TreeMap<>(sees));
            sees.forEach((at, code) -> this.view[at] = code);
            final Map<Integer, Stack> expected = new HashMap<>();
            sees.forEach((at, code) -> {
                if (at != CURSOR) {
                    expected.put(at, stack(code));
                }
            });
            this.play.clicks(this.window, this.number, slot, button, mode, expected, stack(this.view[CURSOR]));
        }

        private static Stack stack(final int code) {
            return code == 0 ? NOTHING : new Stack(code / 100, code % 100, 0);
        }
    }
}
