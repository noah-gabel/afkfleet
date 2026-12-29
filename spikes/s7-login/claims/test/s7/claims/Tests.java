package s7.claims;

import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.nio.ByteBuffer;
import java.nio.ByteOrder;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.time.Instant;
import java.util.Base64;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.Objects;
import java.util.Set;
import java.util.concurrent.atomic.AtomicInteger;
import org.cloudburstmc.netty.util.nethernet.Identity;

/** The reducer's tests. The image's build runs them (Dockerfile) and fails with them. */
public final class Tests {
    private interface Test {
        void run() throws Exception;
    }

    private static final Map<String, Test> ALL = new LinkedHashMap<>();
    private static final String MARK = "S7MARK";

    private static final String OURS = """
        {"logins": 2, "shown": {"GameVersion": "1.26.70", "ServerAddress": "listener:19132"},
         "client": {
          "GameVersion": {"types": ["string"], "formats": ["a dotted version of 3 parts"], "digest": "%1$s"},
          "ServerAddress": {"types": ["string"], "formats": ["a host and a port, no scheme"], "digest": "0"},
          "ArmSize": {"types": ["string"], "formats": ["text of one word, up to 16 characters"], "digest": "%2$s"},
          "GuiScale": {"types": ["number"], "formats": ["a whole number, -20 to -1"], "digest": "0"},
          "DeviceId": {"types": ["string"], "formats": ["hex, lower case, as long as a uuid without its dashes, 17 to 64 characters"], "digest": "0"},
          "SkinId": {"types": ["string"], "formats": ["a uuid, version 4"]},
          "Drawn": {"types": ["number"], "formats": ["a whole number, 0 to 20"]},
          "CapeId": {"types": ["string"], "formats": ["empty"], "digest": "0"},
          "PremiumSkin": {"types": ["boolean"], "formats": ["true or false"], "digest": "%3$s"},
          "TrustedSkin": {"types": ["boolean"], "formats": ["true or false"], "digest": "%3$s"},
          "Typed": {"types": ["boolean"], "formats": ["true or false"], "digest": "%3$s"}}}
        """;

    public static void main(final String[] args) throws Exception {
        shapes();
        reading();
        reports();
        requests();
        ways();
        places();
        int failed = 0;
        for (final Map.Entry<String, Test> test : ALL.entrySet()) {
            try {
                test.getValue().run();
                System.out.println("ok    " + test.getKey());
            } catch (final Exception | AssertionError e) {
                failed++;
                System.out.println("FAIL  " + test.getKey() + ": " + (e instanceof Fault.Broken broken ? broken.fault : e));
            }
        }
        System.out.println(ALL.size() + " tests, " + failed + " failed");
        System.exit(failed == 0 ? 0 : 1);
    }

