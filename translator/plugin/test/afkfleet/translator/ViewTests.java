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
import java.util.function.Predicate;

import com.viaversion.viaversion.api.minecraft.BlockPosition;
import com.viaversion.viaversion.exception.InformativeException;
import com.viaversion.viaversion.protocols.v26_3to26_4.packet.ClientboundPackets26_4;
import net.raphimc.viabedrock.protocol.data.enums.bedrock.generated.ContainerEnumName;
import net.raphimc.viabedrock.protocol.data.enums.java.generated.PlayerActionAction;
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
 *
 * <p>Every click's fate is judged as the agent does it (`ClickGate` in fleet-core): "ok" only if everything that the bot
 * saw it do was so at the server as it answered. And no stack goes that isn't the one the bot clicked on.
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
    /** How the clicks ended, and how often a menu ended with something of the bot's still to be read, by a close or a move. */
    private static int ok;
    private static int refused;
    private static int replaced;
    private static int unanswered;
    private static int cut;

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
                    + (silent ? ", at a server that doesn't answer" : ""), () -> {
                    steps = early = late = ok = refused = replaced = unanswered = cut = 0;
                    for (int seed = 0; seed < SEEDS; seed++) {
                        new World(ways, waits, false, silent, seed).plays(15);
                    }
                    final String tried = steps + " steps, " + early + " early, " + late + " late, " + ok + " ok, " + refused + " rejected, " + replaced + " replaced, "
                        + unanswered + " unanswered, " + cut + " cut";
                    final boolean enough = steps > 200 * SEEDS && early > (waits ? 1 : 10) * SEEDS && late > 3 * SEEDS && refused > SEEDS && replaced > SEEDS && cut > SEEDS / 3
                        && (silent ? ok == 0 && unanswered > SEEDS : ok > SEEDS || ways != Ways.DOES_IT && ways != Ways.TICKS);
                    same("enough of it", enough ? "enough of it" : tried);
                });
            }
        }
        // The only one of 1,500 that found it: only with the whole content does the bot see what lies there.
        test("a bot that stops waiting for a click that came to something else is told the whole menu", () -> new World(Ways.DOES_IT, false, false, true, 282).plays(15));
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
                same(what + (what.equals("another slot") || what.equals("the whole menu") ? " 1 answer" : " 2 answer"), what + " " + told.size() + " " + told.get(told.size() - 1));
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
            same(List.of("answer", "slot 8:1"), play.told());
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
                same(shown ? List.of("all 4:3 5:4 54:60", "slot 4:60", "slot 54:3") : List.of("all 4:60 5:4 54:3"), told.stream().filter(line -> line.startsWith("all") || line.startsWith("slot")).toList());
                same(1L, told.stream().filter("answer"::equals).count());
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
            play.session.requests.goes(new Requests.Request(-1001, 0, 0, 1, List.of(new Move(Clicks.PUT, 64, Screens.own(inventory, 2), new Place(wide, 11, ContainerEnumName.LevelEntityContainer)))));
            play.session.requests.goes(new Requests.Request(-1003, 0, 0, 1, List.of(new Move(Clicks.PUT, 63, Screens.own(inventory, 3), new Place(wide, 50, ContainerEnumName.LevelEntityContainer)))));
            play.closes();
            play.menu++;
            final Map<Integer, Stack> row = new HashMap<>();
            for (int slot = 9; slot < 27; slot++) {
                row.put(slot, new Stack(8, 1, 0)); // Geyser's filler
            }
            play.opens(row);
            for (final int request : new int[] {-1, -1001, -1003}) {
                play.accepts(request);
            }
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
        test("the bot hears at once what Geyser makes of a click after more than five seconds", () -> {
            final Play play = Play.answering();
            final Stack stack = play.diamonds(64);
            play.opens(Map.of(0, stack));
            play.told();
            play.late = true;
            play.takes(0, stack);
            play.asks();
            play.passes(5000);
            same(List.of(), play.told());
            play.refuses(-1);
            same(List.of("all 0:64"), play.told()); // the bot waits no longer, so it hears at once
            play.follows();
            same(List.of("answer"), play.told());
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
            same(List.of("CONTAINER_CLOSE", "own 9:64 36:2", "answer"), play.told());
        });
        test("a \"no\" in the last menu is none to a click in the next one", () -> {
            final Play play = Play.answering();
            final Stack next = play.gold(5);
            play.opens(Map.of(0, play.diamonds(64)));
            play.told();
            play.late = true;
            play.takes(0, play.diamonds(64));
            play.asks();
            play.refuses(-1);
            play.closes();
            play.menu++;
            play.opens(Map.of(0, next));
            play.told();
            play.takes(0, next);
            play.asks();
            play.follows(); // for the first one
            same(List.of("answer"), play.told());
        });
        test("nothing is laid on a stack that Geyser refuses it for", () -> {
            final Play play = Play.silent();
            final Stack stack = play.diamonds(58);
            play.gives(Map.of(9, stack));
            play.opens(Map.of());
            play.late = true;
            play.shifts(27, 0, stack);
            play.passes(10);
            play.told();
            play.cursor(play.diamonds(60)); // the server has put others there meanwhile
            same(List.of("all 27:58 cursor:60"), play.told());
        });
        test("a click goes only if what the bot saw there is so by then, and be it what it expected of an earlier one", () -> {
            final Play play = Play.answering();
            final Stack stack = play.diamonds(64);
            final Stack one = play.diamonds(1);
            final Stack gold = play.gold(5);
            play.gives(Map.of(9, stack, 0, one));
            play.opens(Map.of(3, gold));
            play.told();
            play.shifts(27, 0, stack); // it holds up those behind it
            play.asks();
            play.passes(10);
            play.clicks(3, 0, 2, Map.of(3, one, 54, gold), NOTHING);
            play.asks();
            play.shifts(54, 5, gold);
            play.asks();
            play.menuSlot(3, play.gold(6)); // so the second one doesn't go
            for (int time = 0; time < 4; time++) {
                play.follows();
                play.passes(100);
            }
            same(List.of(), play.sent().stream().filter(line -> line.startsWith("-") && line.contains("own 0")).toList());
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
            play.passes(10);
            same(List.of("CONTAINER_CLOSE", "own 39:7"), play.told());
            play.follows();
            same(List.of("answer"), play.told());
        });
        test("a slot of the bot's that changes behind a menu that it never saw is told once that one is gone", () -> {
            final Play play = Play.answering();
            play.window();
            play.ownSlot(3, play.gold(7));
            same(List.of(), play.told());
            play.closes();
            play.passes(10);
            same(List.of("own 39:7"), play.told());
        });
        test("what the bot drops as the next menu opens is what it had heard of by then", () -> {
            for (final boolean heard : new boolean[] {true, false}) {
                for (final boolean shown : new boolean[] {true, false}) {
                    final Play play = Play.answering();
                    final Stack gold = play.gold(3);
                    play.gives(Map.of(0, play.diamonds(64)));
                    play.opens(Map.of(4, gold));
                    play.takes(4, gold);
                    play.asks();
                    if (heard) {
                        play.follows();
                    }
                    play.ownSlot(0, play.diamonds(1)); // in its hand, and kept back while the click has no answer
                    if (heard) {
                        play.closes();
                        play.passes(10);
                    }
                    play.together(() -> {
                        if (!heard) {
                            play.closes();
                        }
                        play.menu++;
                        if (shown) {
                            play.opens(Map.of());
                        } else {
                            play.window();
                        }
                    });
                    play.sent();
                    play.told();
                    play.drops(PlayerActionAction.DROP_ALL_ITEMS);
                    same(heard ? List.of("drops") : List.of(), play.sent());
                    same(heard ? List.of() : List.of(shown ? "slot 54:1" : "slot 36:1"), play.told());
                }
            }
        });
        test("what the server says of the bot's slots stays, also while Geyser hasn't read a click in the menu that it closes", () -> {
            for (final boolean alone : new boolean[] {true, false}) {
                final Play play = Play.answering();
                final Stack stack = play.diamonds(64);
                play.gives(Map.of(9, stack));
                play.opens(Map.of());
                play.late = true;
                play.takes(27, stack);
                play.asks();
                play.leaves();
                play.asks();
                if (alone) {
                    play.ownSlot(9, play.gold(3));
                } else {
                    play.gives(Map.of(9, play.gold(3)));
                }
                play.hasClosed();
                play.passes(10);
                same("3 gold", Play.what(Screens.own(play.session.inventory(), 0).item()));
            }
        });
        test("a menu drawn anew is told whole, a few slots of it alone", () -> {
            final Play play = Play.answering();
            play.opens(Map.of());
            play.told();
            final Map<Integer, Stack> items = new HashMap<>();
            for (int slot = 0; slot < 9; slot++) {
                items.put(slot, play.gold(1));
            }
            play.shows(items);
            same(9L, play.told().stream().filter(line -> line.startsWith("slot")).count());
            for (int slot = 0; slot < 10; slot++) {
                items.put(slot, play.gold(2));
            }
            play.shows(items);
            same(1, play.told().size());
        });
        test("a click that waits doesn't go for a stack that came since, also of the same kind and as many", () -> {
            final Play play = Play.answering();
            final Stack gold = play.gold(5);
            final Stack stack = play.diamonds(64);
            play.gives(Map.of(9, stack));
            play.opens(Map.of(4, gold));
            play.takes(4, gold);
            play.asks();
            play.follows();
            play.puts(0, gold);
            play.shifts(27, 1, stack);
            play.takes(0, gold);
            play.asks();
            play.passes(10);
            play.menuSlot(0, play.diamonds(1));
            play.menuSlot(0, play.gold(5));
            for (int answer = 0; answer < 4; answer++) {
                play.follows();
                play.passes(60);
            }
            same(List.of(), play.sent().stream().filter(line -> line.endsWith("take 5 menu 0 > cursor 0")).toList());
            same("0:5 1:64", play.held().replaceAll("#-?[0-9]+", ""));
        });
        test("right behind the bot's close a drop goes only for what the bot had heard of", () -> {
            for (final boolean news : new boolean[] {true, false}) {
                final Play play = Play.answering();
                final Stack gold = play.gold(3);
                play.gives(Map.of(0, play.diamonds(64)));
                play.opens(Map.of(4, gold));
                play.takes(4, gold);
                play.asks();
                if (news) {
                    play.ownSlot(0, play.diamonds(1)); // kept back while the click has no answer
                }
                play.leaves();
                play.sent();
                play.told();
                play.drops(PlayerActionAction.DROP_ALL_ITEMS);
                same(news ? List.of() : List.of("drops"), play.sent());
                same(news ? List.of("slot 36:1") : List.of(), play.told());
            }
        });
        test("a close that the bot tries again goes out once", () -> {
            final Play play = Play.answering();
            play.opens(Map.of());
            play.sent();
            play.leaves();
            play.asks();
            play.leaves();
            play.asks();
            same(1L, play.sent().stream().filter(line -> line.startsWith("closes")).count());
        });
        test("a bot that closes the menu before its click's answer is told what it has", () -> {
            final Play play = Play.answering();
            final Stack stack = play.diamonds(64);
            play.gives(Map.of(9, stack));
            play.opens(Map.of());
            play.takes(27, stack);
            play.asks();
            play.passes(10); // Geyser has done it
            play.leaves();
            play.asks();
            play.told();
            play.follows();
            play.hasClosed();
            play.follows();
            play.passes(10);
            same(true, play.told().stream().anyMatch(line -> line.startsWith("own")));
        });
        test("no click goes while the cursor or the key's slot holds something else than the bot has heard of", () -> {
            for (final boolean key : new boolean[] {false, true}) {
                final Play play = Play.answering();
                final Stack gold = play.gold(5);
                final Stack one = play.gold(1);
                final Stack stack = play.diamonds(3);
                play.gives(Map.of(0, gold));
                play.opens(Map.of(4, one, 8, stack));
                play.takes(4, one);
                play.asks();
                play.passes(10);
                play.sent();
                if (key) {
                    play.ownSlot(0, play.diamonds(1));
                    play.clicks(8, 0, 2, Map.of(8, gold, 54, stack), one);
                } else {
                    play.cursor(null);
                    play.clicks(8, 0, 0, Map.of(8, one), stack);
                }
                play.passes(10);
                same(List.of(), play.sent().stream().filter(line -> line.startsWith("-")).toList());
            }
        });
        test("a second number key waits for no answer: it doesn't go", () -> {
            final Play play = Play.answering();
            final Stack gold = play.gold(5);
            final Stack stack = play.diamonds(3);
            play.opens(Map.of(4, gold, 8, stack));
            play.late = true;
            play.clicks(4, 0, 2, Map.of(4, NOTHING, 54, gold), NOTHING);
            play.clicks(8, 0, 2, Map.of(8, gold, 54, stack), NOTHING);
            same(1L, play.sent().stream().filter(line -> line.startsWith("-")).count());
        });
        test("a click that Geyser passes over, as it answers a later one, isn't done, and is a no", () -> {
            final Play silent = Play.silent();
            final Stack gold = silent.gold(5);
            final Stack stack = silent.diamonds(64);
            silent.opens(Map.of(4, stack, 5, gold));
            silent.late = true;
            silent.clicks(4, 0, 2, Map.of(4, NOTHING, 54, stack), NOTHING);
            silent.clicks(5, 1, 2, Map.of(5, NOTHING, 55, gold), NOTHING);
            silent.accepts(-3);
            same("4:64 55:5", silent.held().replaceAll("#-?[0-9]+", ""));
            final Play play = Play.answering();
            final Stack mine = play.gold(5);
            final Stack theirs = play.gold(5);
            final Stack other = play.diamonds(3);
            play.gives(Map.of(0, mine));
            play.opens(Map.of(4, theirs, 5, other));
            play.told();
            play.late = true;
            play.clicks(4, 0, 2, Map.of(4, mine, 54, theirs), NOTHING); // both look the same
            play.clicks(5, 1, 2, Map.of(5, NOTHING, 55, other), NOTHING);
            play.asks();
            play.accepts(-3);
            play.follows();
            same(List.of("all 4:5 54:5 55:3", "answer"), play.told());
        });
        test("what Geyser refuses is a no, also where both stacks look the same", () -> {
            final Play play = Play.answering();
            final Stack mine = play.gold(5);
            final Stack theirs = play.gold(5);
            play.gives(Map.of(0, mine));
            play.opens(Map.of(4, theirs));
            play.told();
            play.late = true;
            play.clicks(4, 0, 2, Map.of(4, mine, 54, theirs), NOTHING);
            play.asks();
            play.refuses(-1);
            play.follows();
            same(List.of("all 4:5 54:5", "answer"), play.told());
        });
        test("a click in the bot's own inventory is a no: all that it has comes in front of the answer", () -> {
            final Play play = Play.answering();
            final Stack stack = play.diamonds(64);
            play.gives(Map.of(9, stack));
            play.told();
            play.clicks(0, 0, 9, 0, 0, Map.of(9, NOTHING), stack);
            play.asks();
            play.follows();
            same(List.of("own 9:64", "answer"), play.told());
        });
        test("what comes into the bot's hand before the next menu is shown is no drop yet", () -> {
            final Play play = Play.answering();
            play.gives(Map.of(0, play.diamonds(64)));
            play.opens(Map.of());
            play.closes();
            play.passes(10);
            play.menu++;
            play.window();
            play.ownSlot(0, play.gold(1));
            play.sent();
            play.told();
            play.drops(PlayerActionAction.DROP_ALL_ITEMS);
            same(List.of(), play.sent());
            same(List.of("slot 36:1"), play.told());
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
            same(List.of("slot 57:7", "own 39:7", "answer"), play.told());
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
        /** Its view distance doesn't follow the client's, so it never answers. */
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
        /** The world that the bot is in, and what every stack's number stands for. */
        private int dimension;
        private final Map<Integer, Integer> kinds = new HashMap<>();
        private int now;

        /** What the bot sees, by {@link Play#code}, and what the plugin has told it and it hasn't read yet. */
        private final int[] view = new int[CURSOR + 1];
        private final Deque<Heard> toBot = new ArrayDeque<>();
        private int window;
        private int number;
        private int contents;
        /** The bot's questions without an answer: each with its click, if there's one in front of it. */
        private final Deque<Question> asks = new ArrayDeque<>();
        /** What truly lay there as each of the answers that are on their way was given. */
        private final Deque<int[]> truths = new ArrayDeque<>();
        /** The click that is still to get its question, and what the bot saw in the slots of its shift-clicks. */
        private Question click;
        private final Map<Integer, TreeSet<Integer>> seen = new HashMap<>();
        /** A click has had no answer for five seconds: the bot's side takes nothing more in this menu. */
        private boolean stuck;

        /** A click, or with no slots a word: what the bot saw it do, and what came for its window since. */
        private static final class Question {
            private final int window;
            private final boolean batch;
            private final Map<Integer, Integer> sees = new HashMap<>();
            private int asked;
            private boolean corrected;
            private boolean gone;
            private boolean over;

            private Question(final int window, final boolean batch) {
                this.window = window;
                this.batch = batch;
            }
        }

        private World(final Ways ways, final boolean waits, final boolean quiet, final boolean silent, final int seed) throws Exception {
            this.play = silent ? Play.silent() : Play.answering();
            this.ways = ways;
            this.waits = waits;
            this.quiet = quiet;
            this.silent = silent;
            this.seed = seed;
            this.random = new Random(seed * 31L + ways.ordinal());
            this.play.late = true;
            this.play.server = this::goes;
            this.play.bot = heard -> {
                this.log.add("plugin: tells " + heard.kind() + " #" + heard.number());
                this.toBot.add(heard);
                if (heard.kind() == ClientboundPackets26_4.AWARD_STATS) {
                    this.truths.add(this.codes());
                }
            };
        }

        /** Something of the plugin's goes to the server: nothing but clicks, closes and questions, and only for a stack that the bot saw as it clicked. */
        private void goes(final Object sent) {
            if (sent instanceof String command) {
                throw new AssertionError("a command: " + command);
            }
            if (sent instanceof Asked asked) {
                final Spot from = asked.steps().get(0).from();
                final int slot = this.at(from);
                final TreeSet<Integer> saw = this.seen.get(slot);
                final Integer kind = this.kinds.get(from.number());
                final int count = asked.steps().stream().mapToInt(Step::count).sum();
                if (slot != CURSOR && saw != null && asked.steps().get(0).to() != null && !asked.steps().get(0).action().equals("swap")) {
                    if (saw.stream().noneMatch(code -> (kind == null || kind == code / 100) && count <= code % 100)) {
                        throw new AssertionError(asked + " of " + kind + ", but the bot saw " + saw);
                    }
                }
            }
            this.log.add("plugin: " + sent);
            this.toServer.add(sent);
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
                        switch (this.random.nextInt(this.quiet ? 2 : 3)) {
                            case 0 -> this.leaves();
                            case 1 -> this.closes();
                            default -> this.moves();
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
            this.settles();
            this.compares();
            if (!this.asks.isEmpty()) { // it isn't confirmed, and stays so until the bot leaves
                same(true, this.silent && this.open);
                this.leaves();
                this.settles();
                this.compares();
            }
            same(0, this.asks.size());
            same(0, this.play.session.requests.kept());
            this.play.sent();
            this.play.told();
        }

        private void settles() throws Exception {
            for (int quiet = 0, time = 0; quiet < (this.silent ? 120 : 5); time++) { // 6 s: by then the bot doesn't wait any more
                final boolean still = this.toServer.isEmpty() && this.toBot.isEmpty() && (this.silent || this.asks.isEmpty());
                quiet = still ? quiet + 1 : 0;
                while (!this.toServer.isEmpty()) {
                    this.reads();
                }
                this.passes(50);
                while (!this.toBot.isEmpty()) {
                    this.hears();
                }
                if (time == 1000) {
                    throw new AssertionError(this.asks.size() + " questions without an answer");
                }
            }
        }

        private void compares() {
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
            same(this.open, this.window != 0);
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
            this.now += millis;
            this.play.passes(millis);
            this.asks.stream().filter(one -> !one.over && one.asked + Session.PATIENCE_MS < this.now).forEach(one -> {
                one.over = true;
                if (!one.sees.isEmpty()) {
                    unanswered++;
                    this.stuck |= !one.gone && one.window == this.window;
                }
            });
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
            if (this.here[slot] != null) {
                this.kinds.put(this.here[slot].number(), item.kind());
            }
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

        /** To another server behind the same proxy. Geyser closes what was open, and the old server answers nothing any more. */
        private void moves() throws Exception {
            this.log.add("server: moves the bot");
            this.cuts();
            this.toServer.removeIf(next -> next instanceof Integer && this.random.nextBoolean()); // the proxy drops it, or asks the next one
            this.open = false;
            this.shown = false;
            this.closing = false;
            for (int slot = 0; slot <= CURSOR; slot++) {
                this.here[slot] = null;
                this.put(slot, slot < MENU || slot == CURSOR ? null : this.any());
            }
            this.dimension = 1 - this.dimension;
            this.play.moves(this.dimension);
            this.play.gives(this.own());
        }

        /** Whether something of the bot's is still to be read as its menu ends. */
        private void cuts() {
            cut += this.toServer.stream().anyMatch(Asked.class::isInstance) ? 1 : 0;
        }

        private void closes() throws Exception {
            this.log.add("server: closes");
            this.cuts();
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
            this.closing = false;
            if (close.window() < 0 && this.open && this.shown) {
                if (++this.tries == 7) {
                    this.closed(); // Geyser gives up
                } else {
                    this.shown = false;
                    this.toServer.add(NOT_NOW);
                }
                return;
            }
            if (this.open && this.shown && close.window() == this.play.menu) {
                this.closed();
            } else if (this.open && !this.shown) {
                this.shows();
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
                    switch (this.random.nextInt(8)) {
                        case 0 -> this.closes();
                        case 1 -> {
                            this.closes();
                            this.opens();
                        }
                        case 2 -> this.moves();
                        default -> {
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
            } else if (next == NOT_NOW && this.open && !this.shown) {
                this.shows();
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
                case AWARD_STATS -> this.fate(this.asks.remove(), this.truths.remove());
                case OPEN_SCREEN -> {
                    this.ends();
                    this.window = heard.window();
                    this.number = 0;
                }
                case CONTAINER_CLOSE, RESPAWN -> this.ends();
                case SET_CURSOR_ITEM -> {
                    this.view[CURSOR] = heard.items()[0];
                    this.corrects(one -> true);
                }
                case CONTAINER_SET_SLOT -> {
                    if (heard.window() == 0) {
                        this.view[MENU + heard.slot() - 9] = heard.items()[0];
                    } else if (heard.window() == this.window) {
                        this.view[heard.slot()] = heard.items()[0];
                        this.number = heard.number();
                        this.corrects(one -> one.batch || one.sees.containsKey(heard.slot()));
                    }
                }
                case CONTAINER_SET_CONTENT -> {
                    if (heard.window() == 0) {
                        System.arraycopy(heard.items(), 9, this.view, MENU, Screens.OWN);
                    } else if (heard.window() == this.window) {
                        System.arraycopy(heard.items(), 0, this.view, 0, CURSOR + 1);
                        this.number = heard.number();
                        this.contents++;
                        this.corrects(one -> true);
                    }
                }
                default -> {
                }
            }
        }

        private void corrects(final Predicate<Question> which) {
            this.asks.stream().filter(one -> one.window == this.window && which.test(one)).forEach(one -> one.corrected = true);
            if (this.click != null && which.test(this.click)) {
                this.click.corrected = true;
            }
        }

        /** The bot's menu ends: no click in it can be "ok" any more. */
        private void ends() {
            this.window = 0;
            this.stuck = false;
            this.asks.forEach(one -> one.gone = true);
            if (this.click != null) {
                this.click.gone = true;
            }
        }

        /** What the agent makes of a click at its answer. */
        private void fate(final Question one, final int[] truth) {
            if (one.sees.isEmpty() || one.over) {
                return;
            }
            final String fate = one.gone ? "replaced" : one.corrected ? "rejected" : "ok";
            this.log.add("bot: that one is " + fate);
            if (one.gone) {
                replaced++;
            } else if (one.corrected) {
                refused++;
            } else {
                ok++;
                if (!this.waits) {
                    return; // later ones may be done by then, too
                }
                one.sees.forEach((slot, code) -> same("ok: " + slot + " is " + code, "ok: " + slot + " is " + truth[slot]));
            }
        }

        private void leaves() throws Exception {
            this.log.add("bot: leaves");
            this.cuts();
            final int left = this.window;
            this.ends();
            this.play.leaves(left);
            this.asks();
        }

        private void asks() throws Exception {
            final Question one = this.click == null ? new Question(0, false) : this.click;
            this.click = null;
            one.asked = this.now;
            this.asks.add(one);
            this.play.asks();
        }

        /** A line, or another slot of the hotbar, which has a question of its own. */
        private void word() throws Exception {
            this.log.add("bot: says something");
            if (this.random.nextBoolean()) {
                this.play.line("one");
            } else {
                this.play.selects(this.random.nextInt(9));
            }
            this.asks();
        }

        private void clicks() throws Exception {
            if (!this.quiet && this.random.nextInt(8) == 0) {
                this.word();
            }
            if (this.window == 0 || this.stuck || this.waits && this.asks.stream().anyMatch(one -> !one.sees.isEmpty() && !one.over)) {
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
                            if (!this.quiet && this.random.nextInt(6) == 0) {
                                this.says();
                            }
                            if (!this.quiet && this.random.nextInt(4) == 0) {
                                this.hears();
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
            if (this.click == null) {
                this.click = new Question(this.window, mode == 1);
            }
            if (this.asks.isEmpty() && this.click.sees.isEmpty()) {
                this.seen.clear();
            }
            if (slot >= 0) {
                this.seen.computeIfAbsent(slot, one -> new TreeSet<>()).add(this.view[slot]);
            }
            this.click.sees.putAll(sees);
            this.click.sees.put(CURSOR, sees.getOrDefault(CURSOR, this.view[CURSOR]));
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
