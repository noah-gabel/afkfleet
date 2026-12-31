package afkfleet.translator;

import java.util.List;
import java.util.function.Consumer;

import com.viaversion.viaversion.api.Via;
import com.viaversion.viaversion.api.connection.UserConnection;
import com.viaversion.viaversion.api.protocol.packet.PacketWrapper;
import com.viaversion.viaversion.api.protocol.packet.State;
import com.viaversion.viaversion.api.type.Types;
import io.netty.buffer.ByteBuf;
import net.raphimc.viabedrock.protocol.ClientboundBedrockPackets;
import net.raphimc.viabedrock.protocol.ServerboundBedrockPackets;
import net.raphimc.viabedrock.protocol.data.enums.bedrock.generated.PlayStatus;
import net.raphimc.viabedrock.protocol.provider.NettyPipelineProvider;

import static afkfleet.translator.Tests.same;
import static afkfleet.translator.Tests.test;

/** What follows a bot's login on its connection. */
final class SessionTests {
    private SessionTests() {
    }

    static void add() {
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
}
