package s7.claims;

import java.util.ArrayList;
import java.util.Collection;
import java.util.HashSet;
import java.util.LinkedHashMap;
import java.util.LinkedHashSet;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.Set;
import java.util.TreeMap;
import java.util.TreeSet;
import java.util.function.Predicate;
import java.util.stream.Collectors;

/**
 * The reduced report. It's put together from the words in here and in {@link Shape}, the names of claims, headers
 * and fields, the login's version number, and the two values the user allowed.
 */
final class Report {
    /** The only claims whose values are written, and only right in the client data, not inside another claim. */
    static final List<String> SHOWN = List.of("GameVersion", "ServerAddress");

    /**
     * Claims with a value of their own for each player, PC or login (by gophertunnel's notes on them and by
     * ViaBedrock's source). That such a one differs from ours says nothing, so it isn't called different.
     */
    private static final Set<String> OWN = Set.of("ClientRandomId", "DeviceId", "Nonce", "PartyId", "PlatformOfflineId",
        "PlatformOnlineId", "PlatformUserId", "PlayFabId", "ProfileHash", "SelfSignedId", "SkinId", "ThirdPartyName", "Token", "x5u");

    /**
     * Claims with only two values that aren't yes/no claims, those by their type: "wide" and "slim", by gophertunnel's
     * note on it (minecraft/protocol/login/data.go). UIProfile isn't one: gophertunnel takes 0 to 2.
     */
    private static final Set<String> TWO = Set.of("ArmSize");

    /** Names a login's tokens are known to have. */
    private static final Set<String> KNOWN = Set.of("AuthenticationType", "Certificate", "Token", "chain", "alg", "kid", "typ", "x5u",
        "x5t", "iss", "aud", "sub", "iat", "nbf", "exp", "jti", "cpk", "xid", "xname", "mid", "tid", "nid", "nname", "pid", "pname", "leguuid",
        "certificateAuthority", "identityPublicKey", "randomNonce", "extraData", "extraData.XUID", "extraData.displayName",
        "extraData.identity", "extraData.sandBoxId", "extraData.titleId");

    private final Login login;
    private final Way way;
    private final Ours ours;
    /** The login's, and with them those of the requests before it. */
    private final List<Json> values;
    private final List<Json> all;
    private final StringBuilder text = new StringBuilder();

    private Report(final Login login, final Way way, final Ours ours) {
        this.login = login;
        this.way = way;
        this.ours = ours;
        this.values = login.values();
        this.all = new ArrayList<>(this.values);
        way.asked().forEach(asked -> this.all.addAll(asked.request().values()));
    }

    static String of(final Login login, final Way way, final Ours ours) throws Fault.Broken {
        final Report report = new Report(login, way, ours);
        report.head();
        report.shown();
        report.clientData();
        report.tokens();
        report.requests();
        report.steps();
        final String text = report.text.toString();
        report.guard(text);
        return text;
    }

    private void line(final String line) {
        this.text.append(line).append('\n');
    }

    private void head() {
        this.line("# One Bedrock login, beside our translator's");
        this.line("");
        this.line(this.login.madeUp() ? "**A run of the rig: this login was made up.**" : "**A real run:** what the game on this PC sent.");
        this.line("");
        this.line("Names, types and formats. **The only two values are those of `GameVersion` and `ServerAddress`.** Before you pass it on:");
        this.line("");
        this.line("- **\"same\" says something too:** the game sent exactly what our translator sends, and that can be looked up.");
        this.line("- **Where a claim has only two values, \"different\" tells the value as well as \"same\" does.** Part 2 names those claims. Where it has a few, such as `UIProfile` or `GuiScale`, \"different\" still narrows it down.");
        this.line("- Strike what you don't want to say, for instance a language, a setting or something about your skin. A claim stands in part 2's table, and often in the lists above it too: strike it in both.");
        this.line("- **Part 3 wasn't in your order.** It has the names, types and formats in the login's other tokens, which a server's check may read as well. There's no value in it. Strike it if you don't want to pass it on.");
        this.line("- **Part 4 wasn't in your order either.** It has the names, types and formats in what the game asked over HTTP before it logged in: the headers, the fields, and its offer for the connection. There's no value in it, not even a version. Strike it if you don't want to pass it on.");
        this.line("- A name that is also a value in the login, or that looks like a number or an ID, is written as \"(a name not shown: …)\". Another person's player name as the name of a claim would stand here as it is. No claim is known to have one.");
        this.line("- **Nothing writes a value in here but those two.** The listener's last look through this text is only a second net, for whole values. It misses one of under 6 characters, one of 6 to 11 letters and nothing else (many player names are like that), a part of a value, and one in another form, such as base64.");
        if (this.ours.logins() == 0) {
            this.line("- **There was no login of our translator's to compare with,** so every claim reads as extra.");
        }
        this.line("");
    }

