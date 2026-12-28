package s7.claims;

import io.netty.bootstrap.ServerBootstrap;
import io.netty.buffer.ByteBuf;
import io.netty.channel.Channel;
import io.netty.channel.ChannelHandlerContext;
import io.netty.channel.ChannelInboundHandlerAdapter;
import io.netty.channel.ChannelInitializer;
import io.netty.channel.MultiThreadIoEventLoopGroup;
import io.netty.channel.nio.NioIoHandler;
import io.netty.handler.codec.DecoderException;
import org.cloudburstmc.netty.channel.nethernet.NetherNetChannelFactory;
import org.cloudburstmc.netty.channel.nethernet.signaling.JoinRefusal;
import org.cloudburstmc.netty.channel.nethernet.signaling.NetherNetHTTPServerSignaling;
import org.cloudburstmc.netty.channel.nethernet.signaling.PongData;
import org.cloudburstmc.netty.util.nethernet.OperatorIdentity;
import org.cloudburstmc.netty.util.nethernet.TokenTrust;
import org.cloudburstmc.protocol.bedrock.codec.BedrockCodec;
import org.cloudburstmc.protocol.bedrock.codec.v2259.Bedrock_v2259;
import org.cloudburstmc.protocol.bedrock.data.PacketCompressionAlgorithm;
import org.cloudburstmc.protocol.bedrock.netty.BedrockPacketWrapper;
import org.cloudburstmc.protocol.bedrock.netty.codec.batch.BedrockBatchDecoder;
import org.cloudburstmc.protocol.bedrock.netty.codec.batch.BedrockBatchEncoder;
import org.cloudburstmc.protocol.bedrock.netty.codec.compression.CompressionCodec;
import org.cloudburstmc.protocol.bedrock.netty.codec.compression.NoopCompression;
import org.cloudburstmc.protocol.bedrock.netty.codec.compression.SimpleCompressionStrategy;
import org.cloudburstmc.protocol.bedrock.netty.codec.compression.ZlibCompression;
import org.cloudburstmc.protocol.bedrock.netty.codec.packet.BedrockPacketCodec;
import org.cloudburstmc.protocol.bedrock.netty.codec.packet.BedrockPacketCodec_v3;
import org.cloudburstmc.protocol.bedrock.packet.BedrockPacket;
import org.cloudburstmc.protocol.bedrock.packet.DisconnectPacket;
import org.cloudburstmc.protocol.bedrock.packet.LoginPacket;
import org.cloudburstmc.protocol.bedrock.packet.NetworkSettingsPacket;
import org.cloudburstmc.protocol.bedrock.packet.RequestNetworkSettingsPacket;
import org.cloudburstmc.protocol.common.util.VarInts;
import org.cloudburstmc.protocol.common.util.Zlib;
import org.geysermc.geyser.network.bedrock.nethernet.codec.NetherNetFrameCodec;
import tel.schich.libdatachannel.LibDataChannelArchDetect;

import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.io.PrintStream;
import java.net.InetSocketAddress;
import java.nio.charset.StandardCharsets;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.atomic.AtomicBoolean;

/**
 * A listener for one Bedrock login, on the libraries of Geyser's own build and without Geyser itself: there's no
 * server behind it, and nothing of Geyser's sees, logs or passes on the login.
 *
 * <p>It speaks up to the login as Geyser does (NetherNetChannelInitialiser and UpstreamPacketHandler at
 * 70bd3faf), takes the login packet's bytes where they arrive, hands them to a {@link Reader}, says goodbye
 * and ends. All it ever writes out is a word of {@link Word} or the name of a {@link Fault}.
 */
public final class Listen {
    private static final int PORT = 19132;
    private static final BedrockCodec CODEC = Bedrock_v2259.CODEC;
    private static final int REQUEST = CODEC.getPacketDefinition(RequestNetworkSettingsPacket.class).getId();
    private static final int LOGIN = CODEC.getPacketDefinition(LoginPacket.class).getId();
    /** Before the login a game sends one packet. */
    private static final int PATIENCE = 32;
    private static final long MINUTES = 30;

    /** What the tool gets to hear (run.mjs has a sentence for each). */
    private enum Word { LISTENING, STATUS, JOINING, CONNECTED, LOGIN, WRITTEN, SECOND }

    private final PrintStream words;
    private final Reader reader;
    private final List<String> steps = new ArrayList<>();
    private final AtomicBoolean over = new AtomicBoolean();

    private Listen(final PrintStream words, final Reader reader) {
        this.words = words;
        this.reader = reader;
    }

    /** The only one in the image the tool starts. */
    public static void main(final String[] args) {
        run(folder -> {
            final Place place = Place.of(folder, System.getenv("S7_KIND"), System.getenv("S7_REPORT"));
            final Ours ours = Ours.read(Path.of("/claims/baseline.json"));
            return (login, steps) -> {
                place.check(login);
                place.write(Report.of(login, steps, ours));
            };
        });
    }

