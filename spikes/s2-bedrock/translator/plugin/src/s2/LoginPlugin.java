package s2;

import java.nio.charset.StandardCharsets;
import java.security.KeyPair;
import java.security.KeyPairGenerator;
import java.security.spec.ECGenParameterSpec;
import java.time.Instant;
import java.time.temporal.ChronoUnit;
import java.util.Base64;
import java.util.Date;
import java.util.UUID;

import io.jsonwebtoken.Jwts;
import io.netty.util.AttributeKey;
import net.lenni0451.lambdaevents.EventHandler;
import net.raphimc.viabedrock.protocol.storage.AuthData;
import net.raphimc.viaproxy.ViaProxy;
import net.raphimc.viaproxy.plugins.ViaProxyPlugin;
import net.raphimc.viaproxy.plugins.events.FillPlayerDataEvent;
import net.raphimc.viaproxy.plugins.events.Proxy2ServerChannelInitializeEvent;
import net.raphimc.viaproxy.plugins.events.types.ITyped;
import org.cloudburstmc.netty.channel.nethernet.config.NetherChannelOption;
import org.cloudburstmc.netty.util.nethernet.OperatorIdentity;

/**
 * Spike S2: gives each connection a login of its own, from outside ViaProxy's accounts.
 *
 * <p>A Bedrock login is needed twice, with one key: the transport's offer carries an identity (a
 * token naming the key, and the key's signature over the connection's fingerprints), and the login
 * packet carries the token again. ViaProxy fills both from an account of its own and, without one,
 * sends no identity, which Geyser refuses whatever its settings. Here both are made on the spot,
 * signed by nobody but the key itself, which only a server with its login check off takes. In the
 * product the same two places would take the token and the key fleet-server handed over.
 */
public final class LoginPlugin extends ViaProxyPlugin {
    private static final AttributeKey<KeyPair> KEY = AttributeKey.valueOf("s2-session-key");

    @Override
    public void onEnable() {
        ViaProxy.EVENT_MANAGER.register(this);
        if ("1".equals(System.getenv("S2_CLICKS"))) {
            ViaProxy.EVENT_MANAGER.register(new Clicks());
        }
    }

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
                OperatorIdentity.fromToken(key, token(key, "player"), "afkfleet-s2"));
    }

    /** The login packet's token: the same key, with the name the bot joined by. */
    @EventHandler
    public void onLogin(final FillPlayerDataEvent event) throws Exception {
        final var connection = event.getProxyConnection();
        final KeyPair key = connection.getChannel().attr(KEY).get();
        final String name = connection.getGameProfile().name();
        connection.getUserConnection().put(new AuthData(token(key, name), key,
                UUID.nameUUIDFromBytes(("s2-device:" + name).getBytes(StandardCharsets.UTF_8))));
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
