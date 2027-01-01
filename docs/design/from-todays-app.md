# What today's app has, and where it is in the new one

- **Status:** built into the joined prototype on 2027-01-01. It isn't a topic with options: each part is today's, in the new look.
- **Why this list:** the user said after playing the joined prototype: "Nothing \"stays as in today's app\". Go through today's app screen by screen, list what the prototype doesn't have yet, and design it in the new look. The script editor is one of them."
- **How to read it:** whoever replaces a screen of today's app goes through its part here, so that nothing gets lost. "Make it happen" is the list in the prototype's bar that shows a case which doesn't come by itself.

The app was read as it was on 2026-12-31. What D1 to D9 already had isn't listed again.

## Everywhere

| Today's app has | In the new one |
|---|---|
| A banner when the fleet's server doesn't answer, is busy, or shows another certificate | One notice at the top of every page, in one sentence, with one button: "Try now", a countdown, or "Look at it". While there's no connection, what's shown is the last known, and every button that changes something is off |
| The line about live updates: paused, reconnecting, open in too many places | The same notice, with what it means for the person |
| A server that's older than the app | The same notice, without a button |
| The start screen while the server is silent, and the error panel when the app breaks | Two whole pages: "Your fleet doesn't answer" ("Try now", or another address), and "Something in afkfleet broke" ("Open it again", with an ID to pass on) |
| The update notice with "Install and restart" | A quiet place at the column's foot, and the same in Profile with the version and a look for a newer one: there is one ("Install and restart", "Later"), it's loading, the update failed |
| "Show more" in lists | A list of events shows 30 and has "Show older"; all others show everything they have |

## Signing in and Profile

