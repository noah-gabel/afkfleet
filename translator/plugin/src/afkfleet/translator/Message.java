package afkfleet.translator;

import java.math.BigInteger;
import java.net.InetAddress;
import java.net.InetSocketAddress;
import java.nio.charset.StandardCharsets;
import java.security.GeneralSecurityException;
import java.security.MessageDigest;
import java.util.Arrays;
import java.util.UUID;

import io.netty.buffer.ByteBuf;
import net.raphimc.viabedrock.api.util.ServerBlacklist;

/**
 * One login as it comes in, byte by byte (../protocol/README.md, A). Its lengths are judged as soon as they're
 * there, so no more than the longest message is ever kept.
 */
final class Message {
    private static final byte[] MAGIC = {'A', 'F', 'K', 'T'};
    private static final int VERSION = 1;
    private static final int VERSION_AT = MAGIC.length;
    private static final int KEY_AT = VERSION_AT + 1;
    private static final int KEY = 32;
    private static final int GATE_AT = KEY_AT + KEY;
    private static final int PORT_AT = GATE_AT + 2;
    private static final int HOST_AT = PORT_AT + 2;
    private static final int HOST_LONGEST = 253;
    private static final int DEVICE = 16;
    private static final int NUMBER = 48;
    private static final int TOKEN_LONGEST = 16_384;
    static final int LONGEST = HOST_AT + 1 + HOST_LONGEST + DEVICE + NUMBER + 2 + TOKEN_LONGEST;

    /** With room for one byte too many, which is how a message that goes on is known. */
    private final byte[] bytes = new byte[LONGEST + 1];
    private int length;

    /** Takes what came, as far as it can be a part of a message, and leaves nothing of it in the network's own memory. */
    void take(final ByteBuf came) {
        final int all = came.readableBytes();
        final int taken = Math.min(all, this.bytes.length - this.length);
        came.getBytes(came.readerIndex(), this.bytes, this.length, taken);
        came.setZero(came.readerIndex(), all);
        this.length += taken;
    }

    /**
     * Whether all of it is here.
     *
     * @throws Refused what's here can't be the beginning of a message
     */
    boolean isWhole() throws Refused {
        if (this.length >= MAGIC.length && !Arrays.equals(this.bytes, 0, MAGIC.length, MAGIC, 0, MAGIC.length)) {
            throw new Refused(Answer.UNREADABLE);
        }
        if (this.length > VERSION_AT && this.bytes[VERSION_AT] != VERSION) {
            throw new Refused(Answer.VERSION);
        }
        if (this.length <= HOST_AT) {
            return false;
        }
        within(this.hostLength(), HOST_LONGEST);
        if (this.length < this.tokenAt()) {
            return false;
        }
        within(this.tokenLength(), TOKEN_LONGEST);
        final int whole = this.tokenAt() + this.tokenLength();
        if (this.length > whole) {
            throw new Refused(Answer.UNREADABLE);
        }
        return this.length == whole;
    }

    /**
     * The login in a whole message.
     *
     * @param from who sent it, where its gate is too
     * @throws Refused a field is outside its rule
     */
    Login login(final InetAddress from) throws Refused {
        final int gate = this.number(GATE_AT);
        final int port = this.number(PORT_AT);
        final int deviceAt = HOST_AT + 1 + this.hostLength();
        final String host = new String(this.bytes, HOST_AT + 1, this.hostLength(), StandardCharsets.ISO_8859_1);
        final UUID device = new UUID(this.half(deviceAt), this.half(deviceAt + DEVICE / 2));
        final byte[] number = Arrays.copyOfRange(this.bytes, deviceAt + DEVICE, deviceAt + DEVICE + NUMBER);
        try {
            if (gate == 0 || port == 0 || !host.equals(Hosts.host(host)) || device.equals(new UUID(0, 0)) || !isPrivateNumber(number)) {
                throw new Refused(Answer.UNREADABLE);
            }
            for (int at = this.tokenAt(); at < this.length; at++) {
                if (this.bytes[at] <= ' ' || this.bytes[at] > '~') {
                    throw new Refused(Answer.UNREADABLE);
                }
            }
            if (ServerBlacklist.isBlacklisted(host)) {
                throw new Refused(Answer.LISTED);
            }
            return new Login(hash(Arrays.copyOfRange(this.bytes, KEY_AT, KEY_AT + KEY)), new InetSocketAddress(from, gate), host, port, device, number,
                    new String(this.bytes, this.tokenAt(), this.tokenLength(), StandardCharsets.US_ASCII));
        } finally {
            Arrays.fill(number, (byte) 0);
        }
    }

    void wipe() {
        Arrays.fill(this.bytes, (byte) 0);
    }

    /** What is kept of a one-time key. The key given here is overwritten. */
    static byte[] hash(final byte[] key) {
        try {
            return MessageDigest.getInstance("SHA-256").digest(key);
        } catch (final GeneralSecurityException fault) {
            throw new IllegalStateException("no SHA-256");
        } finally {
            Arrays.fill(key, (byte) 0);
        }
    }

    private static boolean isPrivateNumber(final byte[] number) throws Refused {
        try {
            final BigInteger value = new BigInteger(1, number);
            return value.signum() > 0 && value.compareTo(Login.curve().getOrder()) < 0;
        } catch (final GeneralSecurityException fault) {
            throw new Refused(Answer.UNREADABLE);
        }
    }

    private static void within(final int length, final int longest) throws Refused {
        if (length == 0 || length > longest) {
            throw new Refused(Answer.UNREADABLE);
        }
    }

    private int hostLength() {
        return this.bytes[HOST_AT] & 0xff;
    }

    private int tokenAt() {
        return HOST_AT + 1 + this.hostLength() + DEVICE + NUMBER + 2;
    }

    private int tokenLength() {
        return this.number(this.tokenAt() - 2);
    }

    private int number(final int at) {
        return (this.bytes[at] & 0xff) << 8 | this.bytes[at + 1] & 0xff;
    }

    private long half(final int at) {
        long half = 0;
        for (int i = 0; i < DEVICE / 2; i++) {
            half = half << 8 | this.bytes[at + i] & 0xff;
        }
        return half;
    }
}
