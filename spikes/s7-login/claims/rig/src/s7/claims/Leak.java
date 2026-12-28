package s7.claims;

import java.nio.file.Path;

/** The control for the search (marks.mjs): a listener that lets one value through, on purpose. Rig only. */
public final class Leak {
    private Leak() { }

    public static void main(final String[] args) {
        Listen.run(folder -> {
            final Place place = Place.of(folder, "rig", System.getenv("S7_REPORT"));
            return (login, steps) -> {
                place.check(login);
                place.write(Report.of(login, steps, Ours.read(Path.of("/claims/baseline.json"))) + "\n" + login.client().claims().string("DeviceModel") + "\n");
            };
        });
    }
}
