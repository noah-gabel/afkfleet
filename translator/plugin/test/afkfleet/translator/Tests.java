package afkfleet.translator;

import java.io.ByteArrayOutputStream;
import java.io.PrintStream;
import java.lang.reflect.Proxy;
import java.nio.charset.StandardCharsets;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.Objects;
import java.util.concurrent.ForkJoinPool;

import com.viaversion.viaversion.api.protocol.packet.PacketWrapper;
import net.raphimc.viabedrock.api.util.ServerBlacklist;
import net.raphimc.viabedrock.protocol.data.enums.bedrock.AuthenticationType;
import net.raphimc.viabedrock.protocol.data.enums.java.generated.PlayerActionAction;
import net.raphimc.viabedrock.protocol.model.BedrockItem;
import afkfleet.translator.Play.Stack;

/** The plugin's tests, run while the image is built, without a network. ViaProxy itself runs beside them ({@link Game}). */
public final class Tests {
    interface Test {
        void run() throws Exception;
    }

    private static final Map<String, Test> ALL = new LinkedHashMap<>();

    /** What is printed goes here, ViaProxy's log too, which takes the outputs as it finds them. */
    private static final ByteArrayOutputStream PRINTED = new ByteArrayOutputStream();

    public static void main(final String[] args) throws Exception {
        final PrintStream own = System.out;
        System.setOut(new PrintStream(PRINTED, true, StandardCharsets.UTF_8));
        System.setErr(System.out);
        claims();
        drops();
        hands();
        test("Java's shared pool has one thread here, so nothing can wait on it unseen", () -> same(1, ForkJoinPool.getCommonPoolParallelism()));
        QuestionTests.add();
        AnswersTests.add();
        ClicksTests.add();
        ShiftsTests.add();
        SilentTests.add();
        ViewTests.add();
        UnreadTests.add();
        CartsTests.add();
        EndingTests.add();
        Gate.protocol = Path.of(args[0]);
        LoginTests.add(Gate.protocol);
        DoorTests.add();
        GateTests.add();
        SessionTests.add();
        BatchTests.add();
        TalkTests.add(Gate.protocol);
        test("no name of a server's was looked up, by any of the tests above", () ->
            same(List.of(), Lookups.NAMES.stream().filter(name -> name.contains("example") || ServerBlacklist.isBlacklisted(name)).toList()));
        test("ViaVersion looked for no update of itself", () ->
            same(List.of(), Lookups.NAMES.stream().filter(name -> name.contains("viaversion")).toList()));
        Game.start();
        int failed = 0;
        for (final Map.Entry<String, Test> test : ALL.entrySet()) {
            final int before = PRINTED.size();
            try {
                test.getValue().run();
                own.println("ok    " + test.getKey());
            } catch (final Throwable fault) {
                failed++;
                own.println("FAIL  " + test.getKey() + ": " + fault);
                fault.printStackTrace(own);
                own.println(printedSince(before));
            }
        }
        own.println("the plugin: " + ALL.size() + " tests, " + failed + " failed");
        System.exit(failed == 0 ? 0 : 1); // the servers' and the clients' threads would hold it
    }

    static void test(final String name, final Test test) {
        if (ALL.put(name, test) != null) {
            throw new IllegalStateException("two tests with one name: " + name);
        }
    }

    /** All that any test has printed so far. */
    static String printed() {
        return printedSince(0);
    }

    /** All that is printed while this runs, by whoever it is. */
    static String printed(final Test test) throws Exception {
        final int before = PRINTED.size();
        test.run();
        return printedSince(before);
    }

    private static String printedSince(final int before) {
        final byte[] all = PRINTED.toByteArray();
        return new String(all, before, all.length - before, StandardCharsets.UTF_8);
    }

