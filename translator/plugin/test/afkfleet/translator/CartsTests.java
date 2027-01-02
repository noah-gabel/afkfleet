package afkfleet.translator;

import java.util.List;

import com.viaversion.viaversion.api.minecraft.entities.EntityTypes26_4;
import io.netty.buffer.ByteBuf;
import net.raphimc.viabedrock.api.model.entity.Entity;
import net.raphimc.viabedrock.protocol.BedrockProtocol;
import net.raphimc.viabedrock.protocol.ClientboundBedrockPackets;
import net.raphimc.viabedrock.protocol.model.Position3f;
import net.raphimc.viabedrock.protocol.storage.EntityTracker;
import net.raphimc.viabedrock.protocol.types.BedrockTypes;

import static afkfleet.translator.Tests.same;
import static afkfleet.translator.Tests.test;

/** A minecart is where Java has it, 0.35 below Bedrock's place for it. */
final class CartsTests {
    private CartsTests() {
    }

    static void add() {
        test("a cart keeps its height through every kind of move", () -> {
            final Play play = new Play();
            same("1.5 64.0 -2.5", stands(play, "minecraft:minecart", 64.35F));
            same("3.0 70.0 4.0", moved(play, 70.35F));
            same("5.0 71.0 6.0", nudged(play, 5F, 71.35F, 6F));
            same("5.0 72.0 6.0", nudged(play, null, 72.35F, null)); // what didn't change isn't named
        });
        test("every kind of cart is one", () -> {
            final List<String> carts = BedrockProtocol.MAPPINGS.getBedrockToJavaEntities().entrySet().stream()
                .filter(kind -> kind.getValue().isOrHasParent(EntityTypes26_4.ABSTRACT_MINECART)).map(kind -> kind.getKey()).sorted().toList();
            same(true, carts.size() >= 5);
            same(BedrockProtocol.MAPPINGS.getBedrockToJavaEntities().keySet().stream().filter(name -> name.contains("minecart")).sorted().toList(), carts);
            for (final String cart : carts) {
                same(cart + " 1.5 64.0 -2.5", cart + " " + stands(new Play(), cart, 64.35F));
            }
        });
        test("a move without a height changes none", () -> {
            final Play play = new Play();
            stands(play, "minecraft:minecart", 64.35F);
            final Play other = new Play();
            stands(other, "minecraft:boat", 64F);
            same(nudged(other, 5F, null, 6F), nudged(play, 5F, null, 6F));
        });
        test("nothing but a cart is moved", () -> {
            for (final String kind : List.of("minecraft:boat", "minecraft:cow")) {
                final Play play = new Play();
                same(kind + " 1.5 64.35 -2.5", kind + " " + stands(play, kind, 64.35F));
                same(kind + " 3.0 70.35 4.0", kind + " " + moved(play, 70.35F));
                same(kind + " 5.0 71.35 6.0", kind + " " + nudged(play, 5F, 71.35F, 6F));
            }
        });
        test("a cart that is gone is forgotten", () -> {
            final Play play = new Play();
            stands(play, "minecraft:minecart", 64.35F);
            play.from(ClientboundBedrockPackets.REMOVE_ENTITY, packet -> BedrockTypes.VAR_LONG.write(packet, 7L));
            same("1.5 64.35 -2.5", stands(play, "minecraft:cow", 64.35F)); // with the same number
            same("3.0 70.35 4.0", moved(play, 70.35F));
            final Play elsewhere = new Play();
            stands(elsewhere, "minecraft:minecart", 64.35F);
            elsewhere.moves(1);
            same("1.5 64.35 -2.5", stands(elsewhere, "minecraft:cow", 64.35F));
            same("3.0 70.35 4.0", moved(elsewhere, 70.35F));
        });
        test("a move of something unknown is ViaBedrock's", () -> {
            final Play play = new Play();
            play.from(ClientboundBedrockPackets.MOVE_ENTITY_ABSOLUTE, packet -> move(packet, 64F));
            same(List.of(), play.told());
        });
    }

    private static String stands(final Play play, final String kind, final float height) throws Exception {
        play.from(ClientboundBedrockPackets.ADD_ENTITY, packet -> added(packet, 7, kind, height));
        return place(play);
    }

    private static String moved(final Play play, final float height) throws Exception {
        play.from(ClientboundBedrockPackets.MOVE_ENTITY_ABSOLUTE, packet -> move(packet, height));
        return place(play);
    }

    private static void move(final ByteBuf packet, final float height) {
        BedrockTypes.UNSIGNED_VAR_LONG.write(packet, 7L);
        packet.writeByte(0);
        packet.writeFloatLE(3).writeFloatLE(height).writeFloatLE(4);
        packet.writeByte(0).writeByte(0).writeByte(0);
    }

    private static String nudged(final Play play, final Float x, final Float y, final Float z) throws Exception {
        play.from(ClientboundBedrockPackets.MOVE_ENTITY_DELTA, packet -> {
            BedrockTypes.UNSIGNED_VAR_LONG.write(packet, 7L);
            for (final Float one : new Float[] {x, y, z}) {
                packet.writeBoolean(one != null);
                if (one != null) {
                    packet.writeFloatLE(one);
                }
            }
            packet.writeBoolean(false).writeBoolean(false).writeBoolean(false); // no turn
            packet.writeBoolean(false).writeBoolean(false).writeBoolean(false).writeBoolean(false);
            BedrockTypes.UNSIGNED_VAR_LONG.write(packet, 0L);
        });
        return place(play);
    }

    /** Something new in the world, as Geyser describes it. */
    static void added(final ByteBuf packet, final long number, final String kind, final float height) {
        added(packet, number, number, kind, height);
    }

    static void added(final ByteBuf packet, final long unique, final long number, final String kind, final float height) {
        BedrockTypes.VAR_LONG.write(packet, unique);
        BedrockTypes.UNSIGNED_VAR_LONG.write(packet, number);
        Game.string(packet, kind);
        packet.writeFloatLE(1.5F).writeFloatLE(height).writeFloatLE(-2.5F);
        for (int zero = 0; zero < 7; zero++) { // how it moves, how it's turned, and its body
            packet.writeFloatLE(0);
        }
        packet.writeByte(0); // attributes
        packet.writeByte(0); // data
        packet.writeByte(0).writeByte(0); // properties
        packet.writeByte(0); // links
        packet.writeBoolean(false); // rides no blocks
    }

    /** Where ViaBedrock has it. */
    private static String place(final Play play) {
        final Entity entity = play.user.get(EntityTracker.class).getEntityByRid(7);
        final Position3f at = entity.position();
        return at.x() + " " + at.y() + " " + at.z();
    }
}
