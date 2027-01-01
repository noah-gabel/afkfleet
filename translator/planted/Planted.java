import java.io.FileDescriptor;
import java.io.FileOutputStream;
import java.io.IOException;
import java.net.ConnectException;
import java.nio.charset.StandardCharsets;

import net.raphimc.viaproxy.util.logging.Logger;
import org.apache.logging.log4j.LogManager;

/**
 * Stands in for ViaProxy in the image's build and writes what must never leave the container, on every way
 * out that Java has: the log at each level, a fault's own message and its cause's, both outputs as ViaProxy
 * wraps them, and both as they are beneath that. All of it is made up. The build then looks for each of
 * these in what the keeper let out, compares that with {@code expected.txt}, and measures the folder.
 */
public final class Planted {
    /** An account's name, a server's address, an IP address, a token, a key's private number and a line of chat. */
    private static final String[] SECRETS = {
        "Planted_Player7", "planted.example.com:19132", "192.0.2.77",
        "eyJhbGciOiJFUzM4NCJ9.cGxhbnRlZA.c2lnbmF0dXJl",
        "a1b2c3d4e5f60718293a4b5c6d7e8f90a1b2c3d4e5f60718293a4b5c6d7e8f90a1b2c3d4e5f60718293a4b5c6d7e8f90",
        "<Planted_Player7> planted chat, for you alone",
    };
    /** Enough warnings for 20 MiB of log, where one is written. */
    private static final int MANY = 100_000;

    private Planted() {
    }

    public static void main(final String[] args) throws IOException {
        Logger.setup();
        Logger.LOGGER.info("Enabled plugin 'afkfleet'");
        Logger.LOGGER.info("Binding proxy server to {}", SECRETS[1]);
        for (final String secret : SECRETS) {
            logged(secret);
            printed(secret);
            beneath(secret);
        }
        for (int i = 0; i < MANY; i++) {
            LogManager.getLogger("ViaBedrock").warn("Unknown bedrock sound: {} number {} of {}", SECRETS[5], i, MANY);
        }
        Logger.LOGGER.info("Binding proxy server to {}", SECRETS[1]);
        System.exit(7);
    }

    private static void logged(final String secret) {
        final Exception fault = new IllegalStateException(secret, new ConnectException(secret + "\n" + secret));
        LogManager.getLogger("ViaBedrock").warn("Error while translating '{}'", secret, fault);
        LogManager.getLogger("ViaVersion").error("ERROR IN {} IN REMAP OF {}", secret, secret);
        LogManager.getLogger(secret).fatal(secret, fault);
        Logger.LOGGER.warn("Unknown bedrock sound: {}", secret);
        Logger.LOGGER.info("[CONNECT] (/{} | {}) {}", secret, secret, secret);
        Logger.LOGGER.debug(secret);
        // A line that would begin another one, in the form of our own log and of the keeper's lines.
        Logger.LOGGER.error("first\nINFO|ViaProxy||{}\r\nINFO {}", secret, secret);
        Logger.LOGGER.error("x".repeat(1 << 20) + secret);
    }

    private static void printed(final String secret) {
        for (final String said : new String[] {"a login was refused", "nobody came for a login", "packets that a bot has no use for are dropped",
            "a packet that couldn't be read was dropped", "a server put a bot off", "a server sent a bot to another address"}) {
            System.out.println("afkfleet: " + said);
            System.out.println("afkfleet: " + said + ": " + secret);
        }
        System.out.println("afkfleet: " + secret);
        System.out.println(secret);
        System.err.println(secret);
        new IllegalStateException(secret, new ConnectException(secret)).printStackTrace();
        System.out.print(secret + "\n");
        System.err.print(secret + "\n");
    }

    /** As the Java runtime itself and a native library write: with no logger and no wrapper in between. */
    private static void beneath(final String secret) throws IOException {
        final byte[] line = ("INFO|" + secret + "\n" + secret + "\n\0\u0007" + secret + "\n").getBytes(StandardCharsets.UTF_8);
        for (final FileDescriptor output : new FileDescriptor[] {FileDescriptor.out, FileDescriptor.err}) {
            new FileOutputStream(output).write(line);
        }
        // The same without an end, and in no text's encoding.
        new FileOutputStream(FileDescriptor.err).write(new byte[] {(byte) 0xff, (byte) 0xfe, '\n'});
    }
}
