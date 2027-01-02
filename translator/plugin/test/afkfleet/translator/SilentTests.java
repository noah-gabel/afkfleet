package afkfleet.translator;

import java.util.HashMap;
import java.util.List;
import java.util.Map;

import net.raphimc.viabedrock.protocol.data.enums.java.generated.PlayerActionAction;
import afkfleet.translator.Play.Stack;

import static afkfleet.translator.Play.NOTHING;
import static afkfleet.translator.Tests.same;
import static afkfleet.translator.Tests.test;

/**
 * A server that doesn't answer with the view distance. A click there has the server's own correction for its answer, or
 * none. Then it isn't confirmed: nothing is clicked again, nothing is taken back, and the menu stays open until the
 * script closes it.
 */
final class SilentTests {
    private SilentTests() {
    }

    static void add() {
        questions();
        unconfirmed();
    }

    private static void questions() {
        test("with no menu open a question is answered at once, and nothing goes out that could close the menu that a line opens", () -> {
            final Play play = Play.silent();
            play.line("shop");
            play.asks();
            same(List.of("/shop"), play.sent());
            same(List.of("answer"), play.told());
            play.opens(Map.of(4, play.gold(1)));
            play.passes(20_000);
            same(List.of(), play.sent());
            same(List.of("OPEN_SCREEN", "all 4:1"), play.told());
        });
        test("no question is answered for the server before the agent was told that it never answers", () -> {
            for (final int first : new int[] {0, 2, 10}) { // the distance: none yet, one that leaves no other to ask for, and any
                final Play play = new Play();
                if (first != 0) {
                    play.sees(first);
                }
                play.told();
                play.selects(3);
                play.asks();
                if (first != 2) {
                    play.passes(100);
                    same(List.of(), play.told());
                }
                play.passes(10_000);
                same(List.of("tells 0202", "answer"), play.told());
            }
        });
        test("a question from before the server named its distance still gets the server's own answer", () -> {
            final Play play = new Play();
            play.selects(3);
            play.asks();
            play.passes(500);
            play.sees(10);
            play.passes(3000);
            play.told();
            play.sent();
            play.sees(9);
            same(List.of("tells 0201", "answer"), play.told());
        });
        test("a line in front of a menu is over once the menu is open, and is no act behind the clicks in it", () -> {
            final Play play = Play.silent();
            final Stack stack = play.diamonds(64);
            play.line("sell");
            play.opens(Map.of(0, stack));
            play.told();
            play.asks();
            same(List.of("answer"), play.told());
            play.takes(0, stack);
            play.asks();
            play.passes(1500);
            same(List.of(), play.told());
            play.menuSlot(0, stack); // the server takes the click back
            play.cursor(null);
            play.passes(10);
            same("answer", last(play.told()));
            play.passes(20_000);
            same(List.of("/sell", "-1: take 64 menu 0 > cursor 0"), play.sent());
        });
        test("a menu that puts the stacks into itself stays open, however long they lie there", () -> {
            final Play play = Play.silent();
            final Stack stack = play.diamonds(64);
            play.gives(Map.of(9, stack));
            play.opens(Map.of(3, play.gold(2)));
            play.told();
            play.shifts(27, 0, stack);
            play.asks();
            play.passes(100);
            play.ownSlot(9, null);
            play.menuSlot(0, play.diamonds(64));
            play.cursor(null);
            play.passes(10);
            same("answer", last(play.told()));
            play.takes(3, play.gold(2)); // and then a click that it lets go, without a word
            play.asks();
            play.passes(60_000);
            same(List.of("-1: take 64 own 9 > cursor 0", "-3: take 2 menu 3 > cursor 0"), play.sent());
            same(true, play.session.menu() != null);
        });
        test("an answer that takes longer than a second teaches nothing: every stack still gets one click", () -> {
            final Play play = Play.silent();
            final Map<Integer, Stack> own = Map.of(9, play.diamonds(64), 10, play.diamonds(63), 11, play.diamonds(62));
            play.gives(own);
            play.opens(Map.of());
            for (int stack = 0; stack < 3; stack++) {
                play.shifts(27 + stack, stack, own.get(9 + stack));
            }
            play.asks();
            for (int stack = 0; stack < 3; stack++) {
                play.passes(1200);
                play.ownSlot(9 + stack, null); // the menu takes the stack by itself
                play.cursor(null);
            }
            play.passes(200);
            same(List.of("-1: take 64 own 9 > cursor 0", "-3: take 63 own 10 > cursor 0", "-5: take 62 own 11 > cursor 0"), play.sent());
            same("answer", last(play.told()));
        });
        test("what Geyser refuses is answered at once, and what it repeats of the cursor then is no answer, in the next menu neither", () -> {
            final Play play = Play.silent();
            final Stack old = play.diamonds(64);
            final Stack next = play.gold(5);
            play.opens(Map.of(0, old));
            play.late = true;
            play.takes(0, old);
            play.asks();
            play.told();
            play.refuses(-1);
            play.passes(10);
            same("answer", last(play.told()));
            play.closes(); // and so the cursor doesn't come any more
            play.menu++;
            play.opens(Map.of(0, next));
            play.takes(0, next);
            play.asks();
            play.accepts(-3);
            play.told();
            play.cursor(null); // the server's own word
            play.passes(10);
            same("answer", last(play.told()));
        });
        test("a correction answers a click and never what is no click: a line, a slot or a drop beside it takes none away", () -> {
            final Map<String, Tests.Test> beside = new HashMap<>();
            final Play[] now = {null};
            beside.put("a line", () -> now[0].line("balance"));
            beside.put("a slot", () -> now[0].selects(3));
            beside.put("a drop", () -> now[0].drops(PlayerActionAction.DROP_ITEM));
            for (final String what : beside.keySet()) {
                for (final boolean refused : new boolean[] {false, true}) {
                    final Play play = now[0] = Play.silent();
                    final Stack one = play.diamonds(64);
                    final Stack two = play.gold(5);
                    play.gives(Map.of(0, play.gold(9)));
                    play.opens(Map.of(0, one, 4, two));
                    play.takes(0, one);
                    play.asks();
                    beside.get(what).run();
                    play.passes(10);
                    play.told();
                    play.menuSlot(0, one); // the server takes the first click back
                    play.cursor(null);
                    play.passes(10);
                    same(what + 1, what + play.answers());
                    beside.get(what).run();
                    play.late = true;
                    play.takes(4, two);
                    play.asks();
                    play.passes(10);
                    same(what + 0, what + play.answers());
                    if (refused) {
                        play.refuses(-3);
                    } else {
                        play.accepts(-3);
                        play.menuSlot(4, two);
                        play.cursor(null);
                    }
                    play.passes(10);
                    same(what + 1, what + play.answers());
                }
            }
        });
        test("what Geyser repeats of the menu behind a refusal is no answer to the click before", () -> {
            final Play play = Play.silent();
            final Stack one = play.diamonds(64);
            final Stack two = play.gold(5);
            play.opens(Map.of(0, one, 4, two));
            play.late = true;
            play.clicks(0, 0, 4, Map.of(0, one.with(63)), NOTHING); // Q
            play.asks();
            play.accepts(-1);
            play.clicks(4, 0, 4, Map.of(4, two.with(4)), NOTHING);
            play.asks();
            play.refuses(-3);
            play.cursor(null);
            play.shows(Map.of(0, play.diamonds(63), 4, play.gold(5)));
            play.passes(10);
            same(0, play.answers());
            play.menuSlot(0, play.diamonds(64)); // the server's own word
            play.passes(10);
            same(1, play.answers());
        });
        test("a click that Geyser reads after its menu had closed lies on no slot of the next one, and its refusal hits no other click", () -> {
            for (final boolean silent : new boolean[] {true, false}) {
                final Play play = silent ? Play.silent() : Play.answering();
                final Stack old = play.diamonds(64);
                final Stack next = play.gold(5);
                play.opens(Map.of(0, old));
                play.late = true;
                play.takes(0, old);
                play.asks();
                play.closes();
                play.menu++;
                play.opens(Map.of(0, next));
                same("0:5#" + next.number(), play.held());
                play.passes(10);
                if (!silent) {
                    play.follows();
                }
                play.sent();
                play.told();
                play.takes(0, next);
                play.asks();
                same(true, play.sent().contains("-3: take 5 menu 0 > cursor 0"));
                play.refuses(-1);
                play.accepts(-3);
                if (silent) {
                    play.passes(10);
                    same(List.of(), play.told());
                } else {
                    play.follows();
                    same(List.of("answer"), play.told());
                }
            }
        });
    }

