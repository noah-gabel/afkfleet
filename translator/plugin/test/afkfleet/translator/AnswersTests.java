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

    private AnswersTests() {
    }

    static void add() {
        byDistance();
        words();
        byItself();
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
        test("the answer to a line is no \"no\" to the click behind it, whatever the server has changed by then", () -> {
            final Play play = Play.answering();
            final Stack stack = play.diamonds(64);
            play.opens(Map.of(0, stack));
            play.told();
            play.line("one");
            play.asks();
            play.takes(0, stack);
            play.asks();
            play.menuSlot(5, play.gold(3));
            play.cursor(stack);
            same(List.of(), play.told());
            play.follows();
            same(List.of("answer"), play.told());
            play.follows();
            same(List.of("answer", "slot 5:3"), play.told());
        });
        test("after 30 s without an answer the server is taken for one that gives none, and the bot is told so", () -> {
            final Play play = Play.answering();
            final Stack stack = play.diamonds(64);
            play.opens(Map.of(0, stack));
            play.told();
            play.takes(0, stack);
            play.asks();
            play.passes(31_000);
            same(List.of("-1: take 64 menu 0 > cursor 0", "asks for 10", "asks for 8", "asks for 7", "asks for 6"), play.sent());
            same(List.of("tells 0202"), play.told());
        });
        test("the distance is tried again all the same", () -> {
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
        test("a server with the smallest distance there is has none to answer with", () -> {
            final Play play = new Play();
            play.sees(2);
            play.passes(2000);
            same(List.of("tells 0202"), play.told());
            play.selects(3);
            play.asks();
            same(List.of("MOB_EQUIPMENT"), play.sent());
            same(1, play.answers());
        });
        test("nor has one whose distance shrinks to it while a question is out", () -> {
            final Play play = Play.answering();
            play.selects(3);
            play.asks();
            play.sees(2);
            same(List.of("MOB_EQUIPMENT", "asks for 10"), play.sent());
            same(List.of("tells 0202", "answer"), play.told());
        });
        test("each question gets its answer, also when none came for hours", () -> {
            final Play play = Play.answering();
            for (int ask = 0; ask < 500; ask++) {
                play.selects(ask % 9);
                play.asks();
            }
            same(Answers.OWED, play.session.answers.waiting());
            play.passes(29_000);
            same(0, play.answers());
            play.passes(3_600_000);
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
            play.passes(10_000);
            same(List.of("/sell"), play.sent());
            same(0, play.answers());
            play.closes();
            play.passes(10);
            same(1, play.answers());
        });
    }

    private static void byItself() {
        test("the server's own correction is the answer to a click, and never an \"ok\"", () -> {
            for (final boolean done : new boolean[] {false, true}) {
                final Play play = Play.silent();
                final Stack stack = play.diamonds(64);
                play.opens(Map.of(0, stack));
                play.told();
                play.takes(0, stack);
                play.asks();
                play.accepts(-1);
                play.passes(10);
                same(List.of(), play.told());
                play.shows(done ? Map.of() : Map.of(0, stack));
                play.cursor(done ? stack : null);
                play.passes(10);
                final List<String> told = play.told();
                same(List.of(done ? "all cursor:64" : "all 0:64", "answer"), told.subList(told.size() - 2, told.size()));
                play.passes(5000);
                same(List.of("-1: take 64 menu 0 > cursor 0"), play.sent());
            }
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
            play.passes(10_000);
            same(0, play.answers());
            play.closes();
            play.passes(10);
            same(2, play.answers());
        });
        test("once the menu is closed every question is answered, whoever closed it", () -> {
            for (final String who : List.of("the server", "the bot", "ViaBedrock")) {
                final Play play = Play.silent();
                final Stack stack = play.diamonds(64);
                play.opens(Map.of(0, stack));
                play.takes(0, stack);
                play.asks();
                play.line("one");
                play.asks();
                play.passes(1000);
                same(0, play.answers());
                switch (who) {
                    case "the server" -> play.closes();
                    case "the bot" -> {
                        play.leaves();
                        play.hasClosed();
                    }
                    default -> {
                        play.session.inventory().markPendingClose(play.session.menu()); // and it tells nobody
                        play.hasClosed();
                    }
                }
                play.passes(10);
                same(who + " 2", who + " " + play.answers());
                same(0, play.session.requests.kept());
            }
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
        test("what the old world never answered is asked for in the new one", () -> {
            final Play play = Play.silent();
            play.opens(Map.of());
            play.line("one");
            play.asks();
            play.moves(1);
            play.told();
            play.passes(1000);
            play.follows(); // that may still be what an old question got
            same(0, play.answers());
            play.passes(1000);
            play.follows();
            same(1, play.answers());
        });
        test("a click for the old server changes nothing of what the new one shows", () -> {
            for (final boolean again : new boolean[] {false, true}) {
                final Play play = Play.answering();
                final Stack stack = play.diamonds(64);
                final Stack gold = play.gold(2);
                play.gives(Map.of(0, gold));
                play.opens(Map.of(4, stack));
                play.late = true;
                play.clicks(4, 0, 2, Map.of(4, gold, 54, stack), Play.NOTHING);
                play.asks();
                play.moves(1);
                play.told();
                play.gives(Map.of(0, again ? gold.with(5) : play.gold(5))); // the new one may give a stack the same number
                same("5 gold", Play.what(Screens.own(play.session.inventory(), 27).item()));
                play.menu++;
                final Stack one = play.gold(1);
                play.opens(Map.of(4, one));
                same("4:1 54:5", play.held().replaceAll("#-?[0-9]+", ""));
                same("all 4:1 54:5", play.told().stream().filter(line -> line.startsWith("all")).findFirst().orElse("none"));
                play.takes(4, one); // and that slot isn't blocked
                same(true, play.sent().contains("-3: take 1 menu 4 > cursor 0"));
            }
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
        test("a batch ends at a move, and the next server's menu takes clicks at once", () -> {
            final Play play = Play.answering();
            final Stack one = play.diamonds(64);
            final Stack two = play.diamonds(63);
            final Stack gold = play.gold(1);
            play.gives(Map.of(9, one, 10, two));
            play.opens(Map.of());
            play.shifts(27, 0, one);
            play.shifts(28, 1, two);
            play.asks();
            play.passes(10);
            play.moves(1);
            play.menu++;
            play.opens(Map.of(4, gold));
            play.takes(4, gold);
            play.passes(10);
            same(true, play.sent().contains("-3: take 1 menu 4 > cursor 0"));
        });
        test("right after a move the bot knows what it has", () -> {
            final Play play = Play.answering();
            play.opens(Map.of());
            play.ownSlot(0, play.diamonds(5));
            play.moves(1);
            play.sent();
            play.drops(PlayerActionAction.DROP_ALL_ITEMS);
            same(List.of("drops"), play.sent());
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
        test("right after a move nothing is asked until the new server has the bot", () -> {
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
        });
    }
}
