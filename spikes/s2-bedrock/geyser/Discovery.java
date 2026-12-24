import java.io.FileInputStream;
import java.net.InetSocketAddress;
import java.nio.charset.StandardCharsets;
import java.security.KeyStore;
import java.util.Map;
import javax.net.ssl.KeyManagerFactory;
import javax.net.ssl.SSLContext;

import com.sun.net.httpserver.HttpsConfigurator;
import com.sun.net.httpserver.HttpsServer;

/**
 * Spike S2: the two public documents Geyser reads before its first login, whatever its settings
 * (where a login's keys are listed, and by whom), answered inside the rig, which has no way out.
 *
 * <p>The list of keys is empty, so nothing passes here as signed by Microsoft. The certificate is
 * made while the image is built, and the rig's Geyser is the only thing that trusts it.
 */
public final class Discovery {
    private static final String HOST = "https://client.discovery.minecraft-services.net";
    private static final Map<String, String> DOCUMENTS = Map.of(
            "/api/v1.0/discovery/MinecraftPE/builds/1.0.0.0",
            "{\"result\":{\"serviceEnvironments\":{\"auth\":{\"prod\":{\"serviceUri\":\"" + HOST + "\"}}}}}",
            "/.well-known/openid-configuration",
            "{\"issuer\":\"" + HOST + "\",\"jwks_uri\":\"" + HOST + "/keys\"}",
            "/keys",
            "{\"keys\":[]}");

    public static void main(final String[] args) throws Exception {
        final char[] password = args[1].toCharArray();
        final KeyStore store = KeyStore.getInstance("PKCS12");
        try (var file = new FileInputStream(args[0])) {
            store.load(file, password);
        }
        final KeyManagerFactory keys = KeyManagerFactory.getInstance(KeyManagerFactory.getDefaultAlgorithm());
        keys.init(store, password);
        final SSLContext context = SSLContext.getInstance("TLS");
        context.init(keys.getKeyManagers(), null, null);

        final HttpsServer server = HttpsServer.create(new InetSocketAddress(443), 0);
        server.setHttpsConfigurator(new HttpsConfigurator(context));
        server.createContext("/", exchange -> {
            final String path = exchange.getRequestURI().getPath();
            final byte[] body = DOCUMENTS.getOrDefault(path, "{}").getBytes(StandardCharsets.UTF_8);
            System.out.println(path);
            exchange.getResponseHeaders().set("Content-Type", "application/json");
            exchange.sendResponseHeaders(DOCUMENTS.containsKey(path) ? 200 : 404, body.length);
            exchange.getResponseBody().write(body);
            exchange.close();
        });
        server.start();
    }
}
