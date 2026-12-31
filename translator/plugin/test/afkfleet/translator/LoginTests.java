package afkfleet.translator;

import java.io.IOException;
import java.lang.reflect.Field;
import java.net.InetAddress;
import java.net.InetSocketAddress;
import java.net.Socket;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.security.KeyPair;
import java.time.Duration;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Base64;
import java.util.HexFormat;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.UUID;
import java.util.concurrent.atomic.AtomicLong;

import io.netty.buffer.ByteBuf;
import io.netty.buffer.Unpooled;
import net.raphimc.viabedrock.api.util.ServerBlacklist;

import static afkfleet.translator.Tests.same;
import static afkfleet.translator.Tests.test;

/** A login handed over (../protocol/README.md, A), over the loopback and a socket like the image's. */
final class LoginTests {
    private static final InetSocketAddress ANY = new InetSocketAddress(InetAddress.getLoopbackAddress(), 0);
    private static final Duration LONG = Duration.ofSeconds(20);

    private LoginTests() {
    }

    private interface Change {
        void in(Hand hand) throws Exception;
    }

    static void add(final Path protocol) throws Exception {
        final byte[] example = HexFormat.of().parseHex(Files.readString(protocol.resolve("login.hex")).replaceAll("\\s", ""));
        taken(example);
        refused();
        bounds();
        secrets();
    }

    private static void taken(final byte[] example) {
        test("the example message reads as written", () -> {
            final Login login = read(example);
            same(HexFormat.of().formatHex(Message.hash(HexFormat.of().parseHex("000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f"))), HexFormat.of().formatHex(login.key));
            same(new InetSocketAddress(InetAddress.getLoopbackAddress(), 40001), login.gate);
            same("mc.example.com", login.host);
            same(19133, login.port);
            same(UUID.fromString("01234567-89ab-4def-8123-456789abcdef"), login.device);
            same(new String(example, example.length - login.token.length(), login.token.length(), StandardCharsets.US_ASCII), login.token);
            same("2535400000000001", login.xuid);
            same("AfkBot1", login.name);
            same(true, login.selfSigned);
        });
        test("a login is taken and answered with 0", () -> {
            final Waiting waiting = new Waiting(System::nanoTime);
            final InetSocketAddress socket = new LoginSocket(waiting, LONG).listen(ANY);
            same(0, Hand.over(socket, example));
            same(0, new Hand() {{ this.gate = 40002; }}.over(socket));
            same(2, waiting.size());
        });
        test("it's taken however it's cut into pieces", () -> {
            final InetSocketAddress socket = socket();
            final byte[][] bytes = new byte[example.length][];
            for (int i = 0; i < example.length; i++) {
                bytes[i] = new byte[] {example[i]};
            }
            same(0, Hand.over(socket, bytes));
        });
        test("a token somebody else signed is taken too, and isn't self-signed", () -> {
            final KeyPair microsofts = Hand.pair("secp384r1");
            final KeyPair ours = Hand.pair("secp384r1");
            final Hand hand = new Hand();
            hand.number = Hand.number(ours);
            hand.token = Hand.signed(microsofts, new String(Base64.getUrlDecoder().decode(Hand.token(ours, "AfkBot1", "").split("\\.")[1]), StandardCharsets.UTF_8)).getBytes(StandardCharsets.US_ASCII);
            same(false, read(hand.bytes()).selfSigned);
        });
        test("every form of a server's host is taken as it is", () -> {
            for (final String host : List.of("a", "xn--mnchen-3ya.example.com", "192.0.2.20", "2001:db8::20", "::ffff:192.0.2.20", "a1-b.c2.example")) {
                final Hand hand = new Hand();
                hand.host = host.getBytes(StandardCharsets.US_ASCII);
                same(host, read(hand.bytes()).host);
            }
        });
        test("the longest message is taken", () -> {
            final Hand hand = longest();
            same(Message.LONGEST, hand.bytes().length);
            same(0, hand.over(socket()));
        });
    }

