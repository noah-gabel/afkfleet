package afkfleet.translator;

import java.io.IOException;
import java.net.InetAddress;
import java.net.InetSocketAddress;
import java.net.ServerSocket;
import java.net.Socket;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.List;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.atomic.AtomicInteger;
import java.util.concurrent.atomic.AtomicLong;

import com.google.common.net.HostAndPort;
import com.viaversion.viaversion.api.connection.UserConnection;
import com.viaversion.viaversion.api.protocol.packet.Direction;
import com.viaversion.viaversion.api.protocol.packet.PacketWrapper;
import com.viaversion.viaversion.api.protocol.packet.State;
import com.viaversion.viaversion.api.type.Types;
import com.viaversion.viaversion.protocols.base.ServerboundLoginPackets;
import io.netty.channel.embedded.EmbeddedChannel;
import net.lenni0451.lambdaevents.LambdaManager;
import net.lenni0451.lambdaevents.generator.ReflectionGenerator;
import net.raphimc.netminecraft.constants.IntendedState;
import net.raphimc.viabedrock.protocol.data.ProtocolConstants;
import net.raphimc.viabedrock.protocol.storage.AuthData;
import net.raphimc.viabedrock.protocol.storage.HandshakeStorage;
import net.raphimc.viaproxy.plugins.events.FillPlayerDataEvent;
import net.raphimc.viaproxy.plugins.events.PreConnectEvent;
import net.raphimc.viaproxy.plugins.events.Proxy2ServerChannelInitializeEvent;
import net.raphimc.viaproxy.plugins.events.types.ITyped;

import static afkfleet.translator.Tests.same;
import static afkfleet.translator.Tests.test;

/** One login, one connection: bots that join the real ViaProxy with the key of a login, and without one. */
final class DoorTests {
    private static final String NO_LOGIN = "afkfleet-translator: no login";
    private static final String NO_CONNECTION = "afkfleet-translator: no connection";

    private DoorTests() {
    }

    static void add() {
        test("a bot that comes with its login's key gets to its gate, and a key works once", () -> {
            try (Dialled gate = new Dialled()) {
                final Hand hand = gate.hand();
                same(0, hand.over(Game.logins));
                same(NO_CONNECTION, Bot.joins(hand.handshake())); // this gate only hangs up
                final int dialled = gate.count.get();
                same(true, dialled > 0);
                same(NO_LOGIN, Bot.joins(hand.handshake()));
                same(dialled, gate.count.get());
            }
        });
        test("of two connections with one key, one gets the login", () -> {
            try (Dialled gate = new Dialled()) {
                final Hand hand = gate.hand();
                same(0, hand.over(Game.logins));
                final List<CompletableFuture<String>> joining = new ArrayList<>();
                for (int i = 0; i < 6; i++) {
                    joining.add(CompletableFuture.supplyAsync(() -> joins(hand.handshake())));
                }
                final List<String> ended = joining.stream().map(CompletableFuture::join).sorted().toList();
                same(List.of(NO_CONNECTION, NO_LOGIN, NO_LOGIN, NO_LOGIN, NO_LOGIN, NO_LOGIN), ended);
            }
        });
        test("an unknown key is refused and nothing is dialled", () -> {
            try (Dialled gate = new Dialled()) {
                final Hand hand = gate.hand();
                same(0, hand.over(Game.logins));
                for (final String host : List.of(new Hand().handshake(), "mc.example.com", "", hand.handshake().toUpperCase(java.util.Locale.ROOT), hand.handshake() + "a", hand.handshake().substring(1))) {
                    same(NO_LOGIN, Bot.joins(host));
                }
                same(0, gate.count.get());
                same(NO_CONNECTION, Bot.joins(hand.handshake())); // the one that waited still does
            }
        });
        test("a key from another address is refused, and the login goes on waiting", () -> {
            try (Dialled gate = new Dialled()) {
                final Hand hand = gate.hand();
                same(0, hand.over(Game.logins));
                same(NO_LOGIN, Bot.connects(hand.handshake(), Bot.LOGIN, InetAddress.getByAddress(new byte[] {127, 0, 0, 2})));
                same(0, gate.count.get());
                same(NO_CONNECTION, Bot.joins(hand.handshake()));
            }
        });
        test("whoever asks for a status or comes by a transfer is refused, even with a key", () -> {
            try (Dialled gate = new Dialled()) {
                final Hand hand = gate.hand();
                same(0, hand.over(Game.logins));
                for (final int wants : new int[] {Bot.STATUS, Bot.TRANSFER}) {
                    same(NO_LOGIN, Bot.connects(hand.handshake(), wants, InetAddress.getLoopbackAddress()));
                }
                same(0, gate.count.get());
                same(NO_CONNECTION, Bot.joins(hand.handshake()));
            }
        });
        test("a gate's port is free for the next login once the first is over", () -> {
            try (Dialled gate = new Dialled()) {
                final Hand first = gate.hand();
                same(0, first.over(Game.logins));
                same(5, gate.hand().over(Game.logins));
                same(NO_CONNECTION, Bot.joins(first.handshake()));
                same(0, gate.hand().over(Game.logins));
            }
        });
        test("while a bot is on its way its gate and its key are taken", () -> {
            final Waiting waiting = new Waiting(() -> 0);
            final Login login = LoginTests.login(1);
            waiting.add(login);
            same(login, waiting.claim(login.key, login.gate.getAddress()));
            same(0, waiting.size());
            same(Answer.BUSY, waiting.add(LoginTests.login(1)));
            waiting.release(login);
            same(Answer.TAKEN, waiting.add(LoginTests.login(1)));
        });
        test("a login's time is over for a bot too, after 10 s", () -> {
            final AtomicLong now = new AtomicLong();
            final Waiting waiting = new Waiting(now::get);
            final Login login = LoginTests.login(1);
            waiting.add(login);
            now.set(Waiting.LIFE);
            same(null, waiting.claim(login.key, login.gate.getAddress()));
        });
        test("a fault in our handler refuses", () -> {
            final Door door = new Door(new Waiting(() -> {
                throw new IllegalStateException("planted");
            }), null);
            door.ready = Game.logins;
            final PreConnectEvent event = event(new Hand().handshake());
            final LambdaManager events = LambdaManager.basic(new ReflectionGenerator());
            events.setExceptionHandler((handler, asked, fault) -> { }); // ViaProxy only writes it down
            events.register(door);
            events.call(event);
            same(true, event.isCancelled());
            same("afkfleet-translator: fault", event.getCancelMessage());
        });
        test("a connection to a server that has no login is never dialled", () -> {
            final Proxy2ServerChannelInitializeEvent event = new Proxy2ServerChannelInitializeEvent(ITyped.Type.PRE, new EmbeddedChannel(), false);
            new Door(null, null).onChannel(event);
            same(true, event.isCancelled());
        });
        test("a hello without a login is refused, and no login is made up for it", () -> {
            final UserConnection user = Game.user(State.LOGIN);
            user.put(new HandshakeStorage(ProtocolConstants.BEDROCK_PROTOCOL_VERSION, "mc.example.com", 19133));
            boolean refused = false;
            try {
                hello(user);
            } catch (final Exception fault) {
                refused = true;
            }
            same(true, refused);
            same(false, user.has(AuthData.class));
        });
        test("a hello goes on with its own login, to the server's own name", () -> {
            final Hand hand = new Hand();
            final Login login = LoginTests.read(hand.bytes());
            final UserConnection user = Game.user(State.LOGIN);
            user.put(new HandshakeStorage(ProtocolConstants.BEDROCK_PROTOCOL_VERSION, hand.handshake(), 25568));
            login.scheme = "https";
            final BotConnection connection = new BotConnection(new EmbeddedChannel(), login, null);
            connection.setUserConnection(user);
            user.getChannel().attr(BotConnection.PROXY_CONNECTION_ATTRIBUTE_KEY).set(connection);
            new Door(null, null).onHello(new FillPlayerDataEvent(connection));
            same(new HandshakeStorage(ProtocolConstants.BEDROCK_PROTOCOL_VERSION, "mc.example.com", 19133), user.get(HandshakeStorage.class));
            hello(user);
            final AuthData data = user.get(AuthData.class);
            same(new String(hand.token, StandardCharsets.US_ASCII), data.getMultiplayerToken());
            same(login.keys, data.getSessionKeyPair());
            same(login.device, data.getDeviceId());
            same("planted-name", user.getProtocolInfo().getUsername());
        });
    }

