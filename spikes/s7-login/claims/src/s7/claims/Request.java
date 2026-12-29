package s7.claims;

import java.net.URLDecoder;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.Base64;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.Set;
import java.util.stream.Collectors;
import java.util.stream.Stream;

/**
 * One HTTP request of the game's before its login, taken apart by hand. {@link Report} treats its values as it
 * treats the login's: they feed digests and formats, and none is ever written.
 *
 * @param target  what the request line asks for
 * @param version what the request line ends with
 * @param headers names and values as they came, in their order
 */
record Request(String method, String target, String version, List<Json.Entry> headers, byte[] body) {
    static final String LINE = "line";
    static final String QUERY = "query";
    static final String HEADER = "header";
    static final String BODY = "body";
    /** The two requests of a join. */
    static final String STATUS = "GET /v1/join";
    static final String OFFER = "POST /v1/join/…";

    private static final Set<String> METHODS = Set.of("GET", "POST", "PUT", "HEAD", "OPTIONS", "PATCH", "DELETE", "CONNECT");
    private static final Set<String> SEGMENTS = Set.of("", "v1", "join");
    private static final int LONGEST = 6;

    /** The parts of the lines in an offer (RFC 8866, 8839 and 8122), by their places. */
    private static final Map<String, List<String>> PLACES = Map.of(
        "o", List.of("user", "session", "version", "network", "kind", "address"),
        "c", List.of("network", "kind", "address"),
        "t", List.of("start", "stop"),
        "m", List.of("media", "port", "protocol", "format"),
        "a group", List.of("kind", "of"),
        "a fingerprint", List.of("hash", "digest"),
        "a candidate", List.of("foundation", "component", "transport", "priority", "address", "port", "typ", "type"));

    /** Names that say nothing of anybody, also where a value has the same word in it ("host", "upgrade"). */
    private static final Set<String> KNOWN = Stream.of(
        Stream.of("method", "protocol").map(name -> "line " + name),
        Stream.of("id", "version", "protocol", "platform").map(name -> "query " + name),
        Stream.of("host", "user-agent", "accept", "accept-language", "accept-encoding", "connection", "keep-alive", "upgrade",
            "http2-settings", "content-type", "content-length", "transfer-encoding", "te", "expect", "origin", "referer", "cookie",
            "authorization", "cache-control", "pragma").map(name -> "header " + name),
        PLACES.entrySet().stream().flatMap(line -> line.getValue().stream().map(place -> "body " + line.getKey() + "." + place)),
        Stream.of("raddr", "rport", "tcptype", "generation", "ufrag", "network-id", "network-cost").map(name -> "body a candidate." + name),
        Stream.of("v", "o", "s", "t", "c", "m", "a group", "a candidate", "a fingerprint", "a identity", "a ice-ufrag", "a ice-pwd",
            "a ice-options", "a setup", "a mid", "a sctp-port", "a max-message-size", "a end-of-candidates", "a msid-semantic",
            "a extmap-allow-mixed", "a sendrecv", "a identity.idp", "a identity.idp.domain", "a identity.idp.protocol",
            "a identity.assertion", "a identity.assertion.fingerprints", "a identity.assertion.token").map(name -> "body " + name))
        .flatMap(names -> names).collect(Collectors.toUnmodifiableSet());

    /** What each PC, network or connection has of its own. Our own aren't kept either, not even as a digest. */
    private static final Set<String> OWN = Stream.concat(
        Stream.of("line path 3", "query id", "header host", "header content-length", "body o.session", "body o.address", "body c.address",
            "body m.port", "body a ice-ufrag", "body a ice-pwd", "body a fingerprint.digest", "body a identity.assertion.fingerprints.signature"),
        Stream.of("foundation", "priority", "address", "port", "raddr", "rport", "ufrag", "network-id").map(name -> "body a candidate." + name))
        .collect(Collectors.toUnmodifiableSet());

    /** Whether each has a value of its own there, or somewhere inside, so that a difference says nothing. */
    static boolean own(final String part, final String path) {
        final String field = part + " " + path;
        return OWN.stream().anyMatch(own -> own.equals(field) || own.startsWith(field + "."));
    }

    /** Whether it's Microsoft's token inside the offer: the rig has only a made-up one to compare it with. */
    static boolean issued(final String part, final String path) {
        return part.equals(BODY) && path.startsWith("a identity.assertion.token");
    }

    static Set<String> known(final String part) {
        final String before = part + " ";
        return KNOWN.stream().filter(name -> name.startsWith(before)).map(name -> name.substring(before.length())).collect(Collectors.toSet());
    }

    /** What kind of request it is, in words of this program's: the method and the shape of the path. */
    String kind() {
        final List<String> path = this.path();
        return (METHODS.contains(this.method) ? this.method : "Another method") + " " + (path.size() > LONGEST ? "a longer path"
            : path.stream().map(segment -> "/" + (SEGMENTS.contains(segment) ? segment : "…")).collect(Collectors.joining()));
    }

    private List<String> path() {
        final int query = this.target.indexOf('?');
        final String path = query < 0 ? this.target : this.target.substring(0, query);
        return List.of((path.startsWith("/") ? path.substring(1) : path).split("/", -1));
    }