    /** Makes the reader before anything listens, so that a wrong folder ends it at once. */
    interface Start {
        Reader at(Path folder) throws Exception;
    }

    static void run(final Start start) {
        final PrintStream words = System.out;
        final InputStream held = System.in;
        System.setOut(new PrintStream(OutputStream.nullOutputStream(), false, StandardCharsets.UTF_8));
        System.setErr(new PrintStream(OutputStream.nullOutputStream(), false, StandardCharsets.UTF_8));
        final Reader reader;
        try {
            reader = start.at(Path.of("/out"));
        } catch (final Throwable e) {
            words.println("FAULT " + (e instanceof Fault.Broken broken ? broken.fault : Fault.START));
            words.flush();
            Runtime.getRuntime().halt(3);
            return;
        }
        final Listen listen = new Listen(words, reader);
        Thread.setDefaultUncaughtExceptionHandler((thread, error) -> listen.leave(Fault.INSIDE));
        thread("held", () -> listen.whileHeld(held));
        thread("time", () -> {
            try {
                TimeUnit.MINUTES.sleep(MINUTES);
            } catch (final InterruptedException e) {
                Thread.currentThread().interrupt();
            }
            if (!listen.over.get()) {
                listen.leave(Fault.NOBODY);
            }
        });
        try {
            listen.start();
            listen.say(Word.LISTENING);
        } catch (final Throwable e) {
            listen.leave(Fault.START);
        }
    }

    private static void thread(final String name, final Runnable what) {
        final Thread thread = new Thread(what, name);
        thread.setDaemon(true);
        thread.start();
    }

    /** The tool holds the input for as long as it runs. When it's gone, so is this. */
    private void whileHeld(final InputStream held) {
        try {
            while (held.read() >= 0) {
                continue;
            }
        } catch (final IOException e) {
            // as if it had ended
        }
        Runtime.getRuntime().halt(4);
    }

    private synchronized void say(final Word word) {
        this.words.println(word);
        this.words.flush();
    }

    private synchronized void leave(final Fault fault) {
        if (fault != null) {
            this.words.println("FAULT " + fault);
            this.words.flush();
        }
        Runtime.getRuntime().halt(fault == null ? 0 : 3);
    }

    private synchronized void step(final String step) {
        if (this.steps.isEmpty() || !this.steps.get(this.steps.size() - 1).equals(step)) {
            this.steps.add(step);
        }
    }

    private void start() throws Exception {
        LibDataChannelArchDetect.initialize();
        final PongData status = new PongData.Builder().setServerName("S7").setLevelName("S7").setProtocol(CODEC.getProtocolVersion())
            .setVersion(CODEC.getMinecraftVersion()).setPlayerCount(0).setMaxPlayerCount(1).setOnlineAuth(true).setSelfSignedAuth(false).build();
        final NetherNetHTTPServerSignaling.Builder signaling = new NetherNetHTTPServerSignaling.Builder()
            .setIdentity(OperatorIdentity.generate("afkfleet-s7-claims"))
            // It can't ask Microsoft for the keys, and it lets nobody in: whoever sends a login gets it read.
            .setTokenTrust(TokenTrust.ANY)
            .setMotdProvider((host, from, client) -> {
                this.step("The game asks for the server's status (HTTP, `GET /v1/join`).");
                this.say(Word.STATUS);
                return status;
            })
            .setPlayerFilter((host, player) -> {
                if (this.over.get()) {
                    return JoinRefusal.FULL;
                }
                this.step("The game asks to join, with its offer for the connection (HTTP, `POST /v1/join/…`).");
                this.say(Word.JOINING);
                return null;
            });
        final String advertised = System.getenv("S7_ADVERTISE");
        if (advertised != null && !advertised.isEmpty()) {
            signaling.setAdvertisedAddresses(List.of(advertised));
        }
        new ServerBootstrap()
            .group(new MultiThreadIoEventLoopGroup(2, NioIoHandler.newFactory()))
            .channelFactory(NetherNetChannelFactory.server(signaling.build()))
            .childHandler(new ChannelInitializer<Channel>() {
                @Override
                protected void initChannel(final Channel channel) {
                    pipeline(channel, new Game());
                }
            })
            .bind(new InetSocketAddress("0.0.0.0", PORT)).sync();
    }

    /** Geyser's own order of handlers. The given one gets each packet's bytes, before anything reads them. */
    static void pipeline(final Channel channel, final ChannelInboundHandlerAdapter packets) {
        channel.pipeline()
            .addLast(NetherNetFrameCodec.NAME, NetherNetFrameCodec.INSTANCE)
            .addLast(CompressionCodec.NAME, new CompressionCodec(new SimpleCompressionStrategy(new NoopCompression()), false))
            .addLast(BedrockBatchDecoder.NAME, new BedrockBatchDecoder())
            .addLast("packets", packets)
            .addLast(BedrockBatchEncoder.NAME, new BedrockBatchEncoder());
        final BedrockPacketCodec codec = new BedrockPacketCodec_v3();
        codec.setCodec(CODEC);
        channel.pipeline().addLast(BedrockPacketCodec.NAME, codec);
    }

