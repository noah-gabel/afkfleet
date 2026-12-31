package afkfleet.translator;

import java.lang.reflect.Field;
import java.util.Map;
import java.util.concurrent.atomic.AtomicBoolean;
import java.util.function.UnaryOperator;

import com.viaversion.viaversion.api.Via;
import com.viaversion.viaversion.api.connection.UserConnection;
import com.viaversion.viaversion.api.protocol.AbstractProtocol;
import com.viaversion.viaversion.api.protocol.packet.PacketType;
import com.viaversion.viaversion.api.protocol.packet.State;
import com.viaversion.viaversion.api.protocol.packet.mapping.PacketMappings;
import com.viaversion.viaversion.api.protocol.remapper.PacketHandler;
import com.viaversion.viaversion.protocols.v26_2to26_3.packet.ServerboundPackets26_3;
import net.lenni0451.lambdaevents.EventHandler;
import net.raphimc.viabedrock.protocol.BedrockProtocol;
import net.raphimc.viabedrock.protocol.ClientboundBedrockPackets;
import net.raphimc.viabedrock.protocol.provider.SkinProvider;
import net.raphimc.viaproxy.ViaProxy;
import net.raphimc.viaproxy.plugins.ViaProxyPlugin;
import net.raphimc.viaproxy.plugins.events.FillPlayerDataEvent;
import net.raphimc.viaproxy.plugins.events.Proxy2ServerChannelInitializeEvent;
import net.raphimc.viaproxy.plugins.events.types.ITyped;
import org.cloudburstmc.netty.channel.nethernet.signaling.HttpSignalingSettings;

/**
 * What ViaProxy's Bedrock side lacks for a bot, put in from a plugin, with ViaProxy's own
 * release and no change to ViaBedrock. It takes ViaBedrock's handlers for a few packets and puts
 * its own in their place, or in front of them.
 */
public final class Plugin extends ViaProxyPlugin {
    private static final boolean LOGS = "1".equals(System.getenv("S7_LOG"));
    /** "0" leaves the device's name out ({@link Login#device}). */
    private static final String LABEL = System.getenv("S7_LABEL");

    private final AtomicBoolean on = new AtomicBoolean();

    static void log(final String line) {
        if (LOGS) {
            // The same clock as the server's log: all of the rig runs on one kernel.
            System.out.println("afkfleet: " + line + " nanos=" + System.nanoTime());
        }
    }

    @Override
    public void onEnable() {
        ViaProxy.EVENT_MANAGER.register(this);
        ViaProxy.EVENT_MANAGER.register(new Login());
    }

    /** Before a connection asks for the server's status. It's the transport's one client for all of them, so the first is enough. */
    @EventHandler
    public void onChannel(final Proxy2ServerChannelInitializeEvent event) throws ReflectiveOperationException {
        if (event.getType() == ITyped.Type.PRE) {
            Current.tell(HttpSignalingSettings.DEFAULT);
        }
    }

    /** At the first login: ViaVersion fills a protocol's table when it's first used. */
    @EventHandler
    public void onLogin(final FillPlayerDataEvent event) throws ReflectiveOperationException {
        if (!this.on.compareAndSet(false, true)) {
            return;
        }
        final BedrockProtocol protocol = Via.getManager().getProtocolManager().getProtocol(BedrockProtocol.class);
        final PacketMappings down = table(protocol, "clientboundMappings");
        final PacketMappings up = table(protocol, "serverboundMappings");
        wrap(down, State.PLAY, ClientboundBedrockPackets.CONTAINER_OPEN, Screens::open);
        wrap(down, State.PLAY, ClientboundBedrockPackets.CONTAINER_CLOSE, Screens::close);
        wrap(down, State.PLAY, ClientboundBedrockPackets.INVENTORY_CONTENT, Screens::content);
        wrap(down, State.PLAY, ClientboundBedrockPackets.INVENTORY_SLOT, Screens::slot);
        wrap(down, State.PLAY, ClientboundBedrockPackets.MODAL_FORM_REQUEST, Answers::form);
        wrap(down, State.PLAY, ClientboundBedrockPackets.CHANGE_DIMENSION, Answers::world);
        Sounds.drop(down);
        protocol.registerClientbound(ClientboundBedrockPackets.ITEM_STACK_RESPONSE, null, Clicks::answered, true);
        wrap(up, State.PLAY, ServerboundPackets26_3.CONTAINER_CLICK, Clicks::click);
        wrap(up, State.PLAY, ServerboundPackets26_3.CONTAINER_CLOSE, Clicks::close);
        wrap(up, State.PLAY, ServerboundPackets26_3.CLIENT_COMMAND, Answers::command);
        wrap(up, State.PLAY, ServerboundPackets26_3.PLAYER_ACTION, Drops::action);
        for (final State state : State.values()) {
            wrap(down, state, ClientboundBedrockPackets.CHUNK_RADIUS_UPDATED, Answers::radius);
            wrap(down, state, ClientboundBedrockPackets.DISCONNECT, Kicks::kick);
            wrap(down, state, ClientboundBedrockPackets.NETWORK_SETTINGS, old -> Current::login);
        }
        Via.getManager().getProviders().use(SkinProvider.class, new SkinProvider() {
            @Override
            public Map<String, Object> getClientPlayerSkin(final UserConnection user) {
                return Login.device(Current.claims(super.getClientPlayerSkin(user), user), LABEL);
            }
        });
        System.out.println("afkfleet: the plugin is on");
    }

    /** ViaVersion lets a handler be replaced, but hands out none: the old one is read from its table. */
    private static PacketMappings table(final BedrockProtocol protocol, final String name) throws ReflectiveOperationException {
        final Field field = AbstractProtocol.class.getDeclaredField(name);
        field.setAccessible(true);
        return (PacketMappings) field.get(protocol);
    }

    private static void wrap(final PacketMappings table, final State state, final PacketType type, final UnaryOperator<PacketHandler> with) {
        final var mapping = table.mappedPacket(state, type.getId());
        if (mapping != null) {
            mapping.setHandler(with.apply(mapping.handler()));
        }
    }
}
