package afkfleet.translator;

import java.net.InetSocketAddress;
import java.time.Duration;

import com.viaversion.viaversion.api.Via;
import net.lenni0451.lambdaevents.EventHandler;
import net.raphimc.netminecraft.netty.connection.NetClient;
import net.raphimc.viabedrock.protocol.BedrockProtocol;
import net.raphimc.viaproxy.plugins.events.PreConnectEvent;
import net.raphimc.viaproxy.plugins.events.Proxy2ServerChannelInitializeEvent;
import net.raphimc.viaproxy.plugins.events.ProxySessionCreationEvent;
import net.raphimc.viaproxy.plugins.events.ProxyStartEvent;
import net.raphimc.viaproxy.plugins.events.types.ITyped;
import net.raphimc.viaproxy.proxy.session.ProxyConnection;
import org.cloudburstmc.netty.channel.nethernet.signaling.HttpSignalingSettings;

/**
 * Who gets through ViaProxy, and as what. ViaProxy goes on when a handler of an event fails: it only writes the
 * fault down. So each one here refuses first and lifts its refusal last, and whatever fails, nobody gets through.
 */
public final class Door {
    /** For a login's message and its answer. */
    private static final Duration PATIENCE = Duration.ofSeconds(5);

    private final Waiting waiting = new Waiting(System::nanoTime);
    private final InetSocketAddress logins;
    private volatile boolean ready;

    /** @param logins where the agent hands over the bots' logins */
    Door(final InetSocketAddress logins) {
        this.logins = logins;
    }

    /** Before ViaProxy listens. ViaVersion's own start is over by then; ViaBedrock's tables may still be filling, which is waited for. */
    @EventHandler
    public void onStart(final ProxyStartEvent event) {
        try {
            Via.getManager().getProtocolManager().completeMappingDataLoading(BedrockProtocol.class);
            Handlers.put(Via.getManager().getProtocolManager().getProtocol(BedrockProtocol.class));
            // The transport has one client for all connections, so once is enough.
            Current.tell(HttpSignalingSettings.DEFAULT);
            new LoginSocket(this.waiting, PATIENCE).listen(this.logins);
            this.ready = true;
            Say.READY.say();
        } catch (final Throwable fault) {
            Say.NOT_READY.say();
        }
    }

    /** Before anything is dialled. */
    @EventHandler
    public void onBot(final PreConnectEvent event) {
        event.setCancelMessage(Ending.NOT_READY.words()); // that refuses it
        event.setCancelled(!this.ready);
    }

    /** The server's side of a bot's connection becomes one of ours. */
    @EventHandler
    public void onSession(final ProxySessionCreationEvent<NetClient> event) {
        if (event.getProxySession() instanceof ProxyConnection viaProxys) {
            event.setProxySession(new BotConnection(viaProxys.getC2P()));
        }
    }

    /** Before that side gets its handlers and dials. One that isn't ours doesn't. */
    @EventHandler
    public void onChannel(final Proxy2ServerChannelInitializeEvent event) {
        if (event.getType() == ITyped.Type.PRE) {
            event.setCancelled(BotConnection.of(event.getChannel()) == null);
        }
    }
}