    private static void refused() {
        final Map<String, Change> unreadable = new LinkedHashMap<>();
        unreadable.put("another magic", hand -> hand.magic[3] = 'U');
        unreadable.put("a gate at port 0", hand -> hand.gate = 0);
        unreadable.put("a server at port 0", hand -> hand.port = 0);
        unreadable.put("no host", hand -> hand.host = new byte[0]);
        unreadable.put("a host of 254 letters", hand -> hand.host = ("a.".repeat(126) + "ab").getBytes(StandardCharsets.US_ASCII));
        for (final String host : List.of("MC.example.com", "mc.example.com:19132", "https://mc.example.com", "mc.example.com/x", "[2001:db8::1]", "a b", "1.2.3", "2001:db8:::1", "mc\u0000.example.com")) {
            unreadable.put("the host " + host.replace('\u0000', '?'), hand -> hand.host = host.getBytes(StandardCharsets.ISO_8859_1));
        }
        unreadable.put("a nil device", hand -> hand.device = new byte[16]);
        unreadable.put("the private number 0", hand -> hand.number = new byte[48]);
        unreadable.put("the curve's order as the private number", hand -> hand.number = Arrays.copyOfRange(Login.curve().getOrder().toByteArray(), 1, 49));
        unreadable.put("no token", hand -> hand.token = new byte[0]);
        unreadable.put("a token of 16,385 letters", hand -> hand.token = new byte[16_385]);
        unreadable.put("a token with a space", hand -> hand.token[20] = ' ');
        unreadable.put("a token with a letter outside ASCII", hand -> hand.token[20] = (byte) 0xe4);
        unreadable.put("a byte too many", hand -> hand.behind = new byte[1]);
        for (final Map.Entry<String, Change> change : unreadable.entrySet()) {
            test("a message is refused: " + change.getKey(), () -> same(1, changed(change.getValue())));
        }
        test("a message is refused: another version, as soon as it's read", () -> {
            same(2, changed(hand -> hand.version = 2));
            same(2, Hand.over(socket(), new byte[] {'A', 'F', 'K', 'T', 0}));
        });

        test("a message is refused: a length outside its bounds, as soon as it's read", () -> {
            final byte[] bytes = new Hand().bytes();
            for (final int length : new int[] {0, 254, 255}) {
                final byte[] cut = Arrays.copyOf(bytes, 42);
                cut[41] = (byte) length;
                same(1, Hand.over(socket(), cut));
            }
            for (final int length : new int[] {0, 16_385, 65_535}) {
                final byte[] cut = Arrays.copyOf(bytes, 42 + "mc.example.com".length() + 16 + 48 + 2);
                cut[cut.length - 2] = (byte) (length >> 8);
                cut[cut.length - 1] = (byte) length;
                same(1, Hand.over(socket(), cut));
            }
        });

        final Map<String, Change> mismatched = new LinkedHashMap<>();
        mismatched.put("another pair's private number", hand -> hand.number = Hand.number(Hand.pair("secp384r1")));
        mismatched.put("a token without a key", hand -> token(hand, "{\"xid\":\"1\",\"xname\":\"a\"}"));
        mismatched.put("a token without the account's number", hand -> token(hand, "{\"cpk\":\"" + cpk(hand) + "\",\"xname\":\"a\"}"));
        mismatched.put("a token without a name", hand -> token(hand, "{\"cpk\":\"" + cpk(hand) + "\",\"xid\":\"1\"}"));
        mismatched.put("a token whose key is on another curve", hand -> {
            final KeyPair pair = Hand.pair("secp256r1");
            hand.number = Hand.number(pair);
            hand.token = Hand.token(Hand.pair("secp384r1"), "a", "").getBytes(StandardCharsets.US_ASCII);
            token(hand, "{\"cpk\":\"" + Base64.getEncoder().encodeToString(pair.getPublic().getEncoded()) + "\",\"xid\":\"1\",\"xname\":\"a\"}");
        });
        mismatched.put("a token whose key isn't one", hand -> token(hand, "{\"cpk\":\"cGxhbnRlZA==\",\"xid\":\"1\",\"xname\":\"a\"}"));
        mismatched.put("a token that isn't JSON", hand -> token(hand, "planted"));
        mismatched.put("a token of two parts", hand -> hand.token = "eyJ9.eyJ9".getBytes(StandardCharsets.US_ASCII));
        mismatched.put("a token of four parts", hand -> hand.token = (new String(hand.token, StandardCharsets.US_ASCII) + ".x").getBytes(StandardCharsets.US_ASCII));
        for (final Map.Entry<String, Change> change : mismatched.entrySet()) {
            test("a login is refused: " + change.getKey(), () -> same(3, changed(change.getValue())));
        }
        test("a login for a server that's known to ban is refused", () -> {
            final Field list = ServerBlacklist.class.getDeclaredField("BLACKLISTED_HOSTS");
            list.setAccessible(true);
            final List<?> hosts = (List<?>) list.get(null);
            same(false, hosts.isEmpty());
            for (final Object host : hosts) {
                same(6, changed(hand -> hand.host = host.toString().getBytes(StandardCharsets.US_ASCII)));
            }
        });
        test("a refused login doesn't wait", () -> {
            final Waiting waiting = new Waiting(System::nanoTime);
            final InetSocketAddress socket = new LoginSocket(waiting, LONG).listen(ANY);
            same(1, new Hand() {{ this.port = 0; }}.over(socket));
            same(0, waiting.size());
        });
    }

