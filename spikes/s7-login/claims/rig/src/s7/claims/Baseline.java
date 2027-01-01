package s7.claims;

import com.google.gson.GsonBuilder;
import com.google.gson.JsonArray;
import com.google.gson.JsonObject;

import java.util.Collection;
import java.util.List;
import java.util.Set;

/**
 * Writes down one login of our own translator's and the HTTP requests before it, for the baseline: names, types,
 * formats, digests, and the two values that are shown. What a PC, a network or a connection has of its own in a
 * request gets no digest, and Microsoft's token in it is left out: the rig's is made up. It's in the rig's image alone, and it takes no login but the rig's made-up one.
 */
public final class Baseline {
    private Baseline() { }

    public static void main(final String[] args) {
        Listen.run(folder -> {
            final Place place = Place.of(folder, "rig", System.getenv("S7_REPORT"));
            return (login, way) -> {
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
                final JsonObject names = new JsonObject();
                names.add("envelope", names(login.envelope()));
                names.add("client header", names(login.client().header()));
                names.add("client", names(login.client().claims()));
                record.add("names", names);
                final JsonObject requests = new JsonObject();
                for (final Way.Asked asked : way.asked()) {
                    requests.add(asked.request().kind(), request(asked.request()));
                }
                record.add("requests", requests);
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

    /** Each claim's name, in the order they came in. */
    private static JsonArray names(final Json claims) {
        return all(claims.entries().stream().map(Json.Entry::name).toList());
    }

    private static JsonObject request(final Request request) {
        final JsonObject of = new JsonObject();
        final JsonObject names = new JsonObject();
        request.parts().forEach((part, fields) -> {
            final JsonObject claims = part(fields);
            for (final String path : Set.copyOf(claims.keySet())) {
                if (Request.issued(part, path)) {
                    claims.remove(path);
                } else if (Request.own(part, path)) {
                    claims.getAsJsonObject(path).remove("digest");
                }
            }
            of.add(part, claims);
            names.add(part, all(request.names(part)));
        });
        of.add("names", names);
        return of;
    }

    private static JsonArray all(final Collection<String> words) {
        final JsonArray all = new JsonArray();
        words.forEach(all::add);
        return all;
    }
}