    private static void claims() {
        test("the server's address has the scheme and the port twice, over HTTP and over HTTPS", () -> {
            final Login login = LoginTests.login(1);
            for (final String scheme : List.of("http", "https")) {
                login.scheme = scheme;
                same(scheme + "://mc.example.com:19133:19133", Current.address(login));
            }
            same("https://mc.example.com:19133:19133", Current.claims(old(), Current.address(login)).get("ServerAddress"));
        });
        test("an IPv6 server's address stands in brackets", () -> {
            final Hand hand = new Hand();
            hand.host = "2001:db8::20".getBytes(StandardCharsets.US_ASCII);
            final Login login = LoginTests.read(hand.bytes());
            login.scheme = "https";
            same("https://[2001:db8::20]:19133:19133", Current.address(login));
        });
        test("before the gate has named a scheme there's no login", () -> {
            final Login login = LoginTests.login(1);
            boolean refused = false;
            try {
                Current.address(login);
            } catch (final IllegalStateException fault) {
                refused = true;
            }
            same(true, refused);
        });
        test("the ID the client gives itself is empty", () -> same("", Current.claims(old(), "").get("SelfSignedId")));
        test("nothing speaks of an editor's mode", () -> same(false, Current.claims(old(), "").containsKey("IsEditorMode")));
        test("every other claim stays, in its order", () -> {
            final List<String> names = new ArrayList<>(old().keySet());
            names.remove("IsEditorMode");
            final Map<String, Object> now = Current.claims(old(), "");
            same(names, new ArrayList<>(now.keySet()));
            for (final String name : List.of("ClientIsEditorCapable", "ProfileHash", "DeviceModel")) {
                same(old().get(name), now.get(name));
            }
        });
        test("the proof of who it is has its kind and the token, and no certificate", () -> {
            same("{\"AuthenticationType\":0,\"Token\":\"a.b.c\"}", Current.proof(AuthenticationType.Full, "a.b.c"));
            same("{\"AuthenticationType\":" + AuthenticationType.SelfSigned.ordinal() + ",\"Token\":\"a.b.c\"}", Current.proof(AuthenticationType.SelfSigned, "a.b.c"));
        });
    }

    /** What ViaBedrock's claims have, as far as it matters here. */
    private static Map<String, Object> old() {
        final Map<String, Object> claims = new LinkedHashMap<>();
        claims.put("ClientIsEditorCapable", false);
        claims.put("ServerAddress", "mc.example.com:19133");
        claims.put("IsEditorMode", false);
        claims.put("SelfSignedId", "00000000-0000-3000-8000-000000000000");
        claims.put("ProfileHash", "");
        claims.put("DeviceModel", "a device");
        return claims;
    }

    private static void drops() {
        test("the drop key lets go of one item, with Ctrl of the whole stack", () -> {
            same(1, Drops.count(PlayerActionAction.DROP_ITEM, 64));
            same(64, Drops.count(PlayerActionAction.DROP_ALL_ITEMS, 64));
            same(1, Drops.count(PlayerActionAction.DROP_ALL_ITEMS, 1));
            same(0, Drops.count(PlayerActionAction.DROP_ITEM, 0));
            same(0, Drops.count(PlayerActionAction.DROP_ALL_ITEMS, 0));
        });
        test("the hand's slot comes first and the ground second, and every item is in one of them", () -> {
            same(List.of("Container_Inventory 3: 64 -> 63", "World_Interaction 0: 0 -> 1"), halves(3, 64, 1));
            same(List.of("Container_Inventory 0: 64 -> 0", "World_Interaction 0: 0 -> 64"), halves(0, 64, 64));
            same(List.of("Container_Inventory 8: 1 -> 0", "World_Interaction 0: 0 -> 1"), halves(8, 1, 1));
        });
        test("a left-click beside the menu lets go of the cursor's stack, a right-click of one", () -> {
            same(64, Drops.beside(-999, 0, 0, 64));
            same(1, Drops.beside(-999, 0, 1, 64));
            same(1, Drops.beside(-999, 0, 1, 1));
            same(0, Drops.beside(-999, 0, 0, 0));
            same(0, Drops.beside(-999, 0, 1, 0));
        });
        test("no other click lets go of the cursor's stack", () -> {
            for (final int slot : new int[] {-1, 0, 35, 71}) {
                same(0, Drops.beside(slot, 0, 0, 64));
            }
            same(0, Drops.beside(-999, 0, 2, 64)); // another mouse button
            for (int mode = 1; mode <= 6; mode++) {
                same(0, Drops.beside(-999, mode, 0, 64)); // dragging starts and ends there too
            }
        });
        test("every other act of the bot's goes on as it came", () -> {
            for (final PlayerActionAction action : PlayerActionAction.values()) {
                if (action != PlayerActionAction.DROP_ITEM && action != PlayerActionAction.DROP_ALL_ITEMS) {
                    same(-1, Drops.count(action, 64));
                    final List<String> calls = new ArrayList<>();
                    Drops.action(wrapper -> calls.add("the old handler")).handle(wrapper(calls, action.ordinal()));
                    same(List.of("passthrough", "resetReader", "the old handler"), calls);
                }
            }
        });
    }

