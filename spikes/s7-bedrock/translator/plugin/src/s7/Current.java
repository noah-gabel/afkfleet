package s7;

import java.io.IOException;
import java.lang.reflect.Field;
import java.net.Authenticator;
import java.net.CookieHandler;
import java.net.ProxySelector;
import java.net.URI;
import java.net.http.HttpClient;
import java.net.http.HttpRequest;
import java.net.http.HttpResponse;
import java.time.Duration;
import java.util.Map;
import java.util.Optional;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.Executor;

import javax.net.ssl.SSLContext;
import javax.net.ssl.SSLParameters;

import com.viaversion.viaversion.api.Via;
import com.viaversion.viaversion.api.connection.UserConnection;
import com.viaversion.viaversion.api.protocol.packet.PacketWrapper;
import com.viaversion.viaversion.api.type.Types;
import com.viaversion.viaversion.libs.gson.JsonObject;
import io.jsonwebtoken.JwtException;
import io.jsonwebtoken.Jwts;
import io.netty.channel.Channel;
import net.raphimc.viabedrock.protocol.BedrockProtocol;
import net.raphimc.viabedrock.protocol.ServerboundBedrockPackets;
import net.raphimc.viabedrock.protocol.data.ProtocolConstants;
import net.raphimc.viabedrock.protocol.data.enums.bedrock.AuthenticationType;
import net.raphimc.viabedrock.protocol.data.enums.bedrock.generated.PacketCompressionAlgorithm;
import net.raphimc.viabedrock.protocol.provider.NettyPipelineProvider;
import net.raphimc.viabedrock.protocol.storage.AuthData;
import net.raphimc.viabedrock.protocol.storage.HandshakeStorage;
import net.raphimc.viabedrock.protocol.types.BedrockTypes;
import org.cloudburstmc.netty.channel.nethernet.NetherNetClientChannel;
import org.cloudburstmc.netty.channel.nethernet.signaling.HttpSignalingSettings;
import org.cloudburstmc.netty.channel.nethernet.signaling.NetherNetHTTPClientSignaling;

/**
 * What ViaProxy 3.5.1 and its ViaBedrock (a85ab109) say in an outdated form, or wrong, said as today's game says it:
 * the server's address, the ID the client gives itself, two things the game doesn't send any more, and what the
 * status request tells of the client. The user's own run of the game beside our login found them (docs/spikes/S7.md).
 * Nothing else of the login changes: what the game says of its device, its skin and its settings isn't ours to say.
 */
final class Current {
    /** Where the transport asks for a server's status (NetherNetHTTPClientSignaling). */
    private static final String STATUS = "/v1/join";

    private Current() { }

    // --- The status request ---------------------------------------------------------------------------

    /** What a status request says of who asks: the version and the protocol of the login that follows, before its ID. */
    static String query(final String id) {
        return "version=" + ProtocolConstants.BEDROCK_VERSION_NAME + "&protocol=" + ProtocolConstants.BEDROCK_PROTOCOL_VERSION + "&id=" + id;
    }

    /**
     * Puts that into the transport's own status requests. ViaProxy dials with the default settings, which tell
     * nothing, and has no setting of its own. The transport can tell the version (`withClientInfo`), but never
     * without the platform, which is left out here on purpose. So its HTTP client is asked for, as it is, and gets
     * {@link Telling} in front, which rewrites that one request's query and nothing else.
     */
    static void tell(final HttpSignalingSettings settings) throws ReflectiveOperationException {
        final var http = HttpSignalingSettings.class.getDeclaredMethod("http");
        http.setAccessible(true);
        final HttpClient own = (HttpClient) http.invoke(settings);
        if (!(own instanceof Telling)) {
            field(HttpSignalingSettings.class, "http").set(settings, new Telling(own));
        }
    }

    /** The transport's HTTP client, but for a status request's query. */
    private static final class Telling extends HttpClient {
        private final HttpClient own;

        Telling(final HttpClient own) {
            this.own = own;
        }

        private static HttpRequest told(final HttpRequest request) {
            final URI uri = request.uri();
            final String query = uri.getRawQuery();
            if (!request.method().equals("GET") || !uri.getRawPath().equals(STATUS) || query == null || !query.startsWith("id=")) {
                return request;
            }
            final String whole = uri.toString();
            return HttpRequest.newBuilder(request, (name, value) -> true)
                .uri(URI.create(whole.substring(0, whole.indexOf('?') + 1) + query(query.substring("id=".length())))).build();
        }

        @Override
        public <T> HttpResponse<T> send(final HttpRequest request, final HttpResponse.BodyHandler<T> body) throws IOException, InterruptedException {
            return this.own.send(told(request), body);
        }

        @Override
        public <T> CompletableFuture<HttpResponse<T>> sendAsync(final HttpRequest request, final HttpResponse.BodyHandler<T> body) {
            return this.own.sendAsync(told(request), body);
        }