    private void shown() {
        this.line("## 1. The two values");
        this.line("");
        this.line("| Claim | The game | Our translator, in the rig |");
        this.line("| --- | --- | --- |");
        for (final String name : SHOWN) {
            final Json value = this.login.client().claims().get(name);
            final String ours = this.ours.shown(name);
            this.line("| " + name + " | " + (value == null ? "missing" : value.kind() != Json.Kind.STRING ? "not a string: " + value.kind() : cell(value.text()))
                + " | " + (ours == null ? "unknown" : cell(ours)) + " |");
        }
        this.line("");
    }

    /** What a server's address and a version are made of; anything else in there isn't one, and isn't shown. */
    private static String cell(final String value) {
        return value.matches("[A-Za-z0-9.:/_\\[\\]+-]{1,300}") ? "`" + value + "`" : "not shown, as it has signs that neither a version nor an address has";
    }

    private void clientData() {
        final Map<String, Ours.Claim> ours = this.ours.part("client");
        final Map<String, Table.Row> rows = Table.of(this.login.client().claims(), ours.keySet(), this.values);
        this.line("## 2. The client data");
        this.line("");
        final List<String> lines = this.compared(both(rows.keySet(), ours.keySet()), rows, ours, OWN::contains);
        this.line("- **Order:** the game's claims stand " + order(this.login.client().claims().sorted()) + (this.ours.logins() == 0 ? "." : ", ours " + order(this.ours.sorted()) + "."));
        this.line("");
        this.line("\"its own\" stands where each player, PC or login has a value of its own, and \"ours is random\" where our translator makes up a new one each time: there a difference says nothing. One login can't show which of the game's other values change from login to login.");
        this.line("");
        this.table("Claim", lines);
    }

    /** Says what's missing, extra, different or of another form. The lines of the table are given back. */
    private List<String> compared(final Collection<String> paths, final Map<String, Table.Row> rows, final Map<String, Ours.Claim> ours, final Predicate<String> own) {
        final List<String> lines = new ArrayList<>();
        final Set<String> missing = new LinkedHashSet<>();
        final Set<String> extra = new LinkedHashSet<>();
        final Set<String> different = new LinkedHashSet<>();
        final Set<String> shapes = new LinkedHashSet<>();
        final Set<String> told = new LinkedHashSet<>();
        for (final String path : paths) {
            final String verdict = verdict(own.test(path), rows.get(path), ours.get(path));
            switch (verdict) {
                case "missing" -> missing.add(path);
                case "extra" -> extra.add(path);
                case "different" -> different.add(path);
                default -> { }
            }
            if (shaped(rows.get(path), ours.get(path))) {
                shapes.add(path);
            }
            if ((verdict.equals("same") || verdict.equals("different")) && two(path, rows.get(path), ours.get(path))) {
                told.add(path);
            }
            lines.add(row(path, verdict, rows.get(path), ours.get(path)));
        }
        this.line("- **Missing** (ours has it, the game doesn't): " + names(missing));
        this.line("- **Extra** (the game has it, ours doesn't): " + names(extra));
        this.line("- **Different value:** " + names(different));
        this.line("- **Another type or format:** " + names(shapes));
        if (!told.isEmpty()) {
            this.line("- **\"Same\" and \"different\" both tell the value,** as there are only two: " + names(told));
        }
        return lines;
    }

    private void tokens() {
        this.line("## 3. The login's other tokens");
        this.line("");
        this.line("Names, types and formats alone (not in your order: strike it if you like). What our own translator writes is compared; what Microsoft writes isn't, because the rig has only a made-up one.");
        this.line("");
        this.part("### Around the tokens", this.login.envelope(), "envelope");
        this.part("### The client data's own header", this.login.client().header(), "client header");
        if (this.login.player() == null) {
            this.line("The login has no `Token` that can be read as one.");
            this.line("");
        } else {
            this.described("### `Token`: its header", this.login.player().header());
            this.described("### `Token`: its claims", this.login.player().claims());
        }
        int number = 0;
        for (final Login.Token token : this.login.chain()) {
            number++;
            this.described("### The older chain, token " + number + ": its header", token.header());
            this.described("### The older chain, token " + number + ": its claims", token.claims());
        }
        if (number == 0) {
            this.line("The login has no older chain of tokens that can be read.");
            this.line("");
        }
    }

