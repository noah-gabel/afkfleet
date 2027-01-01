package afkfleet.translator;

import java.io.DataInputStream;
import java.io.IOException;
import java.io.OutputStream;
import java.net.InetAddress;
import java.net.ServerSocket;
import java.net.Socket;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.List;
import java.util.concurrent.CopyOnWriteArrayList;
import java.util.concurrent.atomic.AtomicInteger;
import java.util.function.Consumer;
import java.util.function.UnaryOperator;

/** The gate's side (../protocol/README.md, B): what it answers is the protocol's own files, but for the scheme and an answer's body. */
final class Gate implements AutoCloseable {
    /** With the protocol's files. */
    static Path protocol;

    /** What came over one connection, up to its answer. */
    record Request(List<String> head, String body) {
        String first() {
            return this.head.get(0);
        }

        /** Null where it's not there, or not exactly once. */
        String header(final String name) {
            final List<String> found = this.head.stream().skip(1).filter(line -> line.regionMatches(true, 0, name + ": ", 0, name.length() + 2)).toList();
            return found.size() == 1 ? found.get(0).substring(name.length() + 2) : null;
        }
    }

    final List<Request> heard = new CopyOnWriteArrayList<>();
    final AtomicInteger connections = new AtomicInteger();
    private final ServerSocket socket = new ServerSocket(0, 50, InetAddress.getLoopbackAddress());
    /** The question's answer, whole. */
    String question = text("question-answered.http");
    /** How it refuses an offer, whole. */
    String refusal = refusal(403);
    /** What becomes of an offer: the answer's body, or null where the gate refuses it. */
    UnaryOperator<String> offers = offer -> null;
    /** Hears each thing the gate has done. */
    Consumer<String> tells = step -> { };

    Gate() throws IOException {
        final Thread thread = new Thread(() -> {
            try {
                while (true) {
                    final Socket one = this.socket.accept();
                    this.connections.incrementAndGet();
                    final Thread serving = new Thread(() -> this.serve(one));
                    serving.setDaemon(true);
                    serving.start();
                }
            } catch (final IOException closed) {
                // The test is over.
            }
        });
        thread.setDaemon(true);
        thread.start();
    }

    /** One of the protocol's files, as it's on the wire. */
    static String text(final String file) throws IOException {
        return Files.readString(protocol.resolve(file)).replace("\n", "\r\n");
    }

    /** Says yes to the question, for this scheme. */
    Gate reaches(final String scheme) {
        this.question = this.question.replace("afkfleet-scheme: https\r\n", "afkfleet-scheme: " + scheme + "\r\n");
        return this;
    }

    /** A refusal of either request: a status and nothing more. */
    static String refusal(final int status) {
        return "HTTP/1.1 " + status + " \r\nContent-Length: 0\r\nConnection: close\r\n\r\n";
    }

    /** A login for this gate. */
    Hand hand() throws Exception {
        final Hand hand = new Hand();
        hand.gate = this.socket.getLocalPort();
        return hand;
    }

    private void serve(final Socket one) {
        try (one) {
            one.setSoTimeout(20_000);
            final DataInputStream in = new DataInputStream(one.getInputStream());
            final StringBuilder head = new StringBuilder();
            while (head.indexOf("\r\n\r\n") < 0) {
                head.append((char) in.readUnsignedByte());
            }
            final Request withoutBody = new Request(List.of(head.toString().strip().split("\r\n")), "");
            final String length = withoutBody.header("Content-Length");
            final byte[] body = new byte[length == null ? 0 : Integer.parseInt(length)];
            in.readFully(body);
            final Request request = new Request(withoutBody.head, new String(body, StandardCharsets.UTF_8));
            this.heard.add(request);
            final OutputStream out = one.getOutputStream();
            if (request.first().startsWith("GET ")) {
                out.write(this.question.getBytes(StandardCharsets.UTF_8));
                this.tells.accept("the gate answered the question");
            } else {
                this.tells.accept("the gate heard the offer");
                final String answer = this.offers.apply(request.body);
                out.write((answer == null ? this.refusal : text("offer-answered.http").split("\r\n\r\n")[0]
                    .replaceFirst("Content-Length: \\d+", "Content-Length: " + answer.getBytes(StandardCharsets.UTF_8).length) + "\r\n\r\n" + answer).getBytes(StandardCharsets.UTF_8));
                this.tells.accept("the gate " + (answer == null ? "refused" : "answered") + " the offer");
            }
        } catch (final IOException gone) {
            // It shows in what was heard.
        }
    }

    @Override
    public void close() throws IOException {
        this.socket.close();
    }
}
