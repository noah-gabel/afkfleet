package s7;

import java.lang.reflect.Proxy;
import java.net.InetSocketAddress;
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
import net.raphimc.viabedrock.protocol.ClientboundBedrockPackets;
import net.raphimc.viabedrock.protocol.data.ProtocolConstants;
import net.raphimc.viabedrock.protocol.data.enums.bedrock.AuthenticationType;
import net.raphimc.viabedrock.protocol.storage.HandshakeStorage;
import org.cloudburstmc.netty.channel.nethernet.signaling.HttpSignalingSettings;
import org.cloudburstmc.netty.channel.nethernet.signaling.NetherNetHTTPClientSignaling;

/** The tests of Current, Login's label and Sounds, run while the image is built (../../Dockerfile). They need no container and no network but the PC's own. */
public final class Tests {
    private interface Test {
        void run() throws Exception;
    }

    private static final String VERSION = ProtocolConstants.BEDROCK_VERSION_NAME;
    private static final int PROTOCOL = ProtocolConstants.BEDROCK_PROTOCOL_VERSION;
    private static final HandshakeStorage TO = new HandshakeStorage(PROTOCOL, "mc.example.com", 19133);
    private static final Map<String, Test> ALL = new LinkedHashMap<>();

    public static void main(final String[] args) {
        claims();
        label();
        requests();
        sounds();
        int failed = 0;
        for (final Map.Entry<String, Test> test : ALL.entrySet()) {
            try {
                test.getValue().run();
                System.out.println("ok    " + test.getKey());
            } catch (final Throwable fault) {
                failed++;
                System.out.println("FAIL  " + test.getKey() + ": " + fault);
            }
        }
        System.out.println("the plugin: " + ALL.size() + " tests, " + failed + " failed");
        System.exit(failed == 0 ? 0 : 1); // the servers' and the clients' threads would hold it
    }

    private static void claims() {
        ALL.put("the server's address has the scheme and the port twice, over HTTP and over HTTPS", () -> {
            same("http://mc.example.com:19133:19133", Current.claims(old(), "http", TO).get("ServerAddress"));
            same("https://mc.example.com:19133:19133", Current.claims(old(), "https", TO).get("ServerAddress"));
        });
        ALL.put("where no scheme is known the address stays as it is", () ->
            same("mc.example.com:19133", Current.claims(old(), null, TO).get("ServerAddress")));
        ALL.put("the ID the client gives itself is empty", () -> same("", Current.claims(old(), "http", TO).get("SelfSignedId")));
        ALL.put("nothing speaks of an editor's mode", () -> same(false, Current.claims(old(), "http", TO).containsKey("IsEditorMode")));
        ALL.put("every other claim stays, in its order", () -> {
            final List<String> names = new ArrayList<>(old().keySet());
            names.remove("IsEditorMode");
            final Map<String, Object> now = Current.claims(old(), "http", TO);
            same(names, new ArrayList<>(now.keySet()));
            for (final String name : List.of("ClientIsEditorCapable", "ProfileHash", "DeviceModel")) {
                same(old().get(name), now.get(name));
            }
        });
        ALL.put("the proof of who it is has its kind and the token, and no certificate", () -> {
            same("{\"AuthenticationType\":0,\"Token\":\"a.b.c\"}", Current.proof(AuthenticationType.Full, "a.b.c"));
            same("{\"AuthenticationType\":" + AuthenticationType.SelfSigned.ordinal() + ",\"Token\":\"a.b.c\"}", Current.proof(AuthenticationType.SelfSigned, "a.b.c"));
        });
    }

