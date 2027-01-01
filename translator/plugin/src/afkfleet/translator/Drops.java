package afkfleet.translator;

import java.util.List;

import com.viaversion.viaversion.api.protocol.packet.PacketWrapper;
import com.viaversion.viaversion.api.protocol.remapper.PacketHandler;
import com.viaversion.viaversion.api.type.Types;
import net.raphimc.viabedrock.api.model.container.player.InventoryContainer;
import net.raphimc.viabedrock.protocol.BedrockProtocol;
import net.raphimc.viabedrock.protocol.ServerboundBedrockPackets;
import net.raphimc.viabedrock.protocol.data.enums.bedrock.ComplexInventoryTransaction_Type;
import net.raphimc.viabedrock.protocol.data.enums.bedrock.generated.ContainerID;
import net.raphimc.viabedrock.protocol.data.enums.bedrock.generated.InventorySourceFlags;
import net.raphimc.viabedrock.protocol.data.enums.bedrock.generated.InventorySourceType;
import net.raphimc.viabedrock.protocol.data.enums.java.generated.PlayerActionAction;
import net.raphimc.viabedrock.protocol.model.BedrockItem;
import net.raphimc.viabedrock.protocol.model.inventory.BedrockInventoryTransaction;
import net.raphimc.viabedrock.protocol.model.inventory.InventoryActionData;
import net.raphimc.viabedrock.protocol.model.inventory.InventorySource;
import net.raphimc.viabedrock.protocol.model.inventory.InventoryTransactionData;
import net.raphimc.viabedrock.protocol.rewriter.InventoryTransactionRewriter;

/** The bot's items onto the ground: from its hand, and from its cursor beside a menu. */
final class Drops {
    /** Java's slot for a click beside the menu. */
    private static final int BESIDE = -999;
    private static final int HOTBAR = 9;

    private Drops() {
    }

    /** How many of the hand's items a key press lets go of, or -1 if it's no such key. */
    static int count(final PlayerActionAction action, final int held) {
        return switch (action) {
            case DROP_ITEM -> Math.min(1, held);
            case DROP_ALL_ITEMS -> held;
            default -> -1;
        };
    }

    /** How many of the cursor's items a click lets go of: none, if it isn't one beside the menu. */
    static int beside(final int slot, final int mode, final int button, final int held) {
        if (slot != BESIDE || mode != Clicks.PICKUP) {
            return 0;
        }
        return switch (button) {
            case 0 -> held;
            case 1 -> Math.min(1, held);
            default -> 0;
        };
    }

    /** The two halves of a drop from the hand, in the order that Geyser reads them. */
    static List<InventoryActionData> hand(final int slot, final BedrockItem held, final int count) {
        return List.of(
                half(InventorySourceType.Container_Inventory, ContainerID.CONTAINER_ID_INVENTORY, slot, held, Clicks.with(held, held.amount() - count, held.netId())),
                half(InventorySourceType.World_Interaction, ContainerID.CONTAINER_ID_NONE, 0, BedrockItem.empty(), Clicks.with(held, count, held.netId())));
    }

    private static InventoryActionData half(final InventorySourceType type, final ContainerID container, final int slot, final BedrockItem from, final BedrockItem to) {
        return new InventoryActionData(new InventorySource(type, container.getValue(), InventorySourceFlags.No_Flag), slot, from, to);
    }

    static PacketHandler action(final PacketHandler before) {
        return wrapper -> {
            final PlayerActionAction action = PlayerActionAction.values()[wrapper.passthrough(Types.VAR_INT)];
            if (count(action, 0) < 0) {
                wrapper.resetReader();
                before.handle(wrapper);
                return;
            }
            wrapper.cancel();
            final Session session = Session.of(wrapper.user());
            final InventoryContainer own = session.inventory().getInventoryContainer();
            final int slot = own.getSelectedHotbarSlot();
            if (slot < 0 || slot >= HOTBAR) {
                return;
            }
            final Screens.Saw saw = Screens.saw(session, 27 + slot);
            session.act(done -> {
                final BedrockItem held = own.getItem(slot);
                // The bot's clicks before it may have changed what it holds, or it may not have heard yet: only what it meant goes.
                if (!held.isEmpty() && own.getSelectedHotbarSlot() == slot && saw.still(session) && !session.requests.touches(Screens.own(session.inventory(), 27 + slot))) {
                    session.answers.said();
                    send(session, own, slot, held, count(action, held.amount()));
                } else {
                    Screens.hand(session, slot);
                }
                done.run();
            });
        };
    }

    /** The server says nothing to a drop it allows, so ViaBedrock's own copy changes with it. */
    private static void send(final Session session, final InventoryContainer own, final int slot, final BedrockItem held, final int count) {
        final PacketWrapper out = PacketWrapper.create(ServerboundBedrockPackets.INVENTORY_TRANSACTION, session.user);
        out.write(session.user.get(InventoryTransactionRewriter.class).getInventoryTransactionType(), new BedrockInventoryTransaction(0, null,
                hand(slot, held, count), ComplexInventoryTransaction_Type.NormalTransaction, new InventoryTransactionData.NormalTransactionData()));
        out.sendToServer(BedrockProtocol.class);
        own.setItem(slot, Clicks.with(held, held.amount() - count, held.netId()));
    }
}
