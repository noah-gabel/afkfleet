package afkfleet.translator;

import java.util.Locale;
import java.util.regex.Pattern;

import io.netty.util.NetUtil;

/** The form of a server's host, as fleet-core has it (../protocol/README.md, A): read as a text, never looked up. */
final class Hosts {
    private static final int LONGEST = 253;
    /** Labels of 1 to 63 letters, digits and hyphens, with no hyphen at an end. The last begins with a letter: no address in another writing passes for a name. */
    private static final Pattern NAME = Pattern.compile("([a-z0-9]([a-z0-9-]{0,61}[a-z0-9])?\\.)*[a-z]([a-z0-9-]{0,61}[a-z0-9])?");
    private static final String BYTE = "(25[0-5]|2[0-4][0-9]|1[0-9][0-9]|[1-9]?[0-9])";
    private static final Pattern IPV4 = Pattern.compile(BYTE + "(\\." + BYTE + "){3}");
    private static final Pattern IPV6 = Pattern.compile("[0-9a-f:.]+");

    private Hosts() {
    }

    /** The host in lowercase, or null where the text isn't one: a port, a scheme, a path or a bracket never is. */
    static String host(final String text) {
        if (text.isEmpty() || text.length() > LONGEST || !text.chars().allMatch(letter -> letter < 0x80)) {
            return null;
        }
        final String host = text.toLowerCase(Locale.ROOT);
        return NAME.matcher(host).matches() || IPV4.matcher(host).matches() || isIpv6(host) ? host : null;
    }

    static boolean isIpv6(final String host) {
        return IPV6.matcher(host).matches() && host.indexOf(':') >= 0 && NetUtil.isValidIpV6Address(host);
    }
}
