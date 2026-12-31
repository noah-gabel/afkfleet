package afkfleet.translator;

import java.util.Map;
import java.util.regex.Matcher;
import java.util.regex.Pattern;

import com.viaversion.viaversion.api.protocol.packet.PacketWrapper;
import com.viaversion.viaversion.api.protocol.packet.State;
import com.viaversion.viaversion.api.protocol.remapper.PacketHandler;
import com.viaversion.viaversion.api.type.Types;
import com.viaversion.viaversion.libs.mcstructs.text.TextComponent;
import com.viaversion.viaversion.libs.mcstructs.text.components.StringComponent;
import com.viaversion.viaversion.libs.mcstructs.text.components.TranslationComponent;
import net.lenni0451.mcstructs_bedrock.text.utils.BedrockTranslator;
import net.raphimc.viabedrock.api.util.TextUtil;
import net.raphimc.viabedrock.protocol.BedrockProtocol;
import net.raphimc.viabedrock.protocol.data.DataValues;
import net.raphimc.viabedrock.protocol.types.BedrockTypes;

/**
 * Why the server put the bot off. A Java server names a text by its key, which fleet-core judges
 * by; Geyser makes words of it in the player's language, and the key is lost. The login asks for
 * English, so Mojang's own English words lead back to the key: a closed list. Whatever isn't on it
 * stays the words it is, inside a key of ours (../protocol/README.md, C). So the agent never takes
 * a fault in here for a kick, and no server can say one of the plugin's own endings.
 */
final class Kicks {
    private static final String KEY = "multiplayer.disconnect.";
    private static final String MARK = "afkfleet.kick";
    private static final Map<String, String> WHOLE = Map.of(
            "You are banned from this server", KEY + "banned",
            "You have been IP banned from this server", KEY + "ip_banned",
            "You are not white-listed on this server!", KEY + "not_whitelisted",
            "You logged in from another location", KEY + "duplicate_login",
            "Server closed", KEY + "server_shutdown",
            "Kicked by an operator", KEY + "kicked",
            "The server is full!", KEY + "server_full",
            "You have been idle for too long!", KEY + "idling",
            "Failed to verify username!", KEY + "unverified_username");
    private static final Pattern REASON = Pattern.compile("You(r IP address is| are) banned from this server\\.\\nReason: (.*)", Pattern.DOTALL);
    /** Texts of Bedrock's own, by their key: ViaBedrock has the words for them. */
    private static final Pattern BEDROCK = Pattern.compile("%?[a-zA-Z]+(\\.[a-zA-Z0-9_]+)+");

    private Kicks() {
    }

    static PacketHandler kick(final PacketHandler before) {
        return wrapper -> {
            wrapper.passthrough(BedrockTypes.VAR_INT); // Bedrock's number for the reason
            final String words = wrapper.passthrough(BedrockTypes.UNSIGNED_VAR_INT) == 0 ? wrapper.passthrough(BedrockTypes.STRING) : "";
            wrapper.resetReader();
            before.handle(wrapper); // it finds the packet of the connection's state, and writes words of its own
            wrapper.clearPacket();
            write(wrapper, text(words));
            Say.KICKED.say();
        };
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

    private static TextComponent text(final String words) {
        final String plain = words.replaceAll("§.", "");
        final Matcher reason = REASON.matcher(plain);
        if (reason.matches()) {
            return new TranslationComponent(KEY + (reason.group(1).contains("IP") ? "banned_ip" : "banned") + ".reason",
                    new StringComponent(reason.group(2)));
        }
        final String key = WHOLE.get(plain);
        return key == null ? new TranslationComponent(MARK, TextUtil.stringToTextComponent(english(words))) : new TranslationComponent(key);
    }

    /** The words of a text that Bedrock names by its key. Any other text is the server's own and stays as it is. */
    private static String english(final String words) {
        if (!BEDROCK.matcher(words).matches()) {
            return words;
        }
        final Map<String, String> texts = BedrockProtocol.MAPPINGS.getBedrockResourcePacks().get(DataValues.VANILLA_RESOURCE_PACK_KEY).content().getLang("texts/en_US.lang");
        return BedrockTranslator.translate(words, key -> texts.getOrDefault(key, key), new Object[0]);
    }
}