    private static void hello(final UserConnection user) throws Exception {
        final PacketWrapper hello = PacketWrapper.create(ServerboundLoginPackets.HELLO, user);
        hello.write(Types.STRING, "AfkBot1");
        hello.write(Types.UUID, new java.util.UUID(0, 1));
        hello.resetReader();
        Game.protocol().transform(Direction.SERVERBOUND, State.LOGIN, hello);
    }

    private static PreConnectEvent event(final String host) {
        final EmbeddedChannel bot = new EmbeddedChannel() {
            @Override
            protected java.net.SocketAddress remoteAddress0() {
                return new InetSocketAddress(InetAddress.getLoopbackAddress(), 40100);
            }
        };
        return new PreConnectEvent(new InetSocketAddress("127.0.0.1", 1), ProtocolConstants.JAVA_VERSION, ProtocolConstants.JAVA_VERSION,
            HostAndPort.fromParts(host, 25568), IntendedState.LOGIN, bot);
    }

    private static String joins(final String host) {
        try {
            return Bot.joins(host);
        } catch (final IOException fault) {
            throw new IllegalStateException(fault);
        }
    }

    /** A gate that hangs up on everybody and counts them. */
    private static final class Dialled implements AutoCloseable {
        private final ServerSocket socket = new ServerSocket(0, 50, InetAddress.getLoopbackAddress());
        private final AtomicInteger count = new AtomicInteger();

        Dialled() throws IOException {
            final Thread thread = new Thread(() -> {
                try {
                    while (true) {
                        final Socket one = this.socket.accept();
                        this.count.incrementAndGet();
                        one.close();
                    }
                } catch (final IOException closed) {
                    // The test is over.
                }
            });
            thread.setDaemon(true);
            thread.start();
        }

        Hand hand() throws Exception {
            final Hand hand = new Hand();
            hand.gate = this.socket.getLocalPort();
            return hand;
        }

        @Override
        public void close() throws IOException {
            this.socket.close();
        }
    }
}
