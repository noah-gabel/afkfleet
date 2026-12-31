package afkfleet.translator;

import java.io.IOException;
import java.math.BigInteger;
import java.net.InetAddress;
import java.net.InetSocketAddress;
import java.net.Socket;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.Base64;
import java.util.HexFormat;
import java.util.List;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.TimeUnit;

import net.raphimc.viabedrock.protocol.ClientboundBedrockPackets;
import net.raphimc.viabedrock.protocol.data.enums.bedrock.generated.DisconnectFailReason;
import net.raphimc.viabedrock.protocol.types.BedrockTypes;

import static afkfleet.translator.Tests.same;

/**
 * Plays the agent, a bot, the gates and the servers around a translator that runs beside it, started as the image
 * starts it, all on the machine's own loopback. Everything of a login's goes through once: one that isn't taken, one
 * whose offer its gate refuses with the token in the refusal, and one that a server lets in and then puts off.
 *
 * <p>What must be nowhere afterwards goes into a file, a line each: check.sh looks for it. In what a bot is told it's
 * looked for here.
 */
public final class Rehearsal {
    private static final InetAddress HERE = InetAddress.getLoopbackAddress();
    /** A kick's words, which a bot is told and nobody else. */
    private static final String KICK = "planted words of a kick";
    private static final List<String> PLANTED = new ArrayList<>(List.of("planted", "eyJhbGciOi"));

    private Rehearsal() {
    }

    /** @param args the protocol's folder, and the file that gets what was planted */
    public static void main(final String[] args) throws Exception {
        Gate.protocol = Path.of(args[0]);
        Game.logins = new InetSocketAddress(HERE, 25569);
        Game.bots = new InetSocketAddress(HERE, 25568);
        listens(Game.logins);
        listens(Game.bots);

        final Hand broken = planted(new Hand());
        broken.number = Hand.number(Hand.pair("secp384r1"));
        same(3, planted(broken).over(Game.logins));
        same("afkfleet-translator: no login", told(broken));

        try (Server server = new Server(); Gate gate = new Gate()) {
            final Hand hand = planted(gate.hand());
            gate.offers = offer -> {
                server.answer(offer); // which reads the identity in it, and checks its signature
                return null;
            };
            final String token = new String(hand.token, StandardCharsets.US_ASCII);
            gate.refusal = "HTTP/1.1 403 " + token + "\r\nContent-Length: " + token.length() + "\r\nConnection: close\r\n\r\n" + token;
            same(0, hand.over(Game.logins));
            same("afkfleet-translator: no connection", told(hand));
            same("planted-name", server.player.get(1, TimeUnit.SECONDS).displayName());
        }

        try (Server server = new Server(); Gate gate = new Gate()) {
            final Hand hand = planted(gate.hand());
            gate.offers = server::answer;
            same(0, hand.over(Game.logins));
            final CompletableFuture<String> bot = CompletableFuture.supplyAsync(() -> {
                try {
                    return Bot.joins(hand.handshake());
                } catch (final IOException fault) {
                    throw new IllegalStateException(fault);
                }
            });
            same(new String(hand.token, StandardCharsets.US_ASCII), server.login().proof().get("Token").getAsString());
            server.send(ClientboundBedrockPackets.DISCONNECT, packet -> {
                BedrockTypes.VAR_INT.writePrimitive(packet, DisconnectFailReason.Unknown.getValue());
                packet.writeBoolean(false);
                Game.string(packet, KICK);
                Game.string(packet, "");
            });
            same("afkfleet.kick<" + KICK + ">", bot.get(20, TimeUnit.SECONDS));
        }
        Files.write(Path.of(args[1]), PLANTED);
        System.out.println("rehearsed");
    }

    /** Waits until somebody listens there. */
    private static void listens(final InetSocketAddress address) throws InterruptedException {
        for (final long until = System.nanoTime() + TimeUnit.SECONDS.toNanos(60);;) {
            try (Socket socket = new Socket(address.getAddress(), address.getPort())) {
                return;
            } catch (final IOException notYet) {
                if (System.nanoTime() > until) {
                    throw new AssertionError("nobody listens on port " + address.getPort());
                }
                Thread.sleep(100);
            }
        }
    }

    /** A login with a server's name that's planted too, and every form that one of its secrets could come out in. */
    private static Hand planted(final Hand hand) {
        hand.host = "planted.example.com".getBytes(StandardCharsets.US_ASCII);
        for (final byte[] secret : List.of(hand.key, hand.number, reversed(hand.number))) {
            PLANTED.add(HexFormat.of().formatHex(secret));
            PLANTED.add(HexFormat.of().withUpperCase().formatHex(secret));
            PLANTED.add(Base64.getEncoder().withoutPadding().encodeToString(secret));
            PLANTED.add(Base64.getUrlEncoder().withoutPadding().encodeToString(secret));
        }
        PLANTED.add(new BigInteger(1, hand.number).toString());
        PLANTED.addAll(List.of(new String(hand.token, StandardCharsets.US_ASCII).split("\\.")));
        return hand;
    }

    private static byte[] reversed(final byte[] bytes) {
        final byte[] reversed = new byte[bytes.length];
        for (int i = 0; i < bytes.length; i++) {
            reversed[i] = bytes[bytes.length - 1 - i];
        }
        return reversed;
    }

    /** What a bot with this login is told at its end, in which nothing is planted. */
    private static String told(final Hand hand) throws IOException {
        final String told = Bot.joins(hand.handshake());
        for (final String planted : PLANTED) {
            same(false, told.contains(planted));
        }
        return told;
    }
}
