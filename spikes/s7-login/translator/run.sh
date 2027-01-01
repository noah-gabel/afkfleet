#!/bin/sh
# Runs ViaProxy for as long as the tool holds the container's standard input. Everything it writes
# goes to memory (/viaproxy, /tmp), but for the saved account, which is the one file in /account.
set -u
umask 077
cp -r /app/. /viaproxy/
[ -s /account/saves.json ] || printf '{}' > /account/saves.json
ln -s /account/saves.json /viaproxy/saves.json
cd /viaproxy || exit 1
mkfifo /tmp/console
exec 3<&0

# A crash leaves no dump of the memory. The lock that holds is the limit of 1 in compose.yaml: with it the
# rig saw none. The two here are weaker and stand behind it. Java's own switch covers only the crashes
# Java notices itself; an abort from outside made a dump all the same. The filter keeps Java's heap out
# of one, and not everything: Java sets it back to c at its start, so pages of mapped files stay in.
echo 0 > /proc/self/coredump_filter

# Half an hour at the very most, whatever becomes of the tool. (The rig alone sets another time.)
timeout --kill-after=5 "${S7_LONGEST:-1800}" java -XX:-CreateCoredumpOnCrash -Xmx512M -DskipUpdateCheck=true -jar /ViaProxy.jar cli "$@" < /tmp/console &
java=$!
# The tool closes the input when it ends, and Docker does if the tool is killed.
(cat <&3 > /tmp/console; kill "$java" 2> /dev/null) &
trap 'kill "$java" 2> /dev/null' TERM INT HUP
while kill -0 "$java" 2> /dev/null; do wait "$java"; done

# The tool deletes the whole folder too; this is for the case that it was killed.
[ "${S7_KEEP:-0}" = 1 ] || rm -f /account/saves.json