    private void part(final String title, final Json claims, final String part) {
        final Map<String, Ours.Claim> ours = this.ours.part(part);
        final Set<String> known = new HashSet<>(KNOWN);
        known.addAll(ours.keySet());
        final Map<String, Table.Row> rows = Table.of(claims, known, this.values);
        this.line(title);
        this.line("");
        final List<String> lines = new ArrayList<>();
        for (final String path : both(rows.keySet(), ours.keySet())) {
            lines.add(row(path, verdict(OWN.contains(path), rows.get(path), ours.get(path)), rows.get(path), ours.get(path)));
        }
        this.table("Claim", lines);
    }

    private void described(final String title, final Json claims) {
        this.line(title);
        this.line("");
        final List<String> lines = new ArrayList<>();
        new TreeMap<>(Table.of(claims, KNOWN, this.values)).forEach((path, row) -> lines.add(row(path, "not compared", row, null)));
        this.table("Claim", lines);
    }

    private void requests() {
        this.line("## 4. The HTTP requests before the login");
        this.line("");
        this.line("The game asks over HTTP whether the server is there, and then sends its offer for the connection (WebRTC). Names, types and formats alone, **no value at all**, in the order they came in (not in your order: strike it if you like).");
        this.line("");
        final Set<String> kinds = new LinkedHashSet<>();
        for (final Way.Asked asked : this.way.asked()) {
            kinds.add(asked.request().kind());
            this.request(asked);
        }
        for (final String kind : this.ours.requests()) {
            if (!kinds.contains(kind)) {
                this.line("### `" + kind + "`");
                this.line("");
                this.line("**The game sent no such request.** Our translator does.");
                this.line("");
            }
        }
        if (this.way.asked().isEmpty()) {
            this.line("Nothing came over HTTP.");
            this.line("");
        }
    }

    private void request(final Way.Asked asked) {
        final String kind = asked.request().kind();
        this.line("### `" + kind + "`" + (kind.equals(Request.STATUS) ? ": is the server there?" : kind.equals(Request.OFFER) ? ": the offer for the connection" : ""));
        this.line("");
        this.line((asked.times() == 1 ? "It came once" : "It came " + asked.times() + " times" + (asked.alike() ? ", each time with the same names" : ", **not each time with the same names**; this is the last one"))
            + (this.ours.requests().contains(kind) || this.ours.logins() == 0 ? "." : ". **Our translator sends no such request.**"));
        this.line("");
        final Map<String, Table.Row> rows = new LinkedHashMap<>();
        final Map<String, Ours.Claim> ours = new LinkedHashMap<>();
        final Set<String> own = new HashSet<>();
        final Set<String> issued = new LinkedHashSet<>();
        asked.request().parts().forEach((part, fields) -> {
            final Map<String, Ours.Claim> beside = this.ours.request(kind, part);
            final Set<String> known = new HashSet<>(Request.known(part));
            known.addAll(beside.keySet());
            final Map<String, Table.Row> found = Table.of(fields, known, this.all);
            found.forEach((path, row) -> rows.put(part + " " + path, row));
            found.keySet().stream().filter(path -> Request.issued(part, path)).forEach(path -> issued.add(part + " " + path));
            beside.forEach((path, claim) -> ours.put(part + " " + path, claim));
            both(found.keySet(), beside.keySet()).stream().filter(path -> Request.own(part, path)).forEach(path -> own.add(part + " " + path));
            this.written(part, known, asked.request().names(part), this.ours.names(kind, part));
        });
        final Set<String> paths = new LinkedHashSet<>(rows.keySet());
        paths.addAll(ours.keySet());
        paths.removeAll(issued);
        final List<String> lines = this.compared(paths, rows, ours, own::contains);
        issued.forEach(path -> lines.add(row(path, "not compared", rows.get(path), null)));
        this.line("");
        this.table("Field", lines);
    }