    /** Each part with its fields. A header's name counts in lower case, as every server reads it. */
    Map<String, Json> parts() {
        final Map<String, Json> parts = new LinkedHashMap<>();
        final List<Json.Entry> line = new ArrayList<>();
        line.add(field("method", this.method));
        int number = 0;
        for (final String segment : this.path()) {
            line.add(field("path " + ++number, segment));
        }
        line.add(field("protocol", this.version));
        parts.put(LINE, object(line));
        parts.put(QUERY, object(this.query()));
        parts.put(HEADER, object(this.headers.stream().map(header -> new Json.Entry(header.name().toLowerCase(Locale.ROOT), header.value())).toList()));
        parts.put(BODY, object(this.offer()));
        return parts;
    }

    /** The names of a part as they were written, in their order. One that comes several times in a row counts once. */
    List<String> names(final String part) {
        final List<String> names = new ArrayList<>();
        for (final Json.Entry entry : part.equals(HEADER) ? this.headers : this.parts().get(part).entries()) {
            if (names.isEmpty() || !names.get(names.size() - 1).equals(entry.name())) {
                names.add(entry.name());
            }
        }
        return names;
    }

    private List<Json.Entry> query() {
        final List<Json.Entry> query = new ArrayList<>();
        final int from = this.target.indexOf('?');
        if (from >= 0) {
            for (final String pair : this.target.substring(from + 1).split("&")) {
                final int end = pair.indexOf('=');
                query.add(end < 0 ? field(decoded(pair), "") : field(decoded(pair.substring(0, end)), decoded(pair.substring(end + 1))));
            }
        }
        return query;
    }

    private static String decoded(final String text) {
        try {
            return URLDecoder.decode(text, StandardCharsets.UTF_8);
        } catch (final IllegalArgumentException e) {
            return text;
        }
    }

    /** The lines of the offer for the connection (SDP): "a ice-ufrag" is the line "a=ice-ufrag:…". */
    private List<Json.Entry> offer() {
        final String text = new String(this.body, StandardCharsets.UTF_8);
        if (text.isEmpty()) {
            return List.of();
        }
        if (!text.startsWith("v=")) {
            return List.of(field("no offer", text));
        }
        final List<Json.Entry> lines = new ArrayList<>();
        for (final String line : text.split("\r\n|\n")) {
            if (line.length() < 2 || line.charAt(1) != '=') {
                lines.add(field("no line of an offer", line));
                continue;
            }
            final String value = line.substring(2);
            final int end = value.indexOf(':');
            if (line.charAt(0) != 'a') {
                lines.add(placed(line.substring(0, 1), value));
            } else {
                lines.add(placed("a " + (end < 0 ? value : value.substring(0, end)), end < 0 ? "" : value.substring(end + 1)));
            }
        }
        return lines;
    }

    private static Json.Entry placed(final String name, final String value) {
        if (name.equals("a identity")) {
            return new Json.Entry(name, identity(value));
        }
        final List<String> places = PLACES.get(name);
        if (places == null) {
            return field(name, value);
        }
        final String[] words = value.split(" ");
        final List<Json.Entry> fields = new ArrayList<>();
        for (int at = 0; at < words.length; at++) {
            if (at < places.size()) {
                fields.add(field(places.get(at), words[at]));
            } else if (name.equals("a candidate") && at + 1 < words.length) { // what follows there comes in pairs
                fields.add(field(words[at], words[++at]));
            } else {
                fields.add(field("more", words[at]));
            }
        }
        return new Json.Entry(name, object(fields));
    }

    /** Who offers: JSON in base64, in it an assertion that is JSON as text, and in that two tokens. */
    private static Json identity(final String value) {
        try {
            final Json identity = Json.object(new String(Base64.getDecoder().decode(value.strip()), StandardCharsets.UTF_8));
            final List<Json.Entry> fields = new ArrayList<>();
            for (final Json.Entry entry : identity.entries()) {
                fields.add(entry.name().equals("assertion") && entry.value().kind() == Json.Kind.STRING
                    ? new Json.Entry(entry.name(), assertion(entry.value())) : entry);
            }
            return object(fields);
        } catch (final IllegalArgumentException | Fault.Broken e) {
            return string(value);
        }
    }

    private static Json assertion(final Json text) {
        final List<Json.Entry> fields = new ArrayList<>();
        try {
            for (final Json.Entry entry : Json.object(text.text()).entries()) {
                fields.add(new Json.Entry(entry.name(), entry.value().kind() == Json.Kind.STRING ? token(entry.value()) : entry.value()));
            }
        } catch (final Fault.Broken e) {
            return text;
        }
        return object(fields);
    }

    /** A token's header and claims, or a signature's header where it has nothing in its middle. */
    private static Json token(final Json compact) {
        final String[] parts = compact.text().split("\\.", -1);
        try {
            if (parts.length == 3 && parts[1].isEmpty()) {
                return object(List.of(new Json.Entry("header", Json.object(new String(Base64.getUrlDecoder().decode(parts[0]), StandardCharsets.UTF_8))),
                    field("signature", parts[2])));
            }
            final Login.Token token = Login.Token.read(compact.text());
            return object(List.of(new Json.Entry("header", token.header()), new Json.Entry("claims", token.claims())));
        } catch (final IllegalArgumentException | Fault.Broken e) {
            return compact;
        }
    }

    static Json.Entry field(final String name, final String value) {
        return new Json.Entry(name, string(value));
    }

    private static Json string(final String text) {
        return new Json(Json.Kind.STRING, text, List.of());
    }

    private static Json object(final List<Json.Entry> entries) {
        return new Json(Json.Kind.OBJECT, "", entries);
    }

    /** Each value in it, wherever it stands. */
    List<Json> values() {
        final List<Json> values = new ArrayList<>();
        this.parts().values().forEach(part -> part.leaves(values::add));
        return values;
    }

    @Override
    public String toString() {
        return "a request";
    }
}
