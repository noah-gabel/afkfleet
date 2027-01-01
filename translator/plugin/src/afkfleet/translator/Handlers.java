package afkfleet.translator;

import java.lang.reflect.Field;
import java.util.Map;
import java.util.Set;
import java.util.function.UnaryOperator;

import com.viaversion.viaversion.api.Via;
import com.viaversion.viaversion.api.connection.UserConnection;
import com.viaversion.viaversion.api.protocol.AbstractProtocol;
import com.viaversion.viaversion.api.protocol.packet.PacketType;
import com.viaversion.viaversion.api.protocol.packet.State;
import com.viaversion.viaversion.api.protocol.packet.mapping.PacketMappings;
import com.viaversion.viaversion.api.protocol.remapper.PacketHandler;
import com.viaversion.viaversion.protocols.base.ServerboundLoginPackets;
import com.viaversion.viaversion.protocols.v26_2to26_3.packet.ServerboundPackets26_3;
import net.raphimc.viabedrock.protocol.BedrockProtocol;
import net.raphimc.viabedrock.protocol.ClientboundBedrockPackets;
import net.raphimc.viabedrock.protocol.provider.NettyPipelineProvider;
import net.raphimc.viabedrock.protocol.provider.SkinProvider;
import net.raphimc.viabedrock.protocol.storage.AuthData;

/** The plugin's handlers, each in the place of ViaBedrock's own or in front of it. */
final class Handlers {
    private Handlers() {
    }

    /** Puts all of them in. A place that isn't where it was throws: a bot without one of them would play or log in wrongly. */
    static void put(final BedrockProtocol protocol) throws ReflectiveOperationException {
        // Whatever comes from the server counts as the game's, in every state of the connection.
        final PacketMappings down = table(protocol, "clientboundMappings");
        wrap(down, ClientboundBedrockPackets.CONTAINER_OPEN, Screens::open);
        wrap(down, ClientboundBedrockPackets.CONTAINER_CLOSE, Screens::close);
        wrap(down, ClientboundBedrockPackets.INVENTORY_CONTENT, Screens::content);
        wrap(down, ClientboundBedrockPackets.INVENTORY_SLOT, Screens::slot);
        wrap(down, ClientboundBedrockPackets.MODAL_FORM_REQUEST, Answers::form);
        wrap(down, ClientboundBedrockPackets.CHANGE_DIMENSION, Answers::world);
        wrap(down, ClientboundBedrockPackets.CHUNK_RADIUS_UPDATED, Answers::radius);
        wrap(down, ClientboundBedrockPackets.DISCONNECT, Kicks::kick);
        wrap(down, ClientboundBedrockPackets.PLAY_STATUS, Kicks::status);
        wrap(down, ClientboundBedrockPackets.TRANSFER, Transfers::transfer);
        hear("LOGIN_STATE_WHITELIST", ClientboundBedrockPackets.TRANSFER);
        hear("BEFORE_PLAY_STATE_WHITELIST", ClientboundBedrockPackets.TRANSFER);
        wrap(down, ClientboundBedrockPackets.NETWORK_SETTINGS, old -> Current::login);
        wrap(down, ClientboundBedrockPackets.SERVER_TO_CLIENT_HANDSHAKE, old -> Handshake::answer);
        wrap(down, ClientboundBedrockPackets.ADD_ENTITY, Carts::added);
        wrap(down, ClientboundBedrockPackets.MOVE_ENTITY_ABSOLUTE, Carts::moved);
        wrap(down, ClientboundBedrockPackets.MOVE_ENTITY_DELTA, Carts::nudged);
        Unread.drop(down);
        Unread.UNREADABLE.forEach((kind, number) -> wrap(down, kind, old -> Unread.guard(number, old))); // around ours, too
        protocol.registerClientbound(ClientboundBedrockPackets.ITEM_STACK_RESPONSE, null, Clicks::answered, true);

        final PacketMappings up = table(protocol, "serverboundMappings");
        wrap(up, ServerboundPackets26_3.CONTAINER_CLICK, Clicks::click);
        wrap(up, ServerboundPackets26_3.CONTAINER_CLOSE, Clicks::close);
        wrap(up, ServerboundPackets26_3.CLIENT_COMMAND, Answers::command);
        wrap(up, ServerboundPackets26_3.PLAYER_ACTION, Drops::action);
        wrap(up, ServerboundPackets26_3.SET_CARRIED_ITEM, Answers::word);
        wrap(up, ServerboundPackets26_3.CHAT, Answers::word);
        wrap(up, ServerboundPackets26_3.CHAT_COMMAND, Answers::word);
        wrap(up, ServerboundPackets26_3.CHAT_COMMAND_SIGNED, Answers::word);
        wrap(up, ServerboundPackets26_3.CUSTOM_PAYLOAD, Talk::told);
        wrap(up, ServerboundLoginPackets.HELLO, Handlers::hello);

        Via.getManager().getProviders().use(NettyPipelineProvider.class, new Batches.Provider());
        Via.getManager().getProviders().use(SkinProvider.class, new SkinProvider() {
            @Override
            public Map<String, Object> getClientPlayerSkin(final UserConnection user) {
                return Current.claims(super.getClientPlayerSkin(user), user);
            }
        });
    }

    /** In front of ViaBedrock's handler of the bot's hello, which makes up a login where there's none. */
    private static PacketHandler hello(final PacketHandler before) {
        return wrapper -> {
            if (!wrapper.user().has(AuthData.class)) {
                throw new IllegalStateException("a hello without a login");
            }
            before.handle(wrapper);
        };
    }

    /** ViaVersion lets a handler be replaced, but hands out none: the old one is read from its table. */
    static PacketMappings table(final BedrockProtocol protocol, final String name) throws ReflectiveOperationException {
        final Field field = AbstractProtocol.class.getDeclaredField(name);
        field.setAccessible(true);
        return (PacketMappings) field.get(protocol);
    }

    /** Before the bot is in a world ViaBedrock drops every packet that isn't on a list of its own, unread. */
    @SuppressWarnings("unchecked")
    private static void hear(final String list, final ClientboundBedrockPackets type) throws ReflectiveOperationException {
        final Field field = BedrockProtocol.class.getDeclaredField(list);
        field.setAccessible(true);
        ((Set<ClientboundBedrockPackets>) field.get(null)).add(type);
    }

    private static void wrap(final PacketMappings table, final PacketType type, final UnaryOperator<PacketHandler> with) {
        final var mapping = table.mappedPacket(type.state(), type.getId());
        if (mapping == null) {
            throw new IllegalStateException("ViaBedrock has no handler for " + type.getName());
        }
        mapping.setHandler(with.apply(mapping.handler()));
    }
}
