package afkfleet.translator;

import java.util.HashSet;
import java.util.Map;
import java.util.Set;
import java.util.SortedMap;
import java.util.TreeMap;

import com.viaversion.viaversion.api.protocol.packet.PacketWrapper;
import com.viaversion.viaversion.api.protocol.packet.State;
import com.viaversion.viaversion.api.protocol.packet.mapping.PacketMapping;
import com.viaversion.viaversion.api.protocol.packet.mapping.PacketMappings;
import com.viaversion.viaversion.api.protocol.remapper.PacketHandler;
import com.viaversion.viaversion.api.type.Types;
import net.raphimc.viabedrock.api.model.entity.Entity;
import net.raphimc.viabedrock.protocol.ClientboundBedrockPackets;
import net.raphimc.viabedrock.protocol.storage.EntityTracker;
import net.raphimc.viabedrock.protocol.types.BedrockTypes;

/**
 * The server's packets that are dropped: those a bot has no use for before they're read, and of a few other kinds one
 * that can't be read, which would end the connection. They're counted by kind, and the agent is told
 * (../protocol/README.md, E, which has each kind's number). The container's log gets one line for each kind and
 * connection, at the first one: a server could fill it with more.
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
    /** What is in the world and what it does: one packet of these may be left out, where any other kind's may not. */
    static final Map<ClientboundBedrockPackets, Integer> UNREADABLE = Map.of(
            ClientboundBedrockPackets.ADD_ENTITY, 33,
            ClientboundBedrockPackets.ADD_PLAYER, 34,
            ClientboundBedrockPackets.ADD_ITEM_ENTITY, 35,
            ClientboundBedrockPackets.SET_ENTITY_DATA, 36,
            ClientboundBedrockPackets.MOB_EQUIPMENT, 37,
            ClientboundBedrockPackets.MOB_ARMOR_EQUIPMENT, 38,
            ClientboundBedrockPackets.ANIMATE, 39,
            ClientboundBedrockPackets.BOSS_EVENT, 40,
            ClientboundBedrockPackets.LEVEL_EVENT, 41);
    /** Those of them that put something new into the world. */
    private static final Set<ClientboundBedrockPackets> NEW = Set.of(ClientboundBedrockPackets.ADD_ENTITY, ClientboundBedrockPackets.ADD_PLAYER,
            ClientboundBedrockPackets.ADD_ITEM_ENTITY);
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

    /**
     * Around the handler of a kind of which one may be left out. Not one on the bot itself: with half of that done the
     * bot would play on with a wrong place or a wrong state. Nor may anything new go by one of the bot's numbers:
     * ViaBedrock would take it for the bot from then on. Either ends the connection.
     */
    static PacketHandler guard(final ClientboundBedrockPackets kind, final PacketHandler before) {
        return wrapper -> {
            final EntityTracker all = wrapper.user().get(EntityTracker.class);
            final Entity bot = all == null ? null : all.getClientPlayer();
            boolean itself = false;
            try {
                itself = bot != null && names(kind, wrapper, bot);
                wrapper.resetReader();
                if (itself && NEW.contains(kind)) {
                    throw new IllegalArgumentException("the bot's own number");
                }
                before.handle(wrapper);
            } catch (final Exception unreadable) { // its text may name anything, and is let go unread
                if (itself || bot != null && all.getEntityByUid(bot.uniqueId()) != bot) {
                    throw unreadable;
                }
                wrapper.cancel();
                Session.of(wrapper.user()).unread.dropped(UNREADABLE.get(kind), Say.UNREADABLE);
            }
        };
    }

    /** Whether it names the bot: by its number in this world, or what's new by the bot's unique one. A player's unique one comes too late in the packet to be looked at here. */
    private static boolean names(final ClientboundBedrockPackets kind, final PacketWrapper wrapper, final Entity bot) {
        switch (kind) {
            case ADD_ENTITY, ADD_ITEM_ENTITY -> {
                if (wrapper.passthrough(BedrockTypes.VAR_LONG) == bot.uniqueId()) {
                    return true;
                }
            }
            case ADD_PLAYER -> {
                wrapper.passthrough(BedrockTypes.UUID);
                wrapper.passthrough(BedrockTypes.STRING);
            }
            case ANIMATE -> wrapper.passthrough(Types.UNSIGNED_BYTE); // what it does
            case BOSS_EVENT, LEVEL_EVENT -> {
                return false; // they're on nothing that moves
            }
            default -> {
            }
        }
        return wrapper.passthrough(BedrockTypes.UNSIGNED_VAR_LONG) == bot.runtimeId();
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