    private static void shapes() {
        final Map<String, String> strings = new LinkedHashMap<>();
        strings.put("", "empty");
        strings.put("c18e65aa-7b21-4637-9b63-8ad63622ef01", "a uuid, version 4");
        strings.put("c18e65aa-7b21-3637-9b63-8ad63622ef01", "a uuid, version 3");
        strings.put("c18e65aa-7b21-4637-9b63-8ad63622ef01_Alex", "a uuid, version 4, and more text behind it");
        strings.put("{c18e65aa-7b21-4637-9b63-8ad63622ef01}", "a uuid, version 4, in braces");
        strings.put("c18e65aa7b2146379b638ad63622ef01", "hex, lower case, as long as a uuid without its dashes, 17 to 64 characters");
        strings.put("0123ABCD89AB", "hex, upper case, up to 16 characters");
        strings.put("2535477777777777", "decimal digits, up to 16 characters");
        strings.put("-5", "decimal digits, negative, up to 16 characters");
        strings.put("-", "text of one word, up to 16 characters");
        strings.put("en_US", "a locale, with _");
        strings.put("de-DE", "a locale, with -");
        strings.put("1.26.70", "a dotted version of 3 parts");
        strings.put("#0", "a colour, # and hex digits");
        strings.put("http://127.0.0.1:19132:19132", "an address with a scheme (http), the same port twice");
        strings.put("https://mc.example.com:19132", "an address with a scheme (https), a port");
        strings.put("https://mc.example.com/a", "an address with a scheme (https), no port, a path");
        strings.put("nethernet://1:2:3", "an address with a scheme (another one), several ports");
        strings.put("mc.example.com:19132", "a host and a port, no scheme");
        strings.put("2026-12-28T10:00:00Z", "a date and a time");
        strings.put("{\"chain\":[\"..\"]}\n", "JSON as text, 17 to 64 characters");
        strings.put("{not json}", "text of several words, up to 16 characters");
        strings.put("afkfleet bot", "text of several words, up to 16 characters");
        strings.put("wide", "text of one word, up to 16 characters");
        strings.put("Steve123", "text of one word, up to 16 characters");
        strings.put("application/json", "text of one word, up to 16 characters");
        strings.put(base64("{\"geometry\":{}}"), "base64 with JSON inside, 17 to 64 characters");
        // An engine's version in base64 ends in "=" or doesn't, by its length alone.
        strings.put(base64("0.0.0"), "base64 with a dotted version of 3 parts inside, up to 16 characters");
        strings.put(base64("1.14.0"), "base64 with a dotted version of 3 parts inside, up to 16 characters");
        strings.put(base64("1.26.70.1"), "base64 with a dotted version of 4 parts inside, up to 16 characters");
        strings.put(base64("1.100.100.100.1"), "base64 with a dotted version of 5 parts inside, 17 to 64 characters");
        strings.put(base64("Steve."), "text of one word, up to 16 characters");
        strings.put(base64("123"), "text of one word, up to 16 characters"); // digits, and no version
        strings.put("Steve12.", "text of one word, up to 16 characters");
        strings.put(base64("Steve"), "base64 with text inside, up to 16 characters");
        strings.put(Base64.getEncoder().encodeToString(new byte[16384]), "base64 with bytes inside, more than 1000 characters");
        strings.put("eyJhIjoxfQ.eyJiIjoyfQ.xx", "a token of three parts, 17 to 64 characters");
        strings.forEach((text, shape) -> ALL.put("the shape of a string: " + shape + " (" + ALL.size() + ")", () -> same(shape, Shape.text(text))));

        final Map<String, String> others = new LinkedHashMap<>();
        others.put("0", "a whole number, 0 to 20");
        others.put("20", "a whole number, 0 to 20");
        others.put("21", "a whole number, 21 to 1000");
        others.put("1001", "a whole number over 1000");
        others.put("-1", "a whole number, -20 to -1");
        others.put("-21", "a whole number below -20");
        others.put("1766923200", "a whole number, like a time in seconds");
        others.put("1766923200000", "a whole number, like a time in milliseconds");
        others.put("-9223372036854775808", "a whole number beyond 32 bits");
        others.put("99999999999999999999", "a whole number beyond 64 bits");
        others.put("0.5", "a number with a fraction or an exponent");
        others.put("1" + "0".repeat(60), "a number, very long");
        others.put("true", "true or false");
        others.put("null", "nothing");
        others.put("[]", "empty");
        others.put("[1,2]", "1 to 10 entries");
        others.put("[1,2,3,4,5,6,7,8,9,10,11]", "more than 10 entries");
        others.put("{}", "empty");
        others.put("{\"a\":1}", "names with values");
        others.forEach((json, shape) -> ALL.put("the shape of " + (json.length() > 30 ? "a long number" : json), () -> same(shape, Shape.of(Json.read(json)))));
    }

