#!/bin/sh
# The image's own checks, in its build, by the user it runs as:
#   sh check.sh <java> <classes>
#
# 1. Natives.java: the native libraries load from the image's folder, with a temporary folder that isn't there.
# 2. Planted.java, run the way the image runs ViaProxy, and what came of it. Nothing planted may come out,
#    what comes out is expected.txt's lines and no others (sorted, since Java's two outputs are two pipes, and
#    which is read first is a matter of luck), and the translator's folder stays small. The bound: 256 KiB for
#    all of it, our plugin's jar included, after 100,000 warnings, which are over 10 MiB where a file takes them.
# 3. The rehearsal: ViaProxy with our plugin, started as the image starts it, and bots with made-up logins that
#    come and go (Rehearsal.java). Nothing of a login may be in what came out, nor in any file. Once without the
#    keeper, beside a plugin that leaks on purpose (Leaks.java), so that a search that finds nothing can't pass.
#    The keeper has no name for a library's warning, so what it reads is copied on the way (copied.sh), and the
<<<<<<< origin/main
#    libraries' warnings in it are libraries.txt's and no others.
=======
#    libraries' warnings in it are libraries.txt's kinds and no others, each as often as it says there. One kind's
#    number is luck: a kicked bot's connection can be gone before its two channels are closed, mostly because the
#    server hangs up at that moment too, and each channel that comes too late to say goodbye warns of it, once.
>>>>>>> origin/fix/the-rehearsals-warnings
# 4. ViaVersion looks for no update of itself: without our plugin it does, soon after its start, and with it not in
#    twice that time.
set -eu
java=$1
classes=$2
here=$(dirname "$0")
out=$(mktemp -d)

bare() {
	"$@"
}
run_with() {
	starter=$1
	shift
	"$starter" "$java" -Xmx256M --enable-native-access=ALL-UNNAMED \
		-Djava.library.path=/opt/translator/native -Dlibrary.jline.path=/opt/translator/native \
		-Dlog4j2.configurationFile=/opt/translator/log4j2.xml "$@"
}
keeper() {
	/usr/local/bin/afkfleet-translator run "$@"
}
copied() {
	keeper sh "$here/copied.sh" "$out/read" "$@"
}
squeezed() {
	LC_ALL=C tr '[:upper:]' '[:lower:]' | LC_ALL=C tr -c -d 'a-z0-9\n'
}
# The warnings of libraries that the keeper has no name for, sorted, and masked: a build's log is public. A line with
# anything planted in it, in whatever case and colours, keeps no word. In the others only plain words stay, and # is
# for each that has any other character in it or is long.
#   libraries <a log> <what was planted>
libraries() {
	colours="s/$(printf '\033')\\[[0-9;]*[A-Za-z]//g; s/($(printf '\302\247')|&)[0-9A-Za-z]//g"
	squeezed <"$2" >"$out/squeezed"
	grep -a -E '^(FATAL|ERROR|WARN)[|]' "$1" |
		grep -a -v -E '^[A-Z]+[|](Via(Proxy|Bedrock|Version|Backwards|Rewind|Legacy|AprilFools)|LoggerPrintStream)[|]' |
		while IFS= read -r line; do
			if { printf '%s\n' "$line"; printf '%s\n' "$line" | LC_ALL=C sed -E "$colours"; } | squeezed | grep -q -F -f "$out/squeezed"; then
				line="${line%%|*}|#|#|something planted"
			fi
			printf '%s\n' "$line"
		done |
		LC_ALL=C sed -E "s/[^ |]*[^] |A-Za-z.,;:()'[-][^ |]*/#/g; s/[^ |]{40,}/#/g" | LC_ALL=C sort | head -n 20
}
<<<<<<< origin/main
=======
# Whether these warnings are of known kinds alone, each as often as it may come, or says what's wrong. A kind is a line:
# the fewest, the most, and the warning.
#   known <the kinds> <the warnings>
known() {
	awk '
		{ fewest = $1; most = $2 }
		FNR == NR { sub(/^[0-9]+ [0-9]+ /, ""); least[$0] = fewest; highest[$0] = most; next }
		{ came[$0]++ }
		END {
			for (kind in came) if (!(kind in least)) { wrong = 1; print came[kind] " times, and nobody knows it: " kind }
			for (kind in least) if (came[kind] + 0 < least[kind] + 0 || came[kind] + 0 > highest[kind] + 0) {
				wrong = 1
				print came[kind] + 0 " times, where " least[kind] " to " highest[kind] " are known: " kind
			}
			exit wrong
		}' "$1" "$2"
}
>>>>>>> origin/fix/the-rehearsals-warnings

