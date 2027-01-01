package afkfleet.translator;

import java.net.SocketAddress;
import java.security.KeyPair;

import com.viaversion.viaversion.api.connection.UserConnection;
import com.viaversion.viaversion.api.protocol.version.ProtocolVersion;
import io.netty.channel.Channel;
import io.netty.channel.ChannelFuture;
import io.netty.channel.ChannelFutureListener;
import net.raphimc.netminecraft.netty.connection.NetClient;
import net.raphimc.viaproxy.ViaProxy;
import net.raphimc.viaproxy.plugins.events.Proxy2ServerHandlerCreationEvent;
import net.raphimc.viaproxy.proxy.proxy2server.Proxy2ServerChannelInitializer;
import net.raphimc.viaproxy.proxy.proxy2server.Proxy2ServerHandler;
import net.raphimc.viaproxy.proxy.session.BedrockProxyConnection;
import org.cloudburstmc.netty.channel.nethernet.config.NetherChannelOption;
import org.cloudburstmc.netty.util.nethernet.OperatorIdentity;

/** One bot's connection through ViaProxy, with our words at its end instead of ViaProxy's. */
final class BotConnection extends BedrockProxyConnection {
    /** In the place of a bot's identity: the transport takes no empty one. */
    private static final OperatorIdentity NOBODY = OperatorIdentity.fromToken(new KeyPair(null, null), "", "");

    final Login login;
    private final Waiting waiting;
    private volatile boolean reached;

    /** The same as ViaProxy makes for a Bedrock server (Client2ProxyHandler), but for the class and the login. */
    BotConnection(final Channel bot, final Login login, final Waiting waiting) {
        super(new Proxy2ServerChannelInitializer(() -> ViaProxy.EVENT_MANAGER.call(
                new Proxy2ServerHandlerCreationEvent(new Proxy2ServerHandler(), false)).getHandler()), bot);
        this.login = login;
        this.waiting = waiting;
    }

    /** Dials the login's own gate, whatever server ViaProxy names. */
    @Override
    public ChannelFuture connectToServer(final SocketAddress server, final ProtocolVersion version) {
        // It's told before ViaProxy's own listeners, which end the connection where this failed.
        return super.connectToServer(this.login.gate, version).addListener((ChannelFutureListener) connected -> {
            this.reached(connected.isSuccess());
            this.waiting.release(this.login);
            connected.channel().config().setOption(NetherChannelOption.NETHER_CLIENT_IDENTITY, NOBODY); // the offer's was used
        });
    }

    void reached(final boolean reached) {
        this.reached = reached;
    }

    /**
     * Every end that ViaProxy, ViaVersion or ViaBedrock gives a connection by a fault comes through here, with a
     * text that can name anything the fault knew of. It's let go unread.
     */
    @Override
    public void kickClient(final String words) {
        this.lastCounts();
        super.kickClient(this.ending().words());
    }

    /** What the plugin remembers belongs to the thread of the server's side. From any other one its last counts are lost. */
    private void lastCounts() {
        final UserConnection user = this.getUserConnection();
        if (user != null && user.has(Session.class) && user.getChannel().eventLoop().inEventLoop()) {
            user.get(Session.class).unread.tell();
        }
    }

    private Ending ending() {
        return this.reached || this.login.unnamed ? Ending.FAULT : Ending.NO_CONNECTION;
    }

    /** The bot's connection that this one is the server's side of, or null where it's none of ours. */
    static BotConnection of(final Channel server) {
        final NetClient connection = fromChannel(server);
        return connection instanceof BotConnection ours ? ours : null;
    }
}
