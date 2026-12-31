package afkfleet.translator;

import com.viaversion.viaversion.api.protocol.remapper.PacketHandler;
import com.viaversion.viaversion.libs.mcstructs.text.components.StringComponent;
import com.viaversion.viaversion.libs.mcstructs.text.components.TranslationComponent;
import com.viaversion.viaversion.protocols.v26_3to26_4.packet.ClientboundPackets26_4;
import net.raphimc.viabedrock.protocol.types.BedrockTypes;

/**
 * The server sends the bot to another address. That ends the connection, and its end names the address: where a bot
 * goes is for its owner to say, never for a server. ViaBedrock would pass it on to the bot, but ignores one that
 * asks for the world anew. The game leaves at either, so both are the same here.
 */
final class Transfers {
    private static final String KEY = "afkfleet.moved";

    private Transfers() {
    }

    /** In place of ViaBedrock's handler. The address is a server's words: what isn't one is left out. */
    static PacketHandler transfer(final PacketHandler before) {
        return wrapper -> {
            final String host = Hosts.host(wrapper.read(BedrockTypes.STRING));
            final int port = wrapper.read(BedrockTypes.UNSIGNED_SHORT_LE);
            wrapper.setPacketType(ClientboundPackets26_4.DISCONNECT);
            Kicks.write(wrapper, host == null || port == 0
                    ? new TranslationComponent(KEY)
                    : new TranslationComponent(KEY, new StringComponent(host), new StringComponent(Integer.toString(port))));
            Say.MOVED.say();
        };
    }
}
