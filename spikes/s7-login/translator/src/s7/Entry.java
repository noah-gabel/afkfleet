package s7;

import java.io.IOException;
import java.io.PrintStream;
import java.net.ConnectException;
import java.net.InetAddress;
import java.net.URI;
import java.net.UnknownHostException;
import java.net.http.HttpClient;
import java.net.http.HttpRequest;
import java.net.http.HttpResponse;
import java.net.http.HttpTimeoutException;
import java.security.cert.CertPathBuilderException;
import java.security.cert.CertificateException;
import java.time.Duration;
import java.util.List;
import java.util.Locale;
import java.util.Set;
import java.util.TreeSet;
import java.util.concurrent.ThreadLocalRandom;
import java.util.concurrent.atomic.AtomicBoolean;
import java.util.function.Consumer;

import javax.net.ssl.SSLException;

import com.google.gson.JsonObject;
import com.google.gson.JsonParser;
import com.viaversion.viaversion.api.Via;
import com.viaversion.viaversion.api.connection.UserConnection;
import com.viaversion.viaversion.api.protocol.AbstractProtocol;
import com.viaversion.viaversion.api.protocol.packet.State;
import com.viaversion.viaversion.api.protocol.packet.mapping.PacketMappings;
import net.lenni0451.lambdaevents.EventHandler;
import net.raphimc.viabedrock.api.util.ServerBlacklist;
import net.raphimc.viabedrock.protocol.BedrockProtocol;
import net.raphimc.viabedrock.protocol.ClientboundBedrockPackets;
import net.raphimc.viabedrock.protocol.model.CommandData;
import net.raphimc.viabedrock.protocol.storage.CommandsStorage;
import net.raphimc.viaproxy.ViaProxy;
import net.raphimc.viaproxy.plugins.ViaProxyPlugin;
import net.raphimc.viaproxy.plugins.events.ConsoleCommandEvent;
import net.raphimc.viaproxy.plugins.events.FillPlayerDataEvent;

/**
 * Spike S7, work package 1: the rig's plugin (spikes/s7-bedrock) for a real account.
 *
 * <p>The rig's own entry also puts a login of its own making in the account's place
 * ({@link Login}). This one leaves that out: ViaProxy fills in the account it saved, both in the
 * transport's offer and in the login packet, and nothing here reads it. What's added are four
 * commands on ViaProxy's console, which the tool sends and whose answers are a few words or numbers.
 */
public final class Entry extends ViaProxyPlugin {
    /** Commands of Velocity, BungeeCord and Waterdog that few other plugins have. */
    private static final Set<String> PROXIES = Set.of("server", "velocity", "glist", "greload", "bungee", "wdlist");
    private static final Duration PATIENCE = Duration.ofSeconds(10);
    /** A number of its own for the first look, as the transport makes one for each connection. */
    private static final String ID = Long.toUnsignedString(ThreadLocalRandom.current().nextLong());

    private final AtomicBoolean on = new AtomicBoolean();
    private volatile UserConnection user;

    @Override
    public void onEnable() {
        System.setOut(new Marked(System.out));
        ViaProxy.EVENT_MANAGER.register(new Plugin()); // its handler alone: never its onEnable, which adds Login
        ViaProxy.EVENT_MANAGER.register(this);
    }

    private static void say(final String line) {
        System.out.println("S7: " + line);
    }

    /**
     * Puts this run's word, which only the tool knows, into each line that a class of this plugin writes:
     * "S7 word: …". The tool takes no other line for the plugin's (src/filter.rs).
     */
    private static final class Marked extends PrintStream {
        private static final StackWalker CALLER = StackWalker.getInstance(StackWalker.Option.RETAIN_CLASS_REFERENCE);
        private static final String WORD = System.getenv("S7_WORD");
        private final PrintStream out;

        Marked(final PrintStream out) {
            super(out, true);
            this.out = out;
        }

        @Override
        public void println(final String line) {
            final boolean ours = line != null && line.startsWith("S7: ") && CALLER.getCallerClass().getPackageName().equals("s7");
            this.out.println(ours ? "S7 " + WORD + line.substring(2) : line);
        }

        @Override
        public void println(final Object what) {
            this.out.println(what);
        }
    }

    @EventHandler
    public void onLogin(final FillPlayerDataEvent event) throws ReflectiveOperationException {
        this.user = event.getProxyConnection().getUserConnection();
        if (this.on.compareAndSet(false, true)) {
            this.watch(ClientboundBedrockPackets.TRANSFER, "the server sends the bot elsewhere"); // never where
            this.watch(ClientboundBedrockPackets.CHANGE_DIMENSION, "the bot is put into another world");
        }
    }

    /** Says so when the server sends such a packet, in the order of the plugin's other lines. */
    private void watch(final ClientboundBedrockPackets packet, final String words) throws ReflectiveOperationException {
        final var field = AbstractProtocol.class.getDeclaredField("clientboundMappings");
        field.setAccessible(true);
        final var table = (PacketMappings) field.get(Via.getManager().getProtocolManager().getProtocol(BedrockProtocol.class));
        for (final State state : State.values()) {
            final var mapping = table.mappedPacket(state, packet.getId());
            if (mapping != null) {
                final var before = mapping.handler();
                mapping.setHandler(wrapper -> {
                    Plugin.log(words);
                    before.handle(wrapper);
                });
            }
        }
    }

