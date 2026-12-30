package s7.claims;

import java.math.BigInteger;
import java.nio.ByteBuffer;
import java.nio.charset.CharacterCodingException;
import java.nio.charset.StandardCharsets;
import java.util.Base64;
import java.util.Locale;
import java.util.regex.Matcher;
import java.util.regex.Pattern;

/**
 * What a value looks like, in words that are all written here: nothing of the value goes into them but
 * counts and classes. A length is one of four classes.
 */
final class Shape {
    private static final Pattern UUID = Pattern.compile("(\\{?)[0-9a-fA-F]{8}-[0-9a-fA-F]{4}-([0-9a-fA-F])[0-9a-fA-F]{3}-[0-9a-fA-F]{4}-[0-9a-fA-F]{12}(\\}?)(.*)", Pattern.DOTALL);
    private static final Pattern LOCALE = Pattern.compile("[a-z]{2,3}([_-])[A-Z]{2}");
    private static final Pattern VERSION = Pattern.compile("\\d{1,5}(\\.\\d{1,5}){1,4}");
    private static final Pattern COLOUR = Pattern.compile("#[0-9a-fA-F]{1,8}");
    private static final Pattern ADDRESS = Pattern.compile("(?i)([a-z][a-z0-9+.-]*)://[^\\s/:]+((?::\\d{1,5})*)(/\\S*)?");
    private static final Pattern HOST = Pattern.compile("[A-Za-z0-9.-]+:\\d{1,5}");
    private static final Pattern TIME = Pattern.compile("\\d{4}-\\d{2}-\\d{2}[T ]\\d{2}:\\d{2}(:\\d{2}(\\.\\d+)?)?(Z|[+-]\\d{2}:?\\d{2})?");
    /** Longer than this is never held against the patterns above. */
    private static final int SHORT = 512;
    private static final BigInteger TWO = BigInteger.TWO;

    private Shape() { }

    static String of(final Json value) {
        final int entries = value.entries().size();
        return switch (value.kind()) {
            case STRING -> text(value.text());
            case NUMBER -> number(value.text());
            case BOOLEAN -> "true or false";
            case NULL -> "nothing";
            case ARRAY -> entries == 0 ? "empty" : entries <= 10 ? "1 to 10 entries" : "more than 10 entries";
            case OBJECT -> entries == 0 ? "empty" : "names with values";
        };
    }

    static String text(final String text) {
        if (text.isEmpty()) {
            return "empty";
        }
        if (text.length() <= SHORT) {
            final String known = known(text);
            if (known != null) {
                return known;
            }
        }
        return open(text) + ", " + length(text.length());
    }

    static String length(final int length) {
        return length <= 16 ? "up to 16 characters" : length <= 64 ? "17 to 64 characters"
            : length <= 1000 ? "65 to 1000 characters" : "more than 1000 characters";
    }

    /** The shapes that say their length themselves, or null. */
    private static String known(final String text) {
        final Matcher uuid = UUID.matcher(text);
        if (uuid.matches()) {
            final char version = uuid.group(2).charAt(0);
            return "a uuid" + (version >= '1' && version <= '8' ? ", version " + version : "")
                + (uuid.group(1).isEmpty() ? "" : ", in braces") + (uuid.group(4).isEmpty() ? "" : ", and more text behind it");
        }
        final Matcher locale = LOCALE.matcher(text);
        if (locale.matches()) {
            return "a locale, with " + locale.group(1);
        }
        if (VERSION.matcher(text).matches()) {
            return version(text);
        }
        if (COLOUR.matcher(text).matches()) {
            return "a colour, # and hex digits";
        }
        final Matcher address = ADDRESS.matcher(text);
        if (address.matches()) {
            final String scheme = address.group(1).toLowerCase(Locale.ROOT);
            final String[] ports = address.group(2).split(":"); // the first is empty
            return "an address with a scheme (" + (scheme.equals("http") || scheme.equals("https") ? scheme : "another one") + "), "
                + (ports.length < 2 ? "no port" : ports.length == 2 ? "a port" : ports.length == 3 && ports[1].equals(ports[2]) ? "the same port twice" : "several ports")
                + (address.group(3) == null ? "" : ", a path");
        }
        if (HOST.matcher(text).matches()) {
            return "a host and a port, no scheme";
        }
        return TIME.matcher(text).matches() ? "a date and a time" : null;
    }

