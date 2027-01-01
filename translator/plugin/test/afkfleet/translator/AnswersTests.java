package afkfleet.translator;

import java.util.List;
import java.util.Map;

import com.viaversion.viaversion.exception.InformativeException;
import net.raphimc.viabedrock.protocol.ClientboundBedrockPackets;
import net.raphimc.viabedrock.protocol.data.enums.java.generated.PlayerActionAction;
import afkfleet.translator.Play.Stack;

import static afkfleet.translator.Tests.same;
import static afkfleet.translator.Tests.test;

/** The bot's question behind each of its acts: one answer for each, in their order, and none before the server has given it. */
final class AnswersTests {
    private static final String STATISTICS = "/geyser statistics";

    private AnswersTests() {
    }

    static void add() {
        byDistance();
        words();
        byStatistics();
        held();
        worlds();
    }

    private static void byDistance() {
        test("the bot is answered once the server has read its click", () -> {
            final Play play = Play.answering();
            final Stack stack = play.diamonds(64);
            play.opens(Map.of(0, stack));
            play.takes(0, stack);
            play.asks();
            same(List.of("-1: take 64 menu 0 > cursor 0", "asks for 10"), play.sent());
            play.accepts(-1);
            same(0, play.answers()); // that was Geyser's word alone
            play.follows();
            same(List.of("answer"), play.told());
        });
        test("with nothing said or done since, it's answered at once", () -> {
            final Play play = Play.answering();
            play.asks();
            same(List.of("answer"), play.told());
            same(List.of(), play.sent());
        });
        test("a reply that comes after the plugin gave up counts for its own click", () -> {
            final Play play = Play.answering();
            final Stack stack = play.diamonds(64);
            play.opens(Map.of(0, stack));
            play.takes(0, stack);
            play.asks();
            play.passes(1000);
            same(List.of("-1: take 64 menu 0 > cursor 0", "asks for 10", "asks for 8"), play.sent());
            play.puts(1, stack);
            play.asks();
            play.told();
            play.sees(10);
            same(1, play.answers());
            same(List.of("-3: put 64 cursor 0 > menu 1", "asks for 9"), play.sent());
            play.sees(8); // the first click's second question
            same(0, play.answers());
            play.sees(9);
            same(1, play.answers());
        });
        test("what the bot expects of a later click waits for that one's answer", () -> {
            final Play play = Play.answering();
            final Stack stack = play.diamonds(64);
            play.opens(Map.of(0, stack));
            play.takes(0, stack);
            play.asks();
            play.puts(1, stack);
            play.asks();
            play.told();
            play.follows();
            same(List.of("answer"), play.told());
            play.menuSlot(1, null); // the server cancels the second one
            play.cursor(stack);
            same(List.of(), play.told());
            play.follows();
            same(List.of("all cursor:64", "answer"), play.told());
        });
        test("after 30 s without an answer the statistics are asked for", () -> {
            final Play play = Play.answering();
            final Stack stack = play.diamonds(64);
            play.opens(Map.of(0, stack));
            play.told();
            play.takes(0, stack);
            play.asks();
            play.passes(31_000);
            same(List.of("-1: take 64 menu 0 > cursor 0", "asks for 10", "asks for 8", "asks for 7", "asks for 6", STATISTICS), play.sent());
            same(List.of("tells 0202"), play.told());
            play.statistics();
            same(List.of("answer"), play.told());
        });
        test("after the fallback the distance is tried again", () -> {
            final Play play = Play.silent();
            final int[] waits = {30_000, 60_000, 120_000, 300_000, 300_000};
            for (int time = 0; time < waits.length; time++) {
                play.passes(waits[time] - 10);
                same(List.of(), play.sent());
                play.passes(10);
                same(List.of("asks for " + List.of(5, 4, 3, 2, 9).get(time)), play.sent());
            }
            play.follows();
            same(List.of("tells 0201"), play.told());
            play.selects(3);
            play.asks();
            same(List.of("MOB_EQUIPMENT", "asks for 10"), play.sent());
        });
        test("it isn't tried while a menu is open", () -> {
            final Play play = Play.silent();
            play.opens(Map.of());
            play.passes(100_000);
            same(List.of(), play.sent());
            play.closes();
            play.sent();
            play.passes(5000);
            same(List.of("asks for 5"), play.sent());
        });
        test("when the server changes the distance itself, it's tried again at once", () -> {
            final Play play = Play.silent();
            play.sees(12);
            play.sees(13);
            play.passes(1000);
            same(List.of("asks for 12"), play.sent());
        });
        test("a server with the smallest distance there is gets the other question", () -> {
            final Play play = new Play();
            play.sees(2);
            play.passes(2000);
            same(List.of("tells 0202"), play.told());
            play.selects(3);
            play.asks();
            same(List.of("MOB_EQUIPMENT", STATISTICS), play.sent());
        });
        test("one whose distance shrinks to it while a question is out gets the other one too", () -> {
            final Play play = Play.answering();
            play.selects(3);
            play.asks();
            play.sees(2);
            same(List.of("MOB_EQUIPMENT", "asks for 10", STATISTICS), play.sent());
            same(List.of("tells 0202"), play.told());
        });
        test("each question gets its answer, also when none came for hours", () -> {
            final Play play = Play.answering();
            for (int ask = 0; ask < 500; ask++) {
                play.selects(ask % 9);
                play.asks();
            }
            same(Answers.OWED, play.session.answers.waiting());
            play.passes(3_600_000);
            same(0, play.answers());
            play.statistics();
            same(500, play.answers());
            same(0, play.session.answers.waiting());
        });
    }

