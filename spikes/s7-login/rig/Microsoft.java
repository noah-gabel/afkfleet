import java.io.FileInputStream;
import java.net.InetSocketAddress;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.security.KeyPair;
import java.security.KeyPairGenerator;
import java.security.KeyStore;
import java.security.SecureRandom;
import java.security.Signature;
import java.security.interfaces.RSAPublicKey;
import java.time.Instant;
import java.time.temporal.ChronoUnit;
import java.util.Base64;
import java.util.HexFormat;
import java.util.List;
import java.util.UUID;
import java.util.regex.Matcher;
import java.util.regex.Pattern;

import javax.net.ssl.KeyManagerFactory;
import javax.net.ssl.SSLContext;

import com.sun.net.httpserver.HttpExchange;
import com.sun.net.httpserver.HttpsConfigurator;
import com.sun.net.httpserver.HttpsServer;

/**
 * Spike S7, work package 1: stands in for Microsoft's, Xbox's, PlayFab's and Minecraft's services,
 * inside the rig, which has no way out. So ViaProxy's own login runs whole without an account, and
 * everything secret in it is a marker this class made up: {@code S7MARK…}. Test-only.
 *
 * <p>The rig's Geyser reads from it, too, whose signature on a login counts, so a login from here
 * is taken as a signed one, as a real server takes a real one.
 */
public final class Microsoft {
    private static final String DISCOVERY = "https://client.discovery.minecraft-services.net";
    private static final String ISSUER = DISCOVERY;
    private static final SecureRandom RANDOM = new SecureRandom();
    /** What the login has to do next: `ok`, `wait` (nobody enters the code), `body`, `xbox`. */
    private static final Path MODE = Path.of("/tmp/mode");
    private static final Pattern PUBLIC_KEY = Pattern.compile("\"publicKey\":\"([A-Za-z0-9+/=]+)\"");
    private static final String NAME = "Marked Player7";
    private static final String XUID = "2535477777777777";
    private static KeyPair key;
    private static int polls;

    private static String mark(final String what) {
        final byte[] bytes = new byte[24];
        RANDOM.nextBytes(bytes);
        return "S7MARK" + what + HexFormat.of().formatHex(bytes);
    }

    private static String base64(final byte[] bytes) {
        return Base64.getUrlEncoder().withoutPadding().encodeToString(bytes);
    }

    private static String jwt(final String claims) throws Exception {
        final String head = base64("{\"alg\":\"RS256\",\"typ\":\"JWT\",\"kid\":\"s7-rig\"}".getBytes(StandardCharsets.UTF_8))
                + "." + base64(claims.getBytes(StandardCharsets.UTF_8));
        final Signature signature = Signature.getInstance("SHA256withRSA");
        signature.initSign(key.getPrivate());
        signature.update(head.getBytes(StandardCharsets.US_ASCII));
        return head + "." + base64(signature.sign());
    }

    private static String keys() {
        final RSAPublicKey open = (RSAPublicKey) key.getPublic();
        final byte[] n = open.getModulus().toByteArray();
        return "{\"keys\":[{\"kty\":\"RSA\",\"use\":\"sig\",\"alg\":\"RS256\",\"kid\":\"s7-rig\",\"n\":\""
                + base64(n[0] == 0 ? java.util.Arrays.copyOfRange(n, 1, n.length) : n)
                + "\",\"e\":\"" + base64(open.getPublicExponent().toByteArray()) + "\"}]}";
    }

    private static String later() {
        return Instant.now().plus(12, ChronoUnit.HOURS).truncatedTo(ChronoUnit.SECONDS).toString();
    }

    private static String user(final String what) {
        return "{\"IssueInstant\":\"" + Instant.now() + "\",\"NotAfter\":\"" + later() + "\",\"Token\":\"" + mark(what)
                + "\",\"DisplayClaims\":{\"xui\":[{\"uhs\":\"" + mark("hash") + "\"}],\"xti\":{\"tid\":\"" + mark("title")
                + "\"},\"xdi\":{\"did\":\"" + mark("device") + "\"}}}";
    }

    private static String mode() throws Exception {
        return Files.exists(MODE) ? Files.readString(MODE).trim() : "ok";
    }

    private record Answer(int status, String body, String header) {
        Answer(final String body) {
            this(200, body, null);
        }
    }