    private static void reading() {
        ALL.put("a login is taken apart", () -> {
            final Login login = Login.read(packet(2259, envelope("{\"xid\":\"1\"}"), token("{\"A\":{\"B\":1}}"), 0));
            same(2259, login.protocol());
            same(false, login.more());
            same("1", login.player().claims().string("xid"));
            same("1", login.client().claims().get("A").get("B").text());
        });
        ALL.put("something behind the two parts is said and not read", () ->
            same(true, Login.read(packet(2259, envelope("{}"), token("{}"), 3)).more()));
        ALL.put("a login cut short", () -> {
            final byte[] whole = packet(2259, envelope("{}"), token("{}"), 0);
            for (int length = 0; length < whole.length; length++) {
                final byte[] cut = java.util.Arrays.copyOf(whole, length);
                fault(Fault.LENGTHS, () -> Login.read(cut));
            }
        });
        ALL.put("a part that says it's longer than the login", () -> {
            final byte[] packet = packet(2259, envelope("{}"), token("{}"), 0);
            ByteBuffer.wrap(packet).order(ByteOrder.LITTLE_ENDIAN).putInt(first(packet), Integer.MAX_VALUE);
            fault(Fault.LENGTHS, () -> Login.read(packet));
        });
        ALL.put("a part of less than nothing", () -> {
            final byte[] packet = packet(2259, envelope("{}"), token("{}"), 0);
            ByteBuffer.wrap(packet).order(ByteOrder.LITTLE_ENDIAN).putInt(first(packet), -1);
            fault(Fault.LENGTHS, () -> Login.read(packet));
        });
        ALL.put("client data that isn't a token", () -> {
            for (final String none : List.of("", "x", "a.b", "a.b.c.d", "!!.!!.x", "_w._w.x")) {
                fault(Fault.TOKEN, () -> Login.read(packet(1, envelope("{}"), none, 0)));
            }
        });
        ALL.put("claims that aren't an object", () -> {
            for (final String none : List.of("[]", "1", "\"x\"", "{", "{\"a\":1}x", "{a:1}", "{\"a\":NaN}", "{\"a\":" + "[".repeat(40) + "]".repeat(40) + "}")) {
                fault(Fault.CLAIMS, () -> Login.read(packet(1, envelope("{}"), token(none), 0)));
            }
        });
        ALL.put("an envelope that isn't an object", () -> {
            for (final String none : List.of("", "[]", "x", "{\"a\":")) {
                fault(Fault.ENVELOPE, () -> Login.read(packet(1, none, token("{}"), 0)));
            }
        });
        ALL.put("a name given twice is kept twice", () -> same(2, Json.read("{\"a\":1,\"a\":2}").entries().size()));
        ALL.put("a chain is found in the certificate, and right in the envelope", () -> {
            final String inside = "{\"chain\":[\"" + token("{\"a\":1}") + "\",\"..\",3]}";
            same(1, Login.read(packet(1, "{\"Certificate\":" + quoted(inside) + "}", token("{}"), 0)).chain().size());
            same(1, Login.read(packet(1, inside, token("{}"), 0)).chain().size());
            same(0, Login.read(packet(1, "{\"Certificate\":\"no\"}", token("{}"), 0)).chain().size());
        });
        ALL.put("no fault carries words, a cause or a stack", () -> {
            try {
                Json.read("{\"" + MARK + "\":");
                throw new AssertionError("it was read");
            } catch (final Fault.Broken e) {
                same(null, e.getMessage());
                same(null, e.getCause());
                same(0, e.getStackTrace().length);
            }
        });
        ALL.put("neither a login nor a value says itself", () -> {
            final Login login = Login.read(packet(1, envelope("{}"), token("{\"a\":\"" + MARK + "\"}"), 0));
            same("a login", login.toString());
            hasnt(login.client().toString(), MARK);
        });
    }

