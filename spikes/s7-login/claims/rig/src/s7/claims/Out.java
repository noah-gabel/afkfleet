package s7.claims;

import java.net.DatagramPacket;
import java.net.DatagramSocket;
import java.net.InetAddress;
import java.net.InetSocketAddress;
import java.net.Socket;

/**
 * Whether a container gets out: tries each place given, for three seconds. "tcp:host:port" connects, "name:host"
 * looks a name up, and "dns:server" sends a question over UDP. "refused" means that somebody is there who says no.
 * Rig only.
 */
public final class Out {
    private static final int PATIENCE = 3000;
    /** One question for the addresses of example.com. */
    private static final byte[] QUESTION = {0, 1, 1, 0, 0, 1, 0, 0, 0, 0, 0, 0, 7, 'e', 'x', 'a', 'm', 'p', 'l', 'e', 3, 'c', 'o', 'm', 0, 0, 1, 0, 1};

    private Out() { }

    public static void main(final String[] args) {
        for (final String place : args) {
            String answer;
            try {
                attempt(place.split(":"));
                answer = "reached";
            } catch (final Exception e) {
                answer = "not reached (" + (String.valueOf(e.getMessage()).contains("refused") ? "refused" : e.getClass().getSimpleName()) + ")";
            }
            System.out.println(place + " " + answer);
        }
    }

    private static void attempt(final String[] place) throws Exception {
        switch (place[0]) {
            case "tcp" -> {
                try (Socket socket = new Socket()) {
                    socket.connect(new InetSocketAddress(place[1], Integer.parseInt(place[2])), PATIENCE);
                }
            }
            case "name" -> InetAddress.getByName(place[1]);
            case "dns" -> {
                try (DatagramSocket socket = new DatagramSocket()) {
                    socket.setSoTimeout(PATIENCE);
                    socket.send(new DatagramPacket(QUESTION, QUESTION.length, new InetSocketAddress(place[1], 53)));
                    socket.receive(new DatagramPacket(new byte[512], 512));
                }
            }
            default -> throw new IllegalArgumentException(place[0]);
        }
    }
}
