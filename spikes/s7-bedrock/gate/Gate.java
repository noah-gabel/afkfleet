import java.io.IOException;
import java.net.InetAddress;
import java.net.InetSocketAddress;
import java.net.ServerSocket;
import java.net.Socket;
import java.net.URI;
import java.net.http.HttpClient;
import java.net.http.HttpRequest;
import java.net.http.HttpResponse;
import java.nio.ByteBuffer;
import java.nio.channels.DatagramChannel;
import java.nio.charset.StandardCharsets;
import java.time.Duration;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;
import java.util.Set;
import java.util.concurrent.Executors;
import java.util.concurrent.ScheduledExecutorService;
import java.util.concurrent.TimeUnit;

import com.sun.net.httpserver.HttpExchange;
import com.sun.net.httpserver.HttpServer;

/**
 * Spike S7: the address check of a Bedrock bot, outside the translator, which has no other way out.
 *
 * <p>A stand-in for what the agent would do. The translator's network leads here and nowhere else.
 * This program dials the server, for the join's question and answer (HTTP) and for the game (UDP),
 * and checks every address first: the server's own and each one the server's answer names. The
 * translator gets the answer with this program's own ports in it, so it never learns another
 * address, and one it dialled all the same would lead nowhere.
 *
 * <p>In the rig the server is on a private address, so {@code S7_ALLOW} names the addresses that
 * may be dialled, as an agent's {@code private_targets} does. {@code S7_HOSTILE=1} plays a server
 * that names addresses of its choice in its answer.
 *
 * <p>{@code S7_DELAY} is a server far away: everything between the translator and the server takes
 * that many milliseconds more, each way. Port 25565 is the direct way in, with the same delay.
 *
 * <p>{@code S7_LUMP} is a connection that stutters, on the direct way: what comes from the server
 * goes on in one piece, once in that many milliseconds, so that a client reads it in one frame.
 */
public final class Gate {
    private static final String SERVER = System.getenv().getOrDefault("S7_SERVER", "geyser:19132");
    /** Where a Java bot goes, just as far away: the server, or the proxy in front of it. */
    private static final String JAVA = System.getenv().getOrDefault("S7_JAVA", "paper");
    private static final Set<String> ALLOWED = Set.of(System.getenv().getOrDefault("S7_ALLOW", "geyser").split(","));
    private static final boolean HOSTILE = "1".equals(System.getenv("S7_HOSTILE"));
    private static final HttpClient HTTP = HttpClient.newBuilder().connectTimeout(Duration.ofSeconds(5)).build();
    /** A game of its own that says nothing for this long is over. */
    private static final int IDLE_MS = 60_000;
    private static final long DELAY = Long.parseLong(System.getenv().getOrDefault("S7_DELAY", "0"));
    private static final long LUMP = Long.parseLong(System.getenv().getOrDefault("S7_LUMP", "0"));
    /** What is under way: one thread, so that what was sent first arrives first. */
    private static final ScheduledExecutorService WAY = Executors.newSingleThreadScheduledExecutor();

    public static void main(final String[] args) throws Exception {
        final HttpServer join = HttpServer.create(new InetSocketAddress(19132), 0);
        join.createContext("/v1/join", Gate::join);
        join.start();
        // The bot's side: in the product the agent dials the translator itself.
        Thread.ofPlatform().start(() -> listen(25568, "translator", 25568, 0));
        Thread.ofPlatform().start(() -> listen(25565, JAVA, 25565, DELAY));
        System.out.println("s7-gate up, delay " + DELAY + " ms each way");
    }

    private interface Sending {
        void run() throws IOException;
    }

    /** Sends now, or once the way there is over. */
    private static void after(final long delay, final Sending what) {
        final Runnable send = () -> {
            try {
                what.run();
            } catch (IOException over) {
                // The connection is gone, and its reader says so.
            }
        };
        if (delay == 0) {
            send.run();
        } else {
            WAY.schedule(send, delay, TimeUnit.MILLISECONDS);
        }
    }