    private static void bounds() {
        test("the socket never reads past its bound", () -> {
            final Message message = new Message();
            final ByteBuf much = Unpooled.wrappedBuffer(longest().bytes(), new byte[100_000]);
            message.take(much);
            same(Answer.UNREADABLE, refusal(message));
            message.take(Unpooled.wrappedBuffer(new byte[100_000]));
            same(Answer.UNREADABLE, refusal(message));
        });
        test("a message leaves nothing in the network's own memory", () -> {
            final ByteBuf came = Unpooled.buffer().writeBytes(new Hand().bytes());
            new Message().take(came);
            while (came.isReadable()) {
                same((byte) 0, came.readByte());
            }
        });
        test("a slow message is cut off, and nothing is said to it", () -> {
            final InetSocketAddress socket = new LoginSocket(new Waiting(System::nanoTime), Duration.ofMillis(300)).listen(ANY);
            final long begun = System.nanoTime();
            same(-1, Hand.over(socket, Arrays.copyOf(new Hand().bytes(), 100)));
            same(true, System.nanoTime() - begun >= 300_000_000L);
        });
        test("a knock is answered with a close", () -> {
            final InetSocketAddress socket = socket();
            try (Socket knock = new Socket(socket.getAddress(), socket.getPort())) {
                knock.setSoTimeout(5_000);
                knock.shutdownOutput();
                same(-1, knock.getInputStream().read());
            }
        });
        test("the 9th connection is refused, and there's room again after one has gone", () -> {
            final InetSocketAddress socket = socket();
            final List<Socket> open = new ArrayList<>();
            try {
                for (int i = 0; i < 8; i++) {
                    open.add(new Socket(socket.getAddress(), socket.getPort()));
                }
                try (Socket ninth = new Socket(socket.getAddress(), socket.getPort())) {
                    ninth.setSoTimeout(5_000);
                    same(4, Hand.answer(ninth));
                }
                open.remove(0).close();
                same(0, retried(socket));
            } finally {
                for (final Socket one : open) {
                    one.close();
                }
            }
        });
        test("the 33rd waiting login is refused", () -> {
            final Waiting waiting = new Waiting(() -> 0);
            for (int i = 1; i <= 32; i++) {
                same(Answer.TAKEN, waiting.add(login(i)));
            }
            same(Answer.FULL, waiting.add(login(33)));
            same(32, waiting.size());
        });
        test("a one-time key and a gate's port belong to one login at a time", () -> {
            final Waiting waiting = new Waiting(() -> 0);
            final Hand first = new Hand();
            same(Answer.TAKEN, waiting.add(read(first.bytes())));
            final Hand sameGate = new Hand();
            same(Answer.BUSY, waiting.add(read(sameGate.bytes())));
            final Hand sameKey = new Hand();
            System.arraycopy(first.key, 0, sameKey.key, 0, 32);
            sameKey.gate = 40002;
            same(Answer.BUSY, waiting.add(read(sameKey.bytes())));
            same(Answer.TAKEN, waiting.add(login(40002)));
        });
        test("a login that nobody comes for is gone after 10 s, and one is counted", () -> {
            final AtomicLong now = new AtomicLong();
            final Waiting waiting = new Waiting(now::get);
            waiting.add(login(1));
            now.set(Duration.ofMillis(9_999).toNanos());
            waiting.sweep();
            same(1, waiting.size());
            now.set(Duration.ofSeconds(10).toNanos());
            same(true, Tests.printed(waiting::sweep).contains("afkfleet: nobody came for a login"));
            same(0, waiting.size());
        });
    }

