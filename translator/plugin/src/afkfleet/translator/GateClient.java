package afkfleet.translator;

import java.io.IOException;
import java.net.Authenticator;
import java.net.ConnectException;
import java.net.CookieHandler;
import java.net.ProxySelector;
import java.net.URI;
import java.net.http.HttpClient;
import java.net.http.HttpRequest;
import java.net.http.HttpResponse;
import java.time.Duration;
import java.util.List;
import java.util.Optional;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.CompletionException;
import java.util.concurrent.Executor;

import javax.net.ssl.SSLContext;
import javax.net.ssl.SSLException;
import javax.net.ssl.SSLParameters;

import net.raphimc.viabedrock.protocol.data.ProtocolConstants;
import org.cloudburstmc.netty.channel.nethernet.signaling.HttpSignalingSettings;

/**
 * In front of the transport's HTTP client, which all bots' connections share: it speaks to the gates of the logins
 * whose bots are on their way, and to nobody else (../protocol/README.md, B). ViaProxy dials with the transport's
 * default settings and has none of its own, so this takes the place of the client in them.
 */
final class GateClient extends HttpClient {
    /** Where the transport asks for a server's status, and under it, with an ID, where it sends its offer (NetherNetHTTPClientSignaling). */
    private static final String JOIN = "/v1/join";
    private static final String SCHEME = "afkfleet-scheme";

    private final HttpClient own;
    private final Waiting waiting;

    private GateClient(final HttpClient own, final Waiting waiting) {
        this.own = own;
        this.waiting = waiting;
    }

    static void put(final HttpSignalingSettings settings, final Waiting waiting) throws ReflectiveOperationException {
        final var http = HttpSignalingSettings.class.getDeclaredMethod("http");
        http.setAccessible(true);
        final var field = HttpSignalingSettings.class.getDeclaredField("http");
        field.setAccessible(true);
        field.set(settings, new GateClient((HttpClient) http.invoke(settings), waiting));
    }

    /**
     * What a status request says of who asks: the version and the protocol of the login that follows, before its ID,
     * as today's game does. The transport could tell the version, but never without the platform, which is left out
     * here on purpose.
     */
    static String query(final String id) {
        return "version=" + ProtocolConstants.BEDROCK_VERSION_NAME + "&protocol=" + ProtocolConstants.BEDROCK_PROTOCOL_VERSION + "&id=" + id;
    }

    @Override
    public <T> CompletableFuture<HttpResponse<T>> sendAsync(final HttpRequest request, final HttpResponse.BodyHandler<T> body) {
        final URI uri = request.uri();
        if (!"http".equals(uri.getScheme())) {
            // The transport tries TLS first and goes on without it only at a fault of TLS's own.
            return CompletableFuture.failedFuture(new SSLException("a gate has no TLS"));
        }
        final Login login = this.waiting.at(uri.getHost(), uri.getPort());
        if (login == null) {
            return CompletableFuture.failedFuture(new ConnectException("no login's gate"));
        }
        if (uri.getRawPath().equals(JOIN)) {
            return this.ask(login, request, body);
        }
        if (login.scheme == null) {
            return CompletableFuture.failedFuture(new ConnectException("an offer before the scheme"));
        }
        return this.own.sendAsync(plain(request, uri), body);
    }

    /** The question. Its answer names the scheme, which the login will say to the server. Without one the way ends here. */
    private <T> CompletableFuture<HttpResponse<T>> ask(final Login login, final HttpRequest request, final HttpResponse.BodyHandler<T> body) {
        final String asked = request.uri().toString();
        final int id = asked.indexOf("?id=");
        if (id < 0) {
            return CompletableFuture.failedFuture(new ConnectException("a question without an ID"));
        }
        final URI told = URI.create(asked.substring(0, id + 1) + query(asked.substring(id + "?id=".length())));
        return this.own.sendAsync(plain(request, told), body).thenApply(answer -> {
            if (answer.statusCode() / 100 == 2) {
                final List<String> schemes = answer.headers().allValues(SCHEME);
                if (schemes.size() != 1 || !schemes.get(0).equals("https") && !schemes.get(0).equals("http")) {
                    login.unnamed = true;
                    throw new CompletionException(new ConnectException("a gate that names no scheme"));
                }
                login.scheme = schemes.get(0);
            }
            return answer;
        });
    }

    /** HTTP/1.1 and not a word of a newer one, which the client would offer by itself. */
    private static HttpRequest plain(final HttpRequest request, final URI to) {
        return HttpRequest.newBuilder(request, (name, value) -> true).uri(to).version(Version.HTTP_1_1).build();
    }

    // --- The transport uses neither of these two. ---

    @Override
    public <T> HttpResponse<T> send(final HttpRequest request, final HttpResponse.BodyHandler<T> body) throws IOException {
        throw new IOException("not the transport's");
    }

    @Override
    public <T> CompletableFuture<HttpResponse<T>> sendAsync(final HttpRequest request, final HttpResponse.BodyHandler<T> body, final HttpResponse.PushPromiseHandler<T> pushed) {
        return CompletableFuture.failedFuture(new IOException("not the transport's"));
    }

    // --- As the transport's own. ---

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
