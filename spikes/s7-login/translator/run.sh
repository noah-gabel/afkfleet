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

# Half an hour at the very most, whatever becomes of the tool.
timeout --kill-after=5 1800 java -Xmx512M -DskipUpdateCheck=true -jar /ViaProxy.jar cli "$@" < /tmp/console &
java=$!
# The tool closes the input when it ends, and Docker does if the tool is killed.
(cat <&3 > /tmp/console; kill "$java" 2> /dev/null) &
trap 'kill "$java" 2> /dev/null' TERM INT HUP
while kill -0 "$java" 2> /dev/null; do wait "$java"; done

# The tool deletes the whole folder too; this is for the case that it was killed.
[ "${S7_KEEP:-0}" = 1 ] || rm -f /account/saves.json
