package afkfleet.translator;

import java.lang.management.ManagementFactory;
import java.nio.ByteBuffer;
import java.nio.channels.FileChannel;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.Collections;
import java.util.List;
import java.util.UUID;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.TimeUnit;
import java.util.function.Consumer;

import com.viaversion.viaversion.api.Via;
import com.sun.management.HotSpotDiagnosticMXBean;
import com.viaversion.viaversion.api.connection.UserConnection;
import com.viaversion.viaversion.api.protocol.packet.Direction;
import com.viaversion.viaversion.api.protocol.packet.PacketWrapper;
import com.viaversion.viaversion.api.protocol.packet.State;
import com.viaversion.viaversion.api.type.Types;
import com.viaversion.viaversion.protocols.v26_2to26_3.packet.ServerboundPackets26_3;
import io.netty.buffer.ByteBuf;
import net.raphimc.viabedrock.api.model.entity.ClientPlayerEntity;
import net.raphimc.viabedrock.protocol.ClientboundBedrockPackets;
import net.raphimc.viabedrock.protocol.ServerboundBedrockPackets;
import net.raphimc.viabedrock.protocol.data.enums.bedrock.generated.ChatRestrictionLevel;
import net.raphimc.viabedrock.protocol.data.enums.bedrock.generated.PlayStatus;
import net.raphimc.viabedrock.protocol.model.PlayerAbilities;
import net.raphimc.viabedrock.protocol.storage.AuthData;
import net.raphimc.viabedrock.protocol.storage.EntityTracker;
import net.raphimc.viabedrock.protocol.storage.GameSessionStorage;
import net.raphimc.viabedrock.protocol.types.BedrockTypes;
import net.raphimc.viabedrock.protocol.provider.NettyPipelineProvider;

import static afkfleet.translator.Tests.same;
import static afkfleet.translator.Tests.test;

/** What follows a bot's login on its connection. */
final class SessionTests {
    private static final byte MASK = 0x5a;

    private SessionTests() {
    }

    static void add() {
        test("after the login neither its token nor its key is on the connection or anywhere else in memory", () -> {
            try (Server server = new Server()) {
                final List<byte[]> hidden = begun(server);
                same(List.of(true, true), alive(hidden).subList(0, 2)); // so the search finds what's there
                server.goesOn();
                // Once this is answered, the step that sent the login is over, and the connection goes on.
                server.send(ClientboundBedrockPackets.PLAY_STATUS, packet -> packet.writeInt(PlayStatus.LoginSuccess.getValue()));
                server.next(ServerboundBedrockPackets.CLIENT_CACHE_STATUS);
                same(List.of(false, false, false), alive(hidden));
            }
        });
        test("a chat line still has the Xbox ID", () -> {
            final AuthData after = LoginTests.login(1).standIn();
            same("2535400000000007", after.getXuid());
            same("planted-name", after.getDisplayName());
            same(null, after.getSessionKeyPair());
            final UserConnection user = Game.user(State.PLAY);
            user.put(after);
            user.get(GameSessionStorage.class).setChatRestrictionLevel(ChatRestrictionLevel.None);
            final EntityTracker entities = new EntityTracker(user);
            user.put(entities);
            entities.addEntity(new ClientPlayerEntity(user, 1, new UUID(0, 1), new PlayerAbilities(1, (byte) 0, (byte) 0)));
            final PacketWrapper chat = PacketWrapper.create(ServerboundPackets26_3.CHAT, user);
            chat.write(Types.STRING, "a line");
            chat.resetReader();
            Game.protocol().transform(Direction.SERVERBOUND, State.PLAY, chat);
            same("2535400000000007", chat.get(BedrockTypes.STRING, 2));
        });
        test("a server that asks for the login a second time gets none", () -> {
            try (Server server = new Server(); Gate gate = new Gate()) {
                gate.offers = server::answer;
                final CompletableFuture<String> bot = GateTests.joins(gate.hand());
                server.login();
                server.settings();
                same("afkfleet-translator: fault", bot.get(20, TimeUnit.SECONDS));
                same(false, server.hears());
            }
        });
        test("the server's handshake is answered and nothing of it is read", () -> {
            for (final State state : List.of(State.LOGIN, State.CONFIGURATION, State.PLAY)) {
                for (final Consumer<ByteBuf> token : List.<Consumer<ByteBuf>>of(packet -> Game.string(packet, "a large token".repeat(10_000)), packet -> packet.writeInt(-1), packet -> { })) {
                    final UserConnection user = Game.user(state);
                    final PacketWrapper packet = Game.from(user, ClientboundBedrockPackets.SERVER_TO_CLIENT_HANDSHAKE, token);
                    same(true, packet.isCancelled());
                    final ByteBuf sent = Game.toServer(user);
                    same(ServerboundBedrockPackets.CLIENT_TO_SERVER_HANDSHAKE.getId(), Types.VAR_INT.readPrimitive(sent));
                    same(0, sent.readableBytes());
                    same(null, Game.toServer(user));
                }
            }
        });
        test("encryption is still the transport's own", () -> {
            try (Server server = new Server(); Gate gate = new Gate()) {
                gate.offers = server::answer;
                GateTests.joins(gate.hand());
                server.login();
                server.send(ClientboundBedrockPackets.SERVER_TO_CLIENT_HANDSHAKE, packet -> Game.string(packet, "a large token"));
                same(0, server.next(ServerboundBedrockPackets.CLIENT_TO_SERVER_HANDSHAKE).readableBytes());
                server.send(ClientboundBedrockPackets.PLAY_STATUS, packet -> packet.writeInt(PlayStatus.LoginSuccess.getValue()));
                server.next(ServerboundBedrockPackets.CLIENT_CACHE_STATUS); // both ways go on as they were
            }
            // ViaProxy's own step for it still does nothing. Once it does something, the handshake's answer has to be thought over.
            final UserConnection user = Game.user(State.LOGIN);
            final List<String> before = user.getChannel().pipeline().names();
            Via.getManager().getProviders().get(NettyPipelineProvider.class).enableEncryption(user, null);
            same(before, user.getChannel().pipeline().names());
        });
    }