    private static void words() {
        test("a slot, a line and a drop are answered by a question alone", () -> {
            for (final String word : List.of("MOB_EQUIPMENT", "/sell", "drops")) {
                final Play play = Play.answering();
                play.gives(Map.of(0, play.diamonds(3)));
                play.sent();
                play.told();
                switch (word) {
                    case "/sell" -> play.line("sell");
                    case "drops" -> play.drops(PlayerActionAction.DROP_ITEM);
                    default -> play.selects(3);
                }
                play.asks();
                same(List.of(word, "asks for 10"), play.sent());
                same(0, play.answers());
                play.follows();
                same(1, play.answers());
            }
        });
        test("what a menu shows is no answer to a line", () -> {
            final Play play = Play.silent();
            play.opens(Map.of());
            play.line("sell");
            play.asks();
            play.cursor(null);
            play.shows(Map.of(4, play.gold(1)));
            play.passes(999);
            same(List.of("/sell"), play.sent());
            same(0, play.answers());
            play.passes(1);
            same(List.of(STATISTICS), play.sent());
            play.statistics();
            same(1, play.answers());
        });
    }

    private static void byStatistics() {
        test("without a menu the statistics are asked for at once, one question at a time", () -> {
            final Play play = Play.silent();
            play.line("one");
            play.asks();
            play.line("two");
            play.asks();
            same(List.of("/one", STATISTICS, "/two"), play.sent());
            play.statistics();
            same(1, play.answers());
            same(List.of("closes the form", STATISTICS), play.sent());
            play.statistics();
            same(1, play.answers());
            same(List.of("closes the form"), play.sent());
        });
        test("statistics that never came are asked for again", () -> {
            final Play play = Play.silent();
            play.line("one");
            play.asks();
            play.passes(44_990);
            same(List.of("/one", STATISTICS), play.sent().stream().filter(line -> line.startsWith("/")).toList());
            play.passes(10);
            same(List.of(STATISTICS), play.sent());
        });
        test("the server's own correction is the answer to a click", () -> {
            final Play play = Play.silent();
            final Stack stack = play.diamonds(64);
            play.opens(Map.of(0, stack));
            play.told();
            play.takes(0, stack);
            play.asks();
            play.accepts(-1);
            play.passes(10);
            same(List.of(), play.told());
            play.shows(Map.of(0, stack));
            play.cursor(null);
            play.passes(10);
            same(List.of("all 0:64", "answer"), play.told());
            play.passes(5000);
            same(List.of("-1: take 64 menu 0 > cursor 0"), play.sent());
        });
        test("what Geyser sends behind a refusal is no answer of the server's", () -> {
            final Play play = Play.silent();
            final Stack stack = play.diamonds(64);
            play.opens(Map.of(0, stack));
            play.takes(0, stack);
            play.asks();
            play.puts(1, stack);
            play.asks();
            play.told();
            play.accepts(-1);
            play.refuses(-3);
            play.cursor(stack);
            play.shows(Map.of());
            play.passes(999);
            same(0, play.answers());
            play.passes(1);
            same(STATISTICS, play.sent().get(2));
            play.statistics();
            same(List.of("all cursor:64", "answer", "all cursor:64", "answer"), play.told());
        });
        test("another screen is the answer to a click, and never to the bot's own close", () -> {
            final Play play = Play.silent();
            final Stack stack = play.diamonds(64);
            play.opens(Map.of(0, stack));
            play.takes(0, stack);
            play.asks();
            play.told();
            play.closes();
            play.passes(10);
            same(1, play.answers());
            play.opens(Map.of());
            play.sent();
            play.leaves();
            play.hasClosed();
            play.opens(Map.of());
            play.asks();
            play.passes(10);
            same(0, play.answers());
            play.passes(1000);
            same(List.of("closes 5", STATISTICS), play.sent());
        });
        test("a close that ViaBedrock doesn't take is no other screen", () -> {
            final Play play = Play.silent();
            final Stack stack = play.diamonds(64);
            play.opens(Map.of(0, stack));
            play.takes(0, stack);
            play.asks();
            play.told();
            play.closesAnother();
            play.passes(10);
            same(0, play.answers());
        });
    }

