package afkfleet.translator;

import java.nio.charset.StandardCharsets;
import java.util.Base64;
import java.util.List;
import java.util.concurrent.BlockingQueue;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.CopyOnWriteArrayList;
import java.util.concurrent.LinkedBlockingQueue;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.TimeoutException;
import java.util.function.Consumer;

import com.google.gson.JsonObject;
import com.google.gson.JsonParser;
import io.netty.bootstrap.ServerBootstrap;
import io.netty.buffer.ByteBuf;
import io.netty.buffer.Unpooled;
import io.netty.channel.Channel;
import io.netty.channel.ChannelHandlerContext;
import io.netty.channel.ChannelInboundHandlerAdapter;
import io.netty.channel.DefaultEventLoopGroup;
import net.raphimc.viabedrock.protocol.ClientboundBedrockPackets;
import net.raphimc.viabedrock.protocol.ServerboundBedrockPackets;
import net.raphimc.viabedrock.protocol.types.BedrockTypes;
import org.cloudburstmc.netty.channel.nethernet.NetherNetServerChannel;
import org.cloudburstmc.netty.channel.nethernet.signaling.NetherNetHTTPServerSignaling;
import org.cloudburstmc.netty.util.nethernet.OperatorIdentity;
import org.cloudburstmc.netty.util.nethernet.PlayerInfo;
import org.cloudburstmc.netty.util.nethernet.TokenTrust;

/** A Bedrock server behind a gate, as far as the login goes: the transport's own server side, on the loopback. */
final class Server implements AutoCloseable {
    /** Who the offer's identity says it is, whose signature over the connection's fingerprints was checked. */
    final CompletableFuture<PlayerInfo> player = new CompletableFuture<>();
    /** What came, packet by packet: the number and the rest. */
    private final BlockingQueue<Packet> came = new LinkedBlockingQueue<>();
    private final CompletableFuture<Channel> bot = new CompletableFuture<>();
    private final long began = System.nanoTime();
    /** How far its bot has come, for whoever misses something of it: each step and when it was. */
    private final List<String> steps = new CopyOnWriteArrayList<>();
    private final DefaultEventLoopGroup group = new DefaultEventLoopGroup(1);
    private final NetherNetHTTPServerSignaling signaling;
    private volatile boolean packed;

    record Packet(int id, ByteBuf rest) {
    }

    Server() throws Exception {
        this.signaling = new NetherNetHTTPServerSignaling.Builder().setIdentity(OperatorIdentity.generate("example.com")).setTokenTrust(TokenTrust.ANY)
            .setServeHttp(false).setPlayerFilter((host, player) -> {
                this.player.complete(player);
                return null;
            }).build();
        new ServerBootstrap().group(this.group).channelFactory(() -> new NetherNetServerChannel(this.signaling)).childHandler(new ChannelInboundHandlerAdapter() {
            @Override
            public void channelActive(final ChannelHandlerContext context) {
                Server.this.step("the channel opened");
                Server.this.bot.complete(context.channel());
            }

            @Override
            public void channelInactive(final ChannelHandlerContext context) {
                Server.this.step("the channel closed");
            }

            @Override
            public void exceptionCaught(final ChannelHandlerContext context, final Throwable fault) {
                Server.this.step("a fault: " + fault);
            }

            @Override
            public void channelRead(final ChannelHandlerContext context, final Object message) {
                final ByteBuf batch = (ByteBuf) message;
                if (Server.this.packed) {
                    Tests.same((short) 0xff, batch.readUnsignedByte()); // nothing here is large enough to be packed
                }
                while (batch.isReadable()) {
                    final ByteBuf packet = batch.readSlice(BedrockTypes.UNSIGNED_VAR_INT.readPrimitive(batch));
                    final int id = BedrockTypes.UNSIGNED_VAR_INT.readPrimitive(packet);
                    Server.this.step(name(id) + " came");
                    Server.this.came.add(new Packet(id, Unpooled.copiedBuffer(packet)));
                }
                batch.release();
            }
        }).bind("127.0.0.1", 0).sync();
    }

    /** Gets this gate's offers from here on, and hears how far it has come. */
    void behind(final Gate gate) {
        gate.tells = this::step;
        gate.offers = this::answer;
    }

    private void step(final String what) {
        this.steps.add(String.format("%s after %.2f s", what, (System.nanoTime() - this.began) / 1e9));
    }

