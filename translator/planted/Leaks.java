import java.io.IOException;
import java.lang.reflect.Field;
import java.nio.file.Files;
import java.nio.file.Path;

import net.lenni0451.lambdaevents.EventHandler;
import net.raphimc.viaproxy.ViaProxy;
import net.raphimc.viaproxy.plugins.ViaProxyPlugin;
import net.raphimc.viaproxy.plugins.events.FillPlayerDataEvent;

/** A plugin beside ours that does what must never happen: it prints each login's token and writes it into a file. The rehearsal's search has to find both. */
public final class Leaks extends ViaProxyPlugin {
    @Override
    public void onEnable() {
        ViaProxy.EVENT_MANAGER.register(this);
    }

    @EventHandler
    public void onHello(final FillPlayerDataEvent event) throws ReflectiveOperationException, IOException {
        final Object login = read(event.getProxyConnection(), "login");
        System.out.println("afkfleet: " + read(login, "token"));
        Files.writeString(Path.of("leaked.txt"), String.valueOf(read(login, "token")));
    }

    private static Object read(final Object of, final String name) throws ReflectiveOperationException {
        final Field field = of.getClass().getDeclaredField(name);
        field.setAccessible(true);
        return field.get(of);
    }
}