| Today's app has | In the new one |
|---|---|
| Too many tries, with a countdown | The sentence on the button that waits, counting down |
| Six digits: three tries, the step's end, "New QR code" | The same page as before; its end leads back to the password with one sentence why |
| "Your session ended" and "Still signed in as …" | The sign-in page says why one is there again |
| "Three wrong 2FA codes since your last login" | "Was that you?" on the overview and in Profile, with "Change password" and "It was me" |
| Few recovery codes left | The same place: "You have 2 recovery codes left", with "Make new ones" |
| Sign out all other sessions | "Sign out every PC but this one" under "Sessions", which asks first |
| Weak password, reused code, a recovery code pasted into six fields | One sentence at the field |
| The theme: Windows, light, dark | Profile: "Like Windows", "Light", "Dark"; a new PC follows Windows (D2's addition) |
| The fleet's own certificate while signed in, and a new address checked before signing out | Connection's window in Profile: the fingerprint, another file, take it out; a new address is tried first, and nothing changes if it doesn't answer |

## The overview

| Today's app has | In the new one |
|---|---|
| A notice per bot that died, was paused, failed or is held | The bot's own card says it in one sentence and has the button that helps; such a bot comes first (T-12) |
| "N waiting for approval" for admins | The number on "Admin" in the column |

## A bot's page

| Today's app has | In the new one |
|---|---|
| The states "Paused" and "Failed", with "Resume" and "Reset" | **One state, "Stopped", and one button, "Start".** The notice under the head says why and what helps: not on the server's list, another Minecraft version, the account may not play online, banned, five losses in a row, a kick in words nobody knows (with the words), it stopped answering, it died and couldn't come back, it died three times in an hour |
| Why it can't connect: address not found, no answer, Minecraft's sign-in down, an address that isn't allowed | The same notice, with what the app does by itself meanwhile, and "Change where it plays" where that helps |
| Why no machine takes it: its owner switched off, accounts without Microsoft not allowed, its machine too old or gone, no Bedrock part | The same notice. Admins get a button to the person or the machine; everybody else gets whom to ask, and never a machine's name |
| A start that's saved while the machine is away | The notice says that it's saved and begins once the machine answers |
| Changing an existing bot's server | A click on the server's name in the head, for its owner: the fleet's servers, or an address. The job goes along, a spot there doesn't |
| The script card: running, refused, crashed, with hook and line | For Admins on the card "Job": "What it did", the live log with sent, not sent, read, refused, clicked, waiting, no answer; a fault leads to its line in the script ("Show it in the script", D10). Everybody else has the sentence and the error ID (D3-12) |
| "What it sees": the open screen, each slot with number, signs, the inventory | "What a bot sees", a window for Admins, opened from that log and from the script editor. A click on a slot copies what the script calls it |
| The timeline's gap while live updates were away | One line: "3 min without a connection: what it did then is missing here" |
| An item's ID, slot number, potion, stored enchantments | The ID and the number in "What a bot sees"; the rest in the item's window (D4) |

## The chat

| Today's app has | In the new one |
|---|---|
| A sent line's mark: on its way, sent, not sent and why | The line stays in the field until it's sent. One that wasn't is still there, with why: too many at once, the server wants signed chat, the bot had just left, nobody knows whether it was sent, or a command that needs Manage |
| The last lines again with ↑ and ↓ | The same |
| The date on older lines | The day's name ("Yesterday") over the first line of another day |

## Accounts and "Add a bot"

| Today's app has | In the new one |
|---|---|
| An account without Microsoft: a name alone | A third way under the two editions, "A bot without a Microsoft account", only where the host allows it. It says that anybody can join under that name, and that it only works on servers that let such players in |
| Why Microsoft, Xbox or Minecraft refused | One sentence each in the same window, with what the person can do |
| No code to be had: busy, too many tries, Microsoft unreachable | The same place, with a countdown where there's one |
| Who has access, given by whom and when | The account's window; a list for everybody else's is "Who may use whose bots" under Admin |
| Taking a right away asks first | Asked where it was pressed (D2-7) |
| Signing in again though all is well | "Sign in again" in the account's window |

**The lists are short now.** The user: "Accounts is too cluttered. […] Check the other lists for the same problem." A row has a picture, a name, one fact and a state, and opens a window with everything else. So it is for accounts, servers, presets, people, machines, invites, sessions and jobs. Nothing unfolds inside a list, and long explanations are behind a "?".

## Servers

| Today's app has | In the new one |
|---|---|
| The fleet's server entries: add, change the address, delete | "Servers of this fleet" for Admins, "Add a server", and both others in the server's window. At most 100 |
| Kick messages that mean "somebody else joined" | "When somebody else joins" in that window: ours, the fleet's own (up to 16), and **"It said lately:"** with the server's last ones to press, so nobody has to copy one |
| Chat formats, with "Try a line" | "How a player's line looks" (D5-7), up to 8, with "Try a line" |
| Somebody else changed it meanwhile, or it's gone | A notice in the window; what was typed stays |

## Admin

| Today's app has | In the new one |
|---|---|
| Approving and refusing a link, both ask first | Approve is one press; refusing asks where it was pressed, since it deletes the sign-in. If somebody else was faster, a note says so |
| The list of people with their 2FA and their bots | A short row, and a window: joined with whose invite, role, sign-in, bots, limits, open invites, what they did |
| The review of every right given | "Who may use whose bots", by bot and by person, also those that don't count now and why |
| Old invites: used, revoked, expired | "Earlier ones" behind a button; only the Owner invites Admins; at most 20 open |
| A machine: disable it, free its bots, its certificate's end, how to add one | The machine's window; "Add a machine" in three steps with the two commands to copy, which waits until it joins. "Free its bots" asks for one's word that the computer is off, since two machines with one bot would put each other off |
| The audit log: one target only, result, address, details | An entry opens: when, who, from which address, what it was before and after, "Only what … did". "Refused" and "Didn't work" stand in the row. The server's own safety events have a kind of their own |

## Left out on purpose
- **Which try of reconnecting it is, and when exactly the next one comes.** "It tries again by itself every minute" says what matters.
- **The card "Scripts" and the list "Modes" as two places.** A job is one thing (D10).
- **A warning that the clipboard keeps a history.** The recovery codes are saved as a file or written down; an invitation counts once.

## Gone by a decision
Nobody should build these again from today's app: the full script log for everybody (D3-12), coordinates that always show (D4-9), a stopped bot's last values (D4-11), the drop-down for the mode (D3), each preset's own switch (D9-3), a release's kick texts that can be switched off (D9-12), and the word "chat format" (D5-7).
