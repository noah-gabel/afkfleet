package s7.claims;

import io.netty.bootstrap.ServerBootstrap;
import io.netty.buffer.ByteBuf;
import io.netty.channel.Channel;
import io.netty.channel.ChannelDuplexHandler;
import io.netty.channel.ChannelHandlerContext;
import io.netty.channel.ChannelInboundHandlerAdapter;
import io.netty.channel.ChannelInitializer;
import io.netty.channel.ChannelPromise;
import io.netty.channel.EventLoopGroup;
import io.netty.channel.MultiThreadIoEventLoopGroup;
import io.netty.channel.nio.NioIoHandler;
import io.netty.channel.socket.nio.NioServerSocketChannel;
import io.netty.handler.codec.DecoderException;
import io.netty.handler.codec.http.HttpContent;
import io.netty.handler.codec.http.HttpRequest;
import io.netty.handler.codec.http.HttpResponse;
import io.netty.handler.codec.http.HttpServerCodec;
import io.netty.handler.codec.http.LastHttpContent;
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
import org.jose4j.jwt.consumer.ErrorCodes;
import org.jose4j.jwt.consumer.InvalidJwtException;
import tel.schich.libdatachannel.LibDataChannelArchDetect;

import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.io.PrintStream;
import java.net.InetSocketAddress;
import java.nio.charset.StandardCharsets;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.atomic.AtomicBoolean;

/**
 * A listener for one Bedrock login, on the libraries of Geyser's own build and without Geyser itself: there's no
 * server behind it, and nothing of Geyser's sees, logs or passes on the login.
 *
 * <p>It speaks up to the login as Geyser does (NetherNetChannelInitialiser and UpstreamPacketHandler at
 * 70bd3faf), keeps the last HTTP request of each kind, takes the login packet's bytes where they arrive, hands
 * them to a {@link Reader}, says goodbye and ends. All it ever writes out is a word of {@link Word} or the name of a {@link Fault}.
 */
public final class Listen {
    private static final int PORT = 19132;
    private static final BedrockCodec CODEC = Bedrock_v2259.CODEC;
    private static final int REQUEST = CODEC.getPacketDefinition(RequestNetworkSettingsPacket.class).getId();
    private static final int LOGIN = CODEC.getPacketDefinition(LoginPacket.class).getId();
    /** Before the login a game sends one packet. */
    private static final int PATIENCE = 32;
    private static final int MOST = 30;
    /** Before the time is over: who came by then may still be told goodbye. */
    private static final int GRACE = 10;
    /** A game sends two kinds of HTTP requests. */
    private static final int KINDS = 8;
    /** The library takes no longer body (HttpObjectAggregator in its pipeline). */
    private static final int BODY = 8 * 1024;
    /** A connection that wants TLS begins with it. */
    private static final byte HANDSHAKE = 0x16;

    /** What the tool gets to hear (run.mjs has a sentence for each). */
    private enum Word { LISTENING, STATUS, JOINING, CLOCK, REFUSED, CONNECTED, LOGIN, WRITTEN, SECOND }