    private static Answer answer(final String path, final String asked) throws Exception {
        final long now = Instant.now().getEpochSecond();
        return switch (path) {
            // --- What Geyser reads before its first login
            case "/api/v1.0/discovery/MinecraftPE/builds/1.0.0.0" ->
                    new Answer("{\"result\":{\"serviceEnvironments\":{\"auth\":{\"prod\":{\"serviceUri\":\"" + DISCOVERY + "\"}}}}}");
            case "/.well-known/openid-configuration" -> new Answer("{\"issuer\":\"" + ISSUER + "\",\"jwks_uri\":\"" + DISCOVERY + "/keys\"}");
            case "/keys", "/.well-known/keys" -> new Answer(keys());
            // --- The login
            case "/" -> new Answer("{}");
            case "/oauth20_connect.srf" -> {
                polls = 0;
                yield new Answer("{\"user_code\":\"RIGCODE7\",\"device_code\":\"" + mark("devicecode")
                        + "\",\"verification_uri\":\"https://www.microsoft.com/link\",\"interval\":1,\"expires_in\":900}");
            }
            case "/oauth20_token.srf" -> {
                if (mode().equals("wait") || ++polls < 3) {
                    yield new Answer(400, "{\"error\":\"authorization_pending\",\"error_description\":\"" + mark("pending") + "\"}", null);
                }
                if (mode().equals("body")) {
                    // An answer the login library doesn't know: it puts the whole body into its message.
                    yield new Answer(500, "{\"access_token\":\"" + mark("body") + "\"}", null);
                }
                yield new Answer("{\"token_type\":\"bearer\",\"expires_in\":86400,\"scope\":\"x\",\"access_token\":\"" + mark("access")
                        + "\",\"refresh_token\":\"" + mark("refresh") + "\",\"user_id\":\"" + mark("user") + "\"}");
            }
            case "/device/authenticate" -> new Answer(user("devicetoken"));
            case "/authorize" -> mode().equals("xbox")
                    ? new Answer(401, "{\"XErr\":2148916233,\"Message\":\"" + mark("xbox") + "\"}", "2148916233")
                    : new Answer("{\"DeviceToken\":\"" + mark("device") + "\",\"TitleToken\":" + user("titletoken") + ",\"UserToken\":"
                            + user("usertoken") + ",\"AuthorizationToken\":" + user("xsts") + "}");
            case "/xsts/authorize" -> new Answer(user("xsts"));
            case "/Client/LoginWithXbox" -> new Answer("{\"code\":200,\"status\":\"OK\",\"data\":{\"PlayFabId\":\"" + mark("playfab")
                    + "\",\"SessionTicket\":\"" + mark("ticket") + "\",\"EntityToken\":{\"EntityToken\":\"" + mark("entity")
                    + "\",\"TokenExpiration\":\"" + later() + "\",\"Entity\":{\"Id\":\"" + mark("entityid") + "\",\"Type\":\"title_player_account\"}}}}");
            case "/api/v1.0/session/start" ->
                    new Answer("{\"result\":{\"authorizationHeader\":\"MCToken " + mark("session") + "\",\"validUntil\":\"" + later() + "\"}}");
            case "/api/v1.0/multiplayer/session/start" -> {
                final Matcher given = PUBLIC_KEY.matcher(asked);
                yield !given.find() ? new Answer(400, "{}", null) : new Answer("{\"result\":{\"validUntil\":\"" + later() + "\",\"signedToken\":\""
                        + jwt("{\"iss\":\"" + ISSUER + "\",\"aud\":\"api://auth-minecraft-services/multiplayer\",\"sub\":\"" + mark("sub")
                                + "\",\"iat\":" + now + ",\"exp\":" + (now + 43200) + ",\"cpk\":\"" + given.group(1) + "\",\"xid\":\"" + XUID
                                + "\",\"xname\":\"" + NAME + "\",\"mid\":\"" + mark("mid") + "\"}") + "\"}}");
            }
            case "/authentication" -> {
                final String claims = "{\"iat\":" + now + ",\"exp\":" + (now + 43200) + ",\"secret\":\"" + mark("chain")
                        + "\",\"extraData\":{\"displayName\":\"" + NAME + "\",\"XUID\":\"" + XUID + "\",\"identity\":\""
                        + UUID.nameUUIDFromBytes(XUID.getBytes(StandardCharsets.UTF_8)) + "\"}}";
                yield new Answer("{\"chain\":[\"" + jwt(claims) + "\",\"" + jwt(claims) + "\"]}");
            }
            default -> new Answer(404, "{}", null);
        };
    }

