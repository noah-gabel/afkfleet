package afkfleet.translator;

import java.net.URI;
import java.net.http.HttpClient;
import java.net.http.HttpRequest;
import java.net.http.HttpResponse;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.List;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.TimeUnit;

import net.raphimc.viabedrock.protocol.data.ProtocolConstants;
import net.raphimc.viabedrock.protocol.data.enums.bedrock.AuthenticationType;
import org.cloudburstmc.netty.channel.nethernet.signaling.HttpSignalingSettings;

import static afkfleet.translator.Tests.same;
import static afkfleet.translator.Tests.test;

/** The way to a server through a gate (../protocol/README.md, B), with the real transport on both of its ends. */
final class GateTests {
    private static final String FAULT = "afkfleet-translator: fault";
    private static final String NO_CONNECTION = "afkfleet-translator: no connection";

    private GateTests() {
    }

    static void add() {
        test("the gate hears the question and the offer of the protocol's files, and nothing else", () -> {
            try (Server server = new Server(); Gate gate = new Gate()) {
                gate.offers = server::answer;
                final Hand hand = gate.hand();
                final CompletableFuture<String> bot = joins(hand);
                server.login();
                same(2, gate.connections.get()); // so no greeting of TLS's
                same(2, gate.heard.size());
                final Gate.Request question = gate.heard.get(0);
                final Gate.Request offer = gate.heard.get(1);
                final String id = question.first().replaceAll(".*id=(\\d{1,20}) .*", "$1");
                as("question.http", question, hand, id);
                as("offer.http", offer, hand, id);
                same("", question.body());
                same(true, offer.body().startsWith("v=0"));
                same(offer.body().getBytes(StandardCharsets.UTF_8).length, Integer.parseInt(offer.header("Content-Length")));
                server.close();
                bot.get(20, TimeUnit.SECONDS);
            }
        });
        test("the server gets the login that was handed over, with its own address and the scheme its gate named", () -> {
            final List<Server> servers = new ArrayList<>();
            final List<Gate> gates = new ArrayList<>();
            final List<Hand> hands = new ArrayList<>();
            for (final String scheme : List.of("https", "http", "https")) { // at once, since all share one client
                final Server server = new Server();
                servers.add(server);
                final Gate gate = new Gate().reaches(scheme);
                gate.offers = server::answer;
                gates.add(gate);
                final Hand hand = gate.hand();
                hand.host = scheme.equals("http") ? "2001:db8::20".getBytes(StandardCharsets.US_ASCII) : hand.host;
                hands.add(hand);
            }
            hands.forEach(GateTests::joins);
            for (int i = 0; i < hands.size(); i++) {
                final Server.Login login = servers.get(i).login();
                same(i == 1 ? "http://[2001:db8::20]:19133:19133" : "https://mc.example.com:19133:19133", login.client().get("ServerAddress").getAsString());
                same(new String(hands.get(i).token, StandardCharsets.US_ASCII), login.proof().get("Token").getAsString());
                same(AuthenticationType.SelfSigned.ordinal(), login.proof().get("AuthenticationType").getAsInt());
                same("2535400000000007", servers.get(i).player.join().xuid());
                same("planted-name", servers.get(i).player.join().displayName());
                gates.get(i).close();
                servers.get(i).close();
            }
        });
        for (final String[] without : new String[][] {{"no scheme", ""}, {"two schemes", "afkfleet-scheme: https\r\nafkfleet-scheme: https\r\n"},
            {"another scheme", "afkfleet-scheme: ftp\r\n"}, {"a scheme in capitals", "afkfleet-scheme: HTTPS\r\n"}}) {
            test("a gate that names " + without[0] + " gets no offer", () -> {
                try (Gate gate = new Gate()) {
                    gate.question = gate.question.replace("afkfleet-scheme: https\r\n", without[1]);
                    same(FAULT, joins(gate.hand()).get(20, TimeUnit.SECONDS));
                    same(1, gate.heard.size());
                }
            });
        }
        test("a gate that refuses the question gets no offer", () -> {
            for (final int status : new int[] {400, 404, 426, 502, 599}) {
                try (Gate gate = new Gate()) {
                    gate.question = Gate.refusal(status);
                    same(NO_CONNECTION, joins(gate.hand()).get(20, TimeUnit.SECONDS));
                    same(1, gate.connections.get());
                }
            }
        });
        test("a gate that refuses the offer ends the way", () -> {
            try (Gate gate = new Gate()) {
                same(NO_CONNECTION, joins(gate.hand()).get(20, TimeUnit.SECONDS));
                same(2, gate.connections.get());
            }
        });
        test("nobody is asked but the gate of a bot on its way, and it's offered nothing before it named the scheme", () -> {
            final HttpSignalingSettings settings = HttpSignalingSettings.DEFAULT.withScheme(HttpSignalingSettings.Scheme.AUTO);
            final Waiting waiting = new Waiting(System::nanoTime);
            GateClient.put(settings, waiting);
            final var http = HttpSignalingSettings.class.getDeclaredMethod("http");
            http.setAccessible(true);
            final HttpClient client = (HttpClient) http.invoke(settings);
            try (Gate gate = new Gate()) {
                final Hand hand = gate.hand();
                final URI join = URI.create("http://127.0.0.1:" + hand.gate + "/v1/join");
                same(true, fails(client, join + "?id=1")); // no login
                final Login login = LoginTests.read(hand.bytes());
                waiting.add(login);
                same(true, fails(client, join + "?id=1")); // its bot hasn't come
                waiting.claim(login.key, login.gate.getAddress());
                same(true, fails(client, join + "/1")); // the offer first
                same(true, fails(client, join.toString().replace("http:", "https:") + "?id=1"));
                same(0, gate.connections.get());
                same(false, fails(client, join + "?id=1"));
                same(false, fails(client, join + "/1"));
                waiting.release(login);
                same(true, fails(client, join + "/1"));
                same(2, gate.connections.get());
            }
        });
        test("the query has the version, the protocol and the ID, in this order", () ->
            same("version=" + ProtocolConstants.BEDROCK_VERSION_NAME + "&protocol=" + ProtocolConstants.BEDROCK_PROTOCOL_VERSION + "&id=7", GateClient.query("7")));
    }

