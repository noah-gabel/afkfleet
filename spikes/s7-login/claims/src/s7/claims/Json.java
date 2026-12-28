package s7.claims;

import com.google.gson.Strictness;
import com.google.gson.stream.JsonReader;
import com.google.gson.stream.JsonToken;

import java.io.IOException;
import java.io.StringReader;
import java.nio.ByteBuffer;
import java.nio.charset.StandardCharsets;
import java.security.MessageDigest;
import java.util.ArrayList;
import java.util.Comparator;
import java.util.List;
import java.util.Locale;
import java.util.function.Consumer;

/**
 * A value of JSON as it stood there: every name is kept, also one nobody knows, one given twice, and a
 * number in the way it was written. An array's entries have the name "".
 */
record Json(Kind kind, String text, List<Entry> entries) {
    private static final int DEEPEST = 32;
    private static final int MOST = 200_000;

    enum Kind {
        STRING, NUMBER, BOOLEAN, NULL, ARRAY, OBJECT;

        @Override
        public String toString() {
            return this.name().toLowerCase(Locale.ROOT);
        }
    }

    record Entry(String name, Json value) { }

    static Json read(final String text) throws Fault.Broken {
        final JsonReader in = new JsonReader(new StringReader(text));
        in.setStrictness(Strictness.STRICT);
        try {
            final Json value = value(in, 0, new int[] {MOST});
            if (in.peek() != JsonToken.END_DOCUMENT) {
                throw Fault.CLAIMS.broken();
            }
            return value;
        } catch (final IOException | IllegalStateException | NumberFormatException e) {
            throw Fault.CLAIMS.broken(); // its words can hold a name or a value
        }
    }

    /** As {@link #read}, for what has to be an object. */
    static Json object(final String text) throws Fault.Broken {
        final Json value = read(text);
        if (value.kind != Kind.OBJECT) {
            throw Fault.CLAIMS.broken();
        }
        return value;
    }

    private static Json value(final JsonReader in, final int depth, final int[] left) throws IOException, Fault.Broken {
        if (depth > DEEPEST || --left[0] < 0) {
            throw Fault.CLAIMS.broken();
        }
        final List<Entry> entries = new ArrayList<>();
        switch (in.peek()) {
            case BEGIN_OBJECT -> {
                in.beginObject();
                while (in.hasNext()) {
                    entries.add(new Entry(in.nextName(), value(in, depth + 1, left)));
                }
                in.endObject();
                return new Json(Kind.OBJECT, "", entries);
            }
            case BEGIN_ARRAY -> {
                in.beginArray();
                while (in.hasNext()) {
                    entries.add(new Entry("", value(in, depth + 1, left)));
                }
                in.endArray();
                return new Json(Kind.ARRAY, "", entries);
            }
            case STRING -> {
                return new Json(Kind.STRING, in.nextString(), entries);
            }
            case NUMBER -> {
                return new Json(Kind.NUMBER, in.nextString(), entries);
            }
            case BOOLEAN -> {
                return new Json(Kind.BOOLEAN, Boolean.toString(in.nextBoolean()), entries);
            }
            case NULL -> {
                in.nextNull();
                return new Json(Kind.NULL, "", entries);
            }
            default -> throw Fault.CLAIMS.broken();
        }
    }

    /** The first value of this name, or null. */
    Json get(final String name) {
        for (final Entry entry : this.entries) {
            if (entry.name.equals(name)) {
                return entry.value;
            }
        }
        return null;
    }

    /** Its text if it's a string, or null. */
    String string(final String name) {
        final Json value = this.get(name);
        return value == null || value.kind != Kind.STRING ? null : value.text;
    }

    /** Whether its names stand in the alphabet's order. */
    boolean sorted() {
        for (int at = 1; at < this.entries.size(); at++) {
            if (this.entries.get(at - 1).name.compareTo(this.entries.get(at).name) > 0) {
                return false;
            }
        }
        return true;
    }

    /** Each value in it that has no others inside. */
    void leaves(final Consumer<Json> to) {
        if (this.kind == Kind.ARRAY || this.kind == Kind.OBJECT) {
            this.entries.forEach(entry -> entry.value.leaves(to));
        } else {
            to.accept(this);
        }
    }

    /** Feeds the whole value, so that two are fed alike only if they're the same. Names count sorted. */
    void feed(final MessageDigest to) {
        feed(to, this.kind.ordinal(), this.text);
        to.update(ByteBuffer.allocate(4).putInt(this.entries.size()).array());
        final List<Entry> sorted = new ArrayList<>(this.entries);
        if (this.kind == Kind.OBJECT) {
            sorted.sort(Comparator.comparing(Entry::name));
        }
        for (final Entry entry : sorted) {
            feed(to, Kind.OBJECT.ordinal(), entry.name);
            entry.value.feed(to);
        }
    }

    private static void feed(final MessageDigest to, final int kind, final String text) {
        final byte[] bytes = text.getBytes(StandardCharsets.UTF_8);
        to.update(ByteBuffer.allocate(8).putInt(kind).putInt(bytes.length).array());
        to.update(bytes);
    }

    /** Never its text, should anything ever put one into a message. */
    @Override
    public String toString() {
        return this.kind.toString();
    }
}