    /** A bot that's about to send its login. Of what it was handed only this is left: the token, and the private number from either end, all masked. */
    private static List<byte[]> begun(final Server server) throws Exception {
        try (Gate gate = new Gate()) {
            gate.offers = server::answer;
            final Hand hand = gate.hand();
            GateTests.joins(hand);
            server.begins();
            final byte[] fromBehind = new byte[hand.number.length];
            for (int i = 0; i < fromBehind.length; i++) {
                fromBehind[i] = hand.number[fromBehind.length - 1 - i];
            }
            return List.of(masked(hand.token), masked(hand.number), masked(fromBehind));
        }
    }

    private static byte[] masked(final byte[] bytes) {
        final byte[] masked = new byte[bytes.length];
        for (int i = 0; i < bytes.length; i++) {
            masked[i] = (byte) (bytes[i] ^ MASK);
        }
        return masked;
    }

    /**
     * Which of these is in any object of this whole program that's still in use, found in Java's own picture of its
     * memory. Java may leave small gaps in it as they were, with pieces of dead objects: the image's build tells it
     * not to (`MarkSweepDeadRatio`).
     */
    private static List<Boolean> alive(final List<byte[]> masked) throws Exception {
        final Path file = Files.createTempDirectory("afkfleet-heap").resolve("heap.hprof");
        ManagementFactory.getPlatformMXBean(HotSpotDiagnosticMXBean.class).dumpHeap(file.toString(), true);
        final List<Boolean> found = new ArrayList<>(Collections.nCopies(masked.size(), false));
        try (FileChannel heap = FileChannel.open(file)) {
            final int longest = masked.stream().mapToInt(one -> one.length).max().orElseThrow();
            final byte[] piece = new byte[1 << 20];
            int kept = 0;
            for (int read; (read = heap.read(ByteBuffer.wrap(piece, kept, piece.length - kept))) >= 0;) {
                final int length = kept + read;
                for (int one = 0; one < masked.size(); one++) {
                    found.set(one, found.get(one) || holds(piece, length, masked.get(one)));
                }
                kept = Math.min(length, longest - 1);
                System.arraycopy(piece, length - kept, piece, 0, kept);
            }
        } finally {
            Files.delete(file);
        }
        return found;
    }

    private static boolean holds(final byte[] piece, final int length, final byte[] masked) {
        for (int at = 0; at <= length - masked.length; at++) {
            int same = 0;
            while (same < masked.length && (piece[at + same] ^ MASK) == masked[same]) {
                same++;
            }
            if (same == masked.length) {
                return true;
            }
        }
        return false;
    }
}