    private static void hands() {
        test("an empty hand drops nothing and says so", () -> {
            final Play play = Play.answering();
            play.gives(Map.of(3, play.diamonds(5)));
            play.told();
            play.drops(PlayerActionAction.DROP_ITEM);
            same(List.of(), play.sent());
            same(List.of("slot 36:0"), play.told());
            play.selects(3);
            play.drops(PlayerActionAction.DROP_ITEM);
            same(List.of("MOB_EQUIPMENT", "drops"), play.sent());
            same(List.of(), play.told());
            play.drops(PlayerActionAction.DROP_ALL_ITEMS);
            play.drops(PlayerActionAction.DROP_ALL_ITEMS);
            same(List.of("drops"), play.sent());
            same(List.of("slot 39:0"), play.told());
        });
        test("with a menu open the bot hears of its hand in the menu's own numbers", () -> {
            final Play play = Play.answering();
            play.opens(Map.of());
            play.told();
            play.selects(2);
            play.drops(PlayerActionAction.DROP_ALL_ITEMS);
            same(List.of("slot 56:0"), play.told());
        });
        test("a drop that waited for the bot's clicks is no drop of another item", () -> {
            for (final String what : List.of("another item", "another count", "another slot", "the same")) {
                final Play play = Play.answering();
                final Stack stack = play.diamonds(64);
                play.gives(Map.of(0, play.diamonds(5), 1, play.gold(5), 9, stack));
                play.opens(Map.of());
                play.shifts(27, 0, stack);
                play.drops(PlayerActionAction.DROP_ITEM);
                play.passes(10);
                same(List.of("-1: take 64 own 9 > cursor 0"), play.sent().stream().filter(line -> !line.startsWith("asks")).toList());
                switch (what) {
                    case "another item" -> play.ownSlot(0, play.gold(5));
                    case "another count" -> play.ownSlot(0, play.diamonds(4));
                    case "another slot" -> play.selects(1);
                    default -> play.ownSlot(0, play.diamonds(5));
                }
                play.closes();
                play.follows();
                play.passes(10);
                same(what + " " + what.equals("the same"), what + " " + play.sent().contains("drops"));
            }
        });
    }

    /** Both halves of a drop, as a line each. */
    private static List<String> halves(final int slot, final int held, final int count) {
        final BedrockItem stack = new BedrockItem(7, (short) 0, (byte) held, null, new String[0], new String[0], 0, 0, 5);
        return Drops.hand(slot, stack, count).stream().map(half -> {
            for (final BedrockItem item : List.of(half.fromItem(), half.toItem())) {
                same(true, item.isEmpty() || item.identifier() == 7 && item.netId() == 5);
            }
            return half.source().type() + " " + half.slot() + ": " + amount(half.fromItem()) + " -> " + amount(half.toItem());
        }).toList();
    }

    private static int amount(final BedrockItem item) {
        return item.isEmpty() ? 0 : item.amount();
    }

    /** A packet that writes down what's done with it, and says `read` to whoever reads it. */
    private static PacketWrapper wrapper(final List<String> calls, final Object read) {
        return (PacketWrapper) Proxy.newProxyInstance(Tests.class.getClassLoader(), new Class<?>[] {PacketWrapper.class},
            (self, method, arguments) -> {
                calls.add(method.getName());
                return method.getReturnType() == void.class ? null : read;
            });
    }

    static void same(final Object wanted, final Object got) {
        if (!Objects.equals(wanted, got)) {
            throw new AssertionError("wanted " + wanted + ", got " + got);
        }
    }
}
