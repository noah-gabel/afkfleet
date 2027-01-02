# 0081. The live view's way from the agent to the app, and who learns that somebody watches

- **Status:** Accepted. Built are the wire (the messages between agent and server, and the API's types), the app's end (W8) and the server (W9, W10). Every agent's hello still names level 0, so every request ends in `agent_too_old`, and no screen asks
- **Date:** 2027-01-01
- **Related:** P18.9 in [Plan.md](../../Plan.md); [ADR-0076](0076-the-live-views-form.md) (the form, F2 and F7); [ADR-0080](0080-the-live-views-reader.md) (the reader, R3); [ADR-0063](0063-a-bots-live-facts.md) (who may see where a bot stands); [the threat model](../threat-model.md)

## Context
A picture of a bot's surroundings has up to 256 KiB deflated, and goes over the one stream that also carries the bot's states and chat. The server is a small machine, and its viewers' lines differ. An agent ends its stream at a message it can't read, and a server drops one unseen. And a picture shows where a base is, so somebody has to know who looks.

## Decision
- **W1. The open socket is the lease.** `POST /bots/{id}/view` answers a ticket for one socket of one session and one bot, or why there's none. Nothing is renewed beside it. Only the app and the server end a view, never an agent.
- **W2. It needs Manage,** as a bot's coordinates do. A person has one view at a time over all their sessions; a second one is refused as `elsewhere`, or takes the first one's place.
- **W3. A message travels in parts of 16 KiB, and 64 KiB at most are on the way** that the server hasn't named as taken, over all of an agent's bots. What HTTP/2 was handed can't be overtaken, so this is what a chat line waits behind: half a second on a line of 1 Mbit/s. The server's word is a running count, so a newer one replaces one that waits. A dropped part counts too, or the agent would wait for ever.
- **W4. What the server must know stands beside the bytes:** where a picture begins, where a message ends, and how the view stands. It never inflates or reads one. Cutting and joining is fleet-proto's for both ends, and the joiner holds one message at most.
- **W5. Two reasons for "no picture" are told apart:** still coming, and something the Minecraft server sent couldn't be read, which only that server can mend (R3). They're two facts, since a picture can run and lack something. `ViewStatus` carries both whole, is the first message of every watch, and comes at each change.
- **W6. Neither end is sent what it can't read.** The hello names a `views` level and how many bots' views the agent sends at once. Without a level of at least 1 the server sends nothing of it and answers `agent_too_old`: an older agent would end its stream there, with every bot's. An agent sends nothing before a `WatchView`: an older server would drop it all and never name a byte as taken. Whatever a later level says to the server needs the server's word first, or it's lost and the agent never learns of it.
- **W7. The bot's owner learns who watches, while they do.** The maintainer, 2027-01-01: "yes. While somebody watches a bot's live view, its owner sees one quiet line on the bot's page, for example \"sam is watching\"." That's read as:
  - **Told is the owner of the bot's account alone,** whatever their role: no Manager and no Admin, and never about themselves.
  - **They're told usernames as they are now** and nothing else: no time, no PC, no count of past looks. Nothing is stored, and there's no audit entry.
  - **It reaches their sessions that have the bot's page open:** in the answer to the page's own watch of the live facts, and as the event `bot_watchers` at each change. An empty list says that nobody does any more.
  - From the first picture sent until the view's place is free; a watcher whose socket only comes back stays named for 10 s.
- **W8. In the app, fleet-client holds the socket and the page only asks.** One command, `live_view`, with four acts; it answers raw bytes or a word.
  - **Nothing grows while the page doesn't ask.** At most 8 messages wait, then the socket isn't read, and the server finds the viewer too slow. 30 s without a question end the view as `idle`, the app's own word.
  - **A message is a zlib stream of its own.** It's inflated up to 255 KiB and no further; one that lies about its size, is cut, or has bytes behind its end is thrown away whole and ends the view as `failed`, not the app.
  - **Each of these ends a view, its socket and its task:** the page's `close`, another `open`, a sign-out, another server, and the window's end. A ticket that arrives after one of them opens nothing.
  - **What comes back by itself,** with the live events' waits and a new ticket, and never with `take_over`: 1001, 1013, 4000, 4001 (at once), any close without a code of the server's own, a broken or silent connection, a ticket or a socket refused with 401, 429 or 5xx, and a ticket that came too late for its socket (404). **What ends it with a word:** 4002 to 4006, 1008, a ticket refused with 403 or 404, a certificate that isn't trusted, and what this version doesn't expect: any other refusal, an answer that doesn't read, and a code from 4000 to 4999 that it doesn't know. A server that was updated would say the same at every attempt.
  - **A request by the session that holds the place is never `elsewhere`:** it ends its own older socket. Otherwise a broken connection would lock its own viewer out until the server notices.
- **W9. Before each frame the server judges its viewer anew.** It takes the frame first, and then reads the session and the rights, both as new as the commits counted by then. A write is counted before its request is answered. So whatever took the right away was answered after every frame that still goes out was made: nothing the bot saw later is sent.
  - **A commit that comes while they're read doesn't start that again,** or a frame would wait for ever on a server where somebody always writes. It only bounds their age: where the reading took longer than the 250 ms a socket's check may be late, it's done again, three times at most. Then the frame isn't sent, and the socket closes as busy (1013): the app opens the view again, at the beginning of a new picture.
  - **Without a frame** the same is judged within 250 ms of a commit, also while a send is stuck.
- **W10. What one may take of the server is bounded:** one view a person, 8 viewers a bot, as many watched bots an agent as its hello names, and over the server 16 bots and 32 viewers (`[live_view]`). 30 tickets a minute a person. At the worst that's 36 MB: 1.25 MiB a bot, half a MiB a viewer.
  - **Nobody waits for a slow viewer.** Who was overtaken goes on at the beginning of a picture; who takes no frame for 10 s is closed (4002).
  - **An agent is believed in nothing it costs to believe:** a part counts only from the stream that holds the bot, and only behind a `ViewStatus` of the newest watch. What comes at more than twice an honest agent's pace is lost, and what a stream without the level sends goes nowhere.

## Consequences
- **The field numbers, the close codes and the words are fixed** once an agent names level 1. Golden bytes hold them.
- **Somebody who watches is told of it nowhere yet.** The app's room should say so, since the owner sees their name.
- **`machine_full` is the one word for every bound but a person's own:** whoever asks can only wait.
- **A view costs a read of the session and the rights for each commit while frames go out.** The rights' read is shared by every socket; the session's is one row by its ID.
- **An agent of the last release goes on as before,** and its bots answer `agent_too_old`.

## Alternatives considered
- **The place and the picture's number beside the bytes,** instead of "begins a picture": one more thing that must agree with what's inside, for nothing the server needs.
- **A second gRPC stream for pictures:** it would share the same connection and its line, and add a second life to end, to authorize and to fence.
- **Starting the reads again until no commit came meanwhile** (W9): it's stricter about nothing that matters, and with many bots and the retention at work a frame may never go out.
- **Renewing a view like the facts' watch:** two things that could disagree about whether somebody watches.
- **Telling everyone who may see the bot, or keeping a history of looks:** more than the maintainer asked for, and a record of people's habits.