    private final PrintStream words;
    private final Reader reader;
    private final Steps steps = new Steps();
    private final Map<String, Way.Asked> asked = new LinkedHashMap<>();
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
            return (login, way) -> {
                place.check(login);
                final String report = Report.of(login, way, ours);
                if (!advertised().isEmpty() && report.contains(advertised())) {
                    throw Fault.VALUE.broken();
                }
                place.write(report);
            };
        });
    }

    /** This PC's address that the game is told for the connection, or nothing. */
    private static String advertised() {
        final String address = System.getenv("S7_ADVERTISE");
        return address == null ? "" : address;
    }

    /**
     * It can't ask Microsoft for the keys, and it lets nobody in: whoever sends a login gets it read. The token's
     * times are still looked at.
     * @param untimely what to do where it's the times that are wrong
     */
    static TokenTrust trust(final Runnable untimely) {
        return identity -> {
            try {
                return TokenTrust.ANY.claims(identity);
            } catch (final InvalidJwtException e) {
                if (e.hasErrorCode(ErrorCodes.EXPIRED) || e.hasErrorCode(ErrorCodes.NOT_YET_VALID)) {
                    untimely.run();
                }
                throw e;
            }
        };
    }

    /** How long it may run, from its start to its end. */
    static int minutes(final String said) throws Fault.Broken {
        if (said == null || !said.matches("[1-9]\\d?") || Integer.parseInt(said) > MOST) {
            throw Fault.START.broken();
        }
        return Integer.parseInt(said);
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
        final int minutes;
        try {
            minutes = minutes(System.getenv("S7_MINUTES"));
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
            pause(minutes * 60 - GRACE);
            if (!listen.over.get()) {
                listen.leave(Fault.NOBODY);
            }
            pause(GRACE);
            Runtime.getRuntime().halt(3); // not leave(): that waits for whoever holds the listener
        });
        try {
            listen.start();
            listen.say(Word.LISTENING);
        } catch (final Throwable e) {
            listen.leave(Fault.START);
        }
    }

    private static void pause(final int seconds) {
        try {
            TimeUnit.SECONDS.sleep(seconds);
        } catch (final InterruptedException e) {
            Thread.currentThread().interrupt();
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
        this.steps.add(step);
    }

    private synchronized void asked(final Request request) {
        final String kind = request.kind();
        if (this.asked.containsKey(kind) || this.asked.size() < KINDS) {
            this.asked.put(kind, Way.Asked.after(this.asked.get(kind), request));
        }
    }

    private void start() throws Exception {
        LibDataChannelArchDetect.initialize();
        final PongData status = new PongData.Builder().setServerName("S7").setLevelName("S7").setProtocol(CODEC.getProtocolVersion())
            .setVersion(CODEC.getMinecraftVersion()).setPlayerCount(0).setMaxPlayerCount(1).setOnlineAuth(true).setSelfSignedAuth(false).build();
        final NetherNetHTTPServerSignaling.Builder builder = new NetherNetHTTPServerSignaling.Builder()
            .setIdentity(OperatorIdentity.generate("afkfleet-s7-claims"))
            .setTokenTrust(trust(() -> {
                if (!this.over.get()) {
                    this.step("By the listener's clock, the token in the game's offer isn't valid at this time.");
                    this.say(Word.CLOCK);
                }
            }))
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
            })
            // On a socket of our own instead (below), where the requests can be seen as they came.
            .setServeHttp(false);
        if (!advertised().isEmpty()) {
            builder.setAdvertisedAddresses(List.of(advertised()));
        }
        final NetherNetHTTPServerSignaling signaling = builder.build();
        final EventLoopGroup loops = new MultiThreadIoEventLoopGroup(2, NioIoHandler.newFactory());
        new ServerBootstrap()
            .group(loops)
            .channelFactory(NetherNetChannelFactory.server(signaling))
            .childHandler(new ChannelInitializer<Channel>() {
                @Override
                protected void initChannel(final Channel channel) {
                    pipeline(channel, new Game());
                }
            })
            .bind(new InetSocketAddress("0.0.0.0", PORT)).sync();
        new ServerBootstrap()
            .group(loops)
            .channel(NioServerSocketChannel.class)
            .childHandler(new ChannelInitializer<Channel>() {
                @Override
                protected void initChannel(final Channel channel) {
                    channel.pipeline().addLast("first", new First());
                    signaling.initChannel(channel);
                    channel.pipeline().addAfter(channel.pipeline().context(HttpServerCodec.class).name(), "asking", new Asking());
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

    /** Whether a connection begins with TLS: a game tries HTTPS first, and the library hangs up on it. */
    private final class First extends ChannelInboundHandlerAdapter {
        private boolean seen;

        @Override
        public void channelRead(final ChannelHandlerContext context, final Object message) {
            if (!this.seen && message instanceof ByteBuf bytes && bytes.isReadable()) {
                this.seen = true;
                if (!Listen.this.over.get() && bytes.getByte(bytes.readerIndex()) == HANDSHAKE) {
                    step("The game tries HTTPS. The listener has no certificate and hangs up.");
                }
            }
            context.fireChannelRead(message);
        }
    }

    /** Keeps each HTTP request as it came, right behind the codec, and passes it on. */
    private final class Asking extends ChannelDuplexHandler {
        private HttpRequest request;
        private ByteArrayOutputStream body;
        private boolean offer;

        @Override
        public void channelRead(final ChannelHandlerContext context, final Object message) {
            if (message instanceof HttpRequest head) {
                this.request = Listen.this.over.get() || head.decoderResult().isFailure() ? null : head;
                this.body = new ByteArrayOutputStream();
                this.offer = false;
            }
            if (this.request != null && message instanceof HttpContent content) {
                final byte[] bytes = new byte[Math.min(content.content().readableBytes(), BODY - this.body.size())];
                content.content().getBytes(content.content().readerIndex(), bytes);
                this.body.writeBytes(bytes);
                if (message instanceof LastHttpContent) {
                    final List<Json.Entry> headers = new ArrayList<>();
                    this.request.headers().iteratorAsString().forEachRemaining(header -> headers.add(Request.field(header.getKey(), header.getValue())));
                    final Request whole = new Request(this.request.method().name(), this.request.uri(), this.request.protocolVersion().text(), headers, this.body.toByteArray());
                    this.offer = whole.kind().equals(Request.OFFER);
                    asked(whole);
                    this.request = null;
                }
            }
            context.fireChannelRead(message);
        }

        @Override
        public void write(final ChannelHandlerContext context, final Object message, final ChannelPromise promise) {
            if (this.offer && message instanceof HttpResponse answer && answer.status().code() >= 400 && !Listen.this.over.get()) {
                step("The listener turned the offer down.");
                say(Word.REFUSED);
            }
            context.write(message, promise);
        }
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
                    Listen.this.reader.read(login, new Way(Listen.this.steps.all(), List.copyOf(Listen.this.asked.values())));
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