    private static void label() {
        ALL.put("the device's name says that it's the bot, unless it's left out", () -> {
            for (final String said : new String[] {null, "", "1", "no"}) {
                same("afkfleet bot", Login.device(old(), said).get("DeviceModel"));
            }
        });
        ALL.put("left out, the device's name is ViaBedrock's own, and nothing else is another", () -> same(old(), Login.device(old(), "0")));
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
        ALL.put("the query has the version, the protocol and the ID, in this order", () ->
            same("version=" + VERSION + "&protocol=" + PROTOCOL + "&id=7", Current.query("7")));
        ALL.put("over HTTP: the status request says what it speaks, and only that changes", () -> {
            final Heard before = heard(false, false);
            final Heard after = heard(false, true);
            same("GET /v1/join?id=1", before.lines.get(0));
            same("GET /v1/join?version=" + VERSION + "&protocol=" + PROTOCOL + "&id=1", after.lines.get(0));
            same("POST /v1/join/1", after.lines.get(1));
            same(before.lines.get(1), after.lines.get(1));
            same(before.headers, after.headers);
            same("http", after.scheme);
        });
        ALL.put("over HTTPS too, and the scheme is the one that answered", () -> {
            final Heard after = heard(true, true);
            same("GET /v1/join?version=" + VERSION + "&protocol=" + PROTOCOL + "&id=1", after.lines.get(0));
            same("POST /v1/join/1", after.lines.get(1));
            same("https", after.scheme);
        });
        ALL.put("a second time changes nothing more", () -> {
            final HttpSignalingSettings settings = HttpSignalingSettings.DEFAULT.withScheme(HttpSignalingSettings.Scheme.AUTO);
            Current.tell(settings);
            final var http = HttpSignalingSettings.class.getDeclaredField("http");
            http.setAccessible(true);
            final Object once = http.get(settings);
            Current.tell(settings);
            same(once, http.get(settings)); // every connection asks for it, and it mustn't pile up
            same("GET /v1/join?version=" + VERSION + "&protocol=" + PROTOCOL + "&id=1", heard(settings, false).lines.get(0));
        });
        ALL.put("a way in that isn't HTTP has no scheme", () -> {
            same(null, Current.scheme("another kind of signaling"));
            same(null, Current.scheme(null));
        });
    }

    private static void sounds() {
        final List<ClientboundBedrockPackets> all = List.of(ClientboundBedrockPackets.values());
        ALL.put("every packet with a sound is on the list, and nothing else", () ->
            same(all.stream().filter(packet -> packet.name().contains("SOUND")).toList(), Sounds.ALL));
        ALL.put("a sound is dropped as it is, and nothing of it is read", () -> {
            final PacketMappings table = table(all, PacketWrapper::resetReader);
            Sounds.drop(table);
            for (final ClientboundBedrockPackets packet : all) {
                if (packet.name().contains("SOUND")) {
                    same(packet + " [cancel]", packet + " " + calls(table, packet));
                }
            }
        });
        ALL.put("a sound that nothing was registered for is dropped too", () -> {
            final PacketMappings table = PacketMappings.arrayMappings();
            Sounds.drop(table);
            for (final ClientboundBedrockPackets packet : all) {
                if (packet.name().contains("SOUND")) {
                    same(packet + " [cancel]", packet + " " + calls(table, packet));
                }
            }
        });
        ALL.put("every other packet keeps its handler", () -> {
            final PacketMappings table = table(all, PacketWrapper::resetReader);
            Sounds.drop(table);
            for (final ClientboundBedrockPackets packet : all) {
                if (!packet.name().contains("SOUND")) {
                    same(packet + " [resetReader]", packet + " " + calls(table, packet));
                }
            }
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
        final PacketWrapper wrapper = (PacketWrapper) Proxy.newProxyInstance(Tests.class.getClassLoader(), new Class<?>[] {PacketWrapper.class},
            (self, method, arguments) -> {
                calls.add(method.getName());
                return null;
            });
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
                final Path file = Files.createTempDirectory("s7").resolve("own.p12");
                final Process made = new ProcessBuilder(Path.of(System.getProperty("java.home"), "bin", "keytool").toString(), "-genkeypair",
                    "-keystore", file.toString(), "-storetype", "PKCS12", "-storepass", "s7-rig", "-keyalg", "EC", "-dname", "CN=localhost",
                    "-ext", "san=dns:localhost").redirectErrorStream(true).start();
                final String said = new String(made.getInputStream().readAllBytes());
                same("0 " + said, made.waitFor() + " " + said);
                final KeyStore store = KeyStore.getInstance(file.toFile(), "s7-rig".toCharArray());
                Files.delete(file);
                final KeyManagerFactory keys = KeyManagerFactory.getInstance(KeyManagerFactory.getDefaultAlgorithm());
                keys.init(store, "s7-rig".toCharArray());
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

    private static void same(final Object wanted, final Object got) {
        if (!Objects.equals(wanted, got)) {
            throw new AssertionError("wanted " + wanted + ", got " + got);
        }
    }
}
