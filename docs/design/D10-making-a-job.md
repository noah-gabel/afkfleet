# D10: making a job

- **Status:** decided on 2027-01-01 (D10-1 to D10-5 in [decisions.md](decisions.md)): option A, "List", as recommended. Option B is out of the prototype and described here only so that nobody tries it again.
- **Date:** 2027-01-01
- **Builds on:** [D3](D3-modes.md) (D3-4: a job declares its settings, its background tasks and its quick actions, and the app draws them from a fixed set), [D8](D8-bedrock.md) (D8-9 and D8-10: what a job needs is read from its script) and [D1](D1-structure.md) (the Workshop is a place of its own, for Admins and the Owner).
- **Prototype:** the joined app. Sit down as the Owner, open "Workshop". Everything is as in option A.

## The problem
D3-4 says that a job declares its settings, its background tasks and its quick actions. Nobody had designed where an admin does that. Today's app has an editor for a mode's steps and one for its script, and neither knows a setting or a button.

**The goal, in the user's words:** "an admin makes a job in the Workshop, from the idea to a bot that runs it, without a manual. A friend then sees a job like every other one."

**Fixed by the user from the start:**
- "Only Admins and the Owner make jobs, as today. Only the fixed controls, no layout of their own (D3-4)."
- "Whether it works on Bedrock is found out by the app (D8-9)."
- At most two options, built into the joined app.

## Who does what

| Who | What they do with a job |
|---|---|
| **An admin who can't code** | Starts from one of our jobs or from a list of steps, changes its name, its picture and what it does, and gives it to a bot |
| **An admin who writes scripts** | Writes the script with the job's own settings offered while they type, tries it, reads its log, mends it |
| **A friend** | Finds the job under "Change job" beside ours, sets it up, and can't tell that it isn't one of ours |
| **Another admin** | Finds it in the Workshop, reads it, tries it and copies it. Only who made it and the Owner change it, as today |

## What both options share

### The Workshop
Two short lists: jobs, and background tasks of this fleet's own. A row has the picture, the name, how many bots have it and who made it; a click opens it. "Look up an error ID" is beside "New job".

### Starting
"New job" offers, in this order: **empty**, from a list of steps (no code) or with a script; **from one of our jobs**, which opens with everything that one declares and the script behind it; **from a copy** of one made here. A background task of one's own starts the same way, without ours to start from.

### A job's page has three rooms
1. **"What friends see"**: the basics, the settings, the quick actions, the background tasks, and what it says while it runs. This room is where the two options differ.
2. **"What it does"**: the steps, or the script.
3. **"Try it"**: on one of one's own bots.

Above them stand the job's name, whether it's saved and who can pick it, which bots have it, and one button: "Save…", or what's still missing ("Give it a name first"). What's being changed is a **draft**: no bot and no friend sees any of it before it's saved, and it's still there when the person comes back.

### The parts of "What friends see"
- **The basics:** the name, one sentence, a picture (an item), and whether it has a spot: none, where it stands, or the block it looks at.
- **Settings:** nine kinds to pick from, each with an example of what it's for: items, items with prices, one of a few, on or off, how often or how long, a time of day, a number, an amount of money, a player. The tenth control of D3-4, the spot, is asked with the basics, since a job has one or none. Each setting has its name, what it is at first, its limits, a short help text (for items also whether something must be picked before the job can begin), and, if wanted, "only shown while another setting is …". The order is changed by dragging or with the arrows.
- **Who may change a setting on a shared bot:** a player, an amount and prices are always its owner's (and Manage's). For any other setting the maker can say so. They can't take it away from the first three (D3-15).
- **Quick actions:** the button's words, one of thirteen pictures, what it runs (a part of the script, one of the job's messages, or a background task at once), when it can't be pressed (it carries nothing of a setting's items, a setting isn't filled in, it isn't on its spot, it was just pressed), and whether it gives something away. What surely does (a payout, a message with a player or an amount from a setting) is so without asking, and can't be switched off. Each reason is said by the button itself.
- **Background tasks:** which ones may run beside the job, ours and the fleet's own. "Make one of your own" leads to the same page for a background task, which has one thing more: when it wants its turn (again and again, at a time of day, when the inventory is full, or only when asked).
- **While it runs:** the sentences the bot's page may say, with gaps ("Next round in {time}"), and the numbers of today. The script says when each shows.

