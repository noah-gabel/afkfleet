package afkfleet.translator;

import java.util.ArrayDeque;
import java.util.Deque;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.TreeMap;

import afkfleet.translator.Play.Stack;

import static afkfleet.translator.Tests.same;
import static afkfleet.translator.Tests.test;

/** The bot's shift-clicks: how its stacks go, and that a batch ends at the first doubt. */
final class ShiftsTests {
    private ShiftsTests() {
    }

    static void add() {
        test("slot to slot, one request a stack", () -> {
            final Play play = batch(Play.answering(), 3);
            same(List.of("-1: take 64 own 9 > cursor 0"), requests(play));
            play.accepts(-1);
            play.follows();
            same(List.of("-3: put 64 cursor 0 > menu 0"), requests(play));
            play.passes(50);
            same(List.of("-5: put 64 own 10 > menu 1"), requests(play));
            play.passes(50);
            same(List.of("-7: put 64 own 11 > menu 2"), requests(play));
            play.passes(100);
            same(List.of(), play.told());
            play.follows();
            same(List.of("answer"), play.told());
        });
        test("a menu that puts a stack back gets one click for each, and the next one waits for the answer", () -> {
            final Play play = batch(Play.answering(), 2);
            for (int stack = 0; stack < 2; stack++) {
                same(List.of((-1 - 2 * stack) + ": take 64 own " + (9 + stack) + " > cursor 0"), requests(play));
                play.accepts(-1 - 2 * stack);
                play.passes(200);
                same(List.of(), requests(play));
                play.ownSlot(9 + stack, null); // it has sold it
                play.cursor(null);
                play.follows();
                play.passes(50);
            }
            same(List.of(), requests(play));
            same(List.of("all", "answer"), play.told()); // not where the bot saw them go
        });
        test("untold, one stack a tick", () -> same(List.of(1, 1, 1, 1, 1, 1), paces(0, 7)));
        test("a batch keeps to the clicks a tick it was told", () -> {
            same(List.of(3, 3), paces(6, 7));
            same(List.of(3, 3), paces(7, 7));
            same(List.of(1, 1), paces(2, 3));
            same(List.of(18, 8), paces(36, 27));
        });
        test("never two stacks in one request", () -> {
            final Play play = batch(Play.answering(), 27);
            play.tells("0124");
            play.follows();
            play.passes(200);
            for (final String request : requests(play)) {
                same(request + " once", request + (request.contains(",") ? " more than once" : " once"));
            }
        });
        test("a stack goes to more than one slot as the bot sees it, and what has no room stays", () -> {
            final Play play = Play.answering();
            final Stack some = play.diamonds(50);
            play.gives(Map.of(9, play.diamonds(1), 10, some));
            play.opens(Map.of(0, play.diamonds(44), 1, play.diamonds(54)));
            play.shifts(27, 0, new Stack(7, 45, 0));
            play.clicks(28, 0, 1, new TreeMap<>(Map.of(0, new Stack(7, 64, 0), 1, new Stack(7, 64, 0), 28, some.with(21))), Play.NOTHING);
            play.asks();
            play.passes(10);
            play.follows();
            play.passes(50);
            same(List.of("-1: take 1 own 9 > cursor 0", "-3: put 1 cursor 0 > menu 0", "-5: put 19 own 10 > menu 0, put 10 own 10 > menu 1"), requests(play));
            play.follows();
            same("answer", last(play.told()));
            same(true, play.held().startsWith("0:64#-5 1:64#-5 28:21#-5"));
        });
        test("a refused putting down ends the batch and the stack goes back", () -> {
            final Play play = batch(Play.answering(), 5);
            play.follows();
            play.passes(50);
            same(3, requests(play).size());
            play.menuSlot(1, null);
            play.cursor(play.diamonds(64)); // the second one's
            play.passes(200);
            same(List.of(), requests(play));
            play.follows();
            same(List.of("-7: put 64 cursor 0 > own 10"), requests(play));
            same(0, play.answers());
            play.follows();
            play.passes(200);
            same(List.of(), requests(play));
            same(List.of("all 0:64 28:64 29:64 30:64 31:64", "answer"), play.told());
        });
        test("one whose own slot is taken meanwhile goes to the first that's free", () -> {
            final Play play = batch(Play.answering(), 3);
            play.follows();
            play.passes(50);
            play.cursor(play.diamonds(64));
            for (int slot = 9; slot < 20; slot++) {
                play.ownSlot(slot, play.gold(1));
            }
            requests(play);
            play.follows();
            same(List.of("-7: put 64 cursor 0 > own 20"), requests(play));
        });
        test("with no slot free it stays on the cursor", () -> {
            final Play play = batch(Play.answering(), 3);
            play.follows();
            play.passes(50);
            play.cursor(play.diamonds(64));
            final Map<Integer, Stack> full = new HashMap<>();
            for (int slot = 0; slot < 36; slot++) {
                full.put(slot, play.gold(1));
            }
            play.gives(full);
            requests(play);
            play.told();
            play.follows();
            play.passes(1000);
            same(List.of(), requests(play));
            same(true, play.told().get(0).endsWith(" cursor:64"));
        });
        test("a stack that turns up on the cursor again and again is left there", () -> {
            final Play play = batch(Play.answering(), 2);
            play.follows();
            play.passes(50);
            requests(play);
            for (int time = 0; time < 3; time++) {
                play.cursor(play.diamonds(64));
                play.follows();
                same(1, requests(play).size());
            }
            play.cursor(play.diamonds(64));
            play.follows();
            play.passes(1000);
            same(List.of(), requests(play));
            same("answer", last(play.told()));
        });
        test("a closed menu ends the batch", () -> {
            final Play play = batch(Play.answering(), 5);
            play.follows();
            play.passes(50);
            same(3, requests(play).size());
            play.closes();
            play.passes(1000);
            same(List.of(), requests(play));
            play.follows();
            same(1, play.answers());
        });
        test("a stack that Geyser refuses stays, the others go on, and the bot reads no \"ok\"", () -> {
            final Play play = batch(Play.answering(), 4);
            play.follows();
            play.passes(50);
            play.refuses(-5);
            play.passes(100);
            same(5, requests(play).size());
            play.follows();
            same(List.of("all 0:64 2:64 3:64 28:64", "answer"), play.told());
        });
        test("a batch waits until Geyser has answered for its first stack's slot and for the cursor", () -> {
            for (final boolean cursor : new boolean[] {false, true}) {
                final Play play = Play.answering();
                final Stack stack = play.diamonds(60);
                play.gives(Map.of(9, play.diamonds(64)));
                play.opens(Map.of(4, stack));
                if (cursor) {
                    play.takes(4, stack);
                    play.accepts(-1);
                    play.late = true;
                    play.puts(5, stack);
                    play.shifts(27, 0, play.diamonds(64));
                } else {
                    play.late = true;
                    play.clicks(4, 0, 2, Map.of(4, Play.NOTHING, 54, stack), Play.NOTHING); // the hotbar's first number key
                    play.shifts(54, 0, stack);
                }
                play.asks();
                requests(play);
                play.passes(1000);
                same(List.of(), requests(play));
                play.accepts(cursor ? -3 : -1);
                play.passes(60);
                same(List.of(cursor ? "-5: take 64 own 9 > cursor 0" : "-3: take 60 own 0 > cursor 0"), requests(play));
            }
        });
        test("nothing goes out any more once the bot has stopped waiting", () -> {
            final Play play = batch(Play.answering(), 3);
            requests(play);
            play.passes(5000);
            play.follows();
            play.passes(1000);
            same(List.of(), requests(play));
            same(List.of("all 28:64 29:64 cursor:64", "answer"), play.told());
        });
        test("where each stack costs a round trip, the bot hears in time that the rest stayed, with a server up to half a second away", () -> {
            for (final int roundTrip : List.of(50, 130, 330, 480)) {
                final Far far = far(roundTrip, Integer.MAX_VALUE);
                same(roundTrip + " ms: in time", roundTrip + (far.heard() < Session.PATIENCE_MS ? " ms: in time" : " ms: after " + far.heard()));
                same(roundTrip + ": " + List.of("all", "answer"), roundTrip + ": " + far.told().stream().map(line -> line.split(" ")[0]).toList());
                same(roundTrip + " ms: most of the time is used", roundTrip + (far.sold() >= Math.min(27, 3800 / (roundTrip + 50)) ? " ms: most of the time is used" : " ms: only " + far.sold()));
                same(27 - far.sold(), (int) far.own().chars().filter(letter -> letter == ':').count()); // and every other stack is still the bot's
            }
        });
        test("... and also if the menu stops putting stacks back, whenever that is", () -> {
            for (int lets = 0; lets < Session.PATIENCE_MS; lets += 100) {
                final Far far = far(480, lets);
                same(lets + " ms: in time", lets + (far.heard() < Session.PATIENCE_MS ? " ms: in time" : " ms: after " + far.heard()));
                int held = 0;
                for (final String slot : far.own().isEmpty() ? new String[0] : far.own().split(" ")) {
                    held += Integer.parseInt(slot.replaceAll(".*:|#.*", ""));
                }
                same(lets + " ms: " + 27 * 64, lets + " ms: " + (held + far.sold() * 64));
            }
        });
        test("a batch whose stacks are all out waits for the answer as long as the bot does", () -> {
            final Play play = batch(Play.answering(), 3);
            play.follows();
            play.passes(4900);
            same(3 + 1, requests(play).size());
            play.follows();
            same(List.of("answer"), play.told());
        });
        test("a stack that lay on the bot's cursor before stays there", () -> {
            final Play play = batch(Play.answering(), 0);
            final Stack stack = play.diamonds(5);
            play.menuSlot(3, stack);
            play.told();
            play.takes(3, stack);
            play.ownSlot(9, play.diamonds(1));
            play.shifts(27, 3, play.diamonds(1));
            play.asks();
            play.passes(100);
            play.follows();
            same(List.of("-1: take 5 menu 3 > cursor 0"), requests(play));
            same(List.of("all 27:1 cursor:5", "answer"), play.told());
        });
        test("whether a menu lets a stack out says nothing of one that goes in", () -> {
            final Play play = batch(Play.answering(), 2);
            play.follows();
            play.passes(100);
            play.follows();
            same(3, requests(play).size());
            play.menuSlot(20, play.gold(1));
            play.shifts(20, 40, play.gold(1));
            play.passes(10);
            same(List.of("-7: take 1 menu 20 > cursor 0"), requests(play));
        });
        test("a batch takes only what the bot saw as it clicked, of that kind and as many", () -> {
            for (final Stack other : List.of(new Stack(8, 64, 900), new Stack(7, 63, 901))) {
                for (final boolean lets : new boolean[] {true, false}) {
                    final Play play = batch(Play.answering(), 4);
                    if (!lets) { // or the menu keeps the stack
                        play.ownSlot(9, null);
                        play.cursor(null);
                    }
                    play.ownSlot(10, other);
                    for (int time = 0; time < 5; time++) {
                        play.follows();
                        play.passes(60);
                    }
                    same(List.of(), requests(play).stream().filter(request -> request.contains("own 10")).toList());
                    final List<String> told = play.told();
                    same("answer", last(told));
                    same(true, told.size() == 2 && told.get(0).startsWith("all ") && told.get(0).contains(" 28:" + other.count()));
                }
            }
        });
        test("... and not what was there unheard as it clicked", () -> {
            for (final boolean first : new boolean[] {true, false}) {
                final Play play = batch(Play.answering(), 2);
                final int number = play.number;
                if (!first) { // the menu is known to let a stack go
                    play.follows();
                    play.passes(60);
                    play.follows();
                }
                play.passes(200);
                play.follows();
                play.passes(200);
                play.follows();
                requests(play);
                play.ownSlot(12, play.gold(5)); // the bot hasn't heard of it
                play.told();
                play.clicks(Play.MENU, number, 30, 0, 1, Map.of(30, Play.NOTHING, 5, play.diamonds(5)), Play.NOTHING);
                play.asks();
                play.passes(100);
                same(List.of(), requests(play));
            }
        });
        test("a batch that has stopped stays so for the clicks of later ticks, until the bot's question", () -> {
            final Play play = batch(Play.answering(), 0);
            final Map<Integer, Stack> own = new HashMap<>();
            for (int stack = 0; stack < 6; stack++) {
                own.put(9 + stack, play.diamonds(64));
            }
            play.gives(own);
            play.passes(30);
            play.told();
            for (int stack = 0; stack < 2; stack++) {
                play.shifts(27 + stack, stack, own.get(9 + stack));
            }
            play.passes(10);
            play.follows();
            play.passes(60);
            same(3, requests(play).size());
            play.cursor(play.diamonds(64)); // the second one wasn't put down
            play.passes(50);
            play.shifts(29, 2, own.get(11));
            play.shifts(30, 3, own.get(12));
            play.passes(50);
            play.follows();
            play.passes(200);
            play.shifts(31, 4, own.get(13));
            play.asks();
            play.follows();
            play.passes(200);
            play.follows();
            same(List.of("-7: put 64 cursor 0 > own 10"), requests(play));
            same("answer", last(play.told()));
            play.shifts(29, 2, own.get(11));
            play.asks();
            play.passes(100);
            same(1, requests(play).size());
        });
        test("behind a batch that has stopped the menu's button gets no click before the bot's question", () -> {
            final Play play = Play.silent();
            final Map<Integer, Stack> own = Map.of(9, play.diamonds(64), 10, play.diamonds(63));
            final Stack button = play.gold(1);
            play.gives(own);
            play.opens(Map.of(20, button));
            play.shifts(27, 0, own.get(9));
            play.shifts(28, 1, own.get(10));
            play.passes(10);
            play.cursor(play.gold(9)); // no stack of the batch's
            play.cursor(null);
            play.passes(50); // all of which the bot hears
            play.takes(20, button);
            play.asks();
            play.passes(50);
            same(false, play.sent().stream().anyMatch(line -> line.contains("menu 20")));
            same("answer", last(play.told()));
            play.takes(20, button);
            same(true, play.sent().stream().anyMatch(line -> line.contains("menu 20")));
        });
        test("where Geyser refuses a batch's last putting down, no stack that is clicked later goes before the question", () -> {
            final Play play = Play.answering();
            final Map<Integer, Stack> own = Map.of(9, play.diamonds(64), 10, play.diamonds(63));
            play.gives(own);
            play.opens(Map.of());
            play.shifts(27, 0, own.get(9));
            play.passes(10);
            play.follows();
            play.late = true;
            play.passes(10);
            play.refuses(-3);
            play.late = false;
            for (int answer = 0; answer < 3; answer++) {
                play.follows();
                play.passes(60);
            }
            play.shifts(28, 1, own.get(10));
            play.asks();
            play.passes(60);
            play.follows();
            play.passes(60);
            same(List.of(), requests(play).stream().filter(request -> request.contains("own 10")).toList());
            same("answer", last(play.told()));
        });
        test("a batch that has stopped by its clock takes no later stack before the question", () -> {
            final Play play = Play.answering();
            final Map<Integer, Stack> own = Map.of(9, play.diamonds(64), 10, play.diamonds(63), 11, play.diamonds(62));
            play.gives(own);
            play.opens(Map.of());
            play.shifts(27, 0, own.get(9));
            play.shifts(28, 1, own.get(10));
            play.passes(4050);
            play.shifts(29, 2, own.get(11));
            play.asks();
            for (int answer = 0; answer < 4; answer++) {
                play.follows();
                play.passes(60);
            }
            same(List.of(), requests(play).stream().filter(request -> request.contains("own 11")).toList());
            same("answer", last(play.told()));
        });
        test("what has no room of a batch's first stack goes back at once, and the next stack goes", () -> {
            final Play play = Play.answering();
            final Stack some = play.diamonds(50);
            final Stack gold = play.gold(5);
            play.gives(Map.of(9, some, 10, gold));
            play.opens(Map.of(0, play.diamonds(44)));
            play.clicks(27, 0, 1, new TreeMap<>(Map.of(0, new Stack(7, 64, 0), 27, some.with(30))), Play.NOTHING);
            play.shifts(28, 1, gold);
            play.asks();
            for (int answer = 0; answer < 3; answer++) {
                play.passes(60);
                play.follows();
            }
            same(true, requests(play).stream().anyMatch(request -> request.contains("own 10")));
            same("0:64 1:5 27:30", play.held().replaceAll("#-?[0-9]+", ""));
        });
        test("a batch's time starts anew with each click, as the bot's does", () -> {
            final Play play = Play.answering();
            final Map<Integer, Stack> own = Map.of(9, play.diamonds(64), 10, play.diamonds(63));
            play.gives(own);
            play.opens(Map.of());
            play.shifts(27, 0, own.get(9));
            play.passes(3000);
            play.shifts(28, 1, own.get(10));
            play.asks();
            play.passes(1500);
            play.follows();
            play.passes(200);
            same(true, requests(play).stream().anyMatch(request -> request.contains("own 10")));
        });
        test("where the server doesn't answer, a stack goes down by its word alone, and the next one waits for another", () -> {
            final Play play = batch(Play.silent(), 5);
            play.passes(1000);
            same(List.of("-1: take 64 own 9 > cursor 0"), requests(play));
            play.cursor(play.diamonds(64));
            play.passes(10);
            same(List.of("-3: put 64 cursor 0 > menu 0"), requests(play));
            play.passes(10_000);
            same(List.of(), requests(play));
        });
        test("a batch has no more stacks than there are slots", () -> {
            final Play play = batch(Play.answering(), 1);
            for (int click = 0; click < 1000; click++) {
                play.shifts(28, 1, play.diamonds(1));
            }
            same(63, ((Shifts) play.session.last).left());
        });
    }

