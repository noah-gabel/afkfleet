package afkfleet.translator;

import java.io.ByteArrayOutputStream;
import java.io.DataInputStream;
import java.io.EOFException;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.net.InetAddress;
import java.net.InetSocketAddress;
import java.net.ServerSocket;
import java.net.Socket;
import java.net.URI;
import java.net.http.HttpClient;
import java.net.http.HttpRequest;
import java.net.http.HttpResponse;
import java.nio.ByteBuffer;
import java.nio.charset.StandardCharsets;
import java.security.KeyPair;
import java.time.Duration;
import java.util.Base64;
import java.util.UUID;

/**
 * Spike S7's rig: an agent's part around the product's own translator (translator/protocol/README.md), with
 * made-up logins. For each bot that connects it makes a login nobody signed, opens a gate for it, hands the
 * login over and connects the bot with the one-time key.
 *
 * <p>The gate only passes the question and the offer on. It checks no address: that's the agent's own gate
 * (ADR-0073), and here the translator is on the server's network.
 */
public final class Agent {
    private static final String SERVER = System.getenv().getOrDefault("S7_SERVER", "geyser:19132");
    private static final HttpClient HTTP = HttpClient.newBuilder().version(HttpClient.Version.HTTP_1_1).connectTimeout(Duration.ofSeconds(3)).build();

    private Agent() {
    }

    public static void main(final String[] args) throws IOException {
        try (var bots = new ServerSocket(25581)) {
            System.out.println("s7-agent up");
            while (true) {
                final Socket bot = bots.accept();
                Thread.startVirtualThread(() -> {
                    try (bot) {
                        serve(bot);
                    } catch (final Exception over) {
                        System.out.println("s7-agent a bot's connection is over: " + over);
                    }
                });
            }
        }
    }

    private static void serve(final Socket bot) throws Exception {
        bot.setTcpNoDelay(true);
        final var in = new DataInputStream(bot.getInputStream());
        final ByteBuffer handshake = ByteBuffer.wrap(message(in));
        number(handshake);
        final int version = number(handshake);
        text(handshake);
        final int port = Short.toUnsignedInt(handshake.getShort());
        final int wants = number(handshake);
        if (wants != 2) {
            return; // a status request has no login
        }
        final byte[] hello = message(in);
        final ByteBuffer named = ByteBuffer.wrap(hello);
        number(named);
        final String name = text(named);

        // One look-up for the whole attempt, as the agent does it.
        final InetAddress translator = InetAddress.getByName("translator");
        try (var gate = new ServerSocket(0)) {
            final Hand login = login(name, gate.getLocalPort());
            Thread.startVirtualThread(() -> gate(gate));
            final int answer = login.over(new InetSocketAddress(translator, 25569));
            System.out.println("s7-agent the login's answer: " + answer);
            if (answer != 0) {
                return;
            }
            try (var there = new Socket(translator, 25568)) {
                there.setTcpNoDelay(true);
                final var first = new ByteArrayOutputStream();
                number(first, 0);
                number(first, version);
                text(first, login.handshake());
                first.write(port >> 8);
                first.write(port);
                number(first, wants);
                final var both = new ByteArrayOutputStream();
                message(both, first.toByteArray());
                message(both, hello);
                there.getOutputStream().write(both.toByteArray());
                final Thread back = Thread.startVirtualThread(() -> pipe(there, bot));
                pipe(bot, there);
                back.join();
            }
        }
    }

    /** A login for this name: its number is the same every time, so the server knows the player again. */
    private static Hand login(final String name, final int gate) throws Exception {
        final KeyPair pair = Hand.pair("secp384r1");
        final long now = System.currentTimeMillis() / 1000;
        final Hand login = new Hand();
        login.gate = gate;
        login.host = SERVER.split(":")[0].getBytes(StandardCharsets.US_ASCII);
        login.port = Integer.parseInt(SERVER.split(":")[1]);
        final UUID device = UUID.nameUUIDFromBytes(name.getBytes(StandardCharsets.UTF_8));
        login.device = ByteBuffer.allocate(16).putLong(device.getMostSignificantBits()).putLong(device.getLeastSignificantBits()).array();
        login.number = Hand.number(pair);
        login.token = Hand.signed(pair, "{\"cpk\":\"" + Base64.getEncoder().encodeToString(pair.getPublic().getEncoded())
            + "\",\"xid\":\"" + (2_535_400_000_000_000L + Integer.toUnsignedLong(name.hashCode())) + "\",\"xname\":\"" + name
            + "\",\"iat\":" + now + ",\"exp\":" + (now + 3600) + "}").getBytes(StandardCharsets.US_ASCII);
        return login;
    }

