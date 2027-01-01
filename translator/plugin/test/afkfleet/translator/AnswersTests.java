package afkfleet.translator;

import java.util.List;
import java.util.Map;

import net.raphimc.viabedrock.protocol.data.enums.java.generated.PlayerActionAction;
import afkfleet.translator.Play.Stack;

import static afkfleet.translator.Play.NOTHING;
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
            same(List.of("tells 0201", "answer"), play.told());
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
    }
}