    private static void reports() {
        ALL.put("missing, extra, same, different, its own and random", () -> {
            final String report = report("{\"GameVersion\":\"1.26.70\",\"ArmSize\":\"wide\",\"GuiScale\":0,\"DeviceId\":\"" + "ab12".repeat(8) + "\",\"SkinId\":\"x\",\"Drawn\":3,\"New\":{\"In\":[{\"Deep\":true},{\"Deep\":\"no\"}]}}");
            row(report, "GameVersion", "same");
            has(report, "- **Order:** the game's claims stand in another order than the alphabet's, ours in another order than the alphabet's.\n");
            row(report, "ArmSize", "same");
            row(report, "GuiScale", "different");
            row(report, "DeviceId", "its own");
            row(report, "SkinId", "its own");
            row(report, "Drawn", "ours is random");
            row(report, "CapeId", "missing");
            row(report, "ServerAddress", "missing");
            row(report, "New", "extra");
            has(report, "| New.In[].Deep | extra | boolean or string | text of one word, up to 16 characters; or true or false |  |\n");
            has(report, "- **Missing** (ours has it, the game doesn't): CapeId, PremiumSkin, ServerAddress, TrustedSkin, Typed\n");
            has(report, "- **Extra** (the game has it, ours doesn't): New, New.In, New.In[], New.In[].Deep\n");
            has(report, "- **Different value:** GuiScale\n");
            has(report, "- **Another type or format:** GuiScale, SkinId\n");
            has(report, "| GuiScale | different | number | a whole number, 0 to 20 | number: a whole number, -20 to -1 |\n");
        });
        ALL.put("where a claim has two values, the report names it: different tells the value too", () -> {
            final String report = report("{\"ArmSize\":\"slim\",\"PremiumSkin\":true,\"TrustedSkin\":false,\"Typed\":\"no\",\"GuiScale\":0,\"New\":true}");
            row(report, "PremiumSkin", "different");
            row(report, "TrustedSkin", "same");
            row(report, "Typed", "different");
            has(report, "- **\"Same\" and \"different\" both tell the value,** as there are only two: ArmSize, PremiumSkin, TrustedSkin\n");
            has(report.substring(0, report.indexOf("## 1.")), "\"different\" tells the value as well");
            hasnt(report("{\"GuiScale\":0}"), "both tell the value");
        });
        ALL.put("the report's head says what the last look and the names don't cover", () -> {
            final String head = report("{}");
            has(head, "strike it in both");
            has(head, "a second net");
            has(head, "under 6 characters");
            has(head, "Another person's player name");
        });
        ALL.put("the two values are shown, and no other", () -> {
            final StringBuilder claims = new StringBuilder("{\"GameVersion\":\"1.26." + MARK + "V\",\"ServerAddress\":\"http://" + MARK + "A:1:1\"");
            for (final String name : List.of("ArmSize", "DeviceId", "New")) {
                claims.append(",\"").append(name).append("\":\"").append(MARK).append(name).append('"');
            }
            claims.append(",\"Deep\":{\"GameVersion\":\"").append(MARK).append("inside\"},\"Many\":[\"").append(MARK).append("1\",\"").append(MARK).append("2\"]}");
            final String report = report(claims.toString());
            has(report, "| GameVersion | `1.26." + MARK + "V` | `1.26.70` |\n");
            has(report, "| ServerAddress | `http://" + MARK + "A:1:1` | `listener:19132` |\n");
            same(2, report.split(MARK, -1).length - 1);
        });
        ALL.put("a value that is no version isn't shown", () -> {
            has(report("{\"GameVersion\":\"" + MARK + " | `x`\"}"), "| GameVersion | not shown, as it has signs that neither a version nor an address has |");
            has(report("{\"GameVersion\":[\"" + MARK + "\"]}"), "| GameVersion | not a string: array |");
            hasnt(report("{\"GameVersion\":[\"" + MARK + "\"]}"), MARK);
        });
        ALL.put("a name that is somebody's isn't written", () -> {
            final String report = report("{\"Friends\":{\"" + MARK + "Player7\":1,\"2535477777777777\":2,\"c18e65aa-7b21-4637-9b63-8ad63622ef01\":3,\"a|b\\n#\":4,\"Player\":5},\"ThirdPartyName\":\"" + MARK + "Player7\",\"Said\":\"by Player\"}");
            hasnt(report, MARK);
            hasnt(report, "25354");
            hasnt(report, "c18e65aa");
            hasnt(report, "a|b");
            hasnt(report, "Friends.Player ");
            has(report, "| Friends.(a name not shown: decimal digits, up to 16 characters) | extra |");
        });
        ALL.put("the tokens' values aren't shown, and Microsoft's aren't compared", () -> {
            final String claims = "{\"xid\":\"" + MARK + "1\",\"xname\":\"" + MARK + "2\",\"exp\":1766923200,\"new\":{\"" + "deep\":\"" + MARK + "3\"}}";
            final String report = Report.of(Login.read(packet(1, envelope(claims), token("{}"), 0)), Way.of("one", "two"), Ours.of(OURS.formatted("0", "0", "0")));
            hasnt(report, MARK);
            has(report, "| xname | not compared | string | text of one word, up to 16 characters |  |\n");
            has(report, "| new.deep | not compared | string |");
            has(report, "| exp | not compared | number | a whole number, like a time in seconds |  |\n");
            has(report, "1. one\n2. two\n");
        });
        ALL.put("the last look stops a report with a value in it", () -> {
            final Login login = Login.read(packet(1, envelope("{\"xname\":\"Marked Player7\"}"), token("{\"GameVersion\":\"1.26.70\",\"Same\":\"1.26.70\",\"Model\":\"" + MARK + "\"}"), 0));
            Report.of(login, Way.of(), Ours.of("{}"));
            fault(Fault.VALUE, () -> Report.of(login, Way.of("and " + MARK.toLowerCase(java.util.Locale.ROOT)), Ours.of("{}")));
            fault(Fault.VALUE, () -> Report.of(login, Way.of("by Marked Player7"), Ours.of("{}")));
        });
        ALL.put("a huge claim is no longer than its class", () -> {
            final String report = report("{\"Huge\":\"" + MARK.repeat(500_000) + "!\"}");
            hasnt(report, MARK);
            has(report, "| Huge | extra | string | text of one word, more than 1000 characters |  |\n");
        });
        ALL.put("claims in the alphabet's order are said to be", () -> has(report("{\"A\":1,\"B\":2,\"b\":3}"), "- **Order:** the game's claims stand in the alphabet's order, ours in another"));
        ALL.put("without a baseline it says so", () -> has(Report.of(Login.read(packet(1, envelope("{}"), token("{\"A\":1}"), 0)), Way.of(), Ours.of("{}")), "There was no login of our translator's to compare with"));
    }

