package afkfleet.translator;

import java.lang.management.ManagementFactory;
import java.nio.charset.StandardCharsets;
import java.util.HexFormat;
import java.util.List;
import java.util.Map;

import com.viaversion.viaversion.exception.InformativeException;
import net.raphimc.viabedrock.protocol.ClientboundBedrockPackets;
import net.raphimc.viabedrock.protocol.data.enums.bedrock.generated.ContainerEnumName;
import net.raphimc.viabedrock.protocol.types.BedrockTypes;
import afkfleet.translator.Play.Stack;

import static afkfleet.translator.Play.NOTHING;
import static afkfleet.translator.Tests.same;
import static afkfleet.translator.Tests.test;

/** Each of the bot's clicks as one request, and what is left of it when Geyser refuses it. */
final class ClicksTests {
    /** A click: its name, whether the stack of slot 0 is on the cursor by then, its slot, button and kind, and the request. */
    private record Click(String name, boolean carries, int slot, int button, int mode, int left, String request) {
    }

    private static final List<Click> CLICKS = List.of(
        new Click("a left-click on a stack", false, 0, 0, 0, 64, "take 64 menu 0 > cursor 0"),
        new Click("a right-click on a stack", false, 0, 1, 0, 32, "take 32 menu 0 > cursor 0"),
        new Click("a right-click on an odd one", false, 1, 1, 0, 3, "take 3 menu 1 > cursor 0"),
        new Click("a left-click that puts a stack down", true, 3, 0, 0, 0, "put 64 cursor 0 > menu 3"),
        new Click("one that fills another stack up", true, 4, 0, 0, 10, "put 54 cursor 0 > menu 4"),
        new Click("a right-click that puts one item down", true, 3, 1, 0, 63, "put 1 cursor 0 > menu 3"),
        new Click("a left-click on another kind", true, 1, 0, 0, 5, "swap cursor 0 > menu 1"),
        new Click("a number key", false, 0, 2, 2, 0, "swap menu 0 > own 2"),
        new Click("Q", false, 0, 0, 4, 0, "drop 1 menu 0"),
        new Click("Q with Ctrl", false, 0, 1, 4, 0, "drop 64 menu 0"),
        new Click("a left-click beside the menu", true, -999, 0, 0, 0, "drop 64 cursor 0"),
        new Click("a right-click beside it", true, -999, 1, 0, 63, "drop 1 cursor 0"));

    private ClicksTests() {
    }

