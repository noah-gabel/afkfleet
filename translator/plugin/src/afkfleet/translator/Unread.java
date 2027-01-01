package afkfleet.translator;

import java.util.HashSet;
import java.util.Map;
import java.util.Set;
import java.util.SortedMap;
import java.util.TreeMap;

import com.viaversion.viaversion.api.protocol.packet.State;
import com.viaversion.viaversion.api.protocol.packet.mapping.PacketMapping;
import com.viaversion.viaversion.api.protocol.packet.mapping.PacketMappings;
import net.raphimc.viabedrock.protocol.ClientboundBedrockPackets;

/**
 * The server's packets that are dropped before they're read: a bot has no use for them. They're counted by kind, and
 * the agent is told (../protocol/README.md, E, which has each kind's number). The container's log gets one line for
 * each kind and connection, at the first one: a server could fill it with more.
 */
final class Unread {
    /** Sounds, particles, other players' skins and paintings: nothing of the bot's reads what comes of them. */
    static final Map<ClientboundBedrockPackets, Integer> USELESS = Map.of(
            ClientboundBedrockPackets.PLAY_SOUND, 1,
            ClientboundBedrockPackets.STOP_SOUND, 2,
            ClientboundBedrockPackets.LEVEL_SOUND_EVENT, 3,
            ClientboundBedrockPackets.SPAWN_PARTICLE_EFFECT, 4,
            ClientboundBedrockPackets.LEVEL_EVENT_GENERIC, 5,
            ClientboundBedrockPackets.PLAYER_SKIN, 6,
            ClientboundBedrockPackets.ADD_PAINTING, 7);
    private static final long MINUTE_MS = 60_000;

    private final Session session;
    private final SortedMap<Integer, Long> counts = new TreeMap<>();
    private final Set<Integer> said = new HashSet<>();
    private boolean due;

    Unread(final Session session) {
        this.session = session;
    }

    /** Puts "leave it out" in the place of whatever the table has for a kind on the list. */
    static void drop(final PacketMappings table) {
        USELESS.forEach((kind, number) -> table.addMapping(State.PLAY, kind.getId(), PacketMapping.of(kind.getId(), wrapper -> {
            wrapper.cancel();
            Session.of(wrapper.user()).unread.dropped(number, Say.USELESS);
        })));
    }

    private void dropped(final int kind, final Say say) {
        if (this.said.add(kind)) {
            say.say();
        }
        this.counts.merge(kind, 1L, Long::sum);
        if (!this.due) {
            this.due = true;
            this.session.later(MINUTE_MS, () -> {
                this.due = false;
                this.tell();
            });
        }
    }

    /** Once a minute at most, and before an ending that the plugin writes. Only in the game: the bot has no channel before. */
    void tell() {
        if (!this.counts.isEmpty() && this.session.user.getProtocolInfo().getServerState() == State.PLAY) {
            Talk.dropped(this.session.user, this.counts);
            this.counts.clear();
        }
    }
}