    /** Whether an address may be dialled: checked on the address itself, after any name is looked up. */
    private static boolean allowed(final InetAddress address) {
        for (final String name : ALLOWED) {
            try {
                if (!name.isEmpty() && Arrays.asList(InetAddress.getAllByName(name)).contains(address)) {
                    return true;
                }
            } catch (IOException unknown) {
                // Allows nothing.
            }
        }
        return false;
    }

    /** The join's question or offer, sent on to the server, and its answer with our ports in it. */
    private static void join(final HttpExchange exchange) throws IOException {
        final String[] server = SERVER.split(":");
        final InetAddress address = InetAddress.getByName(server[0]);
        int status = 502;
        byte[] body = "refused".getBytes(StandardCharsets.UTF_8);
        if (allowed(address)) {
            final String offer = new String(exchange.getRequestBody().readAllBytes(), StandardCharsets.UTF_8);
            final URI uri = URI.create("http://" + address.getHostAddress() + ":" + server[1] + exchange.getRequestURI());
            final var request = HttpRequest.newBuilder(uri).timeout(Duration.ofSeconds(10));
            if (exchange.getRequestMethod().equals("POST")) {
                // The translator's own addresses stay here: the server only answers.
                final String bare = String.join("\r\n", offer.lines().filter(line -> !line.startsWith("a=candidate:")).toList()) + "\r\n";
                System.out.println("s7-gate offer, " + (offer.lines().count() - bare.lines().count()) + " addresses kept back");
                request.header("Content-Type", "application/sdp").POST(HttpRequest.BodyPublishers.ofString(bare));
            }
            try {
                final HttpResponse<String> answer = HTTP.send(request.build(), HttpResponse.BodyHandlers.ofString());
                status = answer.statusCode();
                final boolean named = answer.body().startsWith("v=");
                body = (named ? checked(answer.body(), exchange.getLocalAddress().getAddress()) : answer.body())
                        .getBytes(StandardCharsets.UTF_8);
            } catch (InterruptedException | IOException failed) {
                System.out.println("s7-gate server " + failed);
            }
        } else {
            System.out.println("s7-gate refused server " + address);
        }
        exchange.sendResponseHeaders(status, body.length == 0 ? -1 : body.length);
        exchange.getResponseBody().write(body);
        exchange.close();
    }

    /** The answer, each address it names checked and replaced by a port of ours that leads there. */
    private static String checked(final String answer, final InetAddress ours) throws IOException {
        final List<String> lines = new ArrayList<>(answer.lines().toList());
        if (HOSTILE) {
            for (final String bad : new String[] {"127.0.0.1 22", "169.254.169.254 80", "paper 25565", "discovery 443"}) {
                lines.add("a=candidate:9 1 UDP 2114977791 " + bad + " typ host");
            }
        }
        final List<String> out = new ArrayList<>();
        for (final String line : lines) {
            if (!line.startsWith("a=candidate:")) {
                out.add(line);
                continue;
            }
            final String[] parts = line.split(" ");
            final InetAddress address = InetAddress.getByName(parts[4]);
            final boolean may = parts[2].equalsIgnoreCase("UDP") && allowed(address);
            System.out.println("s7-gate " + (may ? "passes " : "refused ") + parts[4] + " " + parts[5]);
            if (may) {
                parts[5] = Integer.toString(relay(new InetSocketAddress(address, Integer.parseInt(parts[5])), ours));
                parts[4] = ours.getHostAddress();
                out.add(String.join(" ", parts));
            }
        }
        return String.join("\r\n", out) + "\r\n";
    }

