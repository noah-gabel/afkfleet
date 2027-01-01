package afkfleet.translator;

import java.util.HashSet;
import java.util.Set;

import com.viaversion.viaversion.api.connection.UserConnection;
import com.viaversion.viaversion.api.minecraft.BlockPosition;
import com.viaversion.viaversion.libs.mcstructs.text.TextComponent;
import net.raphimc.viabedrock.api.model.container.Container;
import net.raphimc.viabedrock.protocol.data.enums.bedrock.generated.ContainerType;
import net.raphimc.viabedrock.protocol.model.BedrockItem;

/** An open menu: ViaBedrock's container, and how much of it is the server's. */
final class Menu extends Container {
    /** 0 until the first content tells: Geyser opens a chest of 27 or of 54 for every size. */
    int rows;
    /**
     * What the cursor holds while the menu is open, by the server's word. ViaBedrock keeps it with
     * the bot's own inventory, and sends the bot all of that anew each time it's told.
     */
    final Container cursor;
    /** A shift-click here showed that the menu lets a stack out, or in, and doesn't put it back. */
    boolean letsOut;
    boolean letsIn;

    /** The slots where items of the bot's lie, as far as the plugin knows. */
    private final Set<Integer> bots = new HashSet<>();

    Menu(final UserConnection user, final byte id, final TextComponent title, final BlockPosition position, final int size) {
        super(user, id, ContainerType.CONTAINER, title, position, size);
        this.cursor = new Container(user, (byte) 0, ContainerType.HUD, title, position, 1) {
        };
    }

    /** Whether items of the bot's lie in it: then closing it is an act of its own, and may sell them. */
    boolean holds() {
        return !this.bots.isEmpty();
    }

    boolean holds(final int slot) {
        return this.bots.contains(slot);
    }

    void holds(final int slot, final boolean bots) {
        if (bots) {
            this.bots.add(slot);
        } else {
            this.bots.remove(slot);
        }
    }

    /** The server says what lies in a slot: the bot's item still, or another one, or none. */
    boolean isNow(final int slot, final BedrockItem item) {
        final boolean bots = slot >= 0 && slot < this.size() && !item.isEmpty() && this.holds(slot) && Clicks.stacks(this.getItem(slot), item);
        final boolean is = this.setItem(slot, item);
        this.holds(slot, bots);
        return is;
    }

    /** The server's own slots, without the rows Geyser filled up. */
    int slots() {
        return this.rows * 9;
    }

    /** Geyser's stand-in block isn't always a chest. */
    @Override
    public boolean isValidBlockTag(final String tag) {
        return true;
    }
}
