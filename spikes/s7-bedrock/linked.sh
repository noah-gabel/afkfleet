#!/usr/bin/env bash
# Two logins to one account: a Bedrock account linked to a Java one (Floodgate's /linkaccount), and
# the bot's own ghost after the translator dies. The rig must be freshly up: it links only once.
cd "$(dirname "$0")" || exit 1
out=${S7_OUT:-../../target/s7/out}; mkdir -p "$out"
bot=./target/debug/s7-bedrock
show() { grep -E 'Kicked|ConnectionFailed|Disconnected|class|joined=|still' "$out/linked-$1.txt" | sed "s/^ *\[[^]]*\] */  $2: /" | cut -c1-230; }
online() { timeout 90 $bot $1 "afk:$3" > "$out/linked-$2.txt" 2>&1 & for _ in $(seq 40); do sleep 0.5; grep -q 'joined=' "$out/linked-$2.txt" && break; done; sleep 1; }
direct="direct 127.0.0.1:25580 Human1"; chain="chain 127.0.0.1:25581 Human1"
timeout 100 $bot chain 127.0.0.1:25581 .AfkBot1 link > "$out/linked-link.txt" 2>&1; sleep 2
echo "=== the bot is on over Bedrock, the human comes over Java"
online "$chain" bot 10; S7_ACCOUNT=Human1 timeout 60 $bot $direct afk:3 > "$out/linked-human.txt" 2>&1; wait; show bot "the bot"; show human "the human"; sleep 2
echo "=== the human is on over Java, the bot comes over Bedrock"
export S7_ACCOUNT=Human1; online "$direct" human 10; unset S7_ACCOUNT; timeout 60 $bot $chain afk:3 > "$out/linked-bot.txt" 2>&1; wait; show human "the human"; show bot "the bot"; sleep 2
echo "=== the translator dies under the bot, and it comes back"
online "$chain" ghost 5; docker kill afkfleet-s7-translator-1 > /dev/null; died=$(date +%s%N); wait; show ghost "the bot"
docker compose up -d --wait translator > /dev/null 2>&1
for try in $(seq 20); do
  timeout 60 $bot $chain afk:1 > "$out/linked-back.txt" 2>&1
  echo "  $(( ($(date +%s%N) - died) / 1000000 )) ms after its death, try $try: $(grep -oE 'message: "[^"]*"|joined=true' "$out/linked-back.txt" | head -1)"
  grep -q 'joined=true' "$out/linked-back.txt" && break; sleep 2
done
