package afkfleet.translator;

import java.io.ByteArrayOutputStream;
import java.io.PrintStream;
import java.lang.reflect.Proxy;
import java.net.InetSocketAddress;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.security.KeyStore;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.Objects;
import java.util.TreeMap;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.CopyOnWriteArrayList;
import java.util.concurrent.TimeUnit;

import javax.net.ssl.KeyManagerFactory;
import javax.net.ssl.SSLContext;
import javax.net.ssl.TrustManagerFactory;

import com.sun.net.httpserver.HttpServer;
import com.sun.net.httpserver.HttpsConfigurator;
import com.sun.net.httpserver.HttpsServer;
import com.viaversion.viaversion.api.protocol.packet.PacketWrapper;
import com.viaversion.viaversion.api.protocol.packet.State;
import com.viaversion.viaversion.api.protocol.packet.mapping.PacketMapping;
import com.viaversion.viaversion.api.protocol.packet.mapping.PacketMappings;
import com.viaversion.viaversion.api.protocol.remapper.PacketHandler;
import net.raphimc.viabedrock.api.util.ServerBlacklist;
import net.raphimc.viabedrock.protocol.ClientboundBedrockPackets;
import net.raphimc.viabedrock.protocol.data.ProtocolConstants;
import net.raphimc.viabedrock.protocol.data.enums.bedrock.AuthenticationType;
import net.raphimc.viabedrock.protocol.data.enums.java.generated.PlayerActionAction;
import net.raphimc.viabedrock.protocol.model.BedrockItem;
import net.raphimc.viabedrock.protocol.storage.HandshakeStorage;
import org.cloudburstmc.netty.channel.nethernet.signaling.HttpSignalingSettings;
import org.cloudburstmc.netty.channel.nethernet.signaling.NetherNetHTTPClientSignaling;

/** The plugin's tests, run while the image is built, without a network. ViaProxy itself runs beside them ({@link Game}). */
public final class Tests {
    interface Test {
        void run() throws Exception;
    }

    private static final String VERSION = ProtocolConstants.BEDROCK_VERSION_NAME;
    private static final int PROTOCOL = ProtocolConstants.BEDROCK_PROTOCOL_VERSION;
    private static final HandshakeStorage TO = new HandshakeStorage(PROTOCOL, "mc.example.com", 19133);
    private static final Map<String, Test> ALL = new LinkedHashMap<>();

    /** What is printed goes here, ViaProxy's log too, which takes the outputs as it finds them. */
    private static final ByteArrayOutputStream PRINTED = new ByteArrayOutputStream();

