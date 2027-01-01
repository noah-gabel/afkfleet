package afkfleet.translator;

import java.util.List;
import java.util.Map;
import java.util.function.Predicate;
import java.util.stream.Stream;

import net.raphimc.viabedrock.protocol.BedrockProtocol;
import net.raphimc.viabedrock.protocol.data.DataValues;
import net.raphimc.viabedrock.protocol.data.enums.bedrock.generated.DisconnectFailReason;

import static net.raphimc.viabedrock.protocol.data.enums.bedrock.generated.DisconnectFailReason.*;

/**
 * The reasons for a kick that fleet-core knows by Java's key (crates/fleet-core/src/disconnect.rs), and the three ways
 * a Bedrock server has to name one:
 *
 * <ol>
 * <li><b>A number.</b> They're ViaBedrock's own list, `DisconnectFailReason`.
 * <li><b>A key of Bedrock's own,</b> which the game would translate. They're in `texts/en_US.lang` of the game's own
 *     resource pack, which ViaBedrock has in its jar (`vanilla.mcpack`). A server may send the English of one instead.
 * <li><b>Words.</b> Geyser makes them of a Java server's key. The login asks for English, so they're Mojang's own, from
 *     Java's `en_us.json`.
 * </ol>
 *
 * Both lists are those of ViaBedrock a85ab109 (Bedrock 1.26.70), and a test holds this table to them. What only comes
 * near a reason isn't in here: "friends only", say, or a login whose time is over, which the next try heals.
 */
enum Reason {
    /**
     * Somebody else plays on the account. Of the third number ViaBedrock's list has the name alone: a newer connection
     * takes this one's place. The bot has only one at a time, so the newer one is somebody else's.
     */
    DUPLICATE_LOGIN("duplicate_login", true, List.of(LoggedInOtherLocation, ServerIdConflict, StaleConnectionBeingReplaced),
            List.of("disconnectionScreen.loggedinOtherLocation", "disconnectionScreen.body.loggedInElsewhere", "disconnectionScreen.serverIdConflict"),
            "You logged in from another location"),
    BANNED("banned", true, List.of(DenyListed),
            List.of("disconnectionScreen.title.bannedByHost", "disconnectionScreen.body.needsHostUnblock"),
            "You are banned from this server", "You are banned from this server.\nReason: *"),
    IP_BANNED("ip_banned", true, List.of(), List.of(),
            "You have been IP banned from this server", "Your IP address is banned from this server.\nReason: *"),
    NOT_WHITELISTED("not_whitelisted", true, List.of(NotAllowed), List.of("disconnectionScreen.notAllowed"),
            "You are not white-listed on this server!"),
    INCOMPATIBLE("incompatible", true, List.of(VersionMismatch, OutdatedServer, OutdatedClient, EditionMismatchVanillaToEdu, EditionMismatchEduToVanilla),
            List.of("disconnectionScreen.outdatedClient", "disconnectionScreen.outdatedServer",
                    "disconnectionScreen.title.versionMismatch", "disconnectionScreen.title.versionMismatchHost", "disconnectionScreen.title.versionOutOfDate",
                    "disconnectionScreen.body.versionMismatchHost", "disconnectionScreen.body.versionNotSupported",
                    "disconnectionScreen.body.gameOutOfDate", "disconnectionScreen.body.hostVersionOlder",
                    "disconnectionScreen.editionMismatchEduToVanilla", "disconnectionScreen.editionMismatchVanillaToEdu"),
            "Incompatible client! Please use *"),
    UNVERIFIED_USERNAME("unverified_username", false, List.of(NotAuthenticated, NotAuthenticatedFastFail), List.of("disconnectionScreen.notAuthenticated"),
            "Failed to verify username!"),
    SERVER_FULL("server_full", false, List.of(ServerFull),
            List.of("disconnectionScreen.serverFull", "disconnectionScreen.serverFull.title", "disconnectionScreen.title.worldFull"),
            "The server is full!"),
    SERVER_SHUTDOWN("server_shutdown", false, List.of(Shutdown), List.of(), "Server closed"),
    IDLING("idling", false, List.of(KickedForIdle), List.of("disconnectionScreen.body.idleTooLong"), "You have been idle for too long!"),
    /** Bedrock's number for a kick (`Kicked`) stands beside every kind of one, a ban too, and says nothing that the words don't. */
    KICKED("kicked", false, List.of(), List.of("disconnect.kicked"), "Kicked by an operator");

    /** Java's key for it. */
    final String key;
    /** Whether its number says enough beside words that nobody knows. If not, the owner has to see them. */
    private final boolean clear;
    private final List<DisconnectFailReason> numbers;
    private final List<String> keys;
    /** Java's sentences. Where one ends in a star, more follows. */
    private final List<String> sentences;

    Reason(final String key, final boolean clear, final List<DisconnectFailReason> numbers, final List<String> keys, final String... sentences) {
        this.key = "multiplayer.disconnect." + key;
        this.clear = clear;
        this.numbers = numbers;
        this.keys = keys;
        this.sentences = List.of(sentences);
    }

    /**
     * The reason that the number or the words name, or null. A server may send a number that doesn't fit its words:
     *
     * <ul>
     * <li><b>Somebody else's login</b> is one if either names it, and also in the middle of other words, as a proxy
     *     puts a sentence of its own around a server's. A bot that waits without need does no harm; one that joins
     *     again throws a human off.
     * <li><b>A shutdown</b> is the only reason after which the bot tries again (the user's decision, ADR-0067, F). A bot
     *     that knocks again after a ban or an operator's kick is the one thing that a server's team must not see, and a
     *     bot that stopped without need is off until its owner looks. So whatever else the words say wins over its number.
     * <li><b>Between the others</b> a clear one wins over one that isn't, and else the number counts.
     * <li><b>Beside words of the server's own</b> a number counts only if it's clear: they may say anything, and the
     *     owner has to see them. Then it's null.
     * </ul>
     *
     * @param number `Unknown` for one that ViaBedrock doesn't know
     * @param words without colours, and empty if there are none
     */
    static Reason of(final DisconnectFailReason number, final String words) {
        final Reason named = first(reason -> reason.numbers.contains(number));
        final Reason said = first(reason -> reason.texts().anyMatch(text -> is(text, words)));
        if (DUPLICATE_LOGIN.texts().anyMatch(words::contains)) {
            return DUPLICATE_LOGIN; // where the number names it, nothing below goes past it
        }
        if (said == null) {
            return named != null && (named.clear || words.isEmpty()) ? named : null;
        }
        return named == null || named == SERVER_SHUTDOWN || said.clear && !named.clear ? said : named;
    }

    private static Reason first(final Predicate<Reason> which) {
        return Stream.of(values()).filter(which).findFirst().orElse(null);
    }

    /** Every text that stands for it: Bedrock's keys, their English, and Java's sentences. */
    private Stream<String> texts() {
        return Stream.concat(this.keys.stream().flatMap(key -> Stream.of(key, english(key))), this.sentences.stream());
    }

    private static boolean is(final String text, final String words) {
        return text.endsWith("*") ? words.startsWith(text.substring(0, text.length() - 1)) : words.equals(text) || words.equals("%" + text);
    }

    /** What Bedrock writes for a key of its own. Any other text stays as it is. */
    static String english(final String words) {
        final Map<String, String> texts = BedrockProtocol.MAPPINGS.getBedrockResourcePacks().get(DataValues.VANILLA_RESOURCE_PACK_KEY).content().getLang("texts/en_US.lang");
        return texts.getOrDefault(words.startsWith("%") ? words.substring(1) : words, words);
    }
}
