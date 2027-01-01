package afkfleet.translator;

import java.net.InetAddress;
import java.net.UnknownHostException;
import java.net.spi.InetAddressResolver;
import java.net.spi.InetAddressResolverProvider;
import java.util.List;
import java.util.concurrent.CopyOnWriteArrayList;
import java.util.stream.Stream;

/** Takes the place of the machine's own resolver for all of the tests: it writes down each name that is looked up, and finds none. */
public final class Lookups extends InetAddressResolverProvider {
    static final List<String> NAMES = new CopyOnWriteArrayList<>();

    @Override
    public InetAddressResolver get(final Configuration configuration) {
        return new InetAddressResolver() {
            @Override
            public Stream<InetAddress> lookupByName(final String name, final LookupPolicy policy) throws UnknownHostException {
                NAMES.add(name);
                throw new UnknownHostException(name);
            }

            @Override
            public String lookupByAddress(final byte[] address) throws UnknownHostException {
                throw new UnknownHostException();
            }
        };
    }

    @Override
    public String name() {
        return "the tests' own";
    }
}