    private static boolean fails(final HttpClient client, final String to) throws Exception {
        try {
            client.sendAsync(HttpRequest.newBuilder(URI.create(to)).build(), HttpResponse.BodyHandlers.ofString()).get(20, TimeUnit.SECONDS);
            return false;
        } catch (final java.util.concurrent.ExecutionException fault) {
            return true;
        }
    }

    /** Hands its login over and lets its bot join. */
    static CompletableFuture<String> joins(final Hand hand) {
        try {
            same(0, hand.over(Game.logins));
        } catch (final java.io.IOException fault) {
            throw new IllegalStateException(fault);
        }
        final String host = hand.handshake(); // and nothing else of it is kept
        return CompletableFuture.supplyAsync(() -> {
            try {
                return Bot.joins(host);
            } catch (final java.io.IOException fault) {
                throw new IllegalStateException(fault);
            }
        });
    }

    /** What's fixed in one of the files is in the request too: its first line but for the numbers, and each header. */
    private static void as(final String file, final Gate.Request request, final Hand hand, final String id) throws Exception {
        final List<String> lines = List.of(Gate.text(file).strip().split("\r\n"));
        same(lines.get(0).replaceAll("version=[\\d.]+&protocol=\\d+", "version=" + ProtocolConstants.BEDROCK_VERSION_NAME + "&protocol=" + ProtocolConstants.BEDROCK_PROTOCOL_VERSION)
            .replace("1234567890123456789", id), request.first());
        for (final String line : lines.subList(1, lines.size())) {
            final String name = line.substring(0, line.indexOf(": "));
            final String value = request.header(name);
            same(switch (name) {
                case "Host" -> "127.0.0.1:" + hand.gate;
                case "Content-Length" -> value;
                default -> line.substring(name.length() + 2);
            }, value);
        }
        for (final String none : List.of("Upgrade", "HTTP2-Settings", "Transfer-Encoding", "Expect", "Cookie", "Authorization")) {
            same(false, request.head().stream().anyMatch(line -> line.toLowerCase(java.util.Locale.ROOT).startsWith(none.toLowerCase(java.util.Locale.ROOT) + ":")));
        }
    }
}