    private static final String OFFER = String.join("\r\n", "v=0", "o=rtc 123456789 0 IN IP4 192.0.2.10", "s=-", "t=0 0", "a=group:BUNDLE 0",
        "a=identity:" + base64("{\"idp\":{\"domain\":\"https://" + MARK + ".example.com/\",\"protocol\":\"default\"},\"assertion\":"
            + quoted("{\"token\":\"" + token("{\"xname\":\"" + MARK + "Player7\"}") + "\",\"fingerprints\":\"" + base64Url("{\"alg\":\"ES384\"}") + ".." + MARK + "\"}") + "}"),
        "m=application 50000 UDP/DTLS/SCTP webrtc-datachannel", "c=IN IP4 192.0.2.10", "a=ice-ufrag:" + MARK + "u", "a=ice-pwd:" + MARK + "p",
        "a=fingerprint:sha-256 AB:CD:EF:" + MARK, "a=candidate:1 1 UDP 2122260223 192.0.2.10 50000 typ host generation 0", "a=candidate:2 1 UDP 1 192.0.2.11 50001 typ host",
        "a=sendrecv", "");

    private static Request asked(final String method, final String target, final String body, final String... headers) {
        final List<Json.Entry> all = new java.util.ArrayList<>();
        for (int at = 0; at < headers.length; at += 2) {
            all.add(Request.field(headers[at], headers[at + 1]));
        }
        return new Request(method, target, "HTTP/1.1", all, body.getBytes(StandardCharsets.UTF_8));
    }

    /** A report with these requests before the login. */
    private static String report(final String ours, final Request... requests) throws Exception {
        final Map<String, Way.Asked> asked = new LinkedHashMap<>();
        for (final Request request : requests) {
            asked.merge(request.kind(), Way.Asked.after(null, request), (before, now) -> Way.Asked.after(before, request));
        }
        return Report.of(Login.read(packet(2259, envelope("{}"), token("{}"), 0)), new Way(List.of(), List.copyOf(asked.values())), Ours.of(ours));
    }

    private static String claim(final String format, final String digest) {
        return "{\"types\":[\"string\"],\"formats\":[\"" + format + "\"]" + (digest == null ? "" : ",\"digest\":\"" + digest + "\"") + "}";
    }

