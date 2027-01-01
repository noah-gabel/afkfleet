# Using the afkfleet app

afkfleet's desktop app lets you start, stop and watch the Minecraft bots your server's admin shares with you. It runs on 64-bit Windows 10 and 11.

## Contents
- [Installing the app](#installing-the-app)
  - [Checking the download](#checking-the-download)
  - [Windows warns once](#windows-warns-once)
- [Connecting to a server](#connecting-to-a-server)
- [Registering with an invite](#registering-with-an-invite)
- [Setting up 2FA](#setting-up-2fa)
- [Logging in](#logging-in)
- [Your first bot](#your-first-bot)
- [Chatting with a bot](#chatting-with-a-bot)
- [Watching a bot live](#watching-a-bot-live)
- [Scripted modes](#scripted-modes)
- [Updates](#updates)
- [Removing the app](#removing-the-app)

## Installing the app
1. Download `afkfleet_X.Y.Z_x64-setup.exe` from the latest release: https://github.com/noah-gabel/afkfleet/releases/latest.
2. Run it. The first time, Windows shows a warning: see [Windows warns once](#windows-warns-once).
3. afkfleet installs for your Windows user only and doesn't ask for administrator rights. If your PC doesn't have Microsoft's WebView2 runtime (Windows 11 has it built in), the installer downloads it first.
4. Success: afkfleet starts and asks for a server (see "Connecting to a server").

### Checking the download
Optional: to check the download is complete, run `Get-FileHash "$HOME\Downloads\afkfleet_X.Y.Z_x64-setup.exe"` in PowerShell. The SHA-256 it prints must equal that file's line in the release's `SHA256SUMS` (capital or small letters don't matter).

### Windows warns once
The installer isn't signed with a paid code-signing certificate, so the first time Windows shows **"Windows protected your PC"**. It means Windows doesn't know the publisher, not that it found something harmful.
1. Click **More info**.
2. Check that the app reads `afkfleet_X.Y.Z_x64-setup.exe` and the publisher reads "Unknown publisher".
3. Click **Run anyway**.

Only do this for an installer you got from that releases page.

## Connecting to a server
You need two things from the server's admin: its address, such as `https://fleet.example.com`, and an invite code.

Start afkfleet. The first time, it opens **Server setup**. Enter the address as **Server address** and choose **Save**. Leave **Use a custom CA** unticked: the server's certificate comes from a public certificate authority such as Let's Encrypt, which Windows already trusts.

**A server without a public domain:** the admin sends you their HTTPS CA certificate as a file, and tells you its fingerprint another way (in person, or in a different chat than the file). In **Server setup**, tick **Use a custom CA**, load the file with **Choose file…**, and choose **Save**. Before you log in, choose **Server settings** on the login screen: under **Current custom CA**, compare each fingerprint with what they told you, character by character. If they differ, don't log in. Choose the right file or untick **Use a custom CA**, and ask the admin.

## Registering with an invite
1. On the login screen, choose **Register with an invite**, then enter the **Invite code**, a **Username**, a **Password** and **Repeat password**, and choose **Register**.
2. An invite works once and expires. If it's refused, ask your admin for a new one.

## Setting up 2FA
Every account uses two-factor authentication. Besides your password, you enter a 6-digit code from an authenticator app on your phone (any app for time-based codes).
1. **Set up 2FA:** scan the QR code with an authenticator app and enter its code.
2. Keep the **Recovery codes** somewhere safe, such as a password manager. Each one works once in place of an app code.
3. Lost your phone? Log in with a recovery code (choose **Use a recovery code** where the app asks for its code), then choose **Profile › Replace authenticator**.

## Logging in
Log in with your username, your password and a code from the app. Success: Home opens and shows the bots shared with you.

## Your first bot
1. **Link your Microsoft account.** In **Accounts**, choose **Link Microsoft account**, then **Get a code**. Choose **Open Microsoft's page**, enter the code there, and sign in with the account that owns Minecraft: Java Edition.

   Microsoft's page shows an official Minecraft app, not afkfleet. That's expected, because afkfleet signs in the way the game does. Success: the app says that your account **is now connected to afkfleet**. Whether an Admin or the Owner still has to approve it stands right there.

   **Never enter a code someone sent you,** only one you started yourself in the app: someone else's code would hand them your Minecraft account.
2. **Tell the bot where to play.** Open the bot from **Home**. Under **Settings**, set its **Server** (the Minecraft server's address, such as `play.example.com`) and pick its **Mode**.
3. **Start it.** Choose **Start**. Success: the bot shows **Online**, and its **Chat** fills with what it hears. **Stop** takes it offline again.

To let a friend use your bot too, open the account in **Accounts** and enter their username under **Share with**.

## Chatting with a bot
On a bot's screen, type a chat line or a `/command` and choose **Send**.
- **↑** fills in the last line you sent that bot, **↑** again the one before it, and **↓** goes forward again; past the newest, the box shows what you were typing.
- The app keeps at most 50 lines per bot, and only while you're logged in: it forgets them when you log out, when the session ends and when the bot is removed, and never writes them to disk.

## Watching a bot live
On a bot's screen, **Live** shows its health, its hunger, what's in its hand and everything it carries, as it changes. If you manage the bot, it also shows where the bot stands and in which dimension; nobody else sees that.

- **A grey bar stands for a value that isn't known,** for example while the bot isn't in a world.
- **While the bot has a chest or another container open,** its server says nothing of its armor and its offhand: Live keeps showing what they last held, and after 10 seconds says since when it isn't known.
- **"Live values paused"** means that the app can't get new values just now. What you see is the last known state, and it goes on by itself.
- **If it says that the bot's agent is too old,** whoever hosts your server has to update that agent. "No live values come for this bot" can mean that the server itself is older than your app.

## Scripted modes
A mode can be a script instead of steps. [The script reference](scripting.md) explains the language and every example.

### Writing one
Admins and the Owner write scripts: in **Modes › New mode**, choose **A script** under **What it runs**, and start from an example if you like.
- The editor marks a mistake at its line while you type (a misspelled name, a method that doesn't exist), suggests what follows a dot (**Ctrl+Space**), shows what a name does when you point at it, and finds and replaces (**Ctrl+F**).
- **Tab** indents; to leave the editor, press **Esc**, then **Tab**.
- The server checks the script again when you save.

### Running one
Anyone can run a shared script on a bot they control. A mode that reads the server's chat at any time, rather than only as a reply to its own command, is marked, as the riskier kind.

On a bot's screen, **Script** shows whether its script runs, what stopped it, and its log.
- **Show in the script** opens the mode at the line of the error.
- The app shows what the bot reported while it was open: after a restart of the app, a running script's status comes back at the bot's next join.
- **Waiting for an updated agent** means the bot's mode is a script and every agent online runs a version too old for it: ask the server's admin to update the agent.

### Turning steps into a script
**Convert to script** turns a mode's steps into a script that does the same, for Admins and the Owner: open the mode and press it under its name.
- The script appears in the editor, each line marked with the step it does, and a note lists what a script does differently, such as a swing that never hits a mob or a player in front of the bot.
- Nothing changes until you save; **Keep the steps** goes back to them.
- A chat step becomes one of the script's messages, so a command with a password in it stays hidden from those who can't edit the mode, as it was.

## Updates
Updates come through the app. At each start it checks GitHub, and when a newer version exists, a row at the top says "afkfleet X.Y.Z is available." Click **Install and restart**: a small installer window shows its progress, and afkfleet starts again by itself. **Check for updates** in **Profile › Updates** checks whenever you want. The app installs only updates signed with afkfleet's key. They're downloaded by the app, not a browser, so Windows normally doesn't warn again.

## Removing the app
Log out first, which removes the session this PC keeps in Windows' Credential Manager. Then uninstall it in Windows Settings:
- Windows 11: Apps › Installed apps, then the ⋯ next to afkfleet › Uninstall.
- Windows 10: Apps › Apps & features, then afkfleet › Uninstall.

Tick "Delete the application data" to remove the saved server address too.
