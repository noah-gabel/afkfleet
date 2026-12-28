package s7.claims;

import java.util.ArrayList;
import java.util.HashSet;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.Set;
import java.util.SortedMap;
import java.util.TreeSet;

/**
 * The reduced report. It's put together from the words in here and in {@link Shape}, the claims' names, the
 * login's version number, and the two values the user allowed.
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

    /** Names a login's tokens are known to have. */
    private static final Set<String> KNOWN = Set.of("AuthenticationType", "Certificate", "Token", "chain", "alg", "kid", "typ", "x5u",
        "x5t", "iss", "aud", "sub", "iat", "nbf", "exp", "jti", "cpk", "xid", "xname", "mid", "tid", "nid", "nname", "pid", "pname", "leguuid",
        "certificateAuthority", "identityPublicKey", "randomNonce", "extraData", "extraData.XUID", "extraData.displayName",
        "extraData.identity", "extraData.sandBoxId", "extraData.titleId");

    private final Login login;
    private final List<String> steps;
    private final Ours ours;
    private final List<Json> values;
    private final StringBuilder text = new StringBuilder();

    private Report(final Login login, final List<String> steps, final Ours ours) {
        this.login = login;
        this.steps = steps;
        this.ours = ours;
        this.values = login.values();
    }

    static String of(final Login login, final List<String> steps, final Ours ours) throws Fault.Broken {
        final Report report = new Report(login, steps, ours);
        report.head();
        report.shown();
        report.clientData();
        report.tokens();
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
        this.line("- **\"same\" says something too:** the game sent exactly what our translator sends, and that can be looked up. Strike what you don't want to say, for instance a language or a setting.");
        this.line("- **Part 3 wasn't in your order.** It has the names, types and formats in the login's other tokens, which a server's check may read as well. There's no value in it. Strike it if you don't want to pass it on.");
        this.line("- A name that could itself be somebody's name, number or ID is written as \"(a name not shown: …)\".");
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
        final SortedMap<String, Table.Row> rows = Table.of(this.login.client().claims(), ours.keySet(), this.values);
        final List<String> lines = new ArrayList<>();
        final Set<String> missing = new TreeSet<>();
        final Set<String> extra = new TreeSet<>();
        final Set<String> different = new TreeSet<>();
        final Set<String> shapes = new TreeSet<>();
        for (final String path : both(rows.keySet(), ours.keySet())) {
            final String verdict = verdict(path, rows.get(path), ours.get(path));
            final boolean shaped = shaped(rows.get(path), ours.get(path));
            switch (verdict) {
                case "missing" -> missing.add(path);
                case "extra" -> extra.add(path);
                case "different" -> different.add(path);
                default -> { }
            }
            if (shaped) {
                shapes.add(path);
            }
            lines.add(row(path, verdict, rows.get(path), ours.get(path)));
        }
        this.line("## 2. The client data");
        this.line("");
        this.line("- **Missing** (ours has it, the game doesn't): " + names(missing));
        this.line("- **Extra** (the game has it, ours doesn't): " + names(extra));
        this.line("- **Different value:** " + names(different));
        this.line("- **Another type or format:** " + names(shapes));
        this.line("- **Order:** the game's claims stand " + order(this.login.client().claims().sorted()) + (this.ours.logins() == 0 ? "." : ", ours " + order(this.ours.sorted()) + "."));
        this.line("");
        this.line("\"its own\" stands where each player, PC or login has a value of its own, and \"ours is random\" where our translator makes up a new one each time: there a difference says nothing. One login can't show which of the game's other values change from login to login.");
        this.line("");
        this.table(lines);
    }

    private void tokens() {
        this.line("## 3. The login's other tokens");
        this.line("");
        this.line("Names, types and formats alone (not in your order: strike it if you like). What our own translator writes is compared; what Microsoft writes isn't, because the rig has only a made-up one.");
        this.line("");
        this.compared("### Around the tokens", this.login.envelope(), "envelope");
        this.compared("### The client data's own header", this.login.client().header(), "client header");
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

    private void compared(final String title, final Json claims, final String part) {
        final Map<String, Ours.Claim> ours = this.ours.part(part);
        final Set<String> known = new HashSet<>(KNOWN);
        known.addAll(ours.keySet());
        final SortedMap<String, Table.Row> rows = Table.of(claims, known, this.values);
        this.line(title);
        this.line("");
        final List<String> lines = new ArrayList<>();
        for (final String path : both(rows.keySet(), ours.keySet())) {
            lines.add(row(path, verdict(path, rows.get(path), ours.get(path)), rows.get(path), ours.get(path)));
        }
        this.table(lines);
    }

    private void described(final String title, final Json claims) {
        this.line(title);
        this.line("");
        final List<String> lines = new ArrayList<>();
        Table.of(claims, KNOWN, this.values).forEach((path, row) -> lines.add(row(path, "not compared", row, null)));
        this.table(lines);
    }

    private void steps() {
        this.line("## 4. Up to the login");
        this.line("");
        int number = 0;
        for (final String step : this.steps) {
            this.line(++number + ". " + step);
        }
        this.line("");
        this.line("The login names protocol version " + this.login.protocol() + "."
            + (this.login.more() ? " **Something follows its two parts,** which neither Geyser nor ViaBedrock knows of; it wasn't read." : ""));
    }

    private void table(final List<String> lines) {
        if (lines.isEmpty()) {
            this.line("Nothing in it.");
        } else {
            this.line("| Claim | Beside ours | Type | Format | Ours, where it's another |");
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

    static String verdict(final String path, final Table.Row row, final Ours.Claim ours) {
        if (row == null) {
            return "missing";
        }
        if (ours == null) {
            return "extra";
        }
        if (row.digest().equals(ours.digest())) {
            return "same";
        }
        if (OWN.contains(path)) {
            return "its own";
        }
        return ours.digest() == null ? "ours is random" : "different";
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
     * The last look: no value of the login may stand in the finished report but the two. Nothing above lets
     * one through; this is for the day somebody changes it. Short values and single words aren't looked for,
     * as the report's own words would be found.
     */
    void guard(final String text) throws Fault.Broken {
        final String report = text.toLowerCase(Locale.ROOT);
        final List<String> allowed = new ArrayList<>();
        for (final String name : SHOWN) {
            final Json value = this.login.client().claims().get(name);
            allowed.add(value == null ? "" : value.text().toLowerCase(Locale.ROOT));
            allowed.add(this.ours.shown(name) == null ? "" : this.ours.shown(name).toLowerCase(Locale.ROOT));
        }
        for (final Json value : this.values) {
            final String held = value.text().toLowerCase(Locale.ROOT);
            final boolean telling = held.length() >= 12 || held.length() >= 6 && !held.chars().allMatch(Character::isLetter);
            if (telling && allowed.stream().noneMatch(one -> one.contains(held)) && report.contains(held)) {
                throw Fault.VALUE.broken();
            }
        }
    }
}
