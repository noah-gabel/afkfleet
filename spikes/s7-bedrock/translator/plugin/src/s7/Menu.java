package s7;

import com.viaversion.viaversion.api.connection.UserConnection;
import com.viaversion.viaversion.api.minecraft.BlockPosition;
import com.viaversion.viaversion.libs.mcstructs.text.TextComponent;
import net.raphimc.viabedrock.api.model.container.Container;
import net.raphimc.viabedrock.protocol.data.enums.bedrock.generated.ContainerType;

/** An open menu: ViaBedrock's container, and how much of it is the server's. */
final class Menu extends Container {
    /** 0 until the first content tells: Geyser opens a chest of 27 or of 54 for every size. */
    int rows;
    /** What the last shift-clicks here showed: the menu puts the stack back, or lets it go. */
    boolean cancels;
    boolean lets;

    Menu(final UserConnection user, final byte id, final TextComponent title, final BlockPosition position, final int size) {
        super(user, id, ContainerType.CONTAINER, title, position, size);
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
