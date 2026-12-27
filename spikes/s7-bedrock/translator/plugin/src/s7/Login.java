package s7;

import java.nio.charset.StandardCharsets;
import java.security.KeyPair;
import java.security.KeyPairGenerator;
import java.security.spec.ECGenParameterSpec;
import java.time.Instant;
import java.time.temporal.ChronoUnit;
import java.util.Base64;
import java.util.Date;
import java.util.List;
import java.util.Map;
import java.util.UUID;

import com.viaversion.viaversion.api.Via;
import com.viaversion.viaversion.api.connection.UserConnection;
import io.jsonwebtoken.Jwts;
import io.netty.util.AttributeKey;
import net.lenni0451.lambdaevents.EventHandler;
import net.raphimc.viabedrock.api.util.ServerBlacklist;
import net.raphimc.viabedrock.protocol.provider.SkinProvider;
import net.raphimc.viabedrock.protocol.storage.AuthData;
import net.raphimc.viabedrock.protocol.storage.HandshakeStorage;
import net.raphimc.viaproxy.plugins.events.FillPlayerDataEvent;
import net.raphimc.viaproxy.plugins.events.Proxy2ServerChannelInitializeEvent;
import net.raphimc.viaproxy.plugins.events.types.ITyped;
import org.cloudburstmc.netty.channel.nethernet.config.NetherChannelOption;
import org.cloudburstmc.netty.util.nethernet.OperatorIdentity;

/**
 * Gives each connection a login of its own, from outside ViaProxy's accounts (spike S2's work).
 *
 * <p>A Bedrock login is needed twice, with one key: the transport's offer carries an identity (a
 * token naming the key, and the key's signature over the connection's fingerprints), and the login
 * packet carries the token again. ViaProxy fills both from an account of its own and, without one,
 * sends no identity, which Geyser refuses whatever its settings. Here both are made on the spot,
 * signed by nobody but the key itself, which only a server with its login check off takes. In the
 * product the same two places would take the token and the key fleet-server handed over.
 */
public final class Login {
    private static final AttributeKey<KeyPair> KEY = AttributeKey.valueOf("s7-session-key");
    /**
     * The server's own name, when the translator dials the gate in its place: ViaBedrock's list of
     * servers that ban such players goes by the name, so it must stay the real one. `listed` takes
     * a name from that list itself, to see that it still refuses.
     */
    private static final String SERVER = System.getenv("S7_SERVER_NAME");

    /** The transport's identity: set before the channel connects. The player's name isn't known yet. */
    @EventHandler
    public void onChannel(final Proxy2ServerChannelInitializeEvent event) throws Exception {
        if (event.getType() != ITyped.Type.PRE || event.isLegacyPassthrough()) {
            return;
        }
        final KeyPairGenerator generator = KeyPairGenerator.getInstance("EC");
        generator.initialize(new ECGenParameterSpec("secp384r1"));
        final KeyPair key = generator.generateKeyPair();
        event.getChannel().attr(KEY).set(key);
        event.getChannel().config().setOption(NetherChannelOption.NETHER_CLIENT_IDENTITY,
                OperatorIdentity.fromToken(key, token(key, "player"), "afkfleet-s7"));
    }

    /**
     * ViaBedrock's login calls itself a Windows PC with a mainboard of some maker. The bot is on none,
     * so the device's name says what it is. What else a login must hold stays as ViaBedrock has it.
     */
    static void honestDevice() {
        Via.getManager().getProviders().use(SkinProvider.class, new SkinProvider() {
            @Override
            public Map<String, Object> getClientPlayerSkin(final UserConnection user) {
                final Map<String, Object> claims = super.getClientPlayerSkin(user);
                claims.put("DeviceModel", "afkfleet bot");
                return claims;
            }
        });
    }

    /** The login packet's token: the same key, with the name the bot joined by. */
    @EventHandler
    public void onLogin(final FillPlayerDataEvent event) throws Exception {
        final var connection = event.getProxyConnection();
        if (SERVER != null) {
            final HandshakeStorage dialled = connection.getUserConnection().get(HandshakeStorage.class);
            connection.getUserConnection().put(new HandshakeStorage(dialled.protocolVersion(), serverName(), dialled.port()));
        }
        final KeyPair key = connection.getChannel().attr(KEY).get();
        final String name = connection.getGameProfile().name();
        connection.getUserConnection().put(new AuthData(token(key, name), key,
                UUID.nameUUIDFromBytes(("s7-device:" + name).getBytes(StandardCharsets.UTF_8))));
    }

    private static String serverName() throws ReflectiveOperationException {
        if (!SERVER.equals("listed")) {
            return SERVER;
        }
        final var list = ServerBlacklist.class.getDeclaredField("BLACKLISTED_HOSTS");
        list.setAccessible(true);
        return (String) ((List<?>) list.get(null)).get(0);
    }

    /** A token no service signed: `cpk` is the key it belongs to, `xid` and `xname` who it's for. */
    private static String token(final KeyPair key, final String name) {
        // An offline stand-in for the account's number: the same for a name every time.
        final long xuid = 2_535_400_000_000_000L + Integer.toUnsignedLong(name.hashCode());
        final Instant now = Instant.now();
        return Jwts.builder()
                .signWith(key.getPrivate(), Jwts.SIG.ES384)
                .claim("cpk", Base64.getEncoder().encodeToString(key.getPublic().getEncoded()))
                .claim("xid", Long.toString(xuid))
                .claim("xname", name)
                .issuedAt(Date.from(now))
                .expiration(Date.from(now.plus(1, ChronoUnit.HOURS)))
                .compact();
    }
}