    private static void requests() {
        ALL.put("a request's kind is the method and the shape of its path", () -> {
            same("GET /v1/join", asked("GET", "/v1/join?id=1", "").kind());
            same("POST /v1/join/…", asked("POST", "/v1/join/" + MARK, "").kind());
            same("Another method /…/v1", asked(MARK, "/" + MARK + "/v1", "").kind());
            same("GET a longer path", asked("GET", "/a/b/c/d/e/f/g/h", "").kind());
            same("OPTIONS /…", asked("OPTIONS", "*", "").kind());
            same("GET /", asked("GET", "/?" + MARK, "").kind());
        });
        ALL.put("an offer is taken apart by its places", () -> {
            final Json body = asked("POST", "/v1/join/1", OFFER).parts().get(Request.BODY);
            same("rtc", body.get("o").string("user"));
            same("192.0.2.10", body.get("c").string("address"));
            same("webrtc-datachannel", body.get("m").string("format"));
            same("host", body.get("a candidate").string("type"));
            same("0", body.get("a candidate").string("generation"));
            same("", body.string("a sendrecv"));
            same("https://" + MARK + ".example.com/", body.get("a identity").get("idp").string("domain"));
            same(MARK + "Player7", body.get("a identity").get("assertion").get("token").get("claims").string("xname"));
            same("ES384", body.get("a identity").get("assertion").get("fingerprints").get("header").string("alg"));
            same(MARK, body.get("a identity").get("assertion").get("fingerprints").string("signature"));
        });
        ALL.put("a body that is no offer, and lines that are none of one", () -> {
            same("{\"a\":1}", asked("POST", "/v1/join/1", "{\"a\":1}").parts().get(Request.BODY).string("no offer"));
            same("x", asked("POST", "/v1/join/1", "v=0\nx\n").parts().get(Request.BODY).string("no line of an offer"));
            for (final String none : List.of("!", base64("no"), base64("{\"assertion\":\"no\"}"), base64("{\"assertion\":\"{\\\"token\\\":\\\"a.b.c\\\"}\"}"))) {
                asked("POST", "/v1/join/1", "v=0\na=identity:" + none + "\na=identity\na=candidate:\nm=\no=\n").parts();
            }
            asked("GET", "/v1/join?&=&%zz=%&a", "").parts();
        });
        ALL.put("a request's names stand in their order and as they were written", () -> {
            final Request request = asked("POST", "/v1/join/1?B=1&a=2", OFFER, "Host", "x", "USER-agent", "y", "X-New", "1", "X-New", "2", "Accept", "z");
            same(List.of("Host", "USER-agent", "X-New", "Accept"), request.names(Request.HEADER));
            same(List.of("B", "a"), request.names(Request.QUERY));
            same(List.of("v", "o", "s", "t", "a group", "a identity", "m", "c", "a ice-ufrag", "a ice-pwd", "a fingerprint", "a candidate", "a sendrecv"), request.names(Request.BODY));
        });
        ALL.put("no value of a request is in the report", () -> {
            final String report = report("{}", asked("GET", "/v1/join?version=1.26." + MARK + "&protocol=2259&platform=77777&id=1234567890123456789&other=" + MARK, "", "Host", MARK + ":19132", "User-Agent", MARK + "/1.0", "Connection", "Keep-Alive", "Keep-Alive", MARK),
                asked("POST", "/v1/join/1234567890123456789", OFFER, "Host", "192.0.2.10:19132", "Content-Type", "application/sdp"));
            for (final String value : List.of(MARK, "1.26.", "2259 ", "77777", "1234567890", "192.0.2", "application/", "50000", "webrtc-", "sha-256", "2122260223", "AB:CD")) {
                hasnt(report.substring(report.indexOf("## 4."), report.indexOf("## 5.")), value);
            }
            has(report, "### `GET /v1/join`: is the server there?\n");
            has(report, "- **Headers, as the game writes them:** `Host`, `User-Agent`, `Connection`, `Keep-Alive`\n");
            has(report, "| header host | extra | string | a host and a port, no scheme |  |\n");
            has(report, "| line path 3 | extra | string | decimal digits, 17 to 64 characters |  |\n");
            has(report, "| body a candidate.type | extra | string |");
            has(report, "| body a identity.assertion.token.claims.xname | not compared | string |");
        });
        ALL.put("a header's name that is somebody's isn't written", () -> {
            final String report = report("{}", asked("GET", "/v1/join?Marked7=1", "", "Host", "x", "X-Name", "Marked7", "Marked7", "1", "X-2535477777777777", "1", MARK + "|`", "1"));
            hasnt(report, "Marked7");
            hasnt(report, "25354");
            hasnt(report, MARK);
        });
        ALL.put("a request beside our translator's", () -> {
            final String ours = "{\"logins\":2,\"requests\":{\"GET /v1/join\":{\"names\":{\"line\":[\"method\"],\"query\":[\"id\"],\"header\":[\"Host\",\"User-Agent\",\"Upgrade\"],\"body\":[]},"
                + "\"line\":{\"method\":" + claim("text of one word, up to 16 characters", digest("\"GET\"")) + "},"
                + "\"query\":{\"id\":" + claim("decimal digits, 17 to 64 characters", null) + "},"
                + "\"header\":{\"host\":" + claim("a host and a port, no scheme", null) + ",\"user-agent\":" + claim("text of one word, 17 to 64 characters", "0") + ",\"upgrade\":" + claim("text of one word, up to 16 characters", "0") + ",\"drawn\":" + claim("empty", null) + "},"
                + "\"body\":{}},\"POST /v1/join/…\":{\"names\":{\"line\":[],\"query\":[],\"header\":[],\"body\":[]},\"line\":{},\"query\":{},\"header\":{},\"body\":{}}}}";
            final String report = report(ours, asked("GET", "/v1/join?version=1&id=1234567890123456789", "", "user-agent", "a", "Host", "a:1", "Drawn", ""),
                asked("GET", "/v1/join?version=1&id=1234567890123456780", "", "user-agent", "a", "Host", "a:1", "Drawn", ""));
            row(report, "line method", "same");
            row(report, "query version", "extra");
            row(report, "query id", "its own");
            row(report, "header host", "its own");
            row(report, "header user-agent", "different");
            row(report, "header upgrade", "missing");
            row(report, "header drawn", "ours is random");
            has(report, "It came 2 times, each time with the same names.\n");
            has(report, "- **Headers, as the game writes them:** `user-agent`, `Host`, `Drawn`\n- **Headers, as ours writes them:** `Host`, `User-Agent`, `Upgrade`\n");
            has(report, "- **Missing** (ours has it, the game doesn't): header upgrade\n");
            has(report, "### `POST /v1/join/…`\n\n**The game sent no such request.** Our translator does.\n");
        });
        ALL.put("requests with other names each time are said to be", () ->
            has(report("{}", asked("GET", "/v1/join?id=1", ""), asked("GET", "/v1/join", "")), "It came 2 times, **not each time with the same names**; this is the last one.\n"));
        ALL.put("the last look sees a request's values too", () -> {
            final Login login = Login.read(packet(1, envelope("{}"), token("{}"), 0));
            final List<Way.Asked> asked = List.of(Way.Asked.after(null, asked("GET", "/v1/join", "", "User-Agent", MARK + "/1.0", "Connection", "Keep-Alive", "Keep-Alive", "5")));
            Report.of(login, new Way(List.of(), asked), Ours.of("{}"));
            fault(Fault.VALUE, () -> Report.of(login, new Way(List.of("by " + MARK + "/1.0"), asked), Ours.of("{}")));
        });
        ALL.put("a request doesn't say itself", () -> hasnt(asked("GET", "/" + MARK, MARK, "a", MARK).toString(), MARK));
        ALL.put("what a connection has of its own is known, also around it", () -> {
            same(true, Request.own(Request.BODY, "a candidate.address"));
            same(true, Request.own(Request.BODY, "a candidate"));
            same(true, Request.own(Request.BODY, "c"));
            same(false, Request.own(Request.BODY, "o.user"));
            same(false, Request.own(Request.HEADER, "user-agent"));
            same(true, Request.issued(Request.BODY, "a identity.assertion.token.claims.xid"));
            same(false, Request.issued(Request.BODY, "a identity.idp.domain"));
        });
    }