    public static void main(final String[] args) throws Exception {
        final PrintStream own = System.out;
        System.setOut(new PrintStream(PRINTED, true, StandardCharsets.UTF_8));
        System.setErr(System.out);
        claims();
        requests();
        sounds();
        drops();
        EndingTests.add();
        LoginTests.add(Path.of(args[0]));
        DoorTests.add();
        test("no name of a server's was looked up, by any of the tests above", () ->
            same(List.of(), Lookups.NAMES.stream().filter(name -> name.contains("example") || ServerBlacklist.isBlacklisted(name)).toList()));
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
            same("http://mc.example.com:19133:19133", Current.claims(old(), "http", TO).get("ServerAddress"));
            same("https://mc.example.com:19133:19133", Current.claims(old(), "https", TO).get("ServerAddress"));
        });
        test("where no scheme is known the address stays as it is", () ->
            same("mc.example.com:19133", Current.claims(old(), null, TO).get("ServerAddress")));
        test("the ID the client gives itself is empty", () -> same("", Current.claims(old(), "http", TO).get("SelfSignedId")));
        test("nothing speaks of an editor's mode", () -> same(false, Current.claims(old(), "http", TO).containsKey("IsEditorMode")));
        test("every other claim stays, in its order", () -> {
            final List<String> names = new ArrayList<>(old().keySet());
            names.remove("IsEditorMode");
            final Map<String, Object> now = Current.claims(old(), "http", TO);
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

    private static void requests() {
        test("the query has the version, the protocol and the ID, in this order", () ->
            same("version=" + VERSION + "&protocol=" + PROTOCOL + "&id=7", Current.query("7")));
        test("over HTTP: the status request says what it speaks, and only that changes", () -> {
            final Heard before = heard(false, false);
            final Heard after = heard(false, true);
            same("GET /v1/join?id=1", before.lines.get(0));
            same("GET /v1/join?version=" + VERSION + "&protocol=" + PROTOCOL + "&id=1", after.lines.get(0));
            same("POST /v1/join/1", after.lines.get(1));
            same(before.lines.get(1), after.lines.get(1));
            same(before.headers, after.headers);
            same("http", after.scheme);
        });
        test("over HTTPS too, and the scheme is the one that answered", () -> {
            final Heard after = heard(true, true);
            same("GET /v1/join?version=" + VERSION + "&protocol=" + PROTOCOL + "&id=1", after.lines.get(0));
            same("POST /v1/join/1", after.lines.get(1));
            same("https", after.scheme);
        });
        test("a second time changes nothing more", () -> {
            final HttpSignalingSettings settings = HttpSignalingSettings.DEFAULT.withScheme(HttpSignalingSettings.Scheme.AUTO);
            Current.tell(settings);
            final var http = HttpSignalingSettings.class.getDeclaredField("http");
            http.setAccessible(true);
            final Object once = http.get(settings);
            Current.tell(settings);
            same(once, http.get(settings)); // every connection asks for it, and it mustn't pile up
            same("GET /v1/join?version=" + VERSION + "&protocol=" + PROTOCOL + "&id=1", heard(settings, false).lines.get(0));
        });
        test("a way in that isn't HTTP has no scheme", () -> {
            same(null, Current.scheme("another kind of signaling"));
            same(null, Current.scheme(null));
        });
    }

    private static void sounds() {
        final List<ClientboundBedrockPackets> all = List.of(ClientboundBedrockPackets.values());
        test("every packet with a sound is on the list, and nothing else", () ->
            same(all.stream().filter(packet -> packet.name().contains("SOUND")).toList(), Sounds.ALL));
        test("a sound is dropped as it is, and nothing of it is read", () -> {
            final PacketMappings table = table(all, PacketWrapper::resetReader);
            Sounds.drop(table);
            for (final ClientboundBedrockPackets packet : all) {
                if (packet.name().contains("SOUND")) {
                    same(packet + " [cancel]", packet + " " + calls(table, packet));
                }
            }
        });
        test("a sound that nothing was registered for is dropped too", () -> {
            final PacketMappings table = PacketMappings.arrayMappings();
            Sounds.drop(table);
            for (final ClientboundBedrockPackets packet : all) {
                if (packet.name().contains("SOUND")) {
                    same(packet + " [cancel]", packet + " " + calls(table, packet));
                }
            }
        });
        test("every other packet keeps its handler", () -> {
            final PacketMappings table = table(all, PacketWrapper::resetReader);
            Sounds.drop(table);
            for (final ClientboundBedrockPackets packet : all) {
                if (!packet.name().contains("SOUND")) {
                    same(packet + " [resetReader]", packet + " " + calls(table, packet));
                }
            }
        });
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

    /** A table with one handler for all of `packets`, as ViaVersion keeps one for a protocol. */
    private static PacketMappings table(final List<ClientboundBedrockPackets> packets, final PacketHandler handler) {
        final PacketMappings table = PacketMappings.arrayMappings();
        for (final ClientboundBedrockPackets packet : packets) {
            table.addMapping(State.PLAY, packet.getId(), PacketMapping.of(packet.getId(), handler));
        }
        return table;
    }

    /** What is done with such a packet, by the methods' names. */
    private static List<String> calls(final PacketMappings table, final ClientboundBedrockPackets packet) throws Exception {
        final List<String> calls = new ArrayList<>();
        final PacketWrapper wrapper = wrapper(calls, null);
        final PacketMapping mapping = table.mappedPacket(State.PLAY, packet.getId());
        if (mapping != null) {
            mapping.handler().handle(wrapper);
        }
        return calls;
    }

    /** What a server got from the transport's own signaling: its status request, and its offer. */
    private record Heard(List<String> lines, List<Map<String, List<String>>> headers, String scheme) { }

    private static Heard heard(final boolean secure, final boolean told) throws Exception {
        HttpSignalingSettings settings = HttpSignalingSettings.DEFAULT.withScheme(HttpSignalingSettings.Scheme.AUTO);
        if (secure) {
            settings = settings.withSslContext(Own.trusted());
        }
        if (told) {
            Current.tell(settings);
        }
        return heard(settings, secure);
    }

    private static Heard heard(final HttpSignalingSettings settings, final boolean secure) throws Exception {
        final List<String> lines = new CopyOnWriteArrayList<>();
        final List<Map<String, List<String>>> headers = new CopyOnWriteArrayList<>();
        final InetSocketAddress any = new InetSocketAddress("127.0.0.1", 0);
        final HttpServer server = secure ? HttpsServer.create(any, 0) : HttpServer.create(any, 0);
        if (server instanceof HttpsServer https) {
            https.setHttpsConfigurator(new HttpsConfigurator(Own.trusted()));
        }
        server.createContext("/", exchange -> {
            lines.add(exchange.getRequestMethod() + " " + exchange.getRequestURI());
            final Map<String, List<String>> one = new TreeMap<>(exchange.getRequestHeaders());
            one.remove("Host"); // it has the port, another one each time
            headers.add(one);
            exchange.getRequestBody().readAllBytes();
            final byte[] answer = (exchange.getRequestMethod().equals("GET") ? "" : "v=0\r\n").getBytes();
            exchange.sendResponseHeaders(200, answer.length == 0 ? -1 : answer.length);
            exchange.getResponseBody().write(answer);
            exchange.close();
        });
        server.start();
        try {
            final NetherNetHTTPClientSignaling signaling = new NetherNetHTTPClientSignaling(settings, "1");
            final CompletableFuture<String> answered = new CompletableFuture<>();
            signaling.setSignalHandler("2", signal -> answered.complete("answered"));
            signaling.setFailureHandler(answered::complete);
            signaling.connect(new InetSocketAddress("localhost", server.getAddress().getPort())).get(20, TimeUnit.SECONDS);
            signaling.sendDescription("3", "v=0\r\n");
            same("answered", answered.get(20, TimeUnit.SECONDS));
            return new Heard(lines, headers, Current.scheme(signaling));
        } finally {
            server.stop(0);
        }
    }

    /** A certificate made for this run alone, and an SSL context that trusts it and shows it. */
    private static final class Own {
        private static SSLContext context;

        static synchronized SSLContext trusted() throws Exception {
            if (context == null) {
                final Path file = Files.createTempDirectory("afkfleet").resolve("own.p12");
                final Process made = new ProcessBuilder(Path.of(System.getProperty("java.home"), "bin", "keytool").toString(), "-genkeypair",
                    "-keystore", file.toString(), "-storetype", "PKCS12", "-storepass", "made-up", "-keyalg", "EC", "-dname", "CN=localhost",
                    "-ext", "san=dns:localhost").redirectErrorStream(true).start();
                final String said = new String(made.getInputStream().readAllBytes());
                same("0 " + said, made.waitFor() + " " + said);
                final KeyStore store = KeyStore.getInstance(file.toFile(), "made-up".toCharArray());
                Files.delete(file);
                final KeyManagerFactory keys = KeyManagerFactory.getInstance(KeyManagerFactory.getDefaultAlgorithm());
                keys.init(store, "made-up".toCharArray());
                final KeyStore trust = KeyStore.getInstance("PKCS12");
                trust.load(null, null);
                trust.setCertificateEntry("own", store.getCertificate(store.aliases().nextElement()));
                final TrustManagerFactory trusts = TrustManagerFactory.getInstance(TrustManagerFactory.getDefaultAlgorithm());
                trusts.init(trust);
                context = SSLContext.getInstance("TLS");
                context.init(keys.getKeyManagers(), trusts.getTrustManagers(), null);
            }
            return context;
        }
    }

    static void same(final Object wanted, final Object got) {
        if (!Objects.equals(wanted, got)) {
            throw new AssertionError("wanted " + wanted + ", got " + got);
        }
    }
}