    /** The question, then the offer, each on a connection of its own. */
    private static void gate(final ServerSocket gate) {
        try {
            gate.setSoTimeout(20_000);
            for (int i = 0; i < 2; i++) {
                try (Socket one = gate.accept()) {
                    one.setSoTimeout(7_000);
                    pass(one);
                }
            }
        } catch (final IOException | InterruptedException over) {
            System.out.println("s7-agent the gate is over: " + over);
        }
    }

    private static void pass(final Socket one) throws IOException, InterruptedException {
        final var in = new DataInputStream(one.getInputStream());
        final var head = new StringBuilder();
        while (head.indexOf("\r\n\r\n") < 0) {
            head.append((char) in.readUnsignedByte());
        }
        final String[] lines = head.toString().strip().split("\r\n");
        int length = 0;
        for (final String line : lines) {
            if (line.toLowerCase().startsWith("content-length: ")) {
                length = Integer.parseInt(line.substring(16));
            }
        }
        final byte[] offer = new byte[length];
        in.readFully(offer);
        final String[] first = lines[0].split(" ");
        final var asks = HttpRequest.newBuilder(URI.create("http://" + SERVER + first[1])).timeout(Duration.ofSeconds(5));
        if (first[0].equals("POST")) {
            asks.header("Content-Type", "application/sdp").POST(HttpRequest.BodyPublishers.ofByteArray(offer));
        }
        int status = 502;
        byte[] body = {};
        try {
            final HttpResponse<byte[]> answer = HTTP.send(asks.build(), HttpResponse.BodyHandlers.ofByteArray());
            status = answer.statusCode();
            body = status == 200 && offer.length > 0 ? answer.body() : body;
        } catch (final IOException failed) {
            System.out.println("s7-agent the server: " + failed);
        }
        System.out.println("s7-agent " + first[0] + " answered " + status);
        final String scheme = status == 200 && offer.length == 0 ? "afkfleet-scheme: http\r\n" : "";
        final OutputStream out = one.getOutputStream();
        out.write(("HTTP/1.1 " + status + " \r\n" + scheme + "Content-Length: " + body.length + "\r\nConnection: close\r\n\r\n").getBytes(StandardCharsets.US_ASCII));
        out.write(body);
        out.flush();
    }

    private static void pipe(final Socket from, final Socket to) {
        final byte[] buffer = new byte[65_536];
        try {
            for (int read = from.getInputStream().read(buffer); read >= 0; read = from.getInputStream().read(buffer)) {
                to.getOutputStream().write(buffer, 0, read);
            }
            to.shutdownOutput();
        } catch (final IOException over) {
            try {
                to.close();
            } catch (final IOException gone) {
                // It's closed either way.
            }
        }
    }

    // Minecraft's own forms, as far as a join's first two messages need them.

    private static byte[] message(final InputStream in) throws IOException {
        int length = 0;
        for (int at = 0; at < 3; at++) {
            final int part = in.read();
            if (part < 0) {
                throw new EOFException();
            }
            length |= (part & 0x7f) << at * 7;
            if (part < 0x80) {
                break;
            }
        }
        return in.readNBytes(length);
    }

    private static void message(final ByteArrayOutputStream out, final byte[] message) {
        number(out, message.length);
        out.writeBytes(message);
    }

    private static int number(final ByteBuffer in) {
        int number = 0;
        for (int at = 0; at < 5; at++) {
            final byte part = in.get();
            number |= (part & 0x7f) << at * 7;
            if (part >= 0) {
                break;
            }
        }
        return number;
    }

    private static void number(final ByteArrayOutputStream out, final int number) {
        int left = number;
        while ((left & ~0x7f) != 0) {
            out.write(left & 0x7f | 0x80);
            left >>>= 7;
        }
        out.write(left);
    }

    private static String text(final ByteBuffer in) {
        final byte[] text = new byte[number(in)];
        in.get(text);
        return new String(text, StandardCharsets.UTF_8);
    }

    private static void text(final ByteArrayOutputStream out, final String text) {
        final byte[] bytes = text.getBytes(StandardCharsets.UTF_8);
        number(out, bytes.length);
        out.writeBytes(bytes);
    }
}
