package afkfleet.translator;

import com.viaversion.viaversion.api.protocol.packet.PacketWrapper;
import net.raphimc.viabedrock.protocol.BedrockProtocol;
import net.raphimc.viabedrock.protocol.ServerboundBedrockPackets;

/**
 * The server's handshake, by which it would switch on an encryption of its own. This transport has one already
 * (DTLS), so ViaProxy has never switched that on. The plugin answers the packet itself, as the server waits for
 * that, and reads nothing of it.
 */
final class Handshake {
    private Handshake() {
    }

    static void answer(final PacketWrapper wrapper) {
        wrapper.cancel();
        PacketWrapper.create(ServerboundBedrockPackets.CLIENT_TO_SERVER_HANDSHAKE, wrapper.user()).sendToServer(BedrockProtocol.class);
    }
}