    private static void secrets() {
        test("nothing of a login is printed, whatever becomes of it", () -> {
            final List<String> planted = new ArrayList<>();
            final InetSocketAddress socket = socket();
            final String said = Tests.printed(() -> {
                for (final Change change : List.<Change>of(hand -> { }, hand -> hand.port = 0, hand -> hand.token[hand.token.length - 1] = '!', hand -> hand.number[40]++,
                    hand -> hand.device = new byte[16], hand -> hand.behind = new byte[1], hand -> hand.token[3] = 'x', hand -> hand.host = "planted.example.com:1".getBytes(StandardCharsets.US_ASCII))) {
                    final Hand hand = new Hand();
                    change.in(hand);
                    hand.over(socket);
                    planted.addAll(parts(hand));
                }
            });
            same(true, said.contains("a login was refused"));
            for (final String part : planted) {
                same(false, said.contains(part));
            }
        });
        test("a login has no words for itself, and its faults have none", () -> {
            final Hand hand = new Hand();
            same(true, read(hand.bytes()).toString().startsWith("afkfleet.translator.Login@"));
            hand.number[40]++;
            try {
                read(hand.bytes());
                throw new AssertionError("it was taken");
            } catch (final Refused refused) {
                same(null, refused.getMessage());
                same(null, refused.getCause());
                same(0, refused.getStackTrace().length + refused.getSuppressed().length);
            }
        });
    }

    /** What must never be seen of a login: the token whole and in its parts, the number and the one-time key in every writing. */
    static List<String> parts(final Hand hand) {
        final List<String> parts = new ArrayList<>(List.of("planted", new String(hand.token, StandardCharsets.ISO_8859_1)));
        for (final String part : new String(hand.token, StandardCharsets.ISO_8859_1).split("\\.")) {
            if (part.length() > 20) {
                parts.add(part.substring(0, part.length() - 2));
            }
        }
        for (final byte[] secret : List.of(hand.number, hand.key, Message.hash(hand.key.clone()))) {
            parts.add(HexFormat.of().formatHex(secret));
            parts.add(HexFormat.of().withUpperCase().formatHex(secret));
            parts.add(Base64.getEncoder().withoutPadding().encodeToString(secret));
            parts.add(Base64.getUrlEncoder().withoutPadding().encodeToString(secret));
            parts.add(new java.math.BigInteger(1, secret).toString());
        }
        return parts;
    }

    private static InetSocketAddress socket() {
        return new LoginSocket(new Waiting(System::nanoTime), LONG).listen(ANY);
    }

    private static int changed(final Change change) throws Exception {
        final Hand hand = new Hand();
        change.in(hand);
        return hand.over(socket());
    }

    /** The count goes down once the closed connection is seen, which is soon and not at once. */
    private static int retried(final InetSocketAddress socket) throws Exception {
        final long until = System.nanoTime() + LONG.toNanos();
        int answer = 4;
        while (answer == 4 && System.nanoTime() < until) {
            answer = new Hand().over(socket);
        }
        return answer;
    }

    static Login login(final int gate) throws Exception {
        final Hand hand = new Hand();
        hand.gate = gate;
        return read(hand.bytes());
    }

    static Login read(final byte[] bytes) throws Refused {
        final Message message = new Message();
        message.take(Unpooled.copiedBuffer(bytes));
        if (!message.isWhole()) {
            throw new AssertionError("it isn't whole");
        }
        return message.login(InetAddress.getLoopbackAddress());
    }

    private static Answer refusal(final Message message) {
        try {
            message.isWhole();
            return null;
        } catch (final Refused refused) {
            return refused.answer;
        }
    }

    /** A host of 253 letters and a token of 16,384. */
    private static Hand longest() throws Exception {
        final Hand hand = new Hand();
        hand.host = ("a.".repeat(126) + "a").getBytes(StandardCharsets.US_ASCII);
        final KeyPair pair = Hand.pair("secp384r1");
        hand.number = Hand.number(pair);
        // Three letters of a claim are four of the token: the last one or two are the header's.
        for (int more = 11_000; hand.token.length != 16_384; more++) {
            hand.token = Hand.token(pair, "a", ",\"more\":\"" + "x".repeat(more) + "\"").getBytes(StandardCharsets.US_ASCII);
            if (hand.token.length > 16_384) {
                throw new IllegalStateException("no token of that length");
            }
        }
        return hand;
    }

    private static void token(final Hand hand, final String claims) throws Exception {
        hand.token = Hand.signed(Hand.pair("secp384r1"), claims).getBytes(StandardCharsets.US_ASCII);
    }

    private static String cpk(final Hand hand) {
        final String claims = new String(Base64.getUrlDecoder().decode(new String(hand.token, StandardCharsets.US_ASCII).split("\\.")[1]), StandardCharsets.UTF_8);
        return claims.split("\"")[3];
    }
}
