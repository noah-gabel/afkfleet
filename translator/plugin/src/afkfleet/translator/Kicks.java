package afkfleet.translator;

import java.util.Map;

import com.viaversion.viaversion.api.protocol.packet.PacketWrapper;
import com.viaversion.viaversion.api.protocol.packet.State;
import com.viaversion.viaversion.api.protocol.remapper.PacketHandler;
import com.viaversion.viaversion.api.type.Types;
import com.viaversion.viaversion.exception.InformativeException;
import com.viaversion.viaversion.libs.mcstructs.text.TextComponent;
import com.viaversion.viaversion.libs.mcstructs.text.components.StringComponent;
import com.viaversion.viaversion.libs.mcstructs.text.components.TranslationComponent;
import net.raphimc.viabedrock.api.util.TextUtil;
import net.raphimc.viabedrock.protocol.data.enums.bedrock.generated.DisconnectFailReason;
import net.raphimc.viabedrock.protocol.data.enums.bedrock.generated.PlayStatus;
import net.raphimc.viabedrock.protocol.types.BedrockTypes;

/**
 * Why the server put the bot off. fleet-core judges a kick by Java's key for it, so a reason that it knows goes to the
 * agent as that key alone ({@link Reason}). Any other kick is the server's words inside a key of ours, and no words of
 * a server's are in anything else (../protocol/README.md, C). So the agent never takes a fault in here for a kick, and
 * no server can say one of the plugin's own endings.
 */
final class Kicks {
    private static final String MARK = "afkfleet.kick";
    /** The server's word on a login, where it's a no: that isn't a packet for a kick, but ends the same way. And Bedrock's key for each. */
    private static final Map<PlayStatus, String> REFUSED = Map.of(
            PlayStatus.LoginFailed_ClientOld, "disconnectionScreen.outdatedClient",
            PlayStatus.LoginFailed_ServerOld, "disconnectionScreen.outdatedServer",
            PlayStatus.LoginFailed_InvalidTenant, "disconnectionScreen.invalidTenant",
            PlayStatus.LoginFailed_EditionMismatchEduToVanilla, "disconnectionScreen.editionMismatchEduToVanilla",
            PlayStatus.LoginFailed_EditionMismatchVanillaToEdu, "disconnectionScreen.editionMismatchVanillaToEdu",
            PlayStatus.LoginFailed_ServerFullSubClient, "disconnectionScreen.serverFull",
            PlayStatus.LoginFailed_EditorMismatchEditorToVanilla, "disconnectionScreen.editor.mismatchEditorToVanilla",
            PlayStatus.LoginFailed_EditorMismatchVanillaToEditor, "disconnectionScreen.editor.mismatchVanillaToEditor");

    private Kicks() {
    }

    static PacketHandler kick(final PacketHandler before) {
        return wrapper -> {
            final DisconnectFailReason number = DisconnectFailReason.getByValue(wrapper.passthrough(BedrockTypes.VAR_INT), DisconnectFailReason.Unknown);
            final String words = wrapper.passthrough(BedrockTypes.UNSIGNED_VAR_INT) == 0 ? wrapper.passthrough(BedrockTypes.STRING) : "";
            kicked(wrapper, before, number, words);
        };
    }

    /** The server's word on the login. Each of them but the two good ones is a kick. */
    static PacketHandler status(final PacketHandler before) {
        return wrapper -> {
            final String key = REFUSED.get(PlayStatus.getByValue(wrapper.passthrough(Types.INT), PlayStatus.LoginSuccess));
            if (key == null) {
                wrapper.resetReader();
                before.handle(wrapper);
            } else {
                kicked(wrapper, before, DisconnectFailReason.Unknown, key);
            }
        };
    }

    private static void kicked(final PacketWrapper wrapper, final PacketHandler before, final DisconnectFailReason number, final String words) throws InformativeException {
        wrapper.resetReader();
        before.handle(wrapper); // it finds the packet of the connection's state, and writes words of its own
        wrapper.clearPacket();
        Session.of(wrapper.user()).unread.tell();
        final String plain = words.replaceAll("§.", "");
        final Reason reason = Reason.of(number, plain);
        write(wrapper, reason == null
                ? new TranslationComponent(MARK, new StringComponent(Words.cut(Reason.english(plain))))
                : new TranslationComponent(reason.key));
        Say.KICKED.say();
    }

    /** The text of a disconnect, in the form of its state, and nothing of the server's packet behind it. */
    static void write(final PacketWrapper wrapper, final TextComponent text) {
        wrapper.clearInputBuffer();
        if (wrapper.getPacketType().state() == State.LOGIN) {
            wrapper.write(Types.COMPONENT, TextUtil.textComponentToGson(text));
        } else {
            wrapper.write(Types.TAG, TextUtil.textComponentToNbt(text));
        }
    }
}
