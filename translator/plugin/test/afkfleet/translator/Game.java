package afkfleet.translator;

import java.net.InetSocketAddress;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.function.Consumer;

import com.viaversion.viaversion.api.Via;
import com.viaversion.viaversion.api.connection.UserConnection;
import com.viaversion.viaversion.api.protocol.packet.Direction;
import com.viaversion.viaversion.api.protocol.packet.PacketWrapper;
import com.viaversion.viaversion.api.protocol.packet.State;
import com.viaversion.viaversion.exception.CancelException;
import com.viaversion.viaversion.platform.ViaChannelInitializer;
import io.netty.buffer.ByteBuf;
import io.netty.buffer.Unpooled;
import io.netty.channel.ChannelDuplexHandler;
import io.netty.channel.embedded.EmbeddedChannel;
import net.raphimc.viabedrock.protocol.BedrockProtocol;
import net.raphimc.viabedrock.protocol.ClientboundBedrockPackets;
import net.raphimc.viabedrock.protocol.data.ProtocolConstants;
import net.raphimc.viabedrock.protocol.types.BedrockTypes;
import net.raphimc.viaproxy.ViaProxy;

/** ViaProxy as it is, started in this process with the plugin in it, in a folder of its own. It listens on the machine's own loopback alone. */
final class Game {
    /** Where nothing listens, as in the image: no connection may ever go to ViaProxy's own idea of a server. */
    private static final String NOWHERE = "127.0.0.1:1";

    /** Where the logins are handed over, and where the bots connect. */
    static InetSocketAddress logins;
    static InetSocketAddress bots;

    private Game() {
    }

    /** Starts it and waits until it listens. */
    static void start() throws Exception {
        final Path folder = Files.createTempDirectory("afkfleet-game");
        System.setProperty("user.dir", folder.toString());
        System.setProperty("skipUpdateCheck", "true"); // as in the image
        final Door door = new Door(new Waiting(System::nanoTime), new InetSocketAddress("127.0.0.1", 0));
        ViaProxy.EVENT_MANAGER.register(door);
        final Thread main = new Thread(() -> {
            try {
                ViaProxy.injectedMain("the tests", new String[] {"cli", "--bind-address", "127.0.0.1:0",
                    "--backend-address", NOWHERE, "--backend-version", "Bedrock " + ProtocolConstants.BEDROCK_VERSION_NAME,
                    "--auth-method", "NONE"});
            } catch (final Throwable fault) {
                fault.printStackTrace();
            }
        }, "ViaProxy");
        main.setDaemon(true);
        main.start();
        final long until = System.nanoTime() + 60_000_000_000L;
        while (ViaProxy.getCurrentProxyServer() == null || ViaProxy.getCurrentProxyServer().getChannel() == null || !ViaProxy.getCurrentProxyServer().getChannel().isActive()) {
            if (System.nanoTime() > until || !main.isAlive()) {
                throw new IllegalStateException("ViaProxy didn't start");
            }
            Thread.sleep(20);
        }
        logins = door.ready;
        bots = (InetSocketAddress) ViaProxy.getCurrentProxyServer().getChannel().localAddress();
    }

    /** A connection to a made-up server, at this state of it. */
    static UserConnection user(final State state) {
        // As on a real event loop, no task runs in the middle of another, whatever that one sends.
        final EmbeddedChannel channel = new EmbeddedChannel() {
            private boolean busy;

            @Override
            public void runPendingTasks() {
                if (!this.busy) {
                    this.busy = true;
                    try {
                        super.runPendingTasks();
                    } finally {
                        this.busy = false;
                    }
                }
            }
        };
        channel.pipeline().addLast(Via.getManager().getInjector().getEncoderName(), new ChannelDuplexHandler());
        final UserConnection user = ViaChannelInitializer.createUserConnection(channel, true);
        user.getProtocolInfo().setProtocolVersion(ProtocolConstants.JAVA_VERSION);
        user.getProtocolInfo().setState(state);
        user.getProtocolInfo().getPipeline().add(protocol());
        return user;
    }

    static BedrockProtocol protocol() {
        return Via.getManager().getProtocolManager().getProtocol(BedrockProtocol.class);
    }

    /** Hands one packet of a server's to ViaBedrock, as bytes, the way it comes from the network. Answers what became of it. */
    static PacketWrapper from(final UserConnection user, final ClientboundBedrockPackets type, final Consumer<ByteBuf> content) throws Exception {
        final ByteBuf bytes = Unpooled.buffer();
        content.accept(bytes);
        final PacketWrapper packet = PacketWrapper.create(type.getId(), bytes, user);
        try {
            protocol().transform(Direction.CLIENTBOUND, State.PLAY, packet);
        } catch (final CancelException dropped) {
            packet.cancel();
        }
        return packet;
    }

    /** The next packet that went to the server on such a connection, or null. */
    static ByteBuf toServer(final UserConnection user) {
        return ((EmbeddedChannel) user.getChannel()).readOutbound();
    }

    /** The next packet that went to the bot on such a connection, by the plugin's own hand, or null. */
    static ByteBuf toBot(final UserConnection user) {
        return ((EmbeddedChannel) user.getChannel()).readInbound();
    }

    static void string(final ByteBuf to, final String text) {
        final byte[] bytes = text.getBytes(StandardCharsets.UTF_8);
        BedrockTypes.UNSIGNED_VAR_INT.writePrimitive(to, bytes.length);
        to.writeBytes(bytes);
    }
}