    private static void unconfirmed() {
        test("a click that isn't confirmed stays so: nothing is clicked again, taken back or closed, and the script's close ends it", () -> {
            final Play play = Play.silent();
            final Stack button = play.gold(1);
            play.opens(Map.of(4, button));
            play.told();
            play.takes(4, button);
            play.asks();
            play.passes(120_000);
            same(List.of("-1: take 1 menu 4 > cursor 0"), play.sent());
            same(List.of(), play.told());
            same("cursor:1#-1", play.held());
            play.leaves();
            play.asks();
            same(List.of("closes 5"), play.sent());
            play.hasClosed();
            play.passes(10);
            same(List.of("answer", "answer"), play.told());
        });
        test("what the server says meanwhile reaches the bot as it comes, and makes no answer of its own", () -> {
            final Play play = Play.silent();
            final Stack button = play.gold(1);
            play.opens(Map.of(4, button));
            play.told();
            play.takes(4, button);
            play.asks();
            play.passes(100);
            play.ownSlot(12, play.diamonds(3)); // what was bought
            same(List.of("slot 30:3"), play.told());
            play.menuSlot(8, play.gold(7)); // the balance, as the menu shows it
            same(List.of("slot 8:7"), play.told());
            play.passes(10_000);
            same(List.of(), play.told());
        });
        test("where a menu keeps the stacks, the first one of a batch stays on the cursor: nothing throws it out or clicks it anywhere", () -> {
            final Play play = Play.silent();
            final Map<Integer, Stack> own = Map.of(9, play.diamonds(64), 10, play.diamonds(63), 11, play.diamonds(62));
            play.gives(own);
            play.opens(Map.of());
            play.told();
            for (int stack = 0; stack < 3; stack++) {
                play.shifts(27 + stack, stack, own.get(9 + stack));
            }
            play.asks();
            play.passes(5000);
            same(List.of("all 28:63 29:62 cursor:64"), play.told()); // the bot sees it there
            play.passes(120_000);
            same(List.of("-1: take 64 own 9 > cursor 0"), play.sent());
            same(List.of(), play.told());
            play.leaves();
            play.asks();
            same(List.of("closes 5"), play.sent());
            play.ownSlot(9, play.diamonds(64)); // the server puts it back
            play.hasClosed();
            play.passes(10);
            same(List.of("answer", "own 10:63 11:62", "answer", "CONTAINER_SET_SLOT"), play.told());
            same(List.of(), play.sent());
        });
        test("a menu opened anew shows what the server has, whether it took the unconfirmed stack or not", () -> {
            for (final boolean taken : new boolean[] {true, false}) {
                final Play play = Play.silent();
                final Stack stack = play.diamonds(64);
                play.gives(Map.of(9, stack, 10, play.gold(3)));
                play.opens(Map.of());
                play.told();
                play.shifts(27, 0, stack);
                play.asks();
                play.passes(5000);
                same(List.of("all 28:3 cursor:64"), play.told()); // what the click would have done
                play.leaves();
                play.asks();
                if (taken) {
                    play.cursor(null); // the server has it now, and says so only as the menu closes
                } else {
                    play.ownSlot(9, play.diamonds(64));
                }
                play.hasClosed();
                play.passes(10);
                play.told();
                play.menu++;
                play.opens(Map.of());
                same(List.of("OPEN_SCREEN", taken ? "all 28:3" : "all 27:64 28:3"), play.told());
                same(List.of("-1: take 64 own 9 > cursor 0", "closes 5"), play.sent());
            }
        });
        test("a batch of which nothing goes out holds nobody up", () -> {
            final Play play = Play.silent();
            final Stack stack = play.diamonds(64);
            play.gives(Map.of(9, stack));
            play.opens(Map.of());
            play.cursor(play.gold(1));
            play.shifts(27, 0, stack);
            play.asks();
            play.passes(10);
            play.leaves();
            same(List.of("closes 5"), play.sent());
        });
        test("no answer there ever reads \"ok\" while the menu is open", () -> {
            final Play play = Play.silent();
            final Stack stack = play.diamonds(64);
            play.opens(Map.of(0, stack));
            play.told();
            play.clicks(0, 0, 4, Map.of(0, stack.with(63)), NOTHING); // Q
            play.asks();
            play.passes(10);
            play.menuSlot(8, play.gold(1)); // it has changed something, and maybe not for the click
            play.passes(10);
            same(List.of("slot 8:1", "all 0:63 8:1", "answer"), play.told());
        });
        test("what the bot drops is what it sees in its hand, also right after a menu", () -> {
            final Play play = Play.silent();
            final Stack stack = play.diamonds(64);
            play.gives(Map.of(0, play.gold(1)));
            play.opens(Map.of(3, stack));
            play.late = true;
            play.clicks(3, 0, 2, Map.of(3, play.gold(1), 54, stack), NOTHING); // the hand's item for the menu's
            play.asks();
            play.closes();
            play.sent();
            play.told();
            play.drops(PlayerActionAction.DROP_ALL_ITEMS); // it still sees the diamonds there
            same(List.of(), play.sent());
            same(true, play.told().contains("slot 36:1"));
            play.passes(10);
            play.drops(PlayerActionAction.DROP_ALL_ITEMS);
            play.passes(5000);
            play.drops(PlayerActionAction.DROP_ALL_ITEMS);
            same(List.of("drops"), play.sent());
        });
    }

    private static String last(final List<String> lines) {
        return lines.isEmpty() ? "nothing" : lines.get(lines.size() - 1);
    }
}
