package s7.claims;

import io.netty.bootstrap.Bootstrap;
import io.netty.buffer.ByteBuf;
import io.netty.buffer.Unpooled;
import io.netty.channel.Channel;
import io.netty.channel.ChannelHandlerContext;
import io.netty.channel.ChannelInboundHandlerAdapter;
import io.netty.channel.ChannelInitializer;
import io.netty.channel.MultiThreadIoEventLoopGroup;
import io.netty.channel.nio.NioIoHandler;
import org.cloudburstmc.netty.channel.nethernet.NetherNetChannelFactory;
import org.cloudburstmc.netty.channel.nethernet.config.NetherChannelOption;
import org.cloudburstmc.netty.util.nethernet.OperatorIdentity;
import org.cloudburstmc.protocol.bedrock.codec.v2259.Bedrock_v2259;
import org.cloudburstmc.protocol.bedrock.netty.BedrockBatchWrapper;
import org.cloudburstmc.protocol.bedrock.netty.BedrockPacketWrapper;
import org.cloudburstmc.protocol.bedrock.packet.DisconnectPacket;
import org.cloudburstmc.protocol.bedrock.packet.NetworkSettingsPacket;
import org.cloudburstmc.protocol.bedrock.packet.RequestNetworkSettingsPacket;
import org.cloudburstmc.protocol.common.util.VarInts;
import tel.schich.libdatachannel.LibDataChannelArchDetect;

import java.net.InetAddress;
import java.net.InetSocketAddress;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.List;
import java.util.concurrent.CountDownLatch;
import java.util.concurrent.TimeUnit;
import java.util.stream.Stream;

/**
 * The rig's made-up game: it joins the listener and sends the packets that rig/run.mjs put into /case, byte for
 * byte, as "1.packet", "2.packet" and so on. It prints its own address, which the search looks for, and what the
 * listener said at the end. With a file "leave" it goes by itself. {@link ByHand} writes its HTTP requests.
 */
public final class Client {
    private Client() { }

    public static void main(final String[] args) {
        try {
            play(args);
        } catch (final Throwable e) {
            System.out.println("no login: " + e.getClass().getSimpleName());
        }
        Runtime.getRuntime().halt(0); // the connection's threads would hold it
    }

    private static void play(final String[] args) throws Exception {
        final String host = args[0];
        final List<Path> packets;
        try (Stream<Path> files = Files.list(Path.of("/case"))) {
            packets = files.filter(file -> file.toString().endsWith(".packet")).sorted().toList();
        }
        final InetAddress to = InetAddress.getByName(host);
        System.out.println("address " + InetAddress.getLocalHost().getHostAddress());
        System.out.println("to " + to.getHostAddress());
        LibDataChannelArchDetect.initialize();
        final OperatorIdentity player = OperatorIdentity.generate("rig")
            .forPlayer(Files.readString(Path.of("/case/xuid")), Files.readString(Path.of("/case/name")));
        final CountDownLatch gone = new CountDownLatch(1);
        final Channel channel = new Bootstrap()
            .group(new MultiThreadIoEventLoopGroup(1, NioIoHandler.newFactory()))
            .channelFactory(NetherNetChannelFactory.client(new ByHand()))
            .option(NetherChannelOption.NETHER_CLIENT_IDENTITY, player)
            .handler(new ChannelInitializer<Channel>() {
                @Override
                protected void initChannel(final Channel channel) {
                    Listen.pipeline(channel, new Answers(packets));
                }
            })
            .connect(new InetSocketAddress(to, 19132)).sync().channel();
        channel.closeFuture().addListener(closed -> gone.countDown());
        final RequestNetworkSettingsPacket request = new RequestNetworkSettingsPacket();
        request.setProtocolVersion(2259);
        Listen.send(channel, request);
        System.out.println(gone.await(30, TimeUnit.SECONDS) ? "closed" : "still open");
    }

    private static final class Answers extends ChannelInboundHandlerAdapter {
        private final List<Path> packets;

        Answers(final List<Path> packets) {
            this.packets = packets;
        }

        @Override
        public void channelRead(final ChannelHandlerContext context, final Object message) throws Exception {
            final ByteBuf packet = (ByteBuf) message;
            try {
                final int id = VarInts.readUnsignedInt(packet) & 0x3ff;
                if (id == Bedrock_v2259.CODEC.getPacketDefinition(NetworkSettingsPacket.class).getId()) {
                    Listen.compress(context.channel());
                    for (final Path file : this.packets) {
                        context.channel().write(BedrockPacketWrapper.create(0, 0, 0, null, Unpooled.wrappedBuffer(Files.readAllBytes(file))));
                    }
                    if (Files.exists(Path.of("/case/batch"))) { // as it is, where a compressed batch belongs
                        context.channel().write(BedrockBatchWrapper.newInstance(Unpooled.wrappedBuffer(Files.readAllBytes(Path.of("/case/batch"))), null));
                    }
                    context.channel().flush();
                    if (Files.exists(Path.of("/case/leave"))) {
                        context.channel().eventLoop().schedule(() -> context.channel().close(), 2, TimeUnit.SECONDS);
                    }
                } else if (id == Bedrock_v2259.CODEC.getPacketDefinition(DisconnectPacket.class).getId()) {
                    VarInts.readInt(packet);
                    VarInts.readUnsignedInt(packet);
                    System.out.println("told: " + packet.readCharSequence(VarInts.readUnsignedInt(packet), StandardCharsets.UTF_8));
                }
            } finally {
                packet.release();
            }
        }
    }
}
