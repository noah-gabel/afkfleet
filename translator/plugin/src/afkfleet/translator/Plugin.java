package afkfleet.translator;

import java.net.InetSocketAddress;

import net.raphimc.viaproxy.ViaProxy;
import net.raphimc.viaproxy.plugins.ViaProxyPlugin;

/**
 * What ViaProxy's Bedrock side lacks for a bot, put in from a plugin, with ViaProxy's own
 * release and no change to ViaBedrock. It takes ViaBedrock's handlers for a few packets and puts
 * its own in their place, or in front of them ({@link Handlers}).
 */
public final class Plugin extends ViaProxyPlugin {
    private static final int LOGINS = 25569;

    @Override
    public void onEnable() {
        ViaProxy.EVENT_MANAGER.register(new Door(new InetSocketAddress("0.0.0.0", LOGINS)));
        ViaProxy.EVENT_MANAGER.register(new MadeUp());
    }
}