        @Override
        public <T> CompletableFuture<HttpResponse<T>> sendAsync(final HttpRequest request, final HttpResponse.BodyHandler<T> body, final HttpResponse.PushPromiseHandler<T> pushed) {
            return this.own.sendAsync(told(request), body, pushed);
        }

        @Override
        public Optional<CookieHandler> cookieHandler() {
            return this.own.cookieHandler();
        }

        @Override
        public Optional<Duration> connectTimeout() {
            return this.own.connectTimeout();
        }

        @Override
        public Redirect followRedirects() {
            return this.own.followRedirects();
        }

        @Override
        public Optional<ProxySelector> proxy() {
            return this.own.proxy();
        }

        @Override
        public SSLContext sslContext() {
            return this.own.sslContext();
        }

        @Override
        public SSLParameters sslParameters() {
            return this.own.sslParameters();
        }

        @Override
        public Optional<Authenticator> authenticator() {
            return this.own.authenticator();
        }

        @Override
        public Version version() {
            return this.own.version();
        }

        @Override
        public Optional<Executor> executor() {
            return this.own.executor();
        }
    }

    // --- The login ------------------------------------------------------------------------------------

    /** ViaBedrock's claims about the client, with three of them put right. */
    static Map<String, Object> claims(final Map<String, Object> claims, final UserConnection user) {
        final Channel channel = user.getChannel();
        try {
            final Object signaling = channel instanceof NetherNetClientChannel ? field(NetherNetClientChannel.class, "signaling").get(channel) : null;
            return claims(claims, scheme(signaling), user.get(HandshakeStorage.class));
        } catch (final ReflectiveOperationException e) {
            throw new IllegalStateException(e); // another transport than the one this was written for: no login rather than a wrong one
        }
    }

    /** @param scheme how the server was reached, or null where it's not known: the address then stays as it was */
    static Map<String, Object> claims(final Map<String, Object> claims, final String scheme, final HandshakeStorage to) {
        if (scheme != null) {
            claims.put("ServerAddress", scheme + "://" + to.hostname() + ":" + to.port() + ":" + to.port());
        }
        claims.put("SelfSignedId", ""); // ViaBedrock's own number for it stays the source of `ClientRandomId`
        claims.remove("IsEditorMode");
        return claims;
    }

    /**
     * The scheme that answered this connection's status request, which its offer went over too: "https" or "http".
     * A server in the home network, or one behind Xbox's own signaling, was reached another way, and has none.
     */
    static String scheme(final Object signaling) throws ReflectiveOperationException {
        if (!(signaling instanceof NetherNetHTTPClientSignaling)) {
            return null;
        }
        return field(NetherNetHTTPClientSignaling.class, "secure").getBoolean(signaling) ? "https" : "http";
    }

    /** Who it is: the kind of login and Microsoft's token, without the certificate that ViaBedrock only makes up. */
    static String proof(final AuthenticationType type, final String token) {
        final JsonObject proof = new JsonObject();
        proof.addProperty("AuthenticationType", type.ordinal());
        proof.addProperty("Token", token);
        return proof.toString();
    }

    /**
     * In place of ViaBedrock's handler of the server's network settings (LoginPackets), which writes the login: the
     * same steps, with {@link #proof} for its own. It hands out no part of it that could be changed alone.
     */
    static void login(final PacketWrapper wrapper) {
        wrapper.cancel();
        final AuthData account = wrapper.user().get(AuthData.class);
        final int threshold = wrapper.read(BedrockTypes.UNSIGNED_SHORT_LE);
        final var algorithm = PacketCompressionAlgorithm.getByValue(wrapper.read(BedrockTypes.UNSIGNED_SHORT_LE), PacketCompressionAlgorithm.None);
        Via.getManager().getProviders().get(NettyPipelineProvider.class).enableCompression(wrapper.user(), algorithm, threshold);
        wrapper.read(Types.BYTE); // how the transport recovers, which it does by itself

        AuthenticationType type = AuthenticationType.SelfSigned;
        try {
            Jwts.parser().clockSkewSeconds(60).verifyWith(account.getSessionKeyPair().getPublic()).build().parseSignedClaims(account.getMultiplayerToken());
        } catch (final JwtException e) {
            type = AuthenticationType.Full;
        }
        final String proof = proof(type, account.getMultiplayerToken());
        final PacketWrapper login = PacketWrapper.create(ServerboundBedrockPackets.LOGIN, wrapper.user());
        login.write(Types.INT, wrapper.user().get(HandshakeStorage.class).protocolVersion());
        login.write(BedrockTypes.UNSIGNED_VAR_INT, proof.length() + account.getSkinJwt().length() + Integer.BYTES * 2);
        login.write(BedrockTypes.ASCII_STRING, proof);
        login.write(BedrockTypes.ASCII_STRING, account.getSkinJwt());
        login.sendToServer(BedrockProtocol.class);
    }

    private static Field field(final Class<?> of, final String name) throws NoSuchFieldException {
        final Field field = of.getDeclaredField(name);
        field.setAccessible(true);
        return field;
    }
}