    private static void held() {
        test("with items in a menu that keeps them no question goes out", () -> {
            final Play play = keeps();
            play.accepts(-1);
            play.accepts(-3);
            play.passes(3_600_000);
            same(List.of(), play.sent());
            same(List.of(), play.told());
        });
        test("closing the menu asks at once, and the answer counts for the click and the close", () -> {
            final Play play = keeps();
            play.leaves();
            play.asks();
            same(List.of("closes 5", STATISTICS), play.sent());
            play.hasClosed();
            play.passes(100);
            same(0, play.answers());
            play.statistics();
            same(2, play.answers());
        });
        test("so it's asked whoever closes the menu", () -> {
            final Play play = keeps();
            play.closes();
            same(List.of("closes 5", STATISTICS), play.sent());
            same(0, play.answers());
            play.statistics();
            same(1, play.answers());
            final Play far = keeps();
            far.session.inventory().markPendingClose(far.session.menu()); // ViaBedrock does it, and tells nobody
            far.passes(1000);
            same(List.of(STATISTICS), far.sent());
        });
        test("a held click never reads ok", () -> {
            final Play play = keeps();
            play.accepts(-1);
            play.accepts(-3);
            play.menuSlot(0, play.diamonds(64)); // just as the bot expects it
            for (int time = 0; time < 5; time++) {
                play.cursor(null);
            }
            play.passes(10_000);
            same(List.of("slot 0:64", "cursor:0", "cursor:0", "cursor:0", "cursor:0", "cursor:0"), play.told());
            play.closes();
            play.statistics();
            same(List.of("CONTAINER_CLOSE", "answer", "own"), play.told());
        });
        test("once the menu holds nothing of the bot's the question goes out", () -> {
            for (final boolean taken : new boolean[] {true, false}) {
                final Play play = keeps(!taken);
                if (taken) {
                    play.menuSlot(0, null); // the server took it
                } else {
                    play.accepts(-1);
                    play.refuses(-3);
                }
                play.passes(2000);
                same(List.of(STATISTICS), play.sent());
            }
        });
        test("a server that answers is asked, whatever lies in the menu", () -> {
            final Play play = Play.answering();
            final Stack stack = play.diamonds(64);
            play.gives(Map.of(9, stack));
            play.opens(Map.of());
            play.takes(27, stack);
            play.puts(0, stack);
            play.asks();
            same(true, play.sent().contains("asks for 10"));
        });
    }

    /** At a silent server: a stack of the bot's lies in the open menu, and the click that put it there has no answer yet. */
    private static Play keeps() throws Exception {
        return keeps(false);
    }

    /** `late`: so has Geyser. */
    private static Play keeps(final boolean late) throws Exception {
        final Play play = Play.silent();
        play.late = late;
        final Stack stack = play.diamonds(64);
        play.gives(Map.of(9, stack));
        play.opens(Map.of());
        play.shifts(27, 0, stack);
        play.asks();
        play.passes(2500);
        same(List.of("-1: take 64 own 9 > cursor 0", "-3: put 64 cursor 0 > menu 0"), play.sent());
        play.told();
        return play;
    }

