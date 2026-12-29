package s7.claims;

import com.google.gson.JsonElement;
import com.google.gson.JsonObject;
import com.google.gson.JsonParser;

import java.io.IOException;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.Collections;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.SortedMap;
import java.util.TreeMap;
import java.util.TreeSet;

/**
 * Our translator's login, made beforehand in the rig (baseline.json, by rig/run.mjs): for each claim its
 * type, its format, and a digest of the value our translator made up.
 */
final class Ours {
    /** @param digest null if the claim has another value in each of our logins */
    record Claim(Set<String> types, Set<String> formats, String digest) { }

    private final JsonObject from;

    private Ours(final JsonObject from) {
        this.from = from;
    }

    static Ours read(final Path file) throws IOException {
        return new Ours(JsonParser.parseString(Files.readString(file)).getAsJsonObject());
    }

    static Ours of(final String json) {
        return new Ours(JsonParser.parseString(json).getAsJsonObject());
    }

    int logins() {
        return this.from.has("logins") ? this.from.get("logins").getAsInt() : 0;
    }

    /** Whether our client data's claims stand in the alphabet's order. */
    boolean sorted() {
        return this.from.has("sorted") && this.from.get("sorted").getAsBoolean();
    }

    /** One of the two values that are shown, as our translator wrote it in the rig. */
    String shown(final String name) {
        final JsonObject shown = this.from.getAsJsonObject("shown");
        return shown != null && shown.has(name) ? shown.get(name).getAsString() : null;
    }

    SortedMap<String, Claim> part(final String part) {
        return claims(this.from.getAsJsonObject(part));
    }

    /** The kinds of HTTP requests our translator sends before its login. */
    Set<String> requests() {
        final JsonObject requests = this.from.getAsJsonObject("requests");
        return requests == null ? Set.of() : requests.keySet();
    }

    SortedMap<String, Claim> request(final String kind, final String part) {
        return claims(this.requests().contains(kind) ? this.from.getAsJsonObject("requests").getAsJsonObject(kind).getAsJsonObject(part) : null);
    }

    /** The names in a part of such a request, as our translator writes them and in its order. */
    List<String> names(final String kind, final String part) {
        final List<String> names = new ArrayList<>();
        if (this.requests().contains(kind)) {
            this.from.getAsJsonObject("requests").getAsJsonObject(kind).getAsJsonObject("names").getAsJsonArray(part).forEach(name -> names.add(name.getAsString()));
        }
        return names;
    }

    private static SortedMap<String, Claim> claims(final JsonObject of) {
        final SortedMap<String, Claim> claims = new TreeMap<>();
        if (of != null) {
            for (final Map.Entry<String, JsonElement> entry : of.entrySet()) {
                final JsonObject claim = entry.getValue().getAsJsonObject();
                claims.put(entry.getKey(), new Claim(all(claim, "types"), all(claim, "formats"),
                    claim.has("digest") ? claim.get("digest").getAsString() : null));
            }
        }
        return claims;
    }

    private static Set<String> all(final JsonObject claim, final String name) {
        final Set<String> all = new TreeSet<>();
        claim.getAsJsonArray(name).forEach(one -> all.add(one.getAsString()));
        return Collections.unmodifiableSet(all);
    }
}
