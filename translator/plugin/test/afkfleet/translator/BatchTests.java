package afkfleet.translator;

import java.util.Arrays;
import java.util.Random;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.TimeUnit;
import java.util.zip.Deflater;

import io.netty.buffer.ByteBuf;
import io.netty.buffer.Unpooled;
import io.netty.channel.embedded.EmbeddedChannel;
import net.raphimc.viabedrock.protocol.data.enums.bedrock.generated.PacketCompressionAlgorithm;

import static afkfleet.translator.Tests.same;
import static afkfleet.translator.Tests.test;

/** A server's batches, unpacked ({@link Batches}). */
final class BatchTests {
    private static final String REFUSED = "afkfleet: a server sent a batch that is too large or cut short";

    private BatchTests() {
    }

    static void add() {
        for (final PacketCompressionAlgorithm way : new PacketCompressionAlgorithm[] {PacketCompressionAlgorithm.ZLib, PacketCompressionAlgorithm.Snappy}) {
            test("a batch is bounded: " + way, () -> {
                for (final int length : new int[] {Batches.LONGEST + 1, Batches.LONGEST * 8}) {
                    same("refused", unpacked(packed(way, new byte[length])));
                }
            });
            test("a batch at the bound passes unchanged: " + way, () -> {
                final byte[] mixed = new byte[Batches.LONGEST];
                new Random(7).nextBytes(mixed);
                Arrays.fill(mixed, 1000, Batches.LONGEST / 2, (byte) 9);
                for (final int length : new int[] {Batches.LONGEST, 100_000, 1}) {
                    same(Arrays.hashCode(Arrays.copyOf(mixed, length)), unpacked(packed(way, Arrays.copyOf(mixed, length))));
                }
            });
            test("a batch that is cut short ends: " + way, () -> {
                final byte[] whole = packed(way, "a batch of a server's, long enough to be cut in many places".repeat(20).getBytes());
                for (int length = 1; length < whole.length; length++) {
                    final byte[] cut = Arrays.copyOf(whole, length);
                    same("refused", CompletableFuture.supplyAsync(() -> unpacked(cut)).get(5, TimeUnit.SECONDS));
                }
            });
        }
        test("a Snappy batch that names another length than it has is refused", () -> {
            final byte[] batch = packed(PacketCompressionAlgorithm.Snappy, new byte[100]);
            same(100, (int) batch[1]);
            for (final int length : new int[] {0, 99, 101}) {
                batch[1] = (byte) length;
                same("refused", unpacked(batch));
            }
            same("refused", unpacked(new byte[] {1, -1, -1, -1, -1, 7, 0, 0}));
        });
        test("a batch that isn't packed goes on as it was", () -> same(Arrays.hashCode(new byte[] {1, 2, 3}), unpacked(new byte[] {-1, 1, 2, 3})));
        test("a refused batch says so, in fixed words", () -> same(true, Tests.printed(() -> unpacked(new byte[] {0, 1})).contains(REFUSED)));
        test("a batch over the bound ends a bot's connection with a fault", () -> {
            try (Server server = new Server(); Gate gate = new Gate()) {
                gate.offers = server::answer;
                final CompletableFuture<String> bot = GateTests.joins(gate.hand());
                server.login();
                server.raw(packed(PacketCompressionAlgorithm.ZLib, new byte[Batches.LONGEST + 1]));
                same("afkfleet-translator: fault", bot.get(20, TimeUnit.SECONDS));
            }
        });
    }

    /** The unpacked batch's hash, or "refused". */
    private static Object unpacked(final byte[] batch) {
        final EmbeddedChannel channel = new EmbeddedChannel(new Batches(PacketCompressionAlgorithm.ZLib, 1));
        try {
            channel.writeInbound(Unpooled.wrappedBuffer(batch));
            final ByteBuf unpacked = channel.readInbound();
            final byte[] bytes = new byte[unpacked.readableBytes()];
            unpacked.readBytes(bytes);
            unpacked.release();
            return Arrays.hashCode(bytes);
        } catch (final io.netty.handler.codec.DecoderException refused) {
            return "refused";
        } finally {
            channel.finishAndReleaseAll();
        }
    }

    /** As a server packs it, with the way in front. */
    private static byte[] packed(final PacketCompressionAlgorithm way, final byte[] batch) {
        final ByteBuf out = Unpooled.buffer().writeByte(way.getValue());
        if (way == PacketCompressionAlgorithm.ZLib) {
            final Deflater deflater = new Deflater(Deflater.DEFAULT_COMPRESSION, true);
            deflater.setInput(batch);
            deflater.finish();
            final byte[] piece = new byte[8192];
            while (!deflater.finished()) {
                out.writeBytes(piece, 0, deflater.deflate(piece));
            }
            deflater.end();
        } else {
            for (int left = batch.length;; left >>>= 7) {
                out.writeByte(left > 0x7f ? left & 0x7f | 0x80 : left);
                if (left <= 0x7f) {
                    break;
                }
            }
            // Equal bytes are one of them and copies of it, others stand as they are.
            for (int at = 0; at < batch.length;) {
                int equal = 0;
                while (at > 0 && at + equal < batch.length && equal < 64 && batch[at + equal] == batch[at - 1]) {
                    equal++;
                }
                if (equal >= 4) {
                    out.writeByte(equal - 1 << 2 | 2).writeShortLE(1);
                    at += equal;
                } else {
                    final int plain = Math.min(at == 0 ? 1 : 60, batch.length - at);
                    out.writeByte(plain - 1 << 2).writeBytes(batch, at, plain);
                    at += plain;
                }
            }
        }
        final byte[] packed = new byte[out.readableBytes()];
        out.readBytes(packed);
        return packed;
    }
}
