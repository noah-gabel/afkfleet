#!/bin/sh
# The image's own checks, in its build, by the user it runs as:
#   sh check.sh <java> <classes>
#
# 1. Natives.java: the native libraries load from the image's folder, with a temporary folder that isn't there.
# 2. Planted.java, run the way the image runs ViaProxy, and what came of it. Nothing planted may come out,
#    what comes out is expected.txt's lines and no others (sorted, since Java's two outputs are two pipes, and
#    which is read first is a matter of luck), and the translator's folder stays small. The bound: 256 KiB for
#    all of it, our plugin's jar included, after 100,000 warnings, which are over 10 MiB where a file takes them.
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

run_with bare -Djava.io.tmpdir=/nowhere -cp "/opt/translator/ViaProxy.jar:$classes" Natives /opt/translator/native

# Each of them is written, so that a silent program can't pass.
status=0
run_with bare -cp "/opt/translator/ViaProxy.jar:$classes" Planted >"$out/bare" 2>&1 || status=$?
test "$status" = 7
for secret in Planted_Player7 planted.example.com 192.0.2.77 eyJhbGciOiJFUzM4NCJ9 'planted chat'; do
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
if grep -a -i -E 'planted|192\.0|eyJ|chat, for|@|xxx' "$out/kept"; then
	echo "that came out" >&2
	exit 1
fi
LC_ALL=C sort "$out/kept" | diff "$here/expected.txt" - || { cat "$out/kept" >&2; exit 1; }

rm -rf "$out" /tmp/translator
echo "nothing planted came out, and the translator's folder held $size KiB"
