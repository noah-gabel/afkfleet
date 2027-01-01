package afkfleet.translator;

import java.util.ArrayDeque;
import java.util.ArrayList;
import java.util.Deque;
import java.util.List;
import java.util.Random;

import static afkfleet.translator.Tests.same;
import static afkfleet.translator.Tests.test;

/** Which distance is asked for, and what a distance that comes answers. */
final class QuestionTests {
    private QuestionTests() {
    }

    static void add() {
        test("a reply answers its own question", () -> {
            final Question question = new Question();
            same(false, question.can());
            same(Question.OWN, question.came(10));
            same(9, question.ask(3));
            same(3, question.came(9));
            same(10, question.ask(5)); // and back again: two distances are enough
            same(5, question.came(10));
        });
        test("a late reply counts for its own click", () -> {
            final Question question = new Question();
            question.came(10);
            same(9, question.ask(1)); // given up
            same(8, question.ask(2));
            same(1, question.came(9));
            same(2, question.came(8));
        });
        test("silence asks again with another distance, for the same clicks", () -> {
            final Question question = new Question();
            question.came(10);
            same(List.of(9, 8, 7), List.of(question.ask(4), question.again(), question.again()));
            same(4, question.came(7)); // the server took the last of them at once
            same(10, question.ask(6));
            same(6, question.came(10));
        });
        test("no free distance waits", () -> {
            final Question question = new Question();
            question.came(3);
            same(2, question.ask(1));
            same(0, question.again());
            same(2, question.ask(2)); // once more, and the first answer is still the first one's
            same(1, question.came(2));
            same(3, question.again());
            same(2, question.came(3));
        });
        test("a server without a second distance can't be asked", () -> {
            for (final int only : new int[] {2, 1, -1, Integer.MIN_VALUE}) {
                final Question question = new Question();
                question.came(only);
                same(false, question.can());
                same(0, question.ask(1));
            }
        });
        test("the server's own change is no answer", () -> {
            final Question question = new Question();
            question.came(10);
            same(9, question.ask(1));
            same(Question.OWN, question.came(5));
            same(4, question.again()); // what it gives now is the most there is
            same(1, question.came(4));
        });
        test("the distance the bot has already is no answer", () -> {
            final Question question = new Question();
            question.came(10);
            question.ask(1);
            same(Question.SAME, question.came(10));
            same(1, question.came(9));
        });
        test("less than the server was asked for may be the answer to an older question", () -> {
            final Question question = new Question();
            question.came(10);
            same(9, question.ask(1));
            same(8, question.ask(2));
            same(1, question.came(8)); // it gives no more than eight now, and that was for the nine
            same(10, question.again());
            same(2, question.came(10));
        });
        test("a distance from an earlier world answers nothing in this one", () -> {
            final Question question = new Question();
            question.came(10);
            same(9, question.ask(1));
            question.world();
            same(8, question.ask(2));
            same(Question.BEFORE, question.came(9));
            same(2, question.came(8));
            question.world(); // here everything was answered, but a proxy tells the next server the eight
            same(Question.OWN, question.came(12));
            same(11, question.ask(3));
            same(Question.BEFORE, question.came(8));
            same(3, question.came(11));
        });
        test("a distance that no Java client may ask for is never asked for", () -> {
            final Question question = new Question();
            question.came(Integer.MAX_VALUE);
            final List<Integer> asked = new ArrayList<>();
            for (int distance = question.ask(1); distance != 0; distance = question.again()) {
                asked.add(distance);
            }
            same(31, asked.size());
            same(List.of(32, 31), asked.subList(0, 2));
            same(2, asked.get(30));
        });
        test("with every distance out, the one from longest ago is asked for again", () -> {
            final Question question = new Question();
            question.came(5);
            same(List.of(4, 3, 2, 4, 3, 2, 4), List.of(question.ask(1), question.again(), question.again(), question.ask(2), question.ask(3), question.ask(4), question.ask(5)));
            same(List.of(1, 1, 1, 2), List.of(question.came(4), question.came(3), question.came(2), question.came(4)));
        });
        test("a server that never answers can be asked for ever", () -> {
            final Question question = new Question();
            question.came(10);
            for (int ask = 1; ask <= 100_000; ask++) {
                same(true, question.ask(ask) != 0);
            }
            same(100_001 - Question.KEPT, question.came(2)); // the first that's still kept
        });
        test("whatever a server does and however late, no reply counts for a click it hasn't read", () -> {
            for (int seed = 0; seed < 20_000; seed++) {
                new Made(seed).plays();
            }
        });
    }

    /** A server that takes the questions in their order, each whenever it likes, and gives at most what it has. */
    private static final class Made {
        private record Sent(int distance, int acts, int world) {
        }

        private final int seed;
        private final Random random;
        private final Question question = new Question();
        private final Deque<Sent> way = new ArrayDeque<>();
        private int most = 12;
        private int wanted = 12;
        private int gives = 12;
        private int acts;
        private int read;
        private int answered;
        private int world;

        Made(final int seed) {
            this.seed = seed;
            this.random = new Random(seed);
            this.question.came(this.gives);
        }

        void plays() {
            for (int step = 0; step < 60; step++) {
                switch (this.random.nextInt(12)) {
                    case 0, 1, 2 -> {
                        this.acts++;
                        this.sends(this.question.ask(this.acts));
                    }
                    case 3, 4 -> this.sends(this.question.again());
                    case 5 -> this.sets(3 + this.random.nextInt(10));
                    case 6 -> this.hears(this.gives); // Geyser says the old one again
                    case 7 -> {
                        if (this.random.nextInt(4) == 0) {
                            this.question.world();
                            this.world++;
                            this.answered = this.acts; // the bot's menu is gone with its world
                        }
                    }
                    default -> this.reads();
                }
            }
            // From here on it answers at once, and everything gets its answer.
            this.most = 12;
            for (int round = 0; this.answered < this.acts; round++) {
                same(this.seed + " ends", this.seed + (round < 40 ? " ends" : " never ends"));
                while (!this.way.isEmpty()) {
                    this.reads();
                }
                final int again = this.question.again();
                this.sends(again != 0 ? again : this.question.ask(this.acts));
            }
        }

        private void sends(final int distance) {
            if (distance != 0) {
                this.way.add(new Sent(distance, this.acts, this.world));
            }
        }

        private void reads() {
            final Sent next = this.way.poll();
            if (next != null) {
                this.read = next.world() == this.world ? next.acts() : this.read;
                this.wanted = next.distance();
                this.gives(Math.min(this.wanted, this.most));
            }
        }

        /** The server's own doing. Not to a distance that it's still asked for: there nothing could tell the two apart. */
        private void sets(final int most) {
            final int then = Math.min(this.wanted, most);
            if (this.way.stream().noneMatch(one -> one.distance() == then)) {
                this.most = most;
                this.gives(then);
            }
        }

        private void gives(final int distance) {
            if (distance != this.gives) {
                this.gives = distance;
                this.hears(distance);
            }
        }

        private void hears(final int distance) {
            final int acts = this.question.came(distance);
            if (acts >= 0) {
                same(this.seed + " is right", this.seed + (acts <= this.read ? " is right" : ": " + acts + " answered, " + this.read + " read"));
                this.answered = Math.max(this.answered, acts);
            }
        }
    }
}