    private static void ways() {
        ALL.put("the steps stand in their order, and one that repeats the last stands once", () -> {
            final Steps steps = new Steps();
            for (final String step : List.of("a", "a", "b", "a", "a", "c")) {
                steps.add(step);
            }
            same(List.of("a", "b", "a", "c"), steps.all());
        });
        ALL.put("a list of steps that would never end keeps its beginning and its end", () -> {
            final Steps steps = new Steps();
            for (int at = 0; at < 100_000; at++) {
                steps.add("step " + at);
            }
            final List<String> all = steps.all();
            same(61, all.size());
            same("step 0", all.get(0));
            same("step 39", all.get(39));
            same("(99940 steps more, left out here.)", all.get(40));
            same("step 99980", all.get(41));
            same("step 99999", all.get(60));
        });
        ALL.put("up to the limit no step is left out", () -> {
            final Steps steps = new Steps();
            for (int at = 0; at < 60; at++) {
                steps.add("step " + at);
            }
            same(60, steps.all().size());
            same("step 59", steps.all().get(59));
        });
        ALL.put("a token that is refused for its times is told from any other", () -> {
            final long now = Instant.now().getEpochSecond();
            same("read, 0", trusted("{\"exp\":" + (now + 600) + ",\"nbf\":" + (now - 600) + "}"));
            same("refused, 1", trusted("{\"exp\":" + (now - 600) + "}"));
            same("refused, 1", trusted("{\"exp\":" + (now + 1200) + ",\"nbf\":" + (now + 600) + "}"));
            same("refused, 0", trusted("{}"));
            same("refused, 0", trusted("[]"));
        });
    }

    /** What the listener does with an offer's token, and how often it said that the times are wrong. */
    private static String trusted(final String claims) {
        final AtomicInteger untimely = new AtomicInteger();
        String what = "read";
        try {
            Listen.trust(untimely::incrementAndGet).claims(new Identity(new Identity.Idp("", ""), new Identity.Assertion(token(claims), "")));
        } catch (final Exception e) {
            what = "refused";
        }
        return what + ", " + untimely.get();
    }

    private static void places() {
        ALL.put("each kind of run writes into its own folder alone", () -> {
            final Path real = folder("real");
            final Path rig = folder("rig");
            Place.of(real, "real", "login-20261228-100000.md").write("x");
            Place.of(rig, "rig", "login-20261228-100000.md").write("x");
            same("x", Files.readString(real.resolve("login-20261228-100000.md")));
            fault(Fault.PLACE, () -> Place.of(real, "rig", "login-20261228-100001.md"));
            fault(Fault.PLACE, () -> Place.of(rig, "real", "login-20261228-100001.md"));
            fault(Fault.PLACE, () -> Place.of(Files.createTempDirectory("none"), "real", "login-20261228-100001.md"));
            fault(Fault.PLACE, () -> Place.of(real, null, "login-20261228-100001.md"));
        });
        ALL.put("it runs for 1 to 30 minutes and never without an end", () -> {
            same(5, Listen.minutes("5"));
            same(30, Listen.minutes("30"));
            for (final String none : new String[] {null, "", "0", "31", "05", "-1", "5m", "300"}) {
                fault(Fault.START, () -> Listen.minutes(none));
            }
        });
        ALL.put("nothing is written over, and nowhere else", () -> {
            final Path rig = folder("rig");
            Place.of(rig, "rig", "login-20261228-100000.md").write("x");
            fault(Fault.PLACE, () -> Place.of(rig, "rig", "login-20261228-100000.md").write("y"));
            for (final String name : new String[] {null, "", "../x.md", "kind", "login-20261228-100000.md/../x"}) {
                fault(Fault.PLACE, () -> Place.of(rig, "rig", name));
            }
        });
        ALL.put("a made-up login in a real run is refused, and a real one in the rig", () -> {
            final Login madeUp = Login.read(packet(1, envelope("{}"), token("{}"), 0));
            final Login real = Login.read(packet(1, "{\"Token\":\"" + base64Url("{\"kid\":\"other\"}") + "." + base64Url("{}") + ".x\"}", token("{}"), 0));
            final Login none = Login.read(packet(1, "{}", token("{}"), 0));
            final Place forReal = Place.of(folder("real"), "real", "login-20261228-100000.md");
            final Place forRig = Place.of(folder("rig"), "rig", "login-20261228-100000.md");
            forReal.check(real);
            forRig.check(madeUp);
            fault(Fault.MADE_UP, () -> forReal.check(madeUp));
            fault(Fault.NOT_MADE_UP, () -> forRig.check(real));
            fault(Fault.NOT_MADE_UP, () -> forRig.check(none));
        });
    }

