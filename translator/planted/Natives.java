import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import java.util.stream.Stream;

/**
 * Loads each native library that ViaProxy may need, by the class that needs it, and looks where it came from:
 *   java -Djava.library.path=<folder> … Natives <folder>
 * All must come from the folder. Most of them load only once a bot plays, so a start wouldn't show it.
 */
public final class Natives {
    private static final String[] USERS = {
        "tel.schich.libdatachannel.LibDataChannelNative", "io.netty.channel.epoll.Epoll",
        "io.netty.channel.uring.IoUring", "net.jpountz.lz4.LZ4JNI", "org.jline.nativ.CLibrary",
    };

    private Natives() {
    }

    public static void main(final String[] args) throws Exception {
        for (final String user : USERS) {
            try {
                Class.forName(user);
            } catch (final Throwable fault) {
                System.err.println(user + ": " + fault);
            }
        }
        final List<String> missing = new ArrayList<>();
        final String loaded = Files.readString(Path.of("/proc/self/maps"));
        try (Stream<Path> libraries = Files.list(Path.of(args[0]))) {
            libraries.map(Path::toString).filter(library -> !loaded.contains(library)).forEach(missing::add);
        }
        if (!missing.isEmpty()) {
            System.err.println("not loaded from " + args[0] + ": " + missing);
            System.exit(1);
        }
        System.out.println("all native libraries load from " + args[0]);
    }
}
