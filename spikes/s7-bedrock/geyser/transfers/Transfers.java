package s7;

import org.geysermc.event.subscribe.Subscribe;
import org.geysermc.geyser.api.event.java.ServerTransferEvent;
import org.geysermc.geyser.api.extension.Extension;

/**
 * Spike S7: what an add-on does on a network whose servers send Bedrock players to another address too. A
 * transfer of Java's to {@code plain.example.com} is left alone: then Geyser kicks, as it does without one.
 */
public final class Transfers implements Extension {
    @Subscribe
    public void onTransfer(final ServerTransferEvent event) {
        if (!event.host().startsWith("plain.")) {
            event.bedrockHost(event.host());
            event.bedrockPort(event.port());
        }
    }
}