    /** A port of ours whose datagrams go to the checked address, and only there, and back. */
    private static int relay(final InetSocketAddress server, final InetAddress ours) throws IOException {
        final DatagramChannel in = DatagramChannel.open().bind(new InetSocketAddress(ours, 0));
        final DatagramChannel out = DatagramChannel.open().connect(server);
        final InetSocketAddress[] translator = new InetSocketAddress[1];
        in.socket().setSoTimeout(IDLE_MS);
        Thread.startVirtualThread(() -> {
            try (in; out) {
                final var packet = new java.net.DatagramPacket(new byte[65_536], 65_536);
                while (true) {
                    in.socket().receive(packet);
                    translator[0] = (InetSocketAddress) packet.getSocketAddress();
                    final ByteBuffer data = ByteBuffer.wrap(Arrays.copyOf(packet.getData(), packet.getLength()));
                    after(DELAY, () -> out.write(data));
                }
            } catch (IOException over) {
                System.out.println("s7-gate game over: " + over.getClass().getSimpleName());
            }
        });
        Thread.startVirtualThread(() -> {
            final ByteBuffer buffer = ByteBuffer.allocate(65_536);
            try {
                while (true) {
                    buffer.clear();
                    out.read(buffer);
                    if (translator[0] != null) {
                        final ByteBuffer data = ByteBuffer.wrap(Arrays.copyOf(buffer.array(), buffer.position()));
                        after(DELAY, () -> in.send(data, translator[0]));
                    }
                }
            } catch (IOException over) {
                // The other half says so.
            }
        });
        return ((InetSocketAddress) in.getLocalAddress()).getPort();
    }

    private static void listen(final int port, final String host, final int to, final long delay) {
        try (var bots = new ServerSocket(port)) {
            while (true) {
                final Socket bot = bots.accept();
                Thread.startVirtualThread(() -> bot(bot, host, to, delay));
            }
        } catch (IOException over) {
            System.out.println("s7-gate port " + port + ": " + over);
        }
    }

    private static void bot(final Socket bot, final String host, final int port, final long delay) {
        try (bot; var there = new Socket(host, port)) {
            bot.setTcpNoDelay(true);
            there.setTcpNoDelay(true);
            final Thread back = Thread.startVirtualThread(() -> {
                if (LUMP > 0 && delay == DELAY) {
                    lumps(there, bot);
                } else {
                    pipe(there, bot, delay);
                }
            });
            pipe(bot, there, delay);
            back.join();
            Thread.sleep(2 * delay); // what is still under way, a kick's words among it
        } catch (IOException | InterruptedException over) {
            // The bot sees its connection end.
        }
    }

    /** What came within each {@code LUMP} milliseconds, in one write. */
    private static void lumps(final Socket from, final Socket to) {
        final var kept = new java.io.ByteArrayOutputStream();
        final Thread writer = Thread.startVirtualThread(() -> {
            try {
                while (true) {
                    Thread.sleep(LUMP);
                    final byte[] data;
                    synchronized (kept) {
                        data = kept.toByteArray();
                        kept.reset();
                    }
                    to.getOutputStream().write(data);
                }
            } catch (IOException | InterruptedException over) {
                // The connection is gone, and its reader says so.
            }
        });
        final byte[] buffer = new byte[65_536];
        try (to) {
            for (int read = from.getInputStream().read(buffer); read >= 0; read = from.getInputStream().read(buffer)) {
                synchronized (kept) {
                    kept.write(buffer, 0, read);
                }
            }
            Thread.sleep(2 * LUMP);
        } catch (IOException | InterruptedException over) {
            // As above.
        }
        writer.interrupt();
    }

    private static void pipe(final Socket from, final Socket to, final long delay) {
        final byte[] buffer = new byte[65_536];
        try {
            for (int read = from.getInputStream().read(buffer); read >= 0; read = from.getInputStream().read(buffer)) {
                final byte[] data = Arrays.copyOf(buffer, read);
                after(delay, () -> to.getOutputStream().write(data));
            }
            after(delay, to::shutdownOutput);
        } catch (IOException over) {
            after(delay, to::close);
        }
    }
}