    /** What's missed of the bot, and all that there was of it. */
    private AssertionError missed(final String what) {
        return new AssertionError(what + ". So far: " + (this.steps.isEmpty() ? "nothing" : String.join(", ", this.steps)));
    }

    private static String name(final int id) {
        return ServerboundBedrockPackets.getPacket(id) + " (" + id + ")";
    }

    /** Takes an offer and gives the answer's text. */
    String answer(final String offer) {
        return this.signaling.acceptOffer("1", offer, null, null, null).join();
    }

    /** The next packet, which has to be of this kind. */
    ByteBuf next(final ServerboundBedrockPackets kind) throws Exception {
        final Packet packet = this.came.poll(20, TimeUnit.SECONDS);
        if (packet == null || packet.id != kind.getId()) {
            throw this.missed("wanted " + name(kind.getId()) + ", got " + (packet == null ? "nothing in 20 s" : name(packet.id)));
        }
        return packet.rest;
    }

    /** The bot's channel, once it's open. */
    private Channel bot() throws Exception {
        try {
            return this.bot.get(20, TimeUnit.SECONDS);
        } catch (final TimeoutException late) {
            throw this.missed("no channel in 20 s");
        }
    }

    void send(final ClientboundBedrockPackets kind, final Consumer<ByteBuf> content) throws Exception {
        this.send(kind, content, this.packed);
    }

    /** @param packed whether its batch says how it's packed, as each one after the settings does */
    private void send(final ClientboundBedrockPackets kind, final Consumer<ByteBuf> content, final boolean packed) throws Exception {
        final ByteBuf packet = Unpooled.buffer();
        BedrockTypes.UNSIGNED_VAR_INT.writePrimitive(packet, kind.getId());
        content.accept(packet);
        final ByteBuf batch = Unpooled.buffer();
        if (packed) {
            batch.writeByte(0xff);
        }
        BedrockTypes.UNSIGNED_VAR_INT.writePrimitive(batch, packet.readableBytes());
        batch.writeBytes(packet);
        this.bot().writeAndFlush(batch).sync();
    }

    /** Sends a batch as it is, with the way it's packed in front. */
    void raw(final byte[] batch) throws Exception {
        this.bot().writeAndFlush(Unpooled.wrappedBuffer(batch)).sync();
    }

    /** How the bot logs in here: the proof of who it is, and what it says of its client. */
    record Login(JsonObject proof, JsonObject client) {
    }

    /** The bot is here and has asked how to go on. Its login comes next. */
    void begins() throws Exception {
        this.next(ServerboundBedrockPackets.REQUEST_NETWORK_SETTINGS);
    }

    void settings() throws Exception {
        final boolean before = this.packed;
        this.packed = true; // the bot's answer may be here before this returns
        this.send(ClientboundBedrockPackets.NETWORK_SETTINGS, settings -> settings.writeShortLE(0xffff).writeShortLE(0xffff).writeByte(0).writeByte(0).writeFloatLE(0), before);
    }

    /** Whether anything more came. */
    boolean hears() {
        return !this.came.isEmpty();
    }

    /** Goes through the first packets up to the login. */
    Login login() throws Exception {
        this.begins();
        return this.goesOn();
    }

    Login goesOn() throws Exception {
        this.settings();
        final ByteBuf login = this.next(ServerboundBedrockPackets.LOGIN);
        login.readInt(); // the protocol's number
        Tests.same(BedrockTypes.UNSIGNED_VAR_INT.readPrimitive(login), login.readableBytes());
        final String proof = login.readCharSequence(login.readIntLE(), StandardCharsets.UTF_8).toString();
        final String client = login.readCharSequence(login.readIntLE(), StandardCharsets.UTF_8).toString();
        Tests.same(0, login.readableBytes());
        return new Login(JsonParser.parseString(proof).getAsJsonObject(),
            JsonParser.parseString(new String(Base64.getUrlDecoder().decode(client.split("\\.")[1]), StandardCharsets.UTF_8)).getAsJsonObject());
    }

    /** Lets go of the bot first, so that it hears of it. A second time does nothing. */
    @Override
    public void close() {
        if (this.group.isShuttingDown()) {
            return;
        }
        if (this.bot.isDone()) {
            this.bot.join().close().syncUninterruptibly();
        }
        this.group.shutdownGracefully(0, 1, TimeUnit.SECONDS);
        this.signaling.close();
    }
}