### "What it does"
- **Steps:** when it joins, while it's online, and after it died and is back. Ten steps, each with its own few fields. "Turn it into a script" shows the script first and says that there's no way back.
- **The script,** with everything today's editor can do: colours, folding, completion, a word's explanation on pointing at it, mistakes by line while typing, search, "Look it up" (the whole script API), examples, and "What a bot sees" (the open menu with each slot's number, the signs, what it carries). Beside it: messages (commands and lines of chat it may send), chat lines it reads (with "Try a line"), signs, and limits (how far it may get from where it began, when it puts a tool away, which blocks it may mine).
- **The job's settings are offered while typing** (`settings.` lists them), and stand as buttons under the script.
- **Whether a Bedrock bot can do it** stands under the script, read from it: "For Java bots only" with what it needs, "Not known for Bedrock", or "Works for Java and Bedrock bots" once a Bedrock bot of this fleet has done it (D8-10).

### "Try it"
On one of one's own bots, with the settings filled in as a friend would. The bot's own job waits meanwhile and goes on afterwards. On the left runs the log: what it typed, clicked, read and wrote, with its time; the same thing many times is one line that counts. On the right stands what a friend would see, with the quick actions to press. A mistake stops it and says the line, with "Show it in the script". Nobody else gets the job from that.

### Before a save
"Save…" opens a window that says, and only where there's something to say:
- that it wasn't tried like this, or stopped with a mistake, with "Try it first";
- which bots have it, and that they go on with the change as soon as it's saved;
- what happens to what was set: a setting that's gone, with what each bot had there; a new one, with what each bot begins with; a value that doesn't fit the new limits;
- what it may newly type into the chat;
- who can pick it: only oneself, or everybody in the fleet.

**When the server doesn't take it,** the window says which line and why, and leads there. **While a bot has it that the person may not change** (an Admin, and a bot of the Owner's), it can only be saved as a copy: that's today's rule, and it names no bot. **When somebody else saved meanwhile,** the page says who, and offers "Save mine as a copy" and "Go on from theirs". Nothing is written over. **"Go back to the last version"** brings the one before as a draft. A job that bots have can't be deleted; the page says which ones.

## The options
They differ in how the parts of "What friends see" are shown and opened.

### Option A, "List"
All parts stand in a list on the left: the basics, then the settings, the quick actions, the background tasks and the lines. A click on a part opens it in a window. On the right stands, all the time, **what a friend sees**: the job in the list, while it's set up, and on the bot's page, and it can be used like the real thing. In a small window the preview has no room beside the list, so it opens from "See it".

- **Good:** the preview is exactly what a friend sees, with nothing in it that isn't there for them. All parts and their order are in one view. The form is the one the rest of the app has.
- **Not so good:** one looks back and forth between the part and its place in the preview.

### Option B, "On the page"
There's no list. The job's own page is drawn as a friend sees it, one below the other: in the list, while it's set up, on the bot's page. A click on a part opens its fields beside it, and dashed places with a plus ("A setting", "A quick action") stand where something can be added.

- **Good:** nothing has to be matched: what one clicks is what one changes.
- **Not so good:** what's shown has plus signs and dashed frames in it, so it isn't quite what a friend sees. A setting that's only shown with another one has to be drawn although a friend wouldn't see it now. It's long: a job with six settings and four buttons fills three screens, and in a small window the fields open over what they change.

### The recommendation: A
The user asked for "a live preview beside it: exactly what a friend sees". Only A's preview is that. In A a job with many parts stays in one view, and it works the same in a small window. B is nicer for the first two minutes, with a job that has two parts.

## What building it showed
- **Most of a job is its words.** The names, the sentence and the help texts make the difference between a job a friend understands and one they don't. So every field has an example in it of a good one, and the preview is always there.
- **A setting needs a name for the script** besides the one people read. It's made from the readable one by itself ("How often" is `how_often`). Once the script uses it, it stays, whatever the setting is called later.
- **What the limits protect has to stay out of the script.** A script says "pay"; who gets it and how much is filled in by the engine from the settings (D3, guard 4 of ADR-0037).
- **Without a try nobody dares to save.** That's why "Try it" is a room and not a button, and the save says when it was skipped.

## The questions, and the user's answers
"D10: option A, and your recommendation on questions 2 to 4. Delete B." So every recommendation below is decided.

1. **A or B?** A.
2. **A saved change reaches the bots that have the job at once.** The window says which ones and what changes for them. The other way would be that each bot's owner agrees first; then one job runs in several versions. Recommended: at once, with "Go back to the last version".
3. **A new job is for "Only you" until its maker shares it with everybody.** Recommended, so that nobody finds a half-made job in their list.
4. **Members make nothing any more.** The user said "Only Admins and the Owner make jobs, as today." Today that's so for scripts alone: a Member can make a private list of steps for their own bots. Recommended: as the user said. What Members made stays with their bots, and an Admin can open it and make a job of it. In the prototype: "Look around", which kim made. It can be read, tried and copied, and deleted once no bot has it.

## Acceptance criteria
- An admin gets from "New job" to a bot that runs it without leaving the Workshop but for the last step ("Change job" on the bot's page).
- Whatever is added shows in the preview at once, drawn by the same code that draws it for a friend.
- No draft is seen by a bot or another person. Leaving the page and coming back loses nothing.
- Everything today's script editor can do is there, with the keyboard too.
- Every save with bots behind it says which they are, and what happens to each value that no longer fits.
- A friend finds no difference between a made job and ours: in the list, while setting it up, on the card, on the page.
- It works at 800 × 600, in light and dark, with the keyboard alone and with reduced motion.

## A task a person must manage without help
"Your friends always forget to collect their stars. Make a job that does it every 30 minutes, lets them choose how often, and has a button to do it right away. Try it on AfkBot1, then let everybody have it."