    /** How a batch of 27 went: when the bot heard of it and what, how many were sold, and what the bot holds then. */
    private record Far(int heard, List<String> told, int sold, String own) {
    }

    /** What's on its way from the server: the own slot that it sold, or the distance it was asked for. */
    private record Coming(int when, int slot, int distance) {
    }

    /**
     * A batch in a menu that takes each stack by itself, with the server so many milliseconds away. What's clicked from
     * `lets` on it lets go instead.
     */
    private static Far far(final int roundTrip, final int lets) throws Exception {
        final Play play = batch(Play.answering(), 27);
        final Deque<Coming> coming = new ArrayDeque<>();
        int sold = 0;
        int asked = 0;
        for (int now = 10; now < 10_000; now += 10) {
            for (final String request : requests(play)) {
                if (now < lets) {
                    same(true, request.contains(" > cursor 0"));
                    coming.add(new Coming(now + roundTrip, 9 + sold++, 0));
                }
            }
            if (play.asked != asked) {
                asked = play.asked;
                coming.add(new Coming(now + roundTrip, -1, asked));
            }
            while (!coming.isEmpty() && coming.peek().when() <= now) {
                final Coming one = coming.poll();
                if (one.slot() < 0) {
                    play.sees(one.distance());
                } else {
                    play.ownSlot(one.slot(), null);
                    play.cursor(null);
                }
            }
            play.passes(10);
            final List<String> told = play.told();
            if (told.contains("answer")) {
                return new Far(now, told, sold, play.held());
            }
        }
        throw new AssertionError("no answer");
    }

