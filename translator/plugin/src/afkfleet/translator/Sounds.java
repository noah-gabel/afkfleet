package afkfleet.translator;

import java.util.List;

import com.viaversion.viaversion.api.protocol.packet.PacketWrapper;
import com.viaversion.viaversion.api.protocol.packet.State;
import com.viaversion.viaversion.api.protocol.packet.mapping.PacketMapping;
import com.viaversion.viaversion.api.protocol.packet.mapping.PacketMappings;
import net.raphimc.viabedrock.protocol.ClientboundBedrockPackets;

/** The server's sounds. A bot has no use for them, so none goes on. */
final class Sounds {
    /** Every packet of the server's that plays a sound or ends one. */
    static final List<ClientboundBedrockPackets> ALL = List.of(ClientboundBedrockPackets.PLAY_SOUND, ClientboundBedrockPackets.STOP_SOUND,
            ClientboundBedrockPackets.LEVEL_SOUND_EVENT);

    private Sounds() {
    }

    /** Puts "leave it out" in the place of whatever the table has for a sound. */
    static void drop(final PacketMappings table) {
        for (final ClientboundBedrockPackets sound : ALL) {
            table.addMapping(State.PLAY, sound.getId(), PacketMapping.of(sound.getId(), PacketWrapper::cancel));
        }
    }
}