run_with bare -Djava.io.tmpdir=/nowhere -cp "/opt/translator/ViaProxy.jar:$classes" Natives /opt/translator/native

# Each of them is written, so that a silent program can't pass.
status=0
run_with bare -cp "/opt/translator/ViaProxy.jar:$classes" Planted >"$out/bare" 2>&1 || status=$?
test "$status" = 7
for secret in Planted_Player7 planted.example.com 192.0.2.77 eyJhbGciOiJFUzM4NCJ9 a1b2c3d4e5f6 'planted chat'; do
	grep -a -q "$secret" "$out/bare" || { echo "never written: $secret" >&2; exit 1; }
done
test "$(wc -c <"$out/bare")" -gt 10485760

status=0
run_with keeper -cp "/opt/translator/ViaProxy.jar:$classes" Planted >"$out/kept" 2>&1 || status=$?
test "$status" = 7
size=$(du -s -k /tmp/translator | cut -f 1)
if [ "$size" -gt 256 ]; then
	echo "the translator's folder holds $size KiB:" >&2
	find /tmp/translator -type f -size +1k -exec ls -l '{}' + >&2
	exit 1
fi
if grep -a -i -E 'planted|192\.0|eyJ|a1b2|chat, for|@|xxx' "$out/kept"; then
	echo "that came out" >&2
	exit 1
fi
LC_ALL=C sort "$out/kept" | diff "$here/expected.txt" - || { cat "$out/kept" >&2; exit 1; }

echo "nothing planted came out, and the translator's folder held $size KiB"

# The image's start, with this build's runtime. `just scripts-test` compares the two.
as_the_image() {
	"$@" "$java" -Xmx512M \
		-XX:-CreateCoredumpOnCrash -XX:+SuppressFatalErrorMessage \
		-XX:-UsePerfData -XX:+DisableAttachMechanism -XX:+ExitOnOutOfMemoryError \
		-Djava.awt.headless=true \
		-Djava.library.path=/opt/translator/native \
		-Dlibrary.jline.path=/opt/translator/native \
		-Dlog4j2.configurationFile=/opt/translator/log4j2.xml \
		-DskipUpdateCheck=true \
		-jar /opt/translator/ViaProxy.jar cli \
		--bind-address 0.0.0.0:25568 \
		--backend-address 127.0.0.1:1 \
		--backend-version "Bedrock 1.26.70" \
		--auth-method NONE
}
# Ends the translator that's running.
#   end <its process>
end() {
	for process in /proc/[0-9]*; do
		if [ "$(cat "$process/comm" 2>/dev/null)" = java ]; then
			kill "${process#/proc/}"
		fi
	done
	wait "$1" || true
}
# Plays the bots and their logins beside a translator that's running, then ends it.
#   rehearse <its process> <its output>
rehearse() {
	began=$(date +%s)
	status=0
	(cd "$out" && run_with bare -cp "/opt/translator/ViaProxy.jar:/out:/tests:$classes" \
		afkfleet.translator.Rehearsal /protocol "$out/planted") >"$out/bots" 2>&1 || status=$?
	while [ $(($(date +%s) - began)) -lt $((2 * looked)) ]; do
		sleep 1
	done
	end "$1"
	if [ "$status" != 0 ]; then
		cat "$out/bots" "$2" >&2
		echo "the rehearsal failed" >&2
		exit 1
	fi
}

rm -rf /tmp/translator
mkdir -p /tmp/translator/plugins
cp /opt/translator/viabedrock.yml /tmp/translator/
cd /tmp/translator
looks='Could not check for updates, check your connection.'
began=$(date +%s)
as_the_image bare >"$out/alone" 2>&1 &
until grep -a -q -F "$looks" "$out/alone"; do
	if [ $(($(date +%s) - began)) -gt 60 ]; then
		cat "$out/alone" >&2
		echo "ViaVersion alone looked for no update" >&2
		exit 1
	fi
	sleep 1
done
looked=$(($(date +%s) - began + 1))
end $!