    /** From NetworkSettings on, both sides compress. */
    static void compress(final Channel channel) {
        channel.pipeline().replace(CompressionCodec.NAME, CompressionCodec.NAME,
            new CompressionCodec(new SimpleCompressionStrategy(new ZlibCompression(Zlib.RAW)), true));
    }

    static void send(final Channel channel, final BedrockPacket packet) {
        channel.writeAndFlush(BedrockPacketWrapper.create(0, 0, 0, packet, null));
    }

    private static String name(final int id) {
        final var definition = CODEC.getPacketDefinition(id);
        return definition == null ? "a packet the library has no name for, number " + id
            : definition.getFactory().get().getClass().getSimpleName().replaceFirst("Packet$", "");
    }

    /** One connection up to its login. */
    private final class Game extends ChannelInboundHandlerAdapter {
        private int packets;
        private boolean strange;

        @Override
        public void channelActive(final ChannelHandlerContext context) {
            if (!Listen.this.over.get()) {
                step("The connection is up (WebRTC).");
                say(Word.CONNECTED);
            }
        }

        @Override
        public void channelRead(final ChannelHandlerContext context, final Object message) {
            final ByteBuf packet = (ByteBuf) message;
            try {
                this.read(context.channel(), packet);
            } catch (final RuntimeException e) {
                this.over(context.channel(), Fault.RUBBISH);
            } finally {
                packet.release();
            }
        }

        /** One that said something else than a game does and left without a login wasn't one. */
        @Override
        public void channelInactive(final ChannelHandlerContext context) {
            if (this.strange) {
                this.over(context.channel(), Fault.RUBBISH);
            }
        }

        @Override
        public void exceptionCaught(final ChannelHandlerContext context, final Throwable error) {
            if (error instanceof DecoderException) {
                this.over(context.channel(), Fault.RUBBISH);
            } else {
                context.close(); // the connection's end, not the game's words
            }
        }

        private void read(final Channel channel, final ByteBuf packet) {
            final int id = VarInts.readUnsignedInt(packet) & 0x3ff;
            if (Listen.this.over.get()) {
                if (id == LOGIN) {
                    say(Word.SECOND);
                }
                return;
            }
            if (++this.packets > PATIENCE) {
                this.over(channel, Fault.RUBBISH);
            } else if (id == REQUEST) {
                step("The game: `RequestNetworkSettings`, protocol version " + packet.readInt() + ".");
                final NetworkSettingsPacket settings = new NetworkSettingsPacket();
                settings.setCompressionThreshold(512);
                settings.setCompressionAlgorithm(PacketCompressionAlgorithm.ZLIB);
                send(channel, settings);
                compress(channel);
                step("The listener: `NetworkSettings`.");
            } else if (id == LOGIN) {
                this.login(channel, packet);
            } else {
                this.strange = true;
                step("The game: `" + name(id) + "`.");
            }
        }

        private void login(final Channel channel, final ByteBuf packet) {
            if (!Listen.this.over.compareAndSet(false, true)) {
                say(Word.SECOND);
                return;
            }
            say(Word.LOGIN);
            final byte[] bytes = new byte[packet.readableBytes()];
            packet.readBytes(bytes);
            Fault fault = null;
            try {
                final Login login = Login.read(bytes);
                step("The game: `Login`, protocol version " + login.protocol() + ".");
                synchronized (Listen.this) {
                    Listen.this.reader.read(login, List.copyOf(Listen.this.steps));
                }
            } catch (final Fault.Broken e) {
                fault = e.fault;
            } catch (final Throwable e) {
                fault = Fault.INSIDE;
            }
            Arrays.fill(bytes, (byte) 0);
            this.goodbye(channel, fault);
        }

        private void over(final Channel channel, final Fault fault) {
            if (Listen.this.over.compareAndSet(false, true)) {
                this.goodbye(channel, fault);
            }
        }

        /** The game gets a sentence and the time to read it off the wire. Then everything ends. */
        private void goodbye(final Channel channel, final Fault fault) {
            final DisconnectPacket goodbye = new DisconnectPacket();
            goodbye.setKickMessage(fault == null ? "Read. You can close this." : "That login couldn't be read. You can close this.");
            send(channel, goodbye);
            if (fault == null) {
                say(Word.WRITTEN);
            }
            channel.eventLoop().schedule(() -> channel.close(), 2, TimeUnit.SECONDS);
            channel.eventLoop().schedule(() -> leave(fault), 3, TimeUnit.SECONDS);
        }
    }
}