    private static void run(final String... command) throws Exception {
        if (new ProcessBuilder(List.of(command)).redirectErrorStream(true).redirectOutput(new java.io.File("/tmp/keytool.txt")).start().waitFor() != 0) {
            throw new IllegalStateException(command[1]);
        }
    }

    /** A certificate for every name, new at each start, and a trust store with it alone. */
    private static SSLContext certificate(final String names) throws Exception {
        final String password = "s7-rig";
        run("keytool", "-genkeypair", "-alias", "rig", "-keyalg", "EC", "-groupname", "secp256r1", "-validity", "30",
                "-dname", "CN=afkfleet-s7-login-rig", "-ext", "SAN=dns:" + names.replace(",", ",dns:"),
                "-storetype", "PKCS12", "-keystore", "/tmp/own.p12", "-storepass", password);
        run("keytool", "-exportcert", "-alias", "rig", "-keystore", "/tmp/own.p12", "-storepass", password, "-file", "/tmp/rig.crt");
        Files.deleteIfExists(Path.of("/trust/trust.p12"));
        run("keytool", "-importcert", "-noprompt", "-alias", "rig", "-file", "/tmp/rig.crt",
                "-storetype", "PKCS12", "-keystore", "/trust/trust.p12", "-storepass", password);
        // The certificate itself too, for a Geyser that serves HTTPS (secure.yaml).
        Files.copy(Path.of("/tmp/own.p12"), Path.of("/trust/own.p12"), java.nio.file.StandardCopyOption.REPLACE_EXISTING);
        for (final String name : List.of("trust", "own")) {
            Files.setPosixFilePermissions(Path.of("/trust/" + name + ".p12"), java.nio.file.attribute.PosixFilePermissions.fromString("rw-r--r--"));
        }
        final KeyStore store = KeyStore.getInstance("PKCS12");
        try (var file = new FileInputStream("/tmp/own.p12")) {
            store.load(file, password.toCharArray());
        }
        final KeyManagerFactory own = KeyManagerFactory.getInstance(KeyManagerFactory.getDefaultAlgorithm());
        own.init(store, password.toCharArray());
        final SSLContext context = SSLContext.getInstance("TLS");
        context.init(own.getKeyManagers(), null, null);
        return context;
    }

    /** What a status request says of who asks: not the number, which is another one each time. */
    private static String told(final String query) {
        return query == null ? "" : "?" + query.replaceAll("\\bid=\\d+$", "id=N");
    }

    private static void serve(final HttpExchange exchange) {
        try (exchange) {
            final String asked = new String(exchange.getRequestBody().readAllBytes(), StandardCharsets.UTF_8);
            // One name is a server that says nothing of itself, as Mojang's own does.
            final boolean silent = String.valueOf(exchange.getRequestHeaders().getFirst("Host")).startsWith("empty.");
            final Answer answer = silent ? new Answer("") : answer(exchange.getRequestURI().getPath(), asked);
            // The path alone: what was asked holds the markers.
            System.out.println(exchange.getRequestMethod() + " " + exchange.getRequestHeaders().getFirst("Host")
                    + exchange.getRequestURI().getPath() + (silent ? told(exchange.getRequestURI().getRawQuery()) : "") + " " + answer.status());
            if (answer.header() != null) {
                exchange.getResponseHeaders().set("X-Err", answer.header());
            }
            final byte[] body = answer.body().getBytes(StandardCharsets.UTF_8);
            exchange.getResponseHeaders().set("Content-Type", "application/json");
            exchange.sendResponseHeaders(answer.status(), body.length == 0 ? -1 : body.length);
            exchange.getResponseBody().write(body);
        } catch (final Exception e) {
            e.printStackTrace();
        }
    }

    public static void main(final String[] args) throws Exception {
        final KeyPairGenerator generator = KeyPairGenerator.getInstance("RSA");
        generator.initialize(2048);
        key = generator.generateKeyPair();
        final HttpsServer server = HttpsServer.create(new InetSocketAddress(443), 0);
        server.setHttpsConfigurator(new HttpsConfigurator(certificate(args[0])));
        server.createContext("/", Microsoft::serve);
        server.start();
        System.out.println("ready");
    }
}
