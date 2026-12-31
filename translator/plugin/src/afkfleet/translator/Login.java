package afkfleet.translator;

import java.math.BigInteger;
import java.net.InetSocketAddress;
import java.nio.charset.StandardCharsets;
import java.security.AlgorithmParameters;
import java.security.GeneralSecurityException;
import java.security.KeyFactory;
import java.security.KeyPair;
import java.security.PrivateKey;
import java.security.PublicKey;
import java.security.SecureRandom;
import java.security.Signature;
import java.security.interfaces.ECPublicKey;
import java.security.spec.ECGenParameterSpec;
import java.security.spec.ECParameterSpec;
import java.security.spec.ECPrivateKeySpec;
import java.security.spec.X509EncodedKeySpec;
import java.util.Base64;
import java.util.UUID;

import com.google.gson.JsonObject;
import com.google.gson.JsonParser;
import net.raphimc.viabedrock.protocol.storage.AuthData;

/**
 * One bot's login, as the agent handed it over for one connection. No fault and no text of this class names a part
 * of it, and it has no words for itself: Java's own `toString` gives a class and a number.
 */
final class Login {
    private static final SecureRandom RANDOM = new SecureRandom();

    /** The one-time key's hash. The key itself isn't kept. */
    final byte[] key;
    /** Where the agent's gate for this one connection listens: where the login came from. */
    final InetSocketAddress gate;
    /** The server's name and port as the bot's owner wrote them. Nobody here looks the name up. */
    final String host;
    final int port;
    final UUID device;
    /** Microsoft's word for who this is, and the key that it names. Both null once the login was sent. */
    volatile String token;
    volatile KeyPair keys;
    /** The account's number and name, out of the token. */
    final String xuid;
    final String name;
    /** Whether the token is signed by nobody but its own key, which only a server that checks no logins takes. */
    final boolean selfSigned;
    /** How the gate reaches the server, "https" or "http", as it said in its answer to the question. Null before that. */
    volatile String scheme;
    /** Whether it said yes and named no scheme. */
    volatile boolean unnamed;

    /**
     * @param number the private number, highest byte first
     * @throws Refused the token isn't one, or the number and the token don't belong together
     */
    Login(final byte[] key, final InetSocketAddress gate, final String host, final int port, final UUID device, final byte[] number, final String token) throws Refused {
        this.key = key;
        this.gate = gate;
        this.host = host;
        this.port = port;
        this.device = device;
        this.token = token;
        try {
            final String[] parts = token.split("\\.", -1);
            if (parts.length != 3) {
                throw new Refused(Answer.MISMATCHED);
            }
            JsonParser.parseString(text(parts[0])).getAsJsonObject();
            final JsonObject claims = JsonParser.parseString(text(parts[1])).getAsJsonObject();
            this.xuid = claims.getAsJsonPrimitive("xid").getAsString();
            this.name = claims.getAsJsonPrimitive("xname").getAsString();
            final PublicKey named = KeyFactory.getInstance("EC").generatePublic(
                    new X509EncodedKeySpec(Base64.getDecoder().decode(claims.getAsJsonPrimitive("cpk").getAsString())));
            final PrivateKey ours = KeyFactory.getInstance("EC").generatePrivate(new ECPrivateKeySpec(new BigInteger(1, number), curve()));
            if (!isOnP384(named) || !belong(ours, named)) {
                throw new Refused(Answer.MISMATCHED);
            }
            this.keys = new KeyPair(named, ours);
            this.selfSigned = isSigned(named, parts);
        } catch (final Exception fault) {
            throw new Refused(Answer.MISMATCHED);
        }
    }

    /** P-384, which every key of Bedrock's is on. */
    static ECParameterSpec curve() throws GeneralSecurityException {
        final AlgorithmParameters parameters = AlgorithmParameters.getInstance("EC");
        parameters.init(new ECGenParameterSpec("secp384r1"));
        return parameters.getParameterSpec(ECParameterSpec.class);
    }

    private static boolean isOnP384(final PublicKey key) throws GeneralSecurityException {
        final ECParameterSpec curve = curve();
        return key instanceof ECPublicKey of && of.getParams().getCurve().equals(curve.getCurve()) && of.getParams().getOrder().equals(curve.getOrder());
    }

    /** Whether the one key opens what the other closed, by trying it: a signature of random bytes. */
    private static boolean belong(final PrivateKey ours, final PublicKey named) throws GeneralSecurityException {
        final byte[] bytes = new byte[32];
        RANDOM.nextBytes(bytes);
        final Signature signature = Signature.getInstance("SHA384withECDSA");
        signature.initSign(ours);
        signature.update(bytes);
        final byte[] signed = signature.sign();
        signature.initVerify(named);
        signature.update(bytes);
        return signature.verify(signed);
    }

    /** Whether the token's own key signed it. Another's signature isn't looked at: that's the server's to do. */
    private static boolean isSigned(final PublicKey named, final String[] parts) throws GeneralSecurityException {
        final Signature signature = Signature.getInstance("SHA384withECDSAinP1363Format");
        signature.initVerify(named);
        signature.update((parts[0] + "." + parts[1]).getBytes(StandardCharsets.US_ASCII));
        final byte[] signed = Base64.getUrlDecoder().decode(parts[2]);
        return signed.length == 96 && signature.verify(signed);
    }

    /** The login was sent, or its connection is over: nothing needs the token and the key any more. */
    void forget() {
        this.token = null;
        this.keys = null;
    }

    /**
     * What stands in ViaBedrock's place for a login once it was sent, since every line of chat names the account's
     * number again: that number and the name, with no key, in a token that nobody signed.
     */
    AuthData standIn() {
        final JsonObject claims = new JsonObject();
        claims.addProperty("xid", this.xuid);
        claims.addProperty("xname", this.name);
        final Base64.Encoder encoder = Base64.getUrlEncoder().withoutPadding();
        return new AuthData(encoder.encodeToString("{}".getBytes(StandardCharsets.UTF_8)) + "." + encoder.encodeToString(claims.toString().getBytes(StandardCharsets.UTF_8)) + ".", null);
    }

    private static String text(final String part) {
        return new String(Base64.getUrlDecoder().decode(part), StandardCharsets.UTF_8);
    }
}