    private static String open(final String text) {
        final int from = text.charAt(0) == '-' && text.length() > 1 ? 1 : 0;
        if (all(text, from, "")) {
            return "decimal digits" + (from == 0 ? "" : ", negative");
        }
        final boolean lower = all(text, 0, "abcdef");
        final boolean upper = all(text, 0, "ABCDEF");
        if (text.length() >= 8 && (lower || upper || all(text, 0, "abcdefABCDEF")) && text.chars().anyMatch(Character::isDigit)) {
            return "hex" + (lower ? ", lower case" : upper ? ", upper case" : "") + (text.length() == 32 ? ", as long as a uuid without its dashes" : "");
        }
        if (text.startsWith("eyJ") && text.chars().filter(sign -> sign == '.').count() == 2) {
            return "a token of three parts";
        }
        final String trimmed = text.strip();
        if (trimmed.startsWith("{") || trimmed.startsWith("[")) {
            try {
                Json.read(text);
                return "JSON as text";
            } catch (final Fault.Broken e) {
                return words(text);
            }
        }
        final String encoded = base64(text);
        return encoded == null ? words(text) : encoded;
    }

    private static boolean all(final String text, final int from, final String letters) {
        return text.chars().skip(from).allMatch(sign -> sign >= '0' && sign <= '9' || letters.indexOf(sign) >= 0);
    }

    private static String version(final String text) {
        return "a dotted version of " + text.split("\\.").length + " parts";
    }

    private static String base64(final String text) {
        final boolean url = text.indexOf('-') >= 0 || text.indexOf('_') >= 0;
        if (text.length() % 4 != 0) {
            return null;
        }
        final byte[] inside;
        try {
            inside = (url ? Base64.getUrlDecoder() : Base64.getDecoder()).decode(text);
        } catch (final IllegalArgumentException e) {
            return null;
        }
        final String kind = url ? "base64 for addresses" : "base64";
        // No word decodes to digits and dots by chance, so this holds for a short text too.
        final String dotted = new String(inside, StandardCharsets.ISO_8859_1);
        if (VERSION.matcher(dotted).matches()) {
            return kind + " with " + version(dotted) + " inside";
        }
        if (text.length() < 16 && !text.endsWith("=")) {
            return null;
        }
        // Words such as "application/json" have only signs that base64 has too.
        if (text.chars().noneMatch(sign -> sign >= 'A' && sign <= 'Z' || sign >= '0' && sign <= '9')) {
            return null;
        }
        try {
            final String read = StandardCharsets.UTF_8.newDecoder().decode(ByteBuffer.wrap(inside)).toString();
            if (read.chars().anyMatch(sign -> sign < ' ' && !Character.isWhitespace(sign))) {
                return kind + " with bytes inside";
            }
            Json.object(read);
            return kind + " with JSON inside";
        } catch (final CharacterCodingException e) {
            return kind + " with bytes inside";
        } catch (final Fault.Broken e) {
            return kind + " with text inside";
        }
    }

    private static String words(final String text) {
        return text.chars().anyMatch(Character::isWhitespace) ? "text of several words" : "text of one word";
    }

    private static String number(final String number) {
        if (number.length() > 40) {
            return "a number, very long";
        }
        if (!number.matches("-?\\d+")) {
            return "a number with a fraction or an exponent";
        }
        final BigInteger value = new BigInteger(number);
        final BigInteger size = value.abs();
        if (size.compareTo(TWO.pow(64)) >= 0) {
            return "a whole number beyond 64 bits";
        }
        final long much = size.bitLength() > 63 ? Long.MAX_VALUE : size.longValue();
        if (value.signum() > 0 && much >= 1_000_000_000L && much <= 4_102_444_800L) {
            return "a whole number, like a time in seconds";
        }
        if (value.signum() > 0 && much >= 1_000_000_000_000L && much <= 4_102_444_800_000L) {
            return "a whole number, like a time in milliseconds";
        }
        if (size.bitLength() > 31) {
            return "a whole number beyond 32 bits";
        }
        if (value.signum() < 0) {
            return much <= 20 ? "a whole number, -20 to -1" : "a whole number below -20";
        }
        return much <= 20 ? "a whole number, 0 to 20" : much <= 1000 ? "a whole number, 21 to 1000" : "a whole number over 1000";
    }
}
