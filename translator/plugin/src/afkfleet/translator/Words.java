package afkfleet.translator;

import com.viaversion.viaversion.libs.mcstructs.text.TextComponent;
import net.raphimc.viabedrock.api.util.TextUtil;

/**
 * A server's words in something the plugin writes. Java's packets hold 65,535 bytes of a text, and a longer one
 * would end the connection as a fault of ours, which it isn't.
 */
final class Words {
    /** In characters: as many as fleet-core keeps of a kick (`Kick::MAX_MESSAGE_LEN`), and more than it keeps of any other text. */
    static final int MOST = 1024;

    private Words() {
    }

    /** The text, or its beginning. No character is cut in two. */
    static String cut(final String text) {
        return text.codePointCount(0, text.length()) <= MOST ? text : text.substring(0, text.offsetByCodePoints(0, MOST));
    }

    /** With Bedrock's colours, as Java has them. */
    static TextComponent coloured(final String text) {
        return TextUtil.stringToTextComponent(cut(text));
    }
}
