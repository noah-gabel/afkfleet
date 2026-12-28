package s7.claims;

import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.StandardOpenOption;

/**
 * Where the report goes. A real run and a run of the rig have a folder each, and each folder says in its
 * file "kind" which of the two it is: this is told the kind of the run and writes into no other.
 */
record Place(Path folder, String name, boolean rig) {

    static Place of(final Path folder, final String kind, final String name) throws Fault.Broken {
        if (!"real".equals(kind) && !"rig".equals(kind) || name == null || !name.matches("login-[0-9]{8}-[0-9]{6}\\.(md|json)")) {
            throw Fault.PLACE.broken();
        }
        final Place place = new Place(folder, name, kind.equals("rig"));
        place.check();
        return place;
    }

    private void check() throws Fault.Broken {
        try {
            if (!Files.readString(this.folder.resolve("kind")).strip().equals(this.rig ? "rig" : "real")) {
                throw Fault.PLACE.broken();
            }
        } catch (final IOException e) {
            throw Fault.PLACE.broken();
        }
    }

    /** The made-up login into the rig's folder, any other into the real one. */
    void check(final Login login) throws Fault.Broken {
        this.check();
        if (login.madeUp() != this.rig) {
            throw (this.rig ? Fault.NOT_MADE_UP : Fault.MADE_UP).broken();
        }
    }

    void write(final String text) throws Fault.Broken {
        try {
            Files.write(this.folder.resolve(this.name), text.getBytes(StandardCharsets.UTF_8), StandardOpenOption.CREATE_NEW, StandardOpenOption.WRITE);
        } catch (final IOException e) {
            throw Fault.PLACE.broken();
        }
    }
}
