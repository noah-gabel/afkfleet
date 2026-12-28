package s7.claims;

import java.net.InetSocketAddress;
import java.net.Socket;

/** Whether a container on this network gets out: tries each address given, for three seconds. Rig only. */
public final class Out {
    private Out() { }

    public static void main(final String[] args) {
        for (final String address : args) {
            final String[] parts = address.split(":");
            String answer;
            try (Socket socket = new Socket()) {
                socket.connect(new InetSocketAddress(parts[0], Integer.parseInt(parts[1])), 3000);
                answer = "reached";
            } catch (final Exception e) {
                answer = "not reached (" + e.getClass().getSimpleName() + ")";
            }
            System.out.println(address + " " + answer);
        }
    }
}