    private static Path folder(final String kind) throws IOException {
        final Path folder = Files.createTempDirectory("s7");
        Files.writeString(folder.resolve("kind"), kind + "\n");
        return folder;
    }

    private static String report(final String claims) throws Exception {
        return Report.of(Login.read(packet(2259, envelope("{}"), token(claims), 0)), Way.of("one"),
            Ours.of(OURS.formatted(digest("\"1.26.70\""), digest("\"wide\""), digest("false"))));
    }

    private static String digest(final String json) throws Exception {
        return Table.of(Json.read("{\"a\":" + json + "}"), Set.of("a"), List.of()).get("a").digest();
    }

    /** The rig's own token around these claims. */
    private static String envelope(final String claims) {
        return "{\"AuthenticationType\":0,\"Token\":\"" + base64Url("{\"alg\":\"ES384\",\"kid\":\"s7-rig\"}") + "." + base64Url(claims) + ".x\"}";
    }

    private static String token(final String claims) {
        return base64Url("{\"alg\":\"ES384\"}") + "." + base64Url(claims) + ".x";
    }

    private static byte[] packet(final int protocol, final String envelope, final String client, final int more) {
        final byte[] one = envelope.getBytes(StandardCharsets.UTF_8);
        final byte[] two = client.getBytes(StandardCharsets.UTF_8);
        final ByteArrayOutputStream out = new ByteArrayOutputStream();
        out.writeBytes(ByteBuffer.allocate(4).putInt(protocol).array());
        int length = one.length + two.length + 8 + more;
        while (length > 0x7f) {
            out.write(length & 0x7f | 0x80);
            length >>>= 7;
        }
        out.write(length);
        for (final byte[] part : List.of(one, two)) {
            out.writeBytes(ByteBuffer.allocate(4).order(ByteOrder.LITTLE_ENDIAN).putInt(part.length).array());
            out.writeBytes(part);
        }
        out.writeBytes(new byte[more]);
        return out.toByteArray();
    }

    /** Where the first part's length stands: behind the version and the length of the whole. */
    private static int first(final byte[] packet) {
        int at = 4;
        while (packet[at] < 0) {
            at++;
        }
        return at + 1;
    }

    private static String quoted(final String text) {
        return "\"" + text.replace("\\", "\\\\").replace("\"", "\\\"") + "\"";
    }

    private static String base64(final String text) {
        return Base64.getEncoder().encodeToString(text.getBytes(StandardCharsets.UTF_8));
    }

    private static String base64Url(final String text) {
        return Base64.getUrlEncoder().withoutPadding().encodeToString(text.getBytes(StandardCharsets.UTF_8));
    }

    private static void same(final Object wanted, final Object got) {
        if (!Objects.equals(wanted, got)) {
            throw new AssertionError("wanted " + wanted + ", got " + got);
        }
    }

    private static void row(final String report, final String claim, final String verdict) {
        has(report, "\n| " + claim + " | " + verdict + " | ");
    }

    private static void has(final String text, final String part) {
        if (!text.contains(part)) {
            throw new AssertionError("without " + part + " in:\n" + text);
        }
    }

    private static void hasnt(final String text, final String part) {
        if (text.contains(part)) {
            throw new AssertionError("with " + part + " in:\n" + text);
        }
    }

    private static void fault(final Fault wanted, final Test test) throws Exception {
        try {
            test.run();
        } catch (final Fault.Broken e) {
            same(wanted, e.fault);
            return;
        }
        throw new AssertionError("no fault, wanted " + wanted);
    }
}