    private static void worlds() {
        test("a new world starts anew, and each question still gets its reply", () -> {
            final Play play = Play.answering();
            final Stack stack = play.diamonds(64);
            play.opens(Map.of(0, stack));
            play.takes(0, stack);
            play.asks();
            play.told();
            play.moves(1);
            same(true, play.told().contains("tells 0200"));
            play.passes(1000);
            play.sees(10); // what the proxy told the next server for the bot
            same(0, play.answers());
            play.follows();
            same(List.of("tells 0201", "answer", "own"), play.told()); // nobody knows whether the old server read the click
        });
        test("statistics from the old world answer nothing in the new one", () -> {
            final Play play = Play.silent();
            play.line("one");
            play.asks();
            play.moves(1);
            play.told();
            play.statistics();
            play.passes(1000);
            play.follows(); // that may still be what an old question got
            same(0, play.answers());
            play.passes(1000);
            play.follows();
            same(1, play.answers());
        });
        test("what waits in the queue is thrown away at a move", () -> {
            final Play play = Play.answering();
            final Stack one = play.diamonds(64);
            final Stack two = play.diamonds(64);
            play.gives(Map.of(0, play.gold(5), 9, one, 10, two));
            play.opens(Map.of());
            play.shifts(27, 0, one);
            play.shifts(28, 1, two);
            play.drops(PlayerActionAction.DROP_ITEM);
            play.takes(54, play.gold(5));
            play.passes(10);
            same(List.of("-1: take 64 own 9 > cursor 0", "asks for 10"), play.sent());
            play.moves(1);
            play.follows();
            play.passes(1000);
            play.follows();
            play.passes(10_000);
            same(List.of("closes 5"), play.sent().stream().filter(line -> !line.startsWith("asks for")).toList());
            play.opens(Map.of(0, one)); // and there the bot goes on
            play.takes(0, one);
            same(List.of("-3: take 64 menu 0 > cursor 0"), play.sent());
        });
        test("each question that was out still gets its answer", () -> {
            final Play play = Play.answering();
            final Stack stack = play.diamonds(64);
            play.gives(Map.of(9, stack));
            play.line("one");
            play.asks();
            play.opens(Map.of());
            play.shifts(27, 0, stack);
            play.asks();
            play.asks();
            play.passes(10);
            same(0, play.answers());
            play.moves(1);
            play.passes(1000);
            play.follows();
            play.passes(1000);
            play.follows();
            same(3, play.answers());
        });
        test("the agent is told before the new world", () -> {
            final Play play = Play.answering();
            play.opens(Map.of());
            play.told();
            play.moves(1);
            final List<String> told = play.told();
            same("tells 04", told.get(0));
            same(true, told.contains("RESPAWN"));
            same(1L, told.stream().filter("tells 04"::equals).count());
            play.moves(0); // a move into the same kind of world is two of them
            same("tells 04", play.told().get(0));
        });
        test("a move is no transfer, and a transfer is no move", () -> {
            final Play moved = Play.answering();
            moved.moves(1);
            same(false, moved.told().contains("DISCONNECT"));
            final Play sent = Play.answering();
            sent.from(ClientboundBedrockPackets.TRANSFER, packet -> {
                Game.string(packet, "mc.example.com");
                packet.writeShortLE(19132).writeBoolean(true);
            });
            same(List.of("DISCONNECT"), sent.told());
        });
        test("a move to no world that there is ends the connection, and is told to nobody", () -> {
            for (final int world : new int[] {-1, 3, Integer.MAX_VALUE}) {
                final Play play = Play.answering();
                String fault = "none";
                try {
                    play.moves(world);
                } catch (final InformativeException none) {
                    fault = "a fault";
                }
                same("a fault", fault);
                same(List.of(), play.told());
            }
        });
        test("however many worlds come in a second, one timer waits for the last, and more than any proxy makes end the connection", () -> {
            final Play play = Play.answering();
            play.passes(10_000);
            final int timers = play.timers();
            for (int second = 0; second < 2; second++) {
                for (int move = 0; move < 20; move++) {
                    play.moves(1 - move % 2);
                    play.passes(40);
                }
                same(timers + 1, play.timers());
                play.sent();
                play.passes(950);
                same(List.of(), play.sent());
                play.passes(10);
                same(1L, play.sent().stream().filter(line -> line.startsWith("asks for")).count());
                play.follows();
                play.passes(2000);
            }
            String fault = "none";
            int moves = 0;
            try {
                for (; moves < 1000; moves++) {
                    play.moves(1 - moves % 2);
                    play.passes(10);
                }
            } catch (final InformativeException many) {
                fault = "a fault";
            }
            same("a fault after 20", fault + " after " + moves);
        });
        test("right after a move no question closes the bot's new menu", () -> {
            final Play play = Play.silent();
            play.moves(1);
            final Stack stack = play.diamonds(64);
            play.opens(Map.of(0, stack));
            play.sent();
            play.takes(0, stack);
            play.asks();
            play.passes(990);
            same(List.of("-1: take 64 menu 0 > cursor 0"), play.sent());
            play.passes(10);
            same(List.of("asks for 5"), play.sent());
            play.follows(); // that may still be what an old question got
            play.passes(1000);
            play.follows();
            same(1, play.answers());
            same(false, play.sent().contains(STATISTICS));
        });
    }
}
