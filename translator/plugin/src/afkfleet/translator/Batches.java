package afkfleet.translator;

import java.util.List;
import java.util.zip.Inflater;

import com.viaversion.viaversion.api.connection.UserConnection;
import io.netty.buffer.ByteBuf;
import io.netty.channel.ChannelHandlerContext;
import io.netty.channel.ChannelPipeline;
import io.netty.handler.codec.compression.Snappy;
import net.raphimc.netminecraft.constants.MCPipeline;
import net.raphimc.viabedrock.netty.CompressionCodec;
import net.raphimc.viabedrock.protocol.data.enums.bedrock.generated.PacketCompressionAlgorithm;
import net.raphimc.viaproxy.protocoltranslator.providers.ViaProxyNettyPipelineProvider;

/**
 * Unpacks a server's batches in ViaBedrock's place: a batch is at most 10 MiB unpacked, and ends where its packed
 * data ends. A larger one, and one that's cut short, end the connection. What the bot sends is packed as before.
 */
final class Batches extends CompressionCodec {
    static final int LONGEST = 10 << 20;

    private final Inflater inflater = new Inflater(true);
    private final byte[] piece = new byte[8192];

    Batches(final PacketCompressionAlgorithm preferred, final int threshold) {
        super(preferred, threshold);
    }

    /** ViaBedrock asks for its step here once the server has said how it packs. */
    static final class Provider extends ViaProxyNettyPipelineProvider {
        @Override
        public void enableCompression(final UserConnection user, final PacketCompressionAlgorithm preferred, final int threshold) {
            super.enableCompression(user, preferred, threshold);
            final ChannelPipeline pipeline = user.getChannel().pipeline();
            pipeline.replace(MCPipeline.COMPRESSION_HANDLER_NAME, MCPipeline.COMPRESSION_HANDLER_NAME, new Batches(preferred, threshold));
        }
    }

    @Override
    public void handlerRemoved(final ChannelHandlerContext context) throws Exception {
        super.handlerRemoved(context);
        this.inflater.end();
    }

    @Override
    protected void decode(final ChannelHandlerContext context, final ByteBuf in, final List<Object> out) throws Exception {
        if (!in.isReadable()) {
            return;
        }
        final int way = in.getUnsignedByte(in.readerIndex());
        final boolean zlib = way == PacketCompressionAlgorithm.ZLib.getValue();
        if (!zlib && way != PacketCompressionAlgorithm.Snappy.getValue()) {
            super.decode(context, in, out); // not packed, or in no way that's known
            return;
        }
        in.skipBytes(1);
        final ByteBuf unpacked = context.alloc().buffer(Math.min(in.readableBytes(), LONGEST), LONGEST);
        try {
            if (zlib) {
                this.inflate(in, unpacked);
            } else {
                snappy(in, unpacked);
            }
        } catch (final Exception fault) {
            unpacked.release();
            in.skipBytes(in.readableBytes());
            Say.BATCH.say();
            throw new IllegalStateException("a batch that isn't taken");
        }
        out.add(unpacked);
    }

    private void inflate(final ByteBuf in, final ByteBuf unpacked) throws Exception {
        final byte[] packed = new byte[in.readableBytes()];
        in.readBytes(packed);
        this.inflater.reset();
        this.inflater.setInput(packed);
        boolean over = false;
        while (!this.inflater.finished()) {
            final int more = this.inflater.inflate(this.piece);
            unpacked.writeBytes(this.piece, 0, more); // throws past the longest
            if (more == 0 && !this.inflater.finished()) {
                if (over || !this.inflater.needsInput()) {
                    throw new IllegalStateException("cut short");
                }
                this.inflater.setInput(new byte[1]); // zlib may want one byte more behind such data
                over = true;
            }
        }
    }

    private static void snappy(final ByteBuf in, final ByteBuf unpacked) {
        int length = 0;
        for (int at = 0;; at++) {
            final byte part = in.getByte(in.readerIndex() + at);
            length |= (part & 0x7f) << at * 7;
            if (part >= 0) {
                break;
            }
            if (at == 3) { // four of them hold more than the longest
                throw new IllegalStateException("too large");
            }
        }
        if (length > LONGEST) {
            throw new IllegalStateException("too large");
        }
        new Snappy().decode(in, unpacked);
        if (unpacked.readableBytes() != length) {
            throw new IllegalStateException("cut short");
        }
    }
}
