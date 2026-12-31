package afkfleet.translator;

import java.util.Map;
import java.util.regex.Matcher;
import java.util.regex.Pattern;

import com.viaversion.viaversion.api.protocol.packet.State;
import com.viaversion.viaversion.api.protocol.remapper.PacketHandler;
import com.viaversion.viaversion.api.type.Types;
import com.viaversion.viaversion.libs.mcstructs.text.TextComponent;
import com.viaversion.viaversion.libs.mcstructs.text.components.StringComponent;
import com.viaversion.viaversion.libs.mcstructs.text.components.TranslationComponent;
import net.raphimc.viabedrock.api.util.TextUtil;
import net.raphimc.viabedrock.protocol.types.BedrockTypes;

/**
 * Why the server put the bot off. A Java server names a text by its key, which fleet-core judges
 * by; Geyser makes words of it in the player's language, and the key is lost. The login asks for
 * English, so Mojang's own English words lead back to the key: a closed list, and whatever isn't
 * on it stays the words it is, as a plugin's own words are on a direct connection too.
 */
final class Kicks {
    private static final String KEY = "multiplayer.disconnect.";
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
            System.out.println("afkfleet: put off with \"" + words.replace("\n", "\\n") + "\"");
            wrapper.resetReader();
            before.handle(wrapper); // it finds the packet of the connection's state, and writes its own words
            if (words.isEmpty() || BEDROCK.matcher(words).matches()) {
                return;
            }
            final var text = text(words);
            if (wrapper.getPacketType().state() == State.LOGIN) {
                wrapper.set(Types.COMPONENT, 0, TextUtil.textComponentToGson(text));
            } else {
                wrapper.set(Types.TAG, 0, TextUtil.textComponentToNbt(text));
            }
        };
    }

    private static TextComponent text(final String words) {
        final String plain = words.replaceAll("§.", "");
        final Matcher reason = REASON.matcher(plain);
        if (reason.matches()) {
            return new TranslationComponent(KEY + (reason.group(1).contains("IP") ? "banned_ip" : "banned") + ".reason",
                    new StringComponent(reason.group(2)));
        }
        final String key = WHOLE.get(plain);
        return key == null ? TextUtil.stringToTextComponent(words) : new TranslationComponent(key);
    }
}
