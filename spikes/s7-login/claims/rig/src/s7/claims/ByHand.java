package s7.claims;

import org.cloudburstmc.netty.channel.nethernet.NetherNetConstants;
import org.cloudburstmc.netty.channel.nethernet.signaling.IceServerInfo;
import org.cloudburstmc.netty.channel.nethernet.signaling.NetherNetClientSignaling;
import org.cloudburstmc.netty.util.nethernet.Identity;

import java.io.IOException;
import java.io.OutputStream;
import java.io.UncheckedIOException;
import java.net.InetSocketAddress;
import java.net.Socket;
import java.net.SocketAddress;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.security.SecureRandom;
import java.util.Base64;
import java.util.List;
import java.util.concurrent.CompletableFuture;
import java.util.regex.Matcher;
import java.util.regex.Pattern;

/**
 * The made-up game's HTTP requests, written by hand, so that each header and each field can have a mark: their
 * heads are the files "get" and "post" in /case, and "sdp" has lines for the offer. What the connection makes up
 * by itself is printed, for the search. With a file "late" the offer's token ran out long ago.
 */
final class ByHand implements NetherNetClientSignaling {
    private static final Pattern MADE = Pattern.compile("(?m)^(?:a=(ice-ufrag|ice-pwd|identity):(\\S+)|a=fingerprint:\\S+ (\\S+)|o=\\S+ (\\S+)|a=candidate:\\S+ \\d+ \\S+ \\d+ (\\S+) (\\d+))");

    private final String id = Long.toUnsignedString(new SecureRandom().nextLong());
    private InetSocketAddress to;
    private String connection;
    private SignalHandler handler;
    private FailureHandler failure;

    @Override
    public CompletableFuture<List<IceServerInfo>> connect(final SocketAddress remote) {
        this.to = (InetSocketAddress) remote;
        System.out.println("mark id " + this.id);
        this.exchange("get", null);
        return CompletableFuture.completedFuture(List.of());
    }

    @Override
    public void sendDescription(final String target, final String fresh) {
        final String offer = Files.exists(Path.of("/case/late")) ? late(fresh) : fresh;
        final Matcher made = MADE.matcher(offer);
        while (made.find()) {
            for (int group = 2; group <= made.groupCount(); group++) {
                if (made.group(group) != null) {
                    System.out.println("mark offer" + group + " " + made.group(group));
                }
            }
        }
        final StringBuilder marked = new StringBuilder();
        for (final String line : read("sdp").split("\n")) {
            marked.append(line).append("\r\n");
        }
        // The first two lines of it stand in the place of the offer's own.
        final String[] lines = marked.toString().split("\r\n", 3);
        final String whole = offer.replaceFirst("(?m)^o=\\S+", Matcher.quoteReplacement(lines[0])).replaceFirst("(?m)^s=\\S*", Matcher.quoteReplacement(lines[1])).stripTrailing() + "\r\n" + lines[2];
        final String answer = this.exchange("post", whole);
        if (answer.startsWith("v=")) {
            this.handler.onSignal(NetherNetConstants.buildSignalConnectResponse(this.connection, answer));
        } else {
            System.out.println("turned down");
            this.failure.onFailure("turned down");
        }
    }

    /** What a clock that's wrong makes of a good offer. Nobody signs the token anew: the times are looked at first. */
    private static String late(final String offer) {
        final Identity identity = Identity.fromSdpOffer(offer);
        final String[] token = identity.assertion().token().split("\\.");
        final String claims = new String(Base64.getUrlDecoder().decode(token[1]), StandardCharsets.UTF_8);
        token[1] = Base64.getUrlEncoder().withoutPadding().encodeToString(claims.replaceFirst("\"exp\":\\d+", "\"exp\":1000000000").getBytes(StandardCharsets.UTF_8));
        final Identity late = new Identity(identity.idp(), new Identity.Assertion(String.join(".", token), identity.assertion().fingerprints()));
        return offer.replaceFirst("(?m)^a=identity:\\S+", Matcher.quoteReplacement("a=identity:" + late.toBase64()));
    }

    private static String read(final String file) {
        try {
            return Files.readString(Path.of("/case/" + file));
        } catch (final IOException e) {
            throw new UncheckedIOException(e);
        }
    }

    /** One request on a connection of its own, and the body of its answer. */
    private String exchange(final String head, final String body) {
        final byte[] bytes = (body == null ? "" : body).getBytes(StandardCharsets.UTF_8);
        try (Socket socket = new Socket()) {
            socket.connect(this.to, 5000);
            socket.setSoTimeout(15_000);
            final OutputStream out = socket.getOutputStream();
            out.write((read(head).strip().replace("{id}", this.id).replace("\n", "\r\n")
                + (body == null ? "" : "\r\nContent-Length: " + bytes.length) + "\r\n\r\n").getBytes(StandardCharsets.UTF_8));
            out.write(bytes);
            out.flush();
            final String answer = new String(socket.getInputStream().readAllBytes(), StandardCharsets.UTF_8);
            System.out.println(head + " answered: " + answer.lines().findFirst().orElse("nothing"));
            final int end = answer.indexOf("\r\n\r\n");
            return end < 0 ? "" : answer.substring(end + 4);
        } catch (final IOException e) {
            throw new UncheckedIOException(e);
        }
    }

    @Override
    public boolean usesTrickleIce() {
        return false;
    }

    @Override
    public void setSignalHandler(final String connectionId, final SignalHandler to) {
        this.connection = connectionId;
        this.handler = to;
    }

    @Override
    public void removeSignalHandler(final String connectionId) {
        // one connection, one signaling
    }

    @Override
    public void setFailureHandler(final FailureHandler to) {
        this.failure = to;
    }

    @Override
    public String getLocalNetworkId() {
        return this.id;
    }

    @Override
    public boolean isActive() {
        return true;
    }

    @Override
    public void close() {
        // nothing is held
    }
}
