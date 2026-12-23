# What the approved screens need

For the build track: the data and the actions each approved screen needs, how fresh the data must be, and what the screen shows while it's missing. Only approved topics are here. The decisions behind each line are in [decisions.md](decisions.md).

**"Exists" is as read from the code on 2026-12-23,** before `docs/ui-contract.md` was on `main`. Where the two disagree, the contract is right, and this file gets corrected.

**Rules for every screen:**
- A value that isn't there yet shows as a quiet placeholder of the value's own size, never as 0 and never as an error.
- A value the app has but can't refresh (live updates are down) stays on the screen, and one mark at the top of the column says that what's shown is the last known state. No screen pretends to be live.
- A person only ever gets data of bots they may view. Nothing here widens a right; where a new right is needed, it says so.

## D1: the column, the overview and where things live
Approved in the broad overview on 2026-12-23 (D1-2 to D1-10).

### The bots' column and the overview ("All bots")

| What the screen shows | Needs | Exists | How fresh | While it's missing |
|---|---|---|---|---|
| Each bot the person may view: name, edition, state, since when | The bots list and its live updates. **All of the server's states,** also paused (someone plays on the account; a takeover causes it too) and failed (banned, wrong version, crash loop) | Yes | Live: a change shows within about a second | First load: rows of the right size without text. Updates down: the last known state, with the one mark on top |
| Whether a bot is the person's own or shared with them | One yes-or-no per bot: "is this account mine". Not the owner's name, which only some may see (S11) | To check | With the list | All bots in one group |
| "Needs you" on a bot: its sign-in ended, it failed, it's paused, its agent is offline | The account's status and the bot's state, with the reason in a form the app can word itself | Mostly: the status and states exist; an agent's name isn't told to Members (S54), so the reason must not need it | Live | No mark |
| A bot's head | **New (D1-5):** the face of the bot's skin, 8×8 with its hat layer, as a small piece of data on the bot. The agent fetches the skin; the app fetches nothing | No | Read when the bot joins, and at most once a day. A changed skin may take a day to show | A drawn head made from the name. Also the permanent picture of a bot that has no skin to fetch |
| A bot's job in one or two words, and its status line | From D3 | No | The word: on change. The line: every 5 s is enough | The mode's name, as today |
| "Online 2 of 3" | Counted in the app from the list | Yes | Live | Not shown until the list is there |
| "1 bot needs you" | Counted in the app from the marks above | Yes | Live | Not shown |
| A bot's balance and other preset values, and "Together" | **New (D1-4):** each bot on a server with a preset reads its values by itself, whoever has the preset on. Per bot: each value, and when it was read. Shown only to a person who switched that preset on (D1-3) | No | After each sale or payout, and otherwise once a minute | A dash. A value older than 5 minutes shows its age. "Together" adds only values it has, and says so when a bot is left out |
| Health and hunger on a card (if D4 keeps them there) | The build track's live facts for **every bot on the overview at once,** not only for one open page | No (planned for one open page) | Every 5 to 10 s is enough on a card | The card without them |
| Start and Stop on a card | The start and stop actions | Yes | - | Disabled, with why (no Control) |
| "Sign in again" on a card | The link-again flow | Yes | - | - |
| Quick actions on a card | From D3 and D9 | No | - | Not shown |
| Counts at the column's foot: accounts to sign in again, links waiting for approval | The person's accounts with their status; for admins, the waiting links | Yes | Live, or on opening the app and every minute | No count |
| "Add a bot" | The link flow, for Java and for Bedrock (D8) | Java: yes | - | - |
| The fold, remembered | Nothing from the server. One flag on the PC (D1-9, which amends S92) | No | - | The window's width decides |

### Servers

| What the screen shows | Needs | Exists | How fresh | While it's missing |
|---|---|---|---|---|
| The presets, each with its switch | The presets ship with the app (D9 decides their form). **New (D1-3):** which presets a person has on. Where that's kept (the fleet's server, so it follows the person to another PC, or the PC) is a question for D9 | No | On change | All presets off |
| The servers the person's own bots play on | From the person's bots. A bot shared with View only doesn't tell its server (S54) and isn't listed | Yes | With the bots list | - |
| A server's icon, MOTD, ping and version | **New (D1-7):** an agent asks the server, as a client's server list does. The answer is a stranger's content: the MOTD is cleaned like chat and bounded, the icon bounded in size and format | No | Asked when the screen opens, and at most once a minute for one server | The name and address alone, with "not asked yet"; with no agent online, "no agent is online to ask" |
| The version check | The version the bots run, against the server's answer | The bots' version: to check | With the status | No check shown |
| For admins: the fleet's saved servers and their settings | Today's server settings, unchanged, with today's rights (S75) | Yes | On opening | - |

### Admin

| What the screen shows | Needs | Exists | How fresh | While it's missing |
|---|---|---|---|---|
| People: users and their roles, invites, links waiting for approval | Today's | Yes | On opening, and after each action | - |
| Agents | Today's | Yes | Live, or every 10 s | - |
| The audit log as a timeline, an entry opening to its details | Today's entries | Yes | On opening, more on scrolling | - |
| Its sentences naming a bot ("sam started Miner_2") | **New:** the log holds IDs. A bot's name may only be shown to someone who may view that bot | No | With the entries | "a bot", without a name |
| Its filters by person and by kind | **New:** today only one target can be filtered (ADR-0020, S48 notes that filtering by person needs a migration) | No | - | The filter isn't offered |

### Workshop, Profile, Connection
Nothing new from D1. What lives in the Workshop is D3's. Connection must stay reachable before signing in.

### Not needed, by decision
- A stored "last bot": the app opens on the overview, or on the bot when there is exactly one (D1-2).
- A feed of events across bots for normal users: later (D1-8).
- A servers list for everyone, or servers an admin publishes (D1-6).
- Anything fetched by the app itself from outside (D1-5, D1-7).
