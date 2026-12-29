package s7.claims;

import java.nio.file.Path;
import java.util.List;

/** The control for the listener's own last look: one value gets into the report, on purpose. Rig only. */
public final class Caught {
    private Caught() { }

    public static void main(final String[] args) {
        Listen.run(folder -> {
            final Place place = Place.of(folder, "rig", System.getenv("S7_REPORT"));
            return (login, way) -> {
                place.check(login);
                final Way slipped = new Way(List.of("By " + login.client().claims().string("DeviceModel")), way.asked());
                place.write(Report.of(login, slipped, Ours.read(Path.of("/claims/baseline.json"))));
            };
        });
    }
}