    static void add() {
        for (final Click click : CLICKS) {
            test(click.name() + " is one request, and a refused one leaves every slot as it was", () -> {
                final Play play = with(click.carries());
                final String before = play.held();
                clicks(play, click);
                final int number = click.carries() ? -3 : -1;
                same(List.of(number + ": " + click.request()), play.sent());
                same(false, before.equals(play.held()));
                play.refuses(number);
                same(before, play.held());
            });
        }
        test("a click that has no request isn't sent, and never reads as done", () -> {
            for (final Click none : List.of(new Click("a right-click on one item", false, 2, 1, 0, 1, ""), new Click("a click on nothing", false, 9, 0, 0, 0, ""),
                new Click("the middle button", false, 0, 2, 3, 0, ""), new Click("a drag", true, -999, 0, 5, 64, ""), new Click("a double click", true, 3, 0, 6, 64, ""),
                new Click("a slot that isn't there", false, 500, 0, 0, 0, ""), new Click("one before the first", false, -1, 0, 0, 0, ""), new Click("F", false, 0, 40, 2, 0, ""))) {
                final Play play = with(none.carries());
                final String before = play.held();
                clicks(play, none);
                play.asks();
                if (none.carries()) {
                    play.follows();
                }
                final List<String> told = play.told();
                same(none.name() + " 2 answer", none.name() + " " + told.size() + " " + told.get(told.size() - 1));
                same(true, told.get(0).startsWith("all 1:5 2:1 4:10") || told.get(0).startsWith("all 0:64 1:5 2:1 4:10"));
                same(before, play.held());
            }
        });
        test("after a refused request the bot sees the slots as they are, and no \"ok\"", () -> {
            final Play play = with(false);
            clicks(play, CLICKS.get(0));
            play.asks();
            play.refuses(-1);
            play.follows();
            same(List.of("all 0:64 1:5 2:1 4:10 55:1 56:2", "answer"), play.told());
            play.asks();
            same(List.of("answer"), play.told()); // it's told once
        });
        test("a slot the server changed since isn't put back", () -> {
            final Play play = with(false);
            play.late = true;
            clicks(play, CLICKS.get(0));
            final Stack other = play.gold(7);
            play.menuSlot(0, other);
            play.refuses(-1);
            same("0:7#" + other.number(), play.held().split(" ")[0]);
            same(false, play.held().contains("cursor"));
        });
        test("nothing is clicked on that Geyser hasn't answered for", () -> {
            // With the stack that the first one has taken, if Geyser lets it; on the slot where it lay; and beside the menu.
            for (final Click next : List.of(CLICKS.get(3), new Click("", false, 0, 2, 2, 0, ""), CLICKS.get(10))) {
                final Play play = with(false);
                play.late = true;
                clicks(play, CLICKS.get(0));
                play.asks();
                final String before = play.held();
                clicks(play, next);
                play.asks();
                same(List.of("-1: take 64 menu 0 > cursor 0"), play.sent().stream().filter(line -> line.startsWith("-")).toList());
                same(before, play.held());
                play.accepts(-1);
                play.follows();
                same(List.of("answer", "all 1:5 2:1 4:10 55:1 56:2 cursor:64", "answer"), play.told());
            }
        });
        test("a stack that is put back has the server's newest name for it", () -> {
            final Play play = with(false);
            clicks(play, CLICKS.get(0));
            play.names(-1, ContainerEnumName.CursorContainer, 0, 64, 900);
            clicks(play, CLICKS.get(3));
            play.refuses(-3);
            same(true, play.held().endsWith("cursor:64#900"));
            heard(play);
            clicks(play, CLICKS.get(3));
            play.names(-5, ContainerEnumName.LevelEntityContainer, 3, 64, 901);
            same(true, play.held().contains(" 3:64#901"));
        });
        test("an answer to a request that nobody sent changes no slot", () -> {
            final Play play = with(true);
            final String before = play.held();
            for (final int number : new int[] {-99, 0, 7, 100, Integer.MIN_VALUE}) {
                play.accepts(number);
                play.refuses(number);
                for (final int slot : new int[] {0, 1, 255}) {
                    play.names(number, ContainerEnumName.LevelEntityContainer, slot, 1, 5);
                }
            }
            same(before, play.held());
        });
        test("a refusal of a request that isn't known any more is a no to what is out", () -> {
            final Play play = with(false);
            clicks(play, CLICKS.get(0));
            play.asks();
            play.refuses(-99);
            play.follows();
            final List<String> told = play.told();
            same(2, told.size());
            same(true, told.get(0).startsWith("all "));
            same("answer", told.get(1));
        });
        test("to a server that answers no request only so many go out", () -> {
            final Play play = with(false);
            for (int request = 1; request < Requests.KEPT; request++) {
                play.session.requests.goes(new Requests.Request(-1000 - request, 0, 0, 0, List.of()));
            }
            play.late = true;
            clicks(play, CLICKS.get(0));
            same(1, play.sent().size());
            clicks(play, CLICKS.get(1));
            same(List.of(), play.sent());
            same(Requests.KEPT, play.session.requests.kept());
        });
        test("a request that Geyser never answered counts for nothing once the server has answered behind it", () -> {
            final Play play = with(false);
            play.late = true;
            final String before = play.held();
            clicks(play, CLICKS.get(0));
            play.asks();
            play.follows();
            same(before, play.held());
            same(List.of("all 0:64 1:5 2:1 4:10 55:1 56:2", "answer"), play.told());
            same(0, play.session.requests.kept());
        });
        bounds();
    }