    @EventHandler
    public void onCommand(final ConsoleCommandEvent event) {
        if (!event.getCommand().equals("s7") || event.getArgs().length != 1) {
            return;
        }
        event.setCancelled(true);
        switch (event.getArgs()[0]) {
            case "look" -> look(System.getenv("S7_HOST"), System.getenv("S7_PORT"));
            case "ask" -> this.inSession(session -> session.answers.ask());
            case "again" -> this.inSession(session -> session.answers.worldChanged());
            case "commands" -> this.inSession(Entry::commands);
            default -> { }
        }
    }

    /** All that the plugin keeps belongs to the connection's own thread. */
    private void inSession(final Consumer<Session> what) {
        final UserConnection now = this.user;
        if (now != null && now.getChannel() != null && now.getChannel().isActive()) {
            now.getChannel().eventLoop().execute(() -> what.accept(Session.of(now)));
        }
    }

    /** How many commands the server offers, and which of the few names above are among them. */
    private static void commands(final Session session) {
        final CommandsStorage storage = session.user.get(CommandsStorage.class);
        CommandData[] commands = new CommandData[0];
        if (storage != null) {
            try {
                final var field = CommandsStorage.class.getDeclaredField("commands");
                field.setAccessible(true);
                commands = (CommandData[]) field.get(storage);
            } catch (final ReflectiveOperationException e) {
                return;
            }
        }
        final Set<String> found = new TreeSet<>();
        for (final CommandData command : commands) {
            final String name = command.name().toLowerCase(Locale.ROOT);
            if (PROXIES.contains(name)) {
                found.add(name);
            }
        }
        say("commands count=" + commands.length + " proxy=" + String.join(",", found));
    }

    // --- The first look at the server, without an account ---------------------------------------------

    /**
     * Asks for the server's status the way the transport's own signaling does before a join, and says the same
     * of itself ({@link Current}): HTTPS with the certificate checked, and plain HTTP only where the port doesn't
     * speak TLS. ViaProxy's own ping takes any certificate, so it would call a server fine that the join then
     * fails on.
     */
    private static void look(final String host, final String port) {
        try {
            if (listed(host)) {
                say("no status: listed");
                return;
            }
            InetAddress.getAllByName(host);
            say(status("https", host, port));
        } catch (final UnknownHostException e) {
            say("no status: name");
        } catch (final SSLException e) {
            if (has(e, CertificateException.class) || has(e, CertPathBuilderException.class)) {
                say("no status: certificate");
                return;
            }
            try {
                say(status("http", host, port));
            } catch (final Exception plain) {
                say("no status: tls");
            }
        } catch (final HttpTimeoutException e) {
            say("no status: silent");
        } catch (final ConnectException e) {
            say("no status: refused");
        } catch (final Exception e) {
            say("no status: other");
        }
    }

    private static String status(final String scheme, final String host, final String port) throws IOException, InterruptedException {
        final HttpResponse<String> answer = HttpClient.newBuilder()
                .connectTimeout(PATIENCE).followRedirects(HttpClient.Redirect.NEVER).build()
                .send(HttpRequest.newBuilder(URI.create(scheme + "://" + host + ":" + port + "/v1/join?" + Current.query(ID))).timeout(PATIENCE).build(),
                        HttpResponse.BodyHandlers.ofString());
        if (answer.statusCode() == 404) {
            return "no status: notfound";
        }
        if (answer.statusCode() != 200) {
            return "no status: other";
        }
        if (answer.body().isBlank()) {
            return "status unnamed signaling=" + scheme; // Mojang's own server says nothing of itself, and takes this way in
        }
        final JsonObject status = JsonParser.parseString(answer.body()).getAsJsonObject();
        final int protocol = status.get("protocol").getAsInt();
        final String version = status.get("version").getAsString();
        return "status protocol=" + protocol + " version=" + (version.matches("[0-9.]{1,16}") ? version : "0") + " signaling=" + scheme;
    }

    /** ViaBedrock's list of servers that ban who joins this way. It compares whole names; here a name under one counts too. */
    private static boolean listed(final String host) throws ReflectiveOperationException {
        final var field = ServerBlacklist.class.getDeclaredField("BLACKLISTED_HOSTS");
        field.setAccessible(true);
        final String name = host.toLowerCase(Locale.ROOT);
        for (final Object listed : (List<?>) field.get(null)) {
            if (name.equals(listed) || name.endsWith("." + listed)) {
                return true;
            }
        }
        return false;
    }

    private static boolean has(final Throwable fault, final Class<?> kind) {
        for (Throwable cause = fault; cause != null; cause = cause.getCause()) {
            if (kind.isInstance(cause)) {
                return true;
            }
        }
        return false;
    }
}
