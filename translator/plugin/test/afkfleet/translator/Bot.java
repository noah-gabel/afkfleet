package afkfleet.translator;

import java.io.ByteArrayOutputStream;
import java.io.DataInputStream;
import java.io.EOFException;
import java.io.IOException;
import java.net.InetAddress;
import java.net.InetSocketAddress;
import java.net.Socket;
import java.nio.charset.StandardCharsets;
import java.util.concurrent.CompletableFuture;

import com.google.gson.JsonElement;
import com.google.gson.JsonParser;
import net.raphimc.viabedrock.protocol.data.ProtocolConstants;

/** The bot's side of a connection: a Java client's first two packets, and how it ends. */
final class Bot {
    static final int STATUS = 1;
    static final int LOGIN = 2;
    static final int TRANSFER = 3;

    private Bot() {
    }

    /** Joins with this server's host and answers the text that ended it, or null where it was only closed. */
    static String joins(final String host) throws IOException {
        return connects(host, LOGIN, InetAddress.getLoopbackAddress());
    }

    /**
     * Joins like that on a thread of the bot's own, as a bot is a program of its own. Java's shared pool isn't for
     * that: it has a thread fewer than the machine has cores, and Java's HTTP client, which the transport uses, hands
     * each answer over on one of them (HttpClientImpl.sendAsync). Bots that wait in it keep them all, and then
     * nobody here hears from a gate.
     */
    static CompletableFuture<String> joining(final String host) {
        final CompletableFuture<String> ended = new CompletableFuture<>();
        final Thread thread = new Thread(() -> {
            try {
                ended.complete(joins(host));
            } catch (final Throwable fault) {
                ended.completeExceptionally(fault);
            }
        }, "a bot");
        thread.setDaemon(true);
        thread.start();
        return ended;
    }

    /**
     * @param wants what the handshake asks for
     * @param from the address it comes from
     */
    static String connects(final String host, final int wants, final InetAddress from) throws IOException {
        try (Socket socket = new Socket()) {
            socket.bind(new InetSocketAddress(from, 0));
            socket.setSoTimeout(30_000);
            socket.connect(Game.bots);
            final ByteArrayOutputStream handshake = new ByteArrayOutputStream();
            number(handshake, 0);
            number(handshake, ProtocolConstants.JAVA_VERSION.getVersion());
            text(handshake, host);
            handshake.write(25568 >> 8);
            handshake.write(25568);
            number(handshake, wants);
            final ByteArrayOutputStream second = new ByteArrayOutputStream();
            number(second, 0);
            if (wants != STATUS) {
                text(second, "AfkBot1");
                second.write(new byte[16]);
            }
            final ByteArrayOutputStream both = new ByteArrayOutputStream();
            for (final ByteArrayOutputStream packet : new ByteArrayOutputStream[] {handshake, second}) {
                number(both, packet.size());
                packet.writeTo(both);
            }
            socket.getOutputStream().write(both.toByteArray());
            final DataInputStream in = new DataInputStream(socket.getInputStream());
            try {
                number(in); // the packet's length
            } catch (final EOFException closed) {
                return null;
            }
            Tests.same(0, number(in)); // a login's disconnect, or a status
            final byte[] text = new byte[number(in)];
            in.readFully(text);
            final JsonElement said = JsonParser.parseString(new String(text, StandardCharsets.UTF_8));
            if (said.isJsonObject() && said.getAsJsonObject().has("translate")) { // a server's: the bot leaves by itself then
                final StringBuilder key = new StringBuilder(said.getAsJsonObject().get("translate").getAsString());
                said.getAsJsonObject().getAsJsonArray("with").forEach(with -> key.append('<').append(with.isJsonPrimitive() ? with.getAsString() : with.getAsJsonObject().get("text").getAsString()).append('>'));
                return key.toString();
            }
            Tests.same(-1, in.read());
            return said.isJsonPrimitive() ? said.getAsString() : said.getAsJsonObject().get(wants == STATUS ? "description" : "text").getAsString();
        }
    }

    private static void text(final ByteArrayOutputStream to, final String text) throws IOException {
        final byte[] bytes = text.getBytes(StandardCharsets.UTF_8);
        number(to, bytes.length);
        to.write(bytes);
    }

    private static void number(final ByteArrayOutputStream to, final int number) {
        int left = number;
        while ((left & ~0x7f) != 0) {
            to.write(left & 0x7f | 0x80);
            left >>>= 7;
        }
        to.write(left);
    }

    private static int number(final DataInputStream in) throws IOException {
        int number = 0;
        for (int at = 0; at < 35; at += 7) {
            final int part = in.readByte();
            number |= (part & 0x7f) << at;
            if (part >= 0) {
                break;
            }
        }
        return number;
    }
}
