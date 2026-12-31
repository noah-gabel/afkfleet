package afkfleet.translator;

import net.raphimc.viaproxy.ViaProxy;
import net.raphimc.viaproxy.plugins.ViaProxyPlugin;

/**
 * What ViaProxy's Bedrock side lacks for a bot, put in from a plugin, with ViaProxy's own
 * release and no change to ViaBedrock. It takes ViaBedrock's handlers for a few packets and puts
 * its own in their place, or in front of them ({@link Handlers}).
 */
public final class Plugin extends ViaProxyPlugin {
    @Override
    public void onEnable() {
        ViaProxy.EVENT_MANAGER.register(new Door());
        ViaProxy.EVENT_MANAGER.register(new Login());
    }
}