    private static void bounds() {
        test("a slot that a window doesn't have is passed over", () -> {
            final Play play = with(true);
            final String before = play.held();
            for (final int slot : new int[] {-1, Integer.MIN_VALUE, Integer.MAX_VALUE, 255, 90, 54, 36}) {
                play.menuSlot(slot, play.diamonds(1));
                play.ownSlot(slot, play.diamonds(1));
            }
            play.menuSlot(27, play.diamonds(1));
            same(before, play.held());
            same(List.of(), play.told());
        });
        test("a content that doesn't fit its window closes it, and the bot hears so", () -> {
            for (final int slots : new int[] {0, 26, 28, 54}) {
                final Play play = with(true);
                play.asks();
                play.sent();
                play.shows(slots);
                play.passes(10);
                same(List.of("CONTAINER_CLOSE", "own 37:1 38:2"), play.told());
                same(List.of("closes 5"), play.sent());
                clicks(play, CLICKS.get(3));
                same(List.of(), play.sent());
                play.asks();
                play.follows();
                same(List.of("answer", "own 37:1 38:2", "answer"), play.told()); // and never an "ok"
                play.hasClosed();
                play.opens(Map.of(0, play.diamonds(1)));
                same("OPEN_SCREEN", play.told().get(0));
            }
        });
        test("a menu that a click in another one opens is the bot's, with its content, in one batch or not", () -> {
            for (final int between : new int[] {0, 60}) {
                final Play play = with(false);
                clicks(play, CLICKS.get(0));
                play.asks();
                play.sent();
                play.closes();
                play.passes(between);
                play.opens(Map.of(4, play.gold(3), 26, play.gold(1)));
                play.follows();
                same(List.of("CONTAINER_CLOSE", "own 37:1 38:2", "OPEN_SCREEN", "all 4:3 26:1 55:1 56:2", "answer"), play.told());
                play.sent();
                play.clicks(4, 0, 0, Map.of(4, Play.NOTHING), play.gold(3));
                same(List.of("-3: take 3 menu 4 > cursor 0"), play.sent());
                play.accepts(-3);
                play.asks();
                play.follows();
                same(List.of("answer"), play.told());
            }
        });
        test("the same one opened once more stays open", () -> {
            final Play play = Play.answering();
            final Stack gold = play.gold(1);
            play.opens(Map.of(4, gold));
            play.told();
            play.window(); // Geyser has read a "not now" that was meant for the one before
            same(List.of(), play.sent());
            same(List.of(), play.told());
            play.shows(Map.of(4, gold));
            play.takes(4, gold);
            same(List.of("-1: take 1 menu 4 > cursor 0"), play.sent());
        });
        test("one that never fitted is closed before the bot sees it, and told", () -> {
            final Play play = Play.answering();
            play.opens(54, Map.of());
            same(List.of("tells 01" + HexFormat.of().formatHex("CONTAINER".getBytes(StandardCharsets.US_ASCII))), play.told());
            same(List.of("closes 5"), play.sent());
        });
        test("nobody guesses what the bot has: its own slots come whole, or the connection ends", () -> {
            for (final int slots : new int[] {0, 35, 37, 40}) {
                for (final boolean menu : new boolean[] {true, false}) {
                    final Play play = menu ? with(false) : Play.answering();
                    String fault = "none";
                    try {
                        play.gives(slots);
                    } catch (final InformativeException unfit) {
                        fault = "a fault";
                    }
                    same(slots + " a fault", slots + " " + fault);
                }
            }
        });
        test("a list of items that says it's longer than its packet is refused before anything is made of it", () -> {
            final var threads = (com.sun.management.ThreadMXBean) ManagementFactory.getThreadMXBean();
            for (final int window : new int[] {0, Play.MENU, 119, 200}) {
                for (final int items : new int[] {50_000_000, -1, 21}) {
                    final Play play = with(false);
                    final long before = threads.getThreadAllocatedBytes(Thread.currentThread().getId());
                    String fault = "none";
                    try {
                        play.from(ClientboundBedrockPackets.INVENTORY_CONTENT, packet -> {
                            BedrockTypes.UNSIGNED_VAR_INT.write(packet, window);
                            BedrockTypes.UNSIGNED_VAR_INT.write(packet, items);
                            packet.writeZero(20);
                        });
                    } catch (final InformativeException longer) {
                        fault = "a fault";
                    }
                    final long made = threads.getThreadAllocatedBytes(Thread.currentThread().getId()) - before;
                    same(items + " a fault", items + " " + fault);
                    same(items + " little", items + (made < 10_000_000 ? " little" : " " + made + " bytes"));
                }
            }
        });
        test("no stack grows past what Java has", () -> {
            final Play play = with(true);
            play.menuSlot(5, play.diamonds(36));
            heard(play);
            clicks(play, new Click("", true, 5, 0, 0, 0, ""));
            same(List.of(), play.sent());
            heard(play);
            play.menuSlot(5, play.diamonds(99));
            clicks(play, new Click("", true, 5, 1, 0, 63, ""));
            same(List.of(), play.sent());
            heard(play);
            play.menuSlot(5, play.diamonds(35));
            clicks(play, new Click("", true, 5, 0, 0, 0, ""));
            same(List.of("-3: put 64 cursor 0 > menu 5"), play.sent());
        });
        test("after hours of clicks nothing is left over", () -> {
            final Play play = with(false);
            for (int round = 0; round < 3000; round++) {
                final Stack stack = play.diamonds(64);
                play.shows(Map.of(0, stack));
                play.cursor(null);
                play.takes(0, stack);
                play.asks();
                if (round % 3 == 0) {
                    play.refuses(play.session.request);
                } else {
                    play.accepts(play.session.request);
                }
                play.passes(round % 7 * 10);
                play.follows();
                play.told();
                play.sent();
            }
            same(0, play.session.requests.kept());
            same(0, play.session.answers.waiting());
            same(0, play.session.expected.size());
            same(0, play.session.changed.size());
        });
    }

    /** The bot gets its answer, and with it all that it wasn't told of. */
    private static void heard(final Play play) throws Exception {
        play.asks();
        play.follows();
        play.sent();
        play.told();
    }

    /** An open menu, and the stack of its first slot on the cursor if the click needs one. */
    private static Play with(final boolean carries) throws Exception {
        final Play play = Play.answering();
        final Stack stack = play.diamonds(64);
        play.gives(Map.of(1, play.diamonds(1), 2, play.gold(2)));
        play.opens(Map.of(0, stack, 1, play.gold(5), 2, play.diamonds(1), 4, play.diamonds(10)));
        if (carries) {
            play.takes(0, stack);
        }
        play.sent();
        play.told();
        return play;
    }

    /** What the bot expects isn't what these tests are about: a click is told by the cursor's count alone. */
    private static void clicks(final Play play, final Click click) throws Exception {
        play.clicks(click.slot(), click.button(), click.mode(), Map.of(), click.left() == 0 ? NOTHING : new Stack(7, click.left(), 0));
    }
}
