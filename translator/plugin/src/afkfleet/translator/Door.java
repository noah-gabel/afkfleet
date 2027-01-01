package afkfleet.translator;

import java.net.InetSocketAddress;
import java.time.Duration;
import java.util.HexFormat;
import java.util.regex.Pattern;

import com.viaversion.viaversion.api.Via;
import io.netty.util.AttributeKey;
import net.lenni0451.lambdaevents.EventHandler;
import net.raphimc.netminecraft.constants.IntendedState;
import net.raphimc.netminecraft.netty.connection.NetClient;
import net.raphimc.viabedrock.protocol.BedrockProtocol;
import net.raphimc.viabedrock.protocol.storage.AuthData;
import net.raphimc.viabedrock.protocol.storage.HandshakeStorage;
import net.raphimc.viaproxy.plugins.events.FillPlayerDataEvent;
import net.raphimc.viaproxy.plugins.events.PreConnectEvent;
import net.raphimc.viaproxy.plugins.events.ProtocolTranslatorInitEvent;
import net.raphimc.viaproxy.plugins.events.Proxy2ServerChannelInitializeEvent;
import net.raphimc.viaproxy.plugins.events.ProxySessionCreationEvent;
import net.raphimc.viaproxy.plugins.events.ProxyStartEvent;
import net.raphimc.viaproxy.plugins.events.types.ITyped;
import net.raphimc.viaproxy.proxy.session.ProxyConnection;
import org.cloudburstmc.netty.channel.nethernet.config.NetherChannelOption;
import org.cloudburstmc.netty.channel.nethernet.signaling.HttpSignalingSettings;
import org.cloudburstmc.netty.util.nethernet.OperatorIdentity;

/**
 * Who gets through ViaProxy, and as whom: a bot whose login the agent handed over just before, once. ViaProxy goes
 * on when a handler of an event fails: it only writes the fault down. So each one here refuses first and lifts its
 * refusal last, and whatever fails, nobody gets through.
 */
public final class Door {
    /** For a login's message and its answer. */
    private static final Duration PATIENCE = Duration.ofSeconds(5);
    /** The one-time key, as the bot names it for its server's host. */
    private static final Pattern KEY = Pattern.compile("[0-9a-f]{64}");
    private static final AttributeKey<Login> LOGIN = AttributeKey.valueOf("afkfleet-login");
    /** Who issues the accounts' tokens: the transport puts it beside the token, as ViaProxy has it for an account of its own. */
    private static final String ISSUER = "https://authorization.franchise.minecraft-services.net/";

    private final Waiting waiting;
    private final InetSocketAddress logins;
    /** Where it listens for logins once it's ready, and null before that. */
    volatile InetSocketAddress ready;

    /** @param logins where the agent hands over the bots' logins */
    Door(final Waiting waiting, final InetSocketAddress logins) {
        this.waiting = waiting;
        this.logins = logins;
    }

    /** ViaVersion starts next, and would look on the web for an update of itself. It asks its settings right after this. */
    @EventHandler
    public void onViaVersion(final ProtocolTranslatorInitEvent event) {
        event.registerPlatform(() -> {
            Via.getConfig().setCheckForUpdates(false);
            return null;
        });
    }

    /** Before ViaProxy listens. ViaVersion's own start is over by then; ViaBedrock's tables may still be filling, which is waited for. */
    @EventHandler
    public void onStart(final ProxyStartEvent event) {
        try {
            Via.getManager().getProtocolManager().completeMappingDataLoading(BedrockProtocol.class);
            Handlers.put(Via.getManager().getProtocolManager().getProtocol(BedrockProtocol.class));
            // The transport has one client for all connections, so once is enough.
            GateClient.put(HttpSignalingSettings.DEFAULT, this.waiting);
            this.ready = new LoginSocket(this.waiting, PATIENCE).listen(this.logins);
            Say.READY.say();
        } catch (final Throwable fault) {
            Say.NOT_READY.say();
        }
    }

    /**
     * Before anything is dialled. A bot comes with the key of its login, and then its gate is dialled, not the
     * server ViaProxy was started with. Nobody else gets anywhere, and nobody is told a server's status.
     */
    @EventHandler
    public void onBot(final PreConnectEvent event) {
        event.setCancelMessage(Ending.FAULT.words()); // that refuses it
        if (this.ready == null) {
            event.setCancelMessage(Ending.NOT_READY.words());
            return;
        }
        final String host = event.getClientHandshakeAddress() == null ? "" : event.getClientHandshakeAddress().getHost();
        final Login login = event.getIntendedState() == IntendedState.LOGIN && KEY.matcher(host).matches()
                ? this.waiting.claim(Message.hash(HexFormat.of().parseHex(host)), ((InetSocketAddress) event.getClientChannel().remoteAddress()).getAddress())
                : null;
        if (login == null) {
            Say.STRANGER.say();
            event.setCancelMessage(Ending.NO_LOGIN.words());
            return;
        }
        event.getClientChannel().closeFuture().addListener(closed -> {
            this.waiting.release(login);
            login.forget();
        });
        event.getClientChannel().attr(LOGIN).set(login);
        event.setServerAddress(login.gate);
        event.setCancelled(false);
    }

    /** The server's side of a bot's connection becomes one of ours, with the bot's login. */
    @EventHandler
    public void onSession(final ProxySessionCreationEvent<NetClient> event) {
        if (event.getProxySession() instanceof ProxyConnection viaProxys) {
            final Login login = viaProxys.getC2P().attr(LOGIN).getAndSet(null);
            if (login != null) {
                event.setProxySession(new BotConnection(viaProxys.getC2P(), login, this.waiting));
            }
        }
    }

    /** Before that side gets its handlers and dials: the transport's offer to the server carries the login's token. One that isn't ours is never dialled. */
    @EventHandler
    public void onChannel(final Proxy2ServerChannelInitializeEvent event) {
        if (event.getType() != ITyped.Type.PRE) {
            return;
        }
        event.setCancelled(true);
        final BotConnection connection = BotConnection.of(event.getChannel());
        if (connection != null) {
            event.getChannel().config().setOption(NetherChannelOption.NETHER_CLIENT_IDENTITY,
                    OperatorIdentity.fromToken(connection.login.keys, connection.login.token, ISSUER));
            event.setCancelled(false);
        }
    }

    /**
     * Before the bot's hello goes to ViaBedrock, which writes the login from what it finds here. With nothing here
     * it would make one up: {@link Handlers#hello} refuses that. The server's own name and port take the place of
     * the key that the bot named.
     */
    @EventHandler
    public void onHello(final FillPlayerDataEvent event) {
        if (event.getProxyConnection() instanceof BotConnection connection) {
            final Login login = connection.login;
            final var user = connection.getUserConnection();
            user.put(new HandshakeStorage(user.get(HandshakeStorage.class).protocolVersion(), login.host, login.port));
            user.put(new AuthData(login.token, login.keys, login.device));
        }
    }
}