    /** The names of a part as each of the two writes them, in its own order. */
    private void written(final String part, final Set<String> known, final List<String> game, final List<String> ours) {
        final String title = switch (part) {
            case Request.QUERY -> "Fields behind the path";
            case Request.HEADER -> "Headers";
            case Request.BODY -> "Lines of the offer";
            default -> null;
        };
        if (title != null && !(game.isEmpty() && ours.isEmpty())) {
            this.line("- **" + title + ", as the game writes them:** " + quoted(Table.shown(game, known, this.all)));
            if (this.ours.logins() > 0) {
                this.line("- **" + title + ", as ours writes them:** " + quoted(ours));
            }
        }
    }

    private static String quoted(final List<String> names) {
        return names.isEmpty() ? "none" : names.stream().map(name -> "`" + name + "`").collect(Collectors.joining(", "));
    }

    private void steps() {
        this.line("## 5. Up to the login");
        this.line("");
        int number = 0;
        for (final String step : this.way.steps()) {
            this.line(++number + ". " + step);
        }
        this.line("");
        this.line("The login names protocol version " + this.login.protocol() + "."
            + (this.login.more() ? " **Something follows its two parts,** which neither Geyser nor ViaBedrock knows of; it wasn't read." : ""));
    }

    private void table(final String what, final List<String> lines) {
        if (lines.isEmpty()) {
            this.line("Nothing in it.");
        } else {
            this.line("| " + what + " | Beside ours | Type | Format | Ours, where it's another |");
            this.line("| --- | --- | --- | --- | --- |");
            lines.forEach(this::line);
        }
        this.line("");
    }

    private static Set<String> both(final Set<String> one, final Set<String> other) {
        final Set<String> all = new TreeSet<>(one);
        all.addAll(other);
        return all;
    }

    private static String verdict(final boolean own, final Table.Row row, final Ours.Claim ours) {
        if (row == null) {
            return "missing";
        }
        if (ours == null) {
            return "extra";
        }
        if (row.digest().equals(ours.digest())) {
            return "same";
        }
        if (own) {
            return "its own";
        }
        return ours.digest() == null ? "ours is random" : "different";
    }

    /** Whether the claim has only two values, so that whoever knows ours knows the game's from either word. */
    private static boolean two(final String path, final Table.Row row, final Ours.Claim ours) {
        final Set<String> yesNo = Set.of(Json.Kind.BOOLEAN.toString());
        return TWO.contains(path) || row.types.equals(yesNo) && ours.types().equals(yesNo);
    }

    /** Whether the two differ in type or in format. */
    private static boolean shaped(final Table.Row row, final Ours.Claim ours) {
        return row != null && ours != null && !(ours.types().containsAll(row.types) && ours.formats().containsAll(row.formats));
    }

    private static String row(final String path, final String verdict, final Table.Row row, final Ours.Claim ours) {
        final String other = ours != null && (row == null || shaped(row, ours)) ? String.join(" or ", ours.types()) + ": " + String.join("; or ", ours.formats()) : "";
        return "| " + path + " | " + verdict + " | " + (row == null ? "" : String.join(" or ", row.types)) + " | "
            + (row == null ? "" : String.join("; or ", row.formats)) + " | " + other + " |";
    }

    private static String order(final boolean sorted) {
        return sorted ? "in the alphabet's order" : "in another order than the alphabet's";
    }

    private static String names(final Set<String> names) {
        return names.isEmpty() ? "none" : String.join(", ", names);
    }

    /**
     * The last look: no value of the login or of the requests before it may stand in the finished report but the
     * two. Nothing above lets one through; this is for the day somebody changes it, and the report's head says what it misses. Short values and single words
     * aren't looked for, as the report's own words would be found, and neither is a header's name where it's
     * another header's value ("Connection: keep-alive").
     */
    void guard(final String text) throws Fault.Broken {
        final String report = text.toLowerCase(Locale.ROOT);
        final List<String> allowed = new ArrayList<>();
        for (final String name : SHOWN) {
            final Json value = this.login.client().claims().get(name);
            allowed.add(value == null ? "" : value.text().toLowerCase(Locale.ROOT));
            allowed.add(this.ours.shown(name) == null ? "" : this.ours.shown(name).toLowerCase(Locale.ROOT));
        }
        final Set<String> headers = Request.known(Request.HEADER);
        for (final Json value : this.all) {
            final String held = value.text().toLowerCase(Locale.ROOT);
            final boolean telling = !headers.contains(held) && (held.length() >= 12 || held.length() >= 6 && !held.chars().allMatch(Character::isLetter));
            if (telling && allowed.stream().noneMatch(one -> one.contains(held)) && report.contains(held)) {
                throw Fault.VALUE.broken();
            }
        }
    }
}