cp /opt/translator/plugins/* "$classes/leaks.jar" /tmp/translator/plugins/
as_the_image bare >"$out/leaky" 2>&1 &
rehearse $! "$out/leaky"
cd /
grep -a -q -F -f "$out/planted" "$out/leaky" || { echo "a login that was printed wasn't found" >&2; exit 1; }
grep -r -a -q -F -f "$out/planted" /tmp/translator || { echo "a login in a file wasn't found" >&2; exit 1; }

if grep -a -F "$looks" "$out/leaky"; then
	echo "ViaVersion looked for an update" >&2
	exit 1
fi

as_the_image copied >"$out/rehearsed" 2>&1 &
rehearse $! "$out/rehearsed"
if grep -a -F -f "$out/planted" "$out/rehearsed"; then
	echo "that came out" >&2
	exit 1
fi
if grep -r -a -l -F -f "$out/planted" /tmp/translator; then
	echo "a login is in that file" >&2
	exit 1
fi
for file in "$out/read" "$out/planted"; do
	test -s "$file" || { echo "nothing is in $file" >&2; exit 1; }
done
printf '%b\n' 'WARN|Some||of PLANTED-NAME' 'WARN|Some||of plan\033[31mted-name' 'WARN|Some||of plan\0302\0247cted-name' \
	'WARN|Some||of \0302\0247planted-name' 'WARN|Some||of unplantedly' 'WARN|Some||a line\\nplanted-name' \
	'planted-name, in the line behind it' 'WARN|Some||p-l-a-n t e d' 'WARN|planted||a name' 'WARN|Some|a.planted.Name|a fault' \
	"ERROR|Other|java.net.ConnectException|can't reach 192.0.2.7 [x] (y): k=v, p\0303\0244th aaaaaaaaaaaaaaaaaaaabbbbbbbbbbbbbbbbbbbb is left" \
	'WARN|ViaProxy||the keeper has a name for it' 'INFO|Other||a note' >"$out/disguised"
libraries "$out/disguised" "$out/planted" | diff "$here/masked.txt" - || { echo "the mask lets something through" >&2; exit 1; }
<<<<<<< origin/main
if ! libraries "$out/read" "$out/planted" | diff "$here/libraries.txt" -; then
	echo "the libraries warned of something else: < is missing, > is new" >&2
	exit 1
fi
LC_ALL=C sort "$out/rehearsed" | sed 's/notes=[0-9]*/notes=N/' | diff "$here/rehearsed.txt" - || { cat "$out/rehearsed" >&2; exit 1; }
=======
# The kinds' own test, of what `known` says to these warnings: 0 for fine, 1 for wrong. Four and five of them are what
# two builds were red for by luck.
tried() {
	expected=$1
	shift
	printf '%s\n' "$@" >"$out/tried"
	status=0
	known "$here/libraries.txt" "$out/tried" >"$out/said" || status=$?
	if [ "$status" != "$expected" ]; then
		cat "$out/tried" "$out/said" >&2
		echo "these warnings should have given $expected and gave $status" >&2
		exit 1
	fi
}
kind() {
	sed -n "s/^[0-9]* [0-9]* \(.*$1.*\)/\1/p" "$here/libraries.txt"
}
way=$(kind 'No local host')
reset=$(kind 'SCTP reset')
address=$(kind 'hardware address')
tried 0 "$way" "$way" "$address"
tried 0 "$way" "$way" "$address" "$reset"
tried 0 "$way" "$way" "$address" "$reset" "$reset"
tried 1 "$way" "$way" "$address" "$reset" "$reset" "$reset"
tried 1 "$way" "$way" "$way" "$address"
tried 1 "$way" "$way"
tried 1 "$way" "$way" "$address" 'WARN|LibDataChannel||# something new'
libraries "$out/read" "$out/planted" >"$out/libraries"
known "$here/libraries.txt" "$out/libraries" || { echo "the libraries warned of something else" >&2; exit 1; }
# The keeper counts them all as one kind, so its numbers go by how many there were this time.
warned=$(wc -l <"$out/libraries")
sed "s/LIBRARIES times/$warned times/; s/4+LIBRARIES/$((4 + warned))/" "$here/rehearsed.txt" | LC_ALL=C sort >"$out/expected"
LC_ALL=C sort "$out/rehearsed" | sed 's/notes=[0-9]*/notes=N/' | diff "$out/expected" - || { cat "$out/rehearsed" >&2; exit 1; }
>>>>>>> origin/fix/the-rehearsals-warnings
echo "the rehearsal: nothing of a login came out, and no file has any"

rm -rf "$out" /tmp/translator