    /** How many stacks go out in each tick after the first one, if the agent said so many clicks. */
    private static List<Integer> paces(final int clicks, final int stacks) throws Exception {
        final Play play = Play.answering();
        play.tells("01" + String.format("%02x", clicks));
        batch(play, stacks);
        play.follows();
        requests(play);
        final Map<Integer, Integer> ticks = new TreeMap<>();
        for (int tick = 1; tick <= 20; tick++) {
            play.passes(40);
            same(0, requests(play).size());
            play.passes(10);
            final int sent = requests(play).size();
            if (sent > 0) {
                ticks.put(tick, sent);
            }
        }
        for (int tick = 1; tick <= ticks.size(); tick++) {
            same(true, ticks.containsKey(tick)); // and no tick without one
        }
        return List.copyOf(ticks.values());
    }

    /** An open chest of 27, and a batch: so many of the bot's stacks, each to the chest's next slot. */
    private static Play batch(final Play play, final int stacks) throws Exception {
        final Map<Integer, Stack> own = new HashMap<>();
        for (int stack = 0; stack < stacks; stack++) {
            own.put(9 + stack, play.diamonds(64));
        }
        play.gives(own);
        play.opens(Map.of());
        play.sent();
        play.told();
        for (int stack = 0; stack < stacks; stack++) {
            play.shifts(27 + stack, stack, own.get(9 + stack));
        }
        if (stacks > 0) {
            play.asks();
        }
        play.passes(10);
        return play;
    }

    private static List<String> requests(final Play play) {
        return play.sent().stream().filter(line -> line.startsWith("-")).toList();
    }

    private static String last(final List<String> lines) {
        return lines.get(lines.size() - 1);
    }
}
