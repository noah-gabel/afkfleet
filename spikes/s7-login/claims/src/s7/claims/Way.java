package s7.claims;

import java.util.List;

/**
 * The way up to the login.
 *
 * @param steps what happened, in words of this program's
 * @param asked the game's HTTP requests, the last one of each kind
 */
record Way(List<String> steps, List<Asked> asked) {
    /**
     * @param times how many requests of its kind came
     * @param alike whether each of them had the same names in the same order
     */
    record Asked(Request request, int times, boolean alike) {
        static final List<String> PARTS = List.of(Request.QUERY, Request.HEADER, Request.BODY);

        static Asked after(final Asked before, final Request request) {
            return before == null ? new Asked(request, 1, true) : new Asked(request, before.times + 1,
                before.alike && PARTS.stream().allMatch(part -> before.request.names(part).equals(request.names(part))));
        }
    }

    static Way of(final String... steps) {
        return new Way(List.of(steps), List.of());
    }
}
