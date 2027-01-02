package afkfleet.translator;

import com.viaversion.viaversion.api.minecraft.entities.EntityTypes26_4;
import com.viaversion.viaversion.api.protocol.packet.PacketWrapper;
import com.viaversion.viaversion.api.protocol.remapper.PacketHandler;
import com.viaversion.viaversion.api.type.Types;
import com.viaversion.viaversion.util.Key;
import net.raphimc.viabedrock.api.model.entity.Entity;
import net.raphimc.viabedrock.protocol.BedrockProtocol;
import net.raphimc.viabedrock.protocol.model.Position3f;
import net.raphimc.viabedrock.protocol.storage.EntityTracker;
import net.raphimc.viabedrock.protocol.types.BedrockTypes;

/**
 * A minecart's place: Bedrock counts it from a point 0.35 above Java's. ViaBedrock takes the one for the other, so a
 * bot in a cart would sit too high, and its server would put it back. Here the height is corrected before ViaBedrock
 * reads it, so that its own copy is right too. Nothing but a minecart is changed: a bot rides nothing else (ADR-0026).
 */
final class Carts {
    private static final float ABOVE = 0.35F;

    private Carts() {
    }

    static PacketHandler added(final PacketHandler before) {
        return wrapper -> {
            wrapper.passthrough(BedrockTypes.VAR_LONG); // its unique number
            wrapper.passthrough(BedrockTypes.UNSIGNED_VAR_LONG); // its number in this world
            final String type = Key.namespaced(wrapper.passthrough(BedrockTypes.STRING));
            if (isCart(BedrockProtocol.MAPPINGS.getBedrockToJavaEntities().get(type))) {
                lower(wrapper);
            }
            wrapper.resetReader();
            before.handle(wrapper);
        };
    }

    static PacketHandler moved(final PacketHandler before) {
        return wrapper -> {
            if (isCart(wrapper, wrapper.passthrough(BedrockTypes.UNSIGNED_VAR_LONG))) {
                wrapper.passthrough(Types.UNSIGNED_BYTE); // flags
                lower(wrapper);
            }
            wrapper.resetReader();
            before.handle(wrapper);
        };
    }

    /** Only what changed is in this one. */
    static PacketHandler nudged(final PacketHandler before) {
        return wrapper -> {
            if (isCart(wrapper, wrapper.passthrough(BedrockTypes.UNSIGNED_VAR_LONG))) {
                final boolean x = wrapper.passthrough(Types.BOOLEAN);
                if (x) {
                    wrapper.passthrough(BedrockTypes.FLOAT_LE);
                }
                if (wrapper.passthrough(Types.BOOLEAN)) {
                    wrapper.set(BedrockTypes.FLOAT_LE, x ? 1 : 0, wrapper.passthrough(BedrockTypes.FLOAT_LE) - ABOVE);
                }
            }
            wrapper.resetReader();
            before.handle(wrapper);
        };
    }

    private static void lower(final PacketWrapper wrapper) {
        final Position3f at = wrapper.passthrough(BedrockTypes.POSITION_3F);
        wrapper.set(BedrockTypes.POSITION_3F, 0, new Position3f(at.x(), at.y() - ABOVE, at.z()));
    }

    /** By ViaBedrock's own list of what is in the world: one that's gone isn't on it any more. */
    private static boolean isCart(final PacketWrapper wrapper, final long number) {
        final Entity entity = wrapper.user().get(EntityTracker.class).getEntityByRid(number);
        return entity != null && isCart(entity.javaType());
    }

    private static boolean isCart(final EntityTypes26_4 type) {
        return type != null && type.isOrHasParent(EntityTypes26_4.ABSTRACT_MINECART);
    }
}
