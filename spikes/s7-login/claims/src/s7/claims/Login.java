package s7.claims;

import java.nio.BufferUnderflowException;
import java.nio.ByteBuffer;
import java.nio.ByteOrder;
import java.nio.charset.CharacterCodingException;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.Base64;
import java.util.List;

/**
 * A login as it arrived, taken apart by hand: nothing here knows a claim's name, so nothing is dropped.
 *
 * @param protocol the version the packet names
 * @param envelope the login's tokens: an object with what the game calls the authentication
 * @param client   the client data
 * @param more     whether anything follows these two, which neither Geyser nor ViaBedrock knows of
 */
record Login(int protocol, Json envelope, Token client, boolean more) {

    /** A token's two readable parts. Nobody checks its signature here. */
    record Token(Json header, Json claims) {
        static Token read(final String compact) throws Fault.Broken {
            final String[] parts = compact.split("\\.", -1);
            if (parts.length != 3) {
                throw Fault.TOKEN.broken();
            }
            return new Token(Json.object(decoded(parts[0])), Json.object(decoded(parts[1])));
        }

        private static String decoded(final String part) throws Fault.Broken {
            try {
                return text(Base64.getUrlDecoder().decode(part));
            } catch (final IllegalArgumentException | CharacterCodingException e) {
                throw Fault.TOKEN.broken();
            }
        }
    }

    /** Reads the packet behind its number: the version, the length of the rest, and the two parts. */
    static Login read(final byte[] packet) throws Fault.Broken {
        final int protocol;
        final byte[] envelope;
        final byte[] client;
        final boolean more;
        try {
            final ByteBuffer in = ByteBuffer.wrap(packet);
            protocol = in.getInt();
            final int length = varint(in);
            if (length < 0 || length > in.remaining()) {
                throw Fault.LENGTHS.broken();
            }
            final ByteBuffer parts = in.slice(in.position(), length).order(ByteOrder.LITTLE_ENDIAN);
            envelope = part(parts);
            client = part(parts);
            more = parts.hasRemaining() || length < in.remaining();
        } catch (final BufferUnderflowException e) {
            throw Fault.LENGTHS.broken();
        }
        final Json tokens;
        try {
            tokens = Json.object(text(envelope));
        } catch (final Fault.Broken | CharacterCodingException e) {
            throw Fault.ENVELOPE.broken();
        }
        return new Login(protocol, tokens, Token.read(new String(client, StandardCharsets.ISO_8859_1)), more);
    }

    private static int varint(final ByteBuffer in) throws Fault.Broken {
        int value = 0;
        for (int shift = 0; shift < 35; shift += 7) {
            final byte next = in.get();
            value |= (next & 0x7f) << shift;
            if (next >= 0) {
                return value;
            }
        }
        throw Fault.LENGTHS.broken();
    }

    private static byte[] part(final ByteBuffer in) throws Fault.Broken {
        final int length = in.getInt();
        if (length < 0 || length > in.remaining()) {
            throw Fault.LENGTHS.broken();
        }
        final byte[] part = new byte[length];
        in.get(part);
        return part;
    }

    /** Unlike a String's own way, this doesn't put a sign in the place of bytes that aren't text. */
    private static String text(final byte[] bytes) throws CharacterCodingException {
        return StandardCharsets.UTF_8.newDecoder().decode(ByteBuffer.wrap(bytes)).toString();
    }

    /** The token that says who plays, or null where the login has none that can be read. */
    Token player() {
        return token(this.envelope.string("Token"));
    }

    /** The tokens of the older chain, those that can be read. */
    List<Token> chain() {
        final List<Token> tokens = new ArrayList<>();
        Json from = this.envelope;
        final String inside = this.envelope.string("Certificate");
        if (inside != null) {
            try {
                from = Json.read(inside);
            } catch (final Fault.Broken e) {
                return tokens;
            }
        }
        final Json chain = from.get("chain");
        if (chain != null) {
            for (final Json.Entry entry : chain.entries()) {
                final Token token = entry.value().kind() == Json.Kind.STRING ? token(entry.value().text()) : null;
                if (token != null) {
                    tokens.add(token);
                }
            }
        }
        return tokens;
    }

    private static Token token(final String compact) {
        try {
            return compact == null ? null : Token.read(compact);
        } catch (final Fault.Broken e) {
            return null;
        }
    }

    /** Whether the rig made it up: only the rig's tokens name this key. */
    boolean madeUp() {
        final List<Token> all = this.chain();
        if (this.player() != null) {
            all.add(this.player());
        }
        return all.stream().anyMatch(token -> "s7-rig".equals(token.header.string("kid")));
    }

    /** Each value in the login, wherever it stands. */
    List<Json> values() {
        final List<Json> values = new ArrayList<>();
        final List<Token> all = this.chain();
        all.add(this.client);
        if (this.player() != null) {
            all.add(this.player());
        }
        this.envelope.leaves(values::add);
        for (final Token token : all) {
            token.header.leaves(values::add);
            token.claims.leaves(values::add);
        }
        return values;
    }

    @Override
    public String toString() {
        return "a login";
    }
}
