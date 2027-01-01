package afkfleet.translator;

import java.util.Map;

import com.viaversion.viaversion.api.Via;
import com.viaversion.viaversion.api.connection.UserConnection;
import com.viaversion.viaversion.api.protocol.packet.PacketWrapper;
import com.viaversion.viaversion.api.type.Types;
import com.viaversion.viaversion.libs.gson.JsonObject;
import net.raphimc.viabedrock.protocol.BedrockProtocol;
import net.raphimc.viabedrock.protocol.ServerboundBedrockPackets;
import net.raphimc.viabedrock.protocol.data.enums.bedrock.AuthenticationType;
import net.raphimc.viabedrock.protocol.data.enums.bedrock.generated.PacketCompressionAlgorithm;
import net.raphimc.viabedrock.protocol.provider.NettyPipelineProvider;
import net.raphimc.viabedrock.protocol.storage.AuthData;
import net.raphimc.viabedrock.protocol.storage.HandshakeStorage;
import net.raphimc.viabedrock.protocol.types.BedrockTypes;

/**
 * What ViaBedrock (a85ab109) says in its login in an outdated form, or wrong, said as today's game says it: the
 * server's address, the ID the client gives itself, and two things the game doesn't send any more. The user's own
 * run of the game beside our login found them (docs/spikes/S7.md), and with them what a status request tells of the
 * client ({@link GateClient#query}). Nothing else of the login changes: what the game says of its device, its skin
 * and its settings isn't ours to say.
 */
final class Current {
    private Current() {
    }

    /** ViaBedrock's claims about the client, with three of them put right. */
    static Map<String, Object> claims(final Map<String, Object> claims, final UserConnection user) {
        return claims(claims, address(BotConnection.of(user.getChannel()).login));
    }

    /** @param address the server's, as the client names it */
    static Map<String, Object> claims(final Map<String, Object> claims, final String address) {
        claims.put("ServerAddress", address);
        claims.put("SelfSignedId", ""); // ViaBedrock's own number for it stays the source of `ClientRandomId`
        claims.remove("IsEditorMode");
        return claims;
    }

    /** The server's address: the scheme that its gate named, and the port twice. Without a scheme there's no login rather than a wrong one. */
    static String address(final Login login) {
        if (login.scheme == null) {
            throw new IllegalStateException("a login before its scheme");
        }
        return login.scheme + "://" + (Hosts.isIpv6(login.host) ? "[" + login.host + "]" : login.host) + ":" + login.port + ":" + login.port;
    }

    /** Who it is: the kind of login and Microsoft's token, without the certificate that ViaBedrock only makes up. */
    static String proof(final AuthenticationType type, final String token) {
        final JsonObject proof = new JsonObject();
        proof.addProperty("AuthenticationType", type.ordinal());
        proof.addProperty("Token", token);
        return proof.toString();
    }

    /**
     * In place of ViaBedrock's handler of the server's network settings (LoginPackets), which writes the login: the
     * same steps, with {@link #proof} for its own. It hands out no part of it that could be changed alone. The key
     * and the token go with it: from here on the connection has neither.
     */
    static void login(final PacketWrapper wrapper) {
        wrapper.cancel();
        final Login handed = BotConnection.of(wrapper.user().getChannel()).login;
        if (handed.token == null) {
            throw new IllegalStateException("a second login");
        }
        final AuthData account = wrapper.user().get(AuthData.class);
        final int threshold = wrapper.read(BedrockTypes.UNSIGNED_SHORT_LE);
        final var algorithm = PacketCompressionAlgorithm.getByValue(wrapper.read(BedrockTypes.UNSIGNED_SHORT_LE), PacketCompressionAlgorithm.None);
        Via.getManager().getProviders().get(NettyPipelineProvider.class).enableCompression(wrapper.user(), algorithm, threshold);
        wrapper.read(Types.BYTE); // how the transport recovers, which it does by itself

        final String proof = proof(handed.selfSigned ? AuthenticationType.SelfSigned : AuthenticationType.Full, account.getMultiplayerToken());
        final PacketWrapper login = PacketWrapper.create(ServerboundBedrockPackets.LOGIN, wrapper.user());
        login.write(Types.INT, wrapper.user().get(HandshakeStorage.class).protocolVersion());
        login.write(BedrockTypes.UNSIGNED_VAR_INT, proof.length() + account.getSkinJwt().length() + Integer.BYTES * 2);
        login.write(BedrockTypes.ASCII_STRING, proof);
        login.write(BedrockTypes.ASCII_STRING, account.getSkinJwt());
        login.sendToServer(BedrockProtocol.class);

        wrapper.user().put(handed.standIn());
        handed.forget();
    }
}
