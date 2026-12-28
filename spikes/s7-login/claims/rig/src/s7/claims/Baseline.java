package s7.claims;

import com.google.gson.GsonBuilder;
import com.google.gson.JsonArray;
import com.google.gson.JsonObject;

import java.util.List;
import java.util.Set;

/**
 * Writes down one login of our own translator's, for the baseline: names, types, formats, digests, and the two
 * values that are shown. It's in the rig's image alone, and it takes no login but the rig's made-up one.
 */
public final class Baseline {
    private Baseline() { }

    public static void main(final String[] args) {
        Listen.run(folder -> {
            final Place place = Place.of(folder, "rig", System.getenv("S7_REPORT"));
            return (login, steps) -> {
                place.check(login);
                final JsonObject record = new JsonObject();
                final JsonObject shown = new JsonObject();
                for (final String name : Report.SHOWN) {
                    shown.addProperty(name, login.client().claims().string(name));
                }
                record.add("shown", shown);
                record.addProperty("sorted", login.client().claims().sorted());
                record.add("envelope", part(login.envelope()));
                record.add("client header", part(login.client().header()));
                record.add("client", part(login.client().claims()));
                place.write(new GsonBuilder().setPrettyPrinting().disableHtmlEscaping().create().toJson(record) + "\n");
            };
        });
    }

    private static JsonObject part(final Json claims) {
        final JsonObject part = new JsonObject();
        Table.of(claims, Set.of(), List.of()).forEach((path, row) -> {
            final JsonObject claim = new JsonObject();
            claim.add("types", all(row.types));
            claim.add("formats", all(row.formats));
            claim.addProperty("digest", row.digest());
            part.add(path, claim);
        });
        return part;
    }

    private static JsonArray all(final Set<String> words) {
        final JsonArray all = new JsonArray();
        words.forEach(all::add);
        return all;
    }
}
