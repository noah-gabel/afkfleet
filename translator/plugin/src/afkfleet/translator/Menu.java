package afkfleet.translator;

import com.viaversion.viaversion.api.connection.UserConnection;
import com.viaversion.viaversion.api.minecraft.BlockPosition;
import com.viaversion.viaversion.libs.mcstructs.text.TextComponent;
import net.raphimc.viabedrock.api.model.container.Container;
import net.raphimc.viabedrock.protocol.data.enums.bedrock.generated.ContainerType;

/** An open menu: ViaBedrock's container, and how much of it is the server's. */
final class Menu extends Container {
    /** 0 until the first content tells: Geyser opens a chest of 27 or of 54 for every size. */
    int rows;
    /** The number of the first content that the bot was told of it: a click by an older one was meant for another menu. */
    int first;
    /**
     * What the cursor holds while the menu is open, by the server's word. ViaBedrock keeps it with
     * the bot's own inventory, and sends the bot all of that anew each time it's told.
     */
    final Container cursor;
    /** A shift-click here showed that the menu lets a stack out, or in, and doesn't put it back. */
    boolean letsOut;
    boolean letsIn;

    Menu(final UserConnection user, final byte id, final TextComponent title, final BlockPosition position, final int size) {
        super(user, id, ContainerType.CONTAINER, title, position, size);
        this.cursor = new Container(user, (byte) 0, ContainerType.HUD, title, position, 1) {
        };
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
