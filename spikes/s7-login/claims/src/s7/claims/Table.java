package s7.claims;

import java.security.MessageDigest;
import java.security.NoSuchAlgorithmException;
import java.util.HexFormat;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.Set;
import java.util.TreeSet;
import java.util.regex.Pattern;
import java.util.stream.Collectors;
import java.util.stream.Stream;

/**
 * The claims by their paths: a claim inside another is "Outer.Inner", and an array's entries are taken
 * together as "Name[]". They stand in the order they came in. What's kept of the values is one digest a path,
 * in memory alone.
 */
final class Table {
    private static final Pattern NAME = Pattern.compile("[A-Za-z_][A-Za-z0-9_ -]{0,63}");
    /** What a name made of somebody's number or ID looks like. */
    private static final Pattern NUMBERED = Pattern.compile("\\d{5}|[0-9a-fA-F]{12}|[0-9a-fA-F]{8}-[0-9a-fA-F]{4}");

    static final class Row {
        final Set<String> types = new TreeSet<>();
        final Set<String> formats = new TreeSet<>();
        private final MessageDigest values = sha256();

        /** Of every value at this path, in their order. It's compared, and never written. */
        String digest() {
            try {
                return HexFormat.of().formatHex(((MessageDigest) this.values.clone()).digest());
            } catch (final CloneNotSupportedException e) {
                throw new IllegalStateException(e);
            }
        }
    }

    private final Map<String, Row> rows = new LinkedHashMap<>();
    private final Set<String> known;
    private final Set<String> values;

    private Table(final Set<String> known, final Set<String> values) {
        this.known = known;
        this.values = values;
    }

    /**
     * @param known  names that may be written whatever they look like: our own translator's
     * @param values the login's values: a name that's one of them, or a word of one, isn't written
     */
    static Map<String, Row> of(final Json claims, final Set<String> known, final List<Json> values) {
        final Table table = new Table(known, words(values));
        for (final Json.Entry entry : claims.entries()) {
            table.add("", entry);
        }
        return table.rows;
    }

    /** Everything of the values that a name could be, in lower case. */
    private static Set<String> words(final List<Json> values) {
        return values.stream().filter(value -> value.kind() == Json.Kind.STRING || value.kind() == Json.Kind.NUMBER)
            .map(Json::text).filter(text -> text.length() <= 256)
            .flatMap(text -> Stream.concat(Stream.of(text), Stream.of(text.split("[^\\p{L}\\p{N}]+"))))
            .filter(word -> word.length() >= 4).map(word -> word.toLowerCase(Locale.ROOT)).collect(Collectors.toSet());
    }

    /** Names as they were written, each as {@link #of} would show it. */
    static List<String> shown(final List<String> names, final Set<String> known, final List<Json> values) {
        final Table table = new Table(known, words(values));
        return names.stream().map(name -> known.contains(name.toLowerCase(Locale.ROOT)) ? name : table.name("", name)).toList();
    }

    private void add(final String before, final Json.Entry entry) {
        final String path = before + this.name(before, entry.name());
        this.value(path, entry.value());
    }

    private void value(final String path, final Json value) {
        final Row row = this.rows.computeIfAbsent(path, at -> new Row());
        row.types.add(value.kind().toString());
        row.formats.add(Shape.of(value));
        value.feed(row.values);
        for (final Json.Entry entry : value.entries()) {
            if (value.kind() == Json.Kind.ARRAY) {
                this.value(path + "[]", entry.value());
            } else {
                this.add(path + ".", entry);
            }
        }
    }

    /** The name, or only its shape where it could be somebody's name, number or ID. */
    private String name(final String before, final String name) {
        if (this.known.contains(before + name)) {
            return name;
        }
        final boolean plain = NAME.matcher(name).matches() && !NUMBERED.matcher(name).find() && !this.values.contains(name.toLowerCase(Locale.ROOT));
        return plain ? name : "(a name not shown: " + Shape.text(name) + ")";
    }

    static MessageDigest sha256() {
        try {
            return MessageDigest.getInstance("SHA-256");
        } catch (final NoSuchAlgorithmException e) {
            throw new IllegalStateException(e);
        }
    }
}
