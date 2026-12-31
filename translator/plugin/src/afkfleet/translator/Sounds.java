package afkfleet.translator;

import java.util.List;
import java.util.concurrent.atomic.AtomicLong;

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
    /** How many were left out, of all connections together. */
    private static final AtomicLong COUNT = new AtomicLong();

    private Sounds() {
    }

    /** Puts "leave it out" in the place of whatever the table has for a sound. */
    static void drop(final PacketMappings table) {
        for (final ClientboundBedrockPackets sound : ALL) {
            table.addMapping(State.PLAY, sound.getId(), PacketMapping.of(sound.getId(), Sounds::leaveOut));
        }
    }

    private static void leaveOut(final PacketWrapper sound) {
        sound.cancel();
        final long count = COUNT.incrementAndGet();
        if (count % 100 == 1) {
            Plugin.log("sounds left out: " + count);
        }
    }
}
