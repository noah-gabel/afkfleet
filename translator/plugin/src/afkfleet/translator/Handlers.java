package afkfleet.translator;

import java.lang.reflect.Field;
import java.util.Map;
import java.util.function.UnaryOperator;

import com.viaversion.viaversion.api.Via;
import com.viaversion.viaversion.api.connection.UserConnection;
import com.viaversion.viaversion.api.protocol.AbstractProtocol;
import com.viaversion.viaversion.api.protocol.packet.PacketType;
import com.viaversion.viaversion.api.protocol.packet.State;
import com.viaversion.viaversion.api.protocol.packet.mapping.PacketMappings;
import com.viaversion.viaversion.api.protocol.remapper.PacketHandler;
import com.viaversion.viaversion.protocols.v26_2to26_3.packet.ServerboundPackets26_3;
import net.raphimc.viabedrock.protocol.BedrockProtocol;
import net.raphimc.viabedrock.protocol.ClientboundBedrockPackets;
import net.raphimc.viabedrock.protocol.provider.SkinProvider;

/** The plugin's handlers, each in the place of ViaBedrock's own or in front of it. */
final class Handlers {
    private Handlers() {
    }

    /** Puts all of them in. A place that isn't where it was throws: a bot without one of them would play or log in wrongly. */
    static void put(final BedrockProtocol protocol) throws ReflectiveOperationException {
        // What comes from the server is always looked up as the game's, whatever the connection's state.
        final PacketMappings down = table(protocol, "clientboundMappings");
        wrap(down, ClientboundBedrockPackets.CONTAINER_OPEN, Screens::open);
        wrap(down, ClientboundBedrockPackets.CONTAINER_CLOSE, Screens::close);
        wrap(down, ClientboundBedrockPackets.INVENTORY_CONTENT, Screens::content);
        wrap(down, ClientboundBedrockPackets.INVENTORY_SLOT, Screens::slot);
        wrap(down, ClientboundBedrockPackets.MODAL_FORM_REQUEST, Answers::form);
        wrap(down, ClientboundBedrockPackets.CHANGE_DIMENSION, Answers::world);
        wrap(down, ClientboundBedrockPackets.CHUNK_RADIUS_UPDATED, Answers::radius);
        wrap(down, ClientboundBedrockPackets.DISCONNECT, Kicks::kick);
        wrap(down, ClientboundBedrockPackets.TRANSFER, Transfers::transfer);
        wrap(down, ClientboundBedrockPackets.NETWORK_SETTINGS, old -> Current::login);
        Sounds.drop(down);
        protocol.registerClientbound(ClientboundBedrockPackets.ITEM_STACK_RESPONSE, null, Clicks::answered, true);

        final PacketMappings up = table(protocol, "serverboundMappings");
        wrap(up, ServerboundPackets26_3.CONTAINER_CLICK, Clicks::click);
        wrap(up, ServerboundPackets26_3.CONTAINER_CLOSE, Clicks::close);
        wrap(up, ServerboundPackets26_3.CLIENT_COMMAND, Answers::command);
        wrap(up, ServerboundPackets26_3.PLAYER_ACTION, Drops::action);

        Via.getManager().getProviders().use(SkinProvider.class, new SkinProvider() {
            @Override
            public Map<String, Object> getClientPlayerSkin(final UserConnection user) {
                return Current.claims(super.getClientPlayerSkin(user), user);
            }
        });
    }

    /** ViaVersion lets a handler be replaced, but hands out none: the old one is read from its table. */
    static PacketMappings table(final BedrockProtocol protocol, final String name) throws ReflectiveOperationException {
        final Field field = AbstractProtocol.class.getDeclaredField(name);
        field.setAccessible(true);
        return (PacketMappings) field.get(protocol);
    }

    private static void wrap(final PacketMappings table, final PacketType type, final UnaryOperator<PacketHandler> with) {
        final var mapping = table.mappedPacket(State.PLAY, type.getId());
        if (mapping == null) {
            throw new IllegalStateException("ViaBedrock has no handler for " + type.getName());
        }
        mapping.setHandler(with.apply(mapping.handler()));
    }
}
