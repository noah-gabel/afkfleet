package afkfleet.translator;

import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.net.InetSocketAddress;
import java.net.Socket;
import java.nio.charset.StandardCharsets;
import java.security.GeneralSecurityException;
import java.security.KeyPair;
import java.security.KeyPairGenerator;
import java.security.SecureRandom;
import java.security.Signature;
import java.security.interfaces.ECPrivateKey;
import java.security.spec.ECGenParameterSpec;
import java.util.Base64;
import java.util.HexFormat;

/** The agent's side of a login (../protocol/README.md, A), with a made-up one: signed by its own key, as no real account's is. */
class Hand {
    byte[] magic = {'A', 'F', 'K', 'T'};
    int version = 1;
    final byte[] key = new byte[32];
    int gate = 40001;
    int port = 19133;
    byte[] host = "mc.example.com".getBytes(StandardCharsets.US_ASCII);
    byte[] device = HexFormat.of().parseHex("0123456789ab4def8123456789abcdef");
    byte[] number;
    byte[] token;
    byte[] behind = {};

    Hand() throws GeneralSecurityException {
        new SecureRandom().nextBytes(this.key);
        final KeyPair pair = pair("secp384r1");
        this.number = number(pair);
        this.token = token(pair, "planted-name", "").getBytes(StandardCharsets.US_ASCII);
    }

    byte[] bytes() throws IOException {
        final ByteArrayOutputStream out = new ByteArrayOutputStream();
        out.write(this.magic);
        out.write(this.version);
        out.write(this.key);
        two(out, this.gate);
        two(out, this.port);
        out.write(this.host.length);
        out.write(this.host);
        out.write(this.device);
        out.write(this.number);
        two(out, this.token.length);
        out.write(this.token);
        out.write(this.behind);
        return out.toByteArray();
    }

    /** What the bot names as its server's host afterwards. */
    String handshake() {
        return HexFormat.of().formatHex(this.key);
    }

    /** Hands it over and answers the byte that came back, or -1 where none did. */
    int over(final InetSocketAddress to) throws IOException {
        return over(to, this.bytes());
    }

    static int over(final InetSocketAddress to, final byte[]... pieces) throws IOException {
        try (Socket socket = new Socket(to.getAddress(), to.getPort())) {
            socket.setSoTimeout(20_000);
            socket.setTcpNoDelay(true);
            for (final byte[] piece : pieces) {
                socket.getOutputStream().write(piece);
                socket.getOutputStream().flush();
            }
            return answer(socket);
        }
    }

    /** The one byte, and that nothing follows it. */
    static int answer(final Socket socket) throws IOException {
        final int answer = socket.getInputStream().read();
        if (answer >= 0 && socket.getInputStream().read() >= 0) {
            throw new AssertionError("more than one byte came back");
        }
        return answer;
    }

    static KeyPair pair(final String curve) throws GeneralSecurityException {
        final KeyPairGenerator generator = KeyPairGenerator.getInstance("EC");
        generator.initialize(new ECGenParameterSpec(curve));
        return generator.generateKeyPair();
    }

    static byte[] number(final KeyPair pair) {
        final byte[] value = ((ECPrivateKey) pair.getPrivate()).getS().toByteArray();
        final byte[] number = new byte[48];
        final int length = Math.min(value.length, number.length);
        System.arraycopy(value, value.length - length, number, number.length - length, length);
        return number;
    }

    /** A token for this key, by this key. */
    static String token(final KeyPair pair, final String name, final String more) throws GeneralSecurityException {
        return signed(pair, "{\"cpk\":\"" + Base64.getEncoder().encodeToString(pair.getPublic().getEncoded()) + "\",\"xid\":\"2535400000000007\",\"xname\":\"" + name + "\",\"exp\":" + (System.currentTimeMillis() / 1000 + 3600) + more + "}");
    }

    static String signed(final KeyPair by, final String claims) throws GeneralSecurityException {
        final Base64.Encoder encoder = Base64.getUrlEncoder().withoutPadding();
        final String unsigned = encoder.encodeToString("{\"alg\":\"ES384\"}".getBytes(StandardCharsets.UTF_8)) + "." + encoder.encodeToString(claims.getBytes(StandardCharsets.UTF_8));
        final Signature signature = Signature.getInstance("SHA384withECDSAinP1363Format");
        signature.initSign(by.getPrivate());
        signature.update(unsigned.getBytes(StandardCharsets.US_ASCII));
        return unsigned + "." + encoder.encodeToString(signature.sign());
    }

    private static void two(final ByteArrayOutputStream out, final int number) {
        out.write(number >> 8);
        out.write(number);
    }
}
