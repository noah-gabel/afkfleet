# The afkfleet runbook

## Contents
- [About this guide](#about-this-guide)
- [What afkfleet adds to a host](#what-afkfleet-adds-to-a-host)
- [Before you start](#before-you-start)
- [The host](#the-host)
  - [The firewall](#the-firewall)
  - [A domain that follows the host's address](#a-domain-that-follows-the-hosts-address)
  - [Time](#time)
  - [The disk](#the-disk)
- [Choosing a proxy path](#choosing-a-proxy-path)
  - [An existing proxy's duties](#an-existing-proxys-duties)
- [Installing](#installing)
- [First login and inviting friends](#first-login-and-inviting-friends)
- [Settings](#settings)
  - [The translator to Bedrock Edition](#the-translator-to-bedrock-edition)
  - [Bedrock accounts](#bedrock-accounts)
- [Updating](#updating)
- [Backups](#backups)
- [Keeping backups off the host](#keeping-backups-off-the-host)
- [The keys' copy](#the-keys-copy)
- [Restoring a backup](#restoring-a-backup)
  - [On a new host](#on-a-new-host)
- [Metrics](#metrics)
- [Agents on other hosts](#agents-on-other-hosts)
- [An agent next to a local Minecraft server](#an-agent-next-to-a-local-minecraft-server)
- [Agents' certificates](#agents-certificates)
- [Renewing the server certificate](#renewing-the-server-certificate)
- [Rotating the vault key](#rotating-the-vault-key)
- [After a crash or a full disk](#after-a-crash-or-a-full-disk)
- [When a service won't start or keeps restarting](#when-a-service-wont-start-or-keeps-restarting)
- [Bots that don't come online](#bots-that-dont-come-online)
  - [Bots on a server behind a proxy](#bots-on-a-server-behind-a-proxy)
- [Incident response](#incident-response)
- [Uninstalling](#uninstalling)

## About this guide

How to run afkfleet on a Linux host with Docker, beside whatever else the host runs, from the install to the uninstall. It names no hosting provider: where a step depends on yours, it says so in general terms.

- **Read it at your release's tag.** Each release's page links this guide as it was for that release (`…/blob/vX.Y.Z/docs/runbook.md`), so its commands match the files you unpacked.
- **Your friends** install and use the app with [Using the afkfleet app](using-the-app.md): hand them that link.
- **Every setting and its default** is in `env.example` (in the release's files); the server's and the agents' own keys are in the developers' guide ([Running the server](development.md#running-the-server), [Running the agent](development.md#running-the-agent)).
- **Every step says what success looks like.** afkfleet's own tests run each command as written, except in the blocks marked otherwise: those touch what no test can reach (your firewall, your DNS, your PC).

The design behind it is [ADR-0022](adr/0022-deployment-and-phase-12-refinements.md).

## What afkfleet adds to a host

Everything below is afkfleet's own, and [Uninstalling](#uninstalling) removes it again; nothing else on the host changes.

- **A folder** with the release's files and your `.env`: `~/afkfleet` in this guide.
- **A compose project,** `afkfleet`: its containers (the server, the agent, Caddy if you use it), its networks `afkfleet_fleet` (and `afkfleet_edge`), and its volumes `afkfleet_data` (the database), `afkfleet_keys` (the vault key and the CA's key), `afkfleet_ca`, `afkfleet_tls` and `afkfleet_agent-data`. No host networking.
- **The backups' folder,** `/srv/afkfleet-backups/backups` by default, owned by the server's user (65532), inside a folder only root changes.
- **The SFTP account** `afkfleet-backup`, if you let your PC pull the backups: the account, its key file and one sshd drop-in.
- **The keys' copies** under `/root`, until you move them off the host.
- **If you turn it on,** [the translator to Bedrock Edition](#the-translator-to-bedrock-edition): the container `translator`, the network `afkfleet_bedrock` and one more image; no volume, and no port of the host's.
- **If you use them:** a dynamic-DNS update (a root-only file and a systemd timer) and the firewall openings you made.

Success, once afkfleet runs: the host's other services run as they did before, and nothing on the host is new but what this list names.

Every service runs unprivileged (the nonroot user 65532, a read-only root, no capabilities but the one Caddy's binary needs, memory and pids limits, `restart: unless-stopped`), and nothing is published but the proxy path's own ports (and 7443 if you publish it).

## Before you start

- **Docker Engine 28.0 or newer with Compose v2.24 or newer,** rootful: `setup.sh` refuses rootless Docker and user-namespace remapping, since the backups' folder must belong to the server's user (65532). Install Docker from Docker's own package repository for your distribution, as Docker's documentation ("Install Docker Engine") describes: a distribution's own Docker package is often older. Updating Docker later restarts every container on the host; afkfleet's start again by themselves.
- **Your own account may run Docker:** this guide runs `docker` and `setup.sh` as your user, in the `docker` group. That group is root-equivalent, so add only your own account (or run those commands with `sudo` instead).
  > **Not run by afkfleet's tests:** it changes the host's users and groups.
  ```sh
  sudo usermod -aG docker <you>
  ```
  The group counts only from your next login: log out of the host and in again (a new shell in the same session isn't enough). Success: Docker's version shows both its **Client** and its **Server** part, without `sudo`; "permission denied" on Docker's socket means the old login is still in use.
  > **Not run by afkfleet's tests:** it checks your own login's groups on the host.
  ```sh
  docker version
  ```
- **`curl`, `sha256sum` and `tar`** on the host.
- **A domain name** pointing at the host's IPv4 address (an A record) if afkfleet's own Caddy gets the HTTPS certificate: Let's Encrypt checks it over port 80. afkfleet listens on IPv4 alone. A free dynamic-DNS subdomain works ([The host](#the-host)).
- **The host's clock in sync** (NTP; [Time](#time)).
- **OpenSSH on your PC** (Windows has it built in) if it's to pull the backups ([Keeping backups off the host](#keeping-backups-off-the-host)).
- **Disk:** the database is mostly chat, bots × `max_lines_per_bot` lines at about 0.3 KB each (4.7 KB at worst): about 300 MB for 20 bots at the default, 5.3 GB at worst. The backups take (`backup_keep` + 1) copies of it. The file never shrinks by itself (SQLite reuses freed pages; only a `VACUUM` shrinks it), and a full disk makes every retention run and every backup fail: watch the free space ([Metrics](#metrics)).

Success: [Installing](#installing)'s `check` says `ok: Docker <version> and Compose <version>`, an Engine of 28.0 or newer; on an older one, or rootless Docker, it refuses and names what it found.

## The host

### The firewall

Open TCP 80 and 443 to everyone in your provider's firewall and the host's, for afkfleet's Caddy (Let's Encrypt needs 80); with an existing proxy, your proxy's ports instead. afkfleet never publishes 8080 (the API behind the proxy), 9480 or 9481 (the metrics), so no firewall needs to open them.

**Docker's published ports go around the host's own firewall:** Docker's packet-filter rules come ahead of ufw's and firewalld's. That matters for 7443, which agents on other hosts dial ([Agents on other hosts](#agents-on-other-hosts)) and nobody else should reach. Limit it to the agents' addresses:
- in your provider's firewall, in front of the host;
- or in Docker's `DOCKER-USER` chain, which Docker checks first and leaves to you: the rule below drops 7443 from every address but one agent's (the same with `ip6tables` if the host has IPv6; keep it across reboots your distribution's way). Success: the chain lists it (`iptables -L DOCKER-USER -n`, as root), and 7443 doesn't answer from another address;
- and, on a host with several addresses, publish 7443 on one alone: `AFKFLEET_GRPC_PUBLISH=192.0.2.10:7443` in `.env`.

> **Not run by afkfleet's tests:** it changes the host's packet filter.
```sh
sudo iptables -I DOCKER-USER -p tcp -m conntrack --ctorigdstport 7443 --ctdir ORIGINAL ! --ctorigsrc 192.0.2.20 -j DROP
```

`setup.sh`'s `check` says whether 80 and 443 are free on the host; only your provider's firewall decides whether they're reachable from outside.

**Never reload or save the host's saved packet-filter rules while Docker runs** (your distribution's "persistent" rules service, or a restore from a rule file): a reload drops the rules Docker wrote for its published ports, which then stop answering, and a save copies Docker's own rules into the file, to come back stale at the next boot. If published ports stop answering after a firewall change, restart Docker, which writes its rules again (and restarts every container). Success: afkfleet's services are healthy again (`ps` in [When a service won't start or keeps restarting](#when-a-service-wont-start-or-keeps-restarting)), and its ports answer.

> **Not run by afkfleet's tests:** it restarts the host's Docker.
```sh
sudo systemctl restart docker
```

### A domain that follows the host's address

If the host's public address changes and your domain comes from a dynamic-DNS service, keep its record in step from the host. The service's update URL holds a token that lets whoever has it point your domain elsewhere, get a certificate for it and read every login, so the token lives in one root-only file, never on a command line, in a shell's history or in this folder.

> **Not run by afkfleet's tests:** they change the host's systemd units and your DNS record.
```sh
sudo install -d -o root -g root -m 700 /etc/afkfleet-dns
sudoedit /etc/afkfleet-dns/update.curl
```

In the editor, write your service's update URL, as its documentation gives it, as curl's settings, and save (`sudoedit` keeps the file root's):

```ini
url = "https://dyndns.example.com/update?hostname=fleet.example.com&token=<your token>"
```

Then the unit, `/etc/systemd/system/afkfleet-dns.service`, which reads the file as its own credential, as a user that exists only while it runs:

```ini
[Unit]
Description=afkfleet's dynamic-DNS record
Wants=network-online.target
After=network-online.target

[Service]
Type=oneshot
DynamicUser=yes
LoadCredential=update:/etc/afkfleet-dns/update.curl
ExecStart=/usr/bin/curl --config %d/update --ipv4 -sS --fail --max-time 30
```

and its timer, `/etc/systemd/system/afkfleet-dns.timer`, every 5 minutes:

```ini
[Unit]
Description=afkfleet's dynamic-DNS record, every 5 minutes

[Timer]
OnBootSec=1min
OnUnitActiveSec=5min

[Install]
WantedBy=timers.target
```

> **Not run by afkfleet's tests:** they change the host's systemd units and your DNS record.
```sh
sudo systemctl daemon-reload
sudo systemctl enable --now afkfleet-dns.timer
sudo systemctl start afkfleet-dns.service
sudo journalctl -u afkfleet-dns.service -n 5
```

Success: the journal shows the service ending with `Deactivated successfully` after your service's own answer, which differs by service: `good` or `nochg` for many, `OK` for others. A failure shows curl's error, such as `The requested URL returned error: 401`: the token or the URL is wrong; fix the file with `sudoedit`. Without systemd, root's crontab can run the same every 5 minutes, one line added in its editor:

> **Not run by afkfleet's tests:** they change the host's crontab and your DNS record.
```sh
sudo crontab -e
```

```text
*/5 * * * * /usr/bin/curl --config /etc/afkfleet-dns/update.curl --ipv4 -sS --fail --max-time 30 >/dev/null
```

### Time

Agents' certificates, TLS, Minecraft sessions (granted for minutes) and 2FA codes (30-second steps) all depend on the clock: keep NTP on, on this host and on every agent's host. "a granted session expires within the connect timeout" in an agent's log means its clock or the server's is off by minutes.

### The disk

The database holds chat in plain text; `secure_delete` overwrites only what SQLite itself deletes. Encrypt the disk under Docker's volumes if you can.

## Choosing a proxy path

`COMPOSE_FILE` in `.env` picks how HTTPS reaches the server. Keep one line:

```ini
# afkfleet's own Caddy on 80 and 443, with a Let's Encrypt certificate for AFKFLEET_DOMAIN:
COMPOSE_FILE=compose.yaml:compose.edge.yaml:compose.caddy.yaml
# An existing reverse proxy in a container, which joins afkfleet_edge at AFKFLEET_PROXY_ADDRESS:
COMPOSE_FILE=compose.yaml:compose.edge.yaml
# An existing reverse proxy on the host, which connects to 127.0.0.1:AFKFLEET_HTTP_PORT:
COMPOSE_FILE=compose.yaml:compose.loopback.yaml
```

The server believes `X-Forwarded-For` from that path's proxy alone. Success: [Installing](#installing)'s `check` names the path you kept, such as `ok: .env: the caddy proxy path`.

### An existing proxy's duties

With your own proxy, it does what afkfleet's Caddy would:

- **TLS** for your domain, with a certificate the friends' Windows trusts (or a CA you hand them: [First login and inviting friends](#first-login-and-inviting-friends)).
- **Only these routes** to the server's port 8080: `/api/v1/*` (WebSocket upgrades included: `/api/v1/events`), `/health/live` and `/health/ready`. Everything else 404. Never route a metrics port (9480, 9481).
- **`X-Forwarded-For`** set to the client's address, never passed on from the client.
- **HSTS** (`Strict-Transport-Security: max-age=31536000`).
- **No `ticket` and no `q` in its logs:** `/api/v1/events?ticket=…` carries a single-use secret, and `q` on `…/grant-candidates` is what a user typed. Drop both from logged URIs, or log no query strings at all.
- **From a container:** it joins the network `afkfleet_edge` at `AFKFLEET_PROXY_ADDRESS` (`172.30.1.2` by default), the one address the server trusts. **On the host:** it connects to `127.0.0.1:8080` (`AFKFLEET_HTTP_PORT`), and the server trusts the fleet network's gateway.

## Installing

About eleven commands from a host with Docker, each with what success looks like. Afterwards, [First login and inviting friends](#first-login-and-inviting-friends).

1. **A folder for afkfleet.** Success: no output; the prompt shows `~/afkfleet`.
   ```sh
   mkdir ~/afkfleet
   cd ~/afkfleet
   ```
2. **The release's files** and their checksums, from the release's page (put its version for `X.Y.Z`). Success: both files are there (`ls` lists them).
   > **Not run by afkfleet's tests:** they download a release from GitHub, which tests can't reach; `setup.sh`'s `fetch` downloads from the same addresses, and its tests pin them.
   ```sh
   curl --proto '=https' --tlsv1.2 -fLO https://github.com/noah-gabel/afkfleet/releases/download/vX.Y.Z/afkfleet-deploy-X.Y.Z.tar.gz
   curl --proto '=https' --tlsv1.2 -fLO https://github.com/noah-gabel/afkfleet/releases/download/vX.Y.Z/SHA256SUMS
   ```
3. **Check, unpack, and start your settings.** Success: the first line prints `afkfleet-deploy-X.Y.Z.tar.gz: OK`; the folder then holds `compose.yaml`, `setup.sh`, `RELEASE` (`version=X.Y.Z`) and the rest; and `.env` exists.
   ```sh
   grep ' afkfleet-deploy-X.Y.Z.tar.gz$' SHA256SUMS | sha256sum -c -
   tar -xzf afkfleet-deploy-X.Y.Z.tar.gz
   cp env.example .env
   ```
4. **Fill in `.env`** with an editor: the proxy path ([Choosing a proxy path](#choosing-a-proxy-path)), `AFKFLEET_DOMAIN`, `AFKFLEET_ACME_EMAIL` for Let's Encrypt, and anything else you change ([Settings](#settings)). The images need no line: `RELEASE` names this release's, pinned by digest. Success: no line of `env.example`'s placeholders (`example.com`) is left.
5. **Check, then install.** `check` changes nothing and says which proxy path fits. `init` (as root, to make the backups' folder for the server's user) checks Docker, `.env` and the files, makes the vault key and the PKI inside the server's image, creates the database, starts the server, enrolls the local agent and starts the rest; it prints the CA's fingerprint, never a key, and never overwrites anything. Success: `check` ends with `the project afkfleet isn't installed yet`, and `init` with `ok: afkfleet is running` and the next steps. On a failure, it names what it created.
   ```sh
   sh setup.sh check
   sudo sh setup.sh init
   ```
6. **The Owner,** the one account that can do everything: it asks for the password twice. Success: `the Owner "<name>" is created`.
   > **Not run by afkfleet's tests:** it asks for the password at a terminal, which tests don't have, so they run the same command with `--password-stdin`.
   ```sh
   docker compose exec server /usr/local/bin/afkfleet-server user create-owner --config /etc/afkfleet/server.toml --username <name>
   ```
7. **The keys' copy,** before anything else: without it, losing the host loses every linked account ([The keys' copy](#the-keys-copy)). Success: `ok: the keys' copy is in /root/afkfleet-keys-…` and the file names.
   ```sh
   sudo sh setup.sh keys-backup
   ```
8. **Your PC's pull of the backups** ([Keeping backups off the host](#keeping-backups-off-the-host)). Success: `ok: the account afkfleet-backup reads … over SFTP, read-only`.
   ```sh
   sudo sh host/sftp-backups.sh install --key /path/to/your_key.pub
   ```
9. **From outside,** before you invite anyone: open `https://<your domain>/health/live` in a browser. Success: an empty page with no certificate warning, so the domain, the certificate and the proxy path all work. A warning, an error page or no answer: see [The host](#the-host) and [Choosing a proxy path](#choosing-a-proxy-path).

## First login and inviting friends

1. In the app (installed by [Using the afkfleet app](using-the-app.md)), connect to `https://<your domain>`, log in as the Owner, and set up 2FA. Success: Home opens.
2. **Invites:** under **Admin › Invites**, make one per friend and send it with the address. An invite works once and expires. Success: its code shows this once, and the list shows it pending until the friend registers.
3. **A server without a public domain:** if your HTTPS certificate isn't from a public certificate authority (your own proxy's own CA, say), hand your friends that CA's certificate as a file, and its SHA-256 fingerprint another way (in person, or in another chat); the friends' guide has them compare it before they log in. Never hand out `ca.crt` from afkfleet's `ca` volume: that's the agents' CA, not HTTPS's. Success: openssl prints one line, `sha256 Fingerprint=` and the fingerprint you hand over.
   > **Not run by afkfleet's tests:** the CA is your own proxy's, not afkfleet's.
   ```sh
   openssl x509 -in your-https-ca.crt -noout -fingerprint -sha256
   ```

## Settings

Every setting is a line in `.env`, which an update never replaces; never edit a file of the release (`fetch` refuses one changed here). `env.example` lists every line with its default:

- the proxy path, the domain and the Let's Encrypt email;
- the backups' folder (`AFKFLEET_BACKUPS_DIR`) and how many backups to keep, how often (`AFKFLEET_SERVER__DATABASE__BACKUP_KEEP`, `AFKFLEET_SERVER__DATABASE__BACKUP_INTERVAL_HOURS`);
- whether [Bedrock accounts](#bedrock-accounts) may be linked, and for which servers (`AFKFLEET_SERVER__BEDROCK__ENABLED`, `AFKFLEET_SERVER__BEDROCK__SERVERS`);
- chat's retention (`AFKFLEET_SERVER__CHAT__RETENTION_DAYS`, `AFKFLEET_SERVER__CHAT__MAX_LINES_PER_BOT`);
- the limits (`AFKFLEET_SERVER_MEMORY`, `AFKFLEET_AGENT_MEMORY`, …; memory never swaps), and the networks' subnets if another network on the host has `172.30.0.0/24` (`AFKFLEET_FLEET_SUBNET`, `AFKFLEET_EDGE_SUBNET`);
- any key of the server's or the agent's config, as `AFKFLEET_SERVER__<SECTION>__<KEY>` or `AFKFLEET_AGENT__…`: an unknown one stops the start, so a typo shows.

Every line of `.env` also reaches the agent's process as it is, so two variables that aren't afkfleet's still change what it does:

- **`AZALEA_PANIC_ON_PACKET_ERROR`: never set it.** The agent never does. azalea, the agent's Minecraft client, drops a packet it can't read, and the bot plays on; the agent's log says how many of which kind were lost ("azalea couldn't read packets the server sent", at `info`, once a minute at most for each bot). Set to `1` or `true`, the variable makes that packet end the bot's session as a crash instead, so a server that sends one can end the session at every join. With a backtrace, azalea also writes a plain `---` line to the agent's stdout, between its JSON lines.
- **`RUST_BACKTRACE` (or `RUST_LIB_BACKTRACE`), for a bug report only.** It adds a `backtrace` field to the agent's and the server's panic reports. It also has azalea write the backtrace of every packet it can't read, as plain text on the agent's stderr, between its JSON lines, which no `[log] filter` holds back, so a log reader that wants JSON alone stumbles on those lines. Remove it once the report is written.

What `.env` can't express (another network for the agent, say) goes into a `compose.override.yaml` of your own beside it, added last to `COMPOSE_FILE` (`…:compose.override.yaml`); updates never touch it either. After a change, apply it. Success: it ends without an error, every container started and the server and the agent `Healthy`.

```sh
docker compose up --detach --wait
```

### The translator to Bedrock Edition

A service beside the agent, for bots on servers of Minecraft's Bedrock Edition ([ADR-0070](adr/0070-the-translator-as-a-third-image.md)). It's off by default, and **no bot uses it yet**: a host needs it for nothing today, so leave it off. It shares a network with the agent alone, which leads nowhere else, and takes up to 1 GiB of memory.

**To turn it on,** add `:compose.bedrock.yaml` to `COMPOSE_FILE` in `.env`: behind the proxy path's files and `compose.grpc.yaml` (or behind `compose.agent.yaml`, on [an agent's own host](#agents-on-other-hosts)), and before a `compose.override.yaml` of yours. **On an agent's own host, also add the line `AFKFLEET_AGENT_NETWORK=default`** to that folder's `.env`: the translator's file names the network the agent is on, and there that's compose's default one. The check below asks for the line. Then check the line and apply it. The server and the agent start anew, as after every change of `.env`, so this agent's bots leave and come back. Success: `check`'s line about `.env` names "and the translator", and compose says `Healthy` for it.

```sh
sh setup.sh check
docker compose up --detach --wait
```

**To turn it off,** take `:compose.bedrock.yaml` out of `COMPOSE_FILE` again, then run the three lines below. The first names your proxy path: **go on only if it's still the one you had,** since the next line ends every service the files no longer name, your Caddy too if its file went out by mistake. The second ends the translator's container, which would run on without `--remove-orphans`; the server and the agent start anew once more. The third removes its network, which compose leaves behind, and which an uninstall no longer finds (on an agent's own host it's `afkfleet-agent_bedrock`). Success: `check`'s line about `.env` no longer names the translator, compose says `Removed` for it, and Docker answers with the network's name.

```sh
sh setup.sh check
docker compose up --detach --wait --remove-orphans
docker network rm afkfleet_bedrock
```

**What it says** is counts and fixed texts, never a name, an address or chat: its log tells that something failed and how often, not for whom. It writes no log file, and its one folder is in memory and empty again at every start.

**If it runs out of its 1 GiB,** nobody else is touched: the agent, its bots on Java Edition, the server and the rest of the host go on. Mostly the kernel then ends the translator, its log says `ERROR the translator was ended by signal 9`, and Docker starts it again within seconds. It can also stand still at its limit instead: compose then lists it as `unhealthy`, and Docker does nothing about that by itself. Start it anew by hand; nothing else restarts:

```sh
docker compose restart translator
```

**If a Minecraft server ever breaks into it,** its log still holds our own lines alone: a small program of ours writes it, and nothing else in the container can. What isn't promised then:

- **That its lines are true.** Code in there can make our program say one of its own sentences, or count what never happened, and so often that the older lines are gone. Docker keeps 50 MB of the log at most.
- **That Linux and Docker have no hole** through which it gets further.
- **The same on a host with `fs.suid_dumpable` set to 1,** a setting for debugging: there such code can write what it likes into the log.

Every line of ours starts with `INFO`, `WARN` or `ERROR`, behind compose's `translator-1  |`. If you find others, don't act on what they say: turn the translator off, and report it.

### Bedrock accounts

Whether an account of Minecraft's Bedrock Edition may be linked here ([ADR-0074](adr/0074-an-accounts-edition-in-the-database.md)). It's off by default, and then nobody sees that there is such a thing. **No bot can play on one yet,** whatever you set here or at [the translator](#the-translator-to-bedrock-edition): that comes with a later version. So turning it on gives you accounts that wait, and there's nothing to do about a Bedrock bot that doesn't start.

**To turn it on,** set both lines in `.env`, with the servers a Bedrock bot may join, then apply them ([Settings](#settings)). **List only servers whose owners allow bots.**

```ini
AFKFLEET_SERVER__BEDROCK__ENABLED=true
AFKFLEET_SERVER__BEDROCK__SERVERS=["play.example.com"]
```

- **An entry** is a name or an address, with a port or without: no port means 19132. A server that's reached by its name and by its address needs both entries, and a name doesn't stand for the names under it. At most 64. A wrong entry stops the start and is named.
- **Who:** the Owner and Admins link one, in the app where a Microsoft account is linked: choose "Bedrock" under "Edition". An Admin's waits for the Owner's approval as ever. Members don't see that the host allows it. Such an account can't be shared yet.
- **Before you go back to 0.5.1 or older,** take both lines out of `.env` ([Updating](#updating), **Going back from the release after 0.5.1**).
- **Turning it off, or taking a server off the list,** stops the bots it's about at the server's next start. The accounts stay, and can be deleted; they can't be linked again meanwhile.
- **Two warnings at the start:** "[bedrock] is on, but servers is empty" means that no Bedrock bot has anywhere to play, and "Bedrock accounts are kept while [bedrock] enabled is off" says how many wait.
- **An Admin you make a Member** keeps their Bedrock account, but its bot stops at once.

## Updating

Two commands. `fetch` downloads a newer release's files, checks them (the sums, every name, that no file of the release was changed here) and puts them in place; it never touches `.env`, `compose.override.yaml` or `ca.crt`, and refuses an older release or one that needs a newer install first. `update` takes a backup with the running server, pulls the new images and starts the server before the rest; it refuses while the running server is newer than the folder's release. Success: `fetch` ends with `ok: this folder holds release X.Y.Z's files` and `update` with `ok: afkfleet is updated`.

```sh
sh setup.sh fetch X.Y.Z
sh setup.sh update
```

- **The release after 0.5.1 changes the database, so going back from it loses what happened since the update.** An older server refuses the changed database on every host, whether you use Bedrock or not. The only way back is the backup `update` takes first: note its name, which `update` prints (`/backups/afkfleet-backup-….db`), and copy the file away from the backups' folder if you want that way for longer than `backup_keep` newer backups last (14 days by default), since it's removed like any other. The steps are under **Going back from the release after 0.5.1** below.
- **The server goes first:** [agents on other hosts](#agents-on-other-hosts) update after it, with the same two commands.
- **Agents older than 0.1.2 never renew their certificate.** Update each before its certificate ends, 60 days after it enrolled ([Agents' certificates](#agents-certificates)): it renews at its first connection. An agent on 0.1.2 beside a server that's still older keeps running, logs "the server doesn't renew certificates yet" and renews within an hour of the server's update.
- **The app from 0.1.2 on asks for the password once, at login.** Only a new password and a new authenticator ask again ([ADR-0028](adr/0028-a-session-is-enough.md)). An app on 0.1.2 beside a server that's still older says "This server is older than the app and still asks for your password here. Ask its owner to update it." where the older server wants the password: update the server. An older app beside a server on 0.1.2 works, and already without those prompts.
- **An agent older than its server's modes** can't read a schedule or an action it doesn't know (`on_respawn`, say), and refuses a step its own version's rules don't allow (a right-click every 200 ms, allowed from 0.1.3 on, where older agents want 250 ms): its stream ends as `unreadable` and reconnects in a loop, logging "a message from the server couldn't be read" with the field, while its bots keep their old modes and take no command. Update the agent; until then, switching its bots off that mode brings the stream back. So after the server's update, update every agent before a mode uses what's new.
- **A release that changes the Minecraft version updates every agent together.** An agent speaks only its release's Minecraft version (every release up to 0.3.0 speaks 26.1, and 0.4.1, 0.5.0 and 0.5.1 speak 26.4.1; each release's notes name it), and the server doesn't know which one an agent speaks, so a bot may run on an agent of either. Update the server, then every agent straight after it, those on other hosts too ([Agents on other hosts](#agents-on-other-hosts)), and move the Minecraft servers to the new version at the same time, unless they run a translation plugin. A bot that joined while the two differed is `Failed` with `wrong_version` ([Bots that don't come online](#bots-that-dont-come-online)): Reset it once both match.
- **Scripted modes need agents that run scripts.** The server sends a scripted mode only to an agent whose version runs its script API level: setting one on a bot whose agent is older answers "This bot's agent runs a version that can't run this scripted mode. Update the agent first.", and a bot on an older agent is let go and waits for one that runs it. Update every agent before you write scripted modes.
- **This release, the first with scripted modes, goes in this order:**
  1. **The server**, with the two commands above. An agent of 0.1.3 beside it keeps running its bots on their step modes and is never sent a script; a scripted mode can't be set on one of its bots, and a bot on a scripted mode waits for an updated agent.
  2. **Every agent**, those on other hosts too ([Agents on other hosts](#agents-on-other-hosts)), with the same two commands.
  3. **The app,** which offers its update by itself at its next start. An app of 0.1.3 shows a scripted mode as a mode without steps: nobody should edit a scripted mode in it, and the server refuses to save one that way, so its script is never lost.

  Only then write scripted modes, or convert step modes to scripts.
- **0.3.0 removes "Get into the nearest minecart"** (`enter_minecart`, [ADR-0034](adr/0034-a-stopgap-action-into-the-nearest-minecart.md), [ADR-0046](adr/0046-the-stopgaps-way-out-and-phase-15s-check.md), C5). **Before you update, on 0.2.1,** open each step mode that still uses it and convert it to a script (**Convert to script** in the mode's editor, then Save): the script gets in with `vehicle.mount("minecart")`. The step exists from 0.1.3 on and only 0.2.1 converts it, so a host on 0.1.3 with such a mode updates to 0.2.1 first.
  - **If one is left,** the 0.3.0 server won't start, and `update` stops at "the new server didn't become healthy". The server's last log line, "the server can't start", names every one, as "`2 stored modes still hold enter_minecart, which this release removed: "Back in" (<id>), …`". A restore doesn't help (the backup holds the same modes), and nothing else changed: go back to 0.2.1 as **Going back from 0.3.0 to 0.2.1** below says (your agents still run 0.2.1, so it's the server's host alone), convert the modes there, then remove the two lines from `.env` and update again.
  - Its agents read a step with the action, sent by an older server, as one they can't read and refuse it (`unreadable`, as above): update the server first, as always.
- **0.3.0 adds script API level 2** (screens, the inventory, clicks, sign editors, the time of day; [ADR-0053](adr/0053-level-2-on-the-wire-in-the-app-and-what-a-bot-sees.md)). The server stamps each script with the lowest level that runs it, so a script that uses none of that stays at level 1. Update in the usual order:
  1. **The server.** An agent of 0.2.1 beside it keeps running step modes and level-1 scripts. It's never sent a level-2 mode, nor asked what a bot sees: setting a level-2 mode on one of its bots says to update the agent, a bot on a level-2 mode waits for an updated agent and says so, and "What it sees" says its agent needs this release.
  2. **Every agent**, those on other hosts too.
  3. **The app.** An app of 0.2.1 can't save a mode that declares signs, which it doesn't show: the server refuses it with "update the app", so the signs are never lost. It saves everything else as before.

  Only then write scripts that use screens, signs or the clock.
- **0.4.1 moves the bots to Minecraft 26.4.1 and adds script API level 3** (`menu.shift_click_all`, a batch of shift-clicks; [ADR-0055](adr/0055-minecraft-26-3-and-where-azalea-comes-from.md), [ADR-0058](adr/0058-a-batch-of-shift-clicks-is-one-action.md)). It's the release after 0.3.0: v0.4.0 was tagged and never released ([ADR-0059](adr/0059-a-push-the-registry-fails-is-tried-again.md)). Update in one go, in the usual order:
  1. **The server.** An agent of 0.3.0 beside it keeps running step modes and scripts of levels 1 and 2. It's never sent a level-3 mode: setting one on one of its bots says to update the agent, and a bot on one waits for an updated agent and says so.
  2. **Every agent, straight after it,** those on other hosts too, and the Minecraft servers to 26.4.1 at the same time (unless they run a translation plugin): an agent of 0.4.1 speaks 26.4.1 alone and an agent of 0.3.0 speaks 26.1 alone, as the rule above says.
  3. **The app.** An app of 0.3.0 reads and saves a level-3 mode, but shows its level-2 texts for it. An app of 0.4.1 beside a server of 0.3.0 says level 3 for a script the old server still stamps 2, which then stops on its agent where it calls the batch: update the server first, as always.

  Only then write scripts that use `menu.shift_click_all`.
  - **Scripts that strafe move the other way.** `keys.left` and `keys.right` were swapped up to 0.3.0: a bot holding `left` walked right. From 0.4.1 on `left` goes to the left of where the bot looks ([ADR-0055](adr/0055-minecraft-26-3-and-where-azalea-comes-from.md)). A script written around the old direction needs its two keys swapped.
- **0.5.0 adds a bot's live values** (the **Live** card on a bot's screen: health, hunger, the inventory, and the position for whoever manages the bot; [ADR-0063](adr/0063-a-bots-live-facts.md)) **and fixes faults in the bots.** The Minecraft version stays 26.4.1, so the agents needn't follow in the same minute. Update in the usual order:
  1. **The server.** An agent of 0.4.1 beside it runs its bots as before, on every mode. It's never asked for live values: the card says "The bot's agent is too old to send live values. It needs an update."
  2. **Every agent**, those on other hosts too. The fixes below are the agent's, so a bot has them once its agent is updated.
  3. **The app.** An app of 0.4.1 has no Live card, and shows the bare value `kick_unread` where 0.5.0 says "Kicked, the reason couldn't be read". An app of 0.5.0 beside a server of 0.4.1 says "No live values come for this bot." until the server is updated.

  What an operator sees differently:
  - **An agent's log holds none of the Minecraft library's own lines.** They could carry a server's text or a bot's chat, so the agent counts them and writes how many there were, by the place in the library, at most once a minute ([ADR-0065](adr/0065-azaleas-own-log-lines-are-counted-and-nothing-is-sent-outside-the-game.md)). To see them while looking for a fault, name their target in `[log] filter`, as [Bots that don't come online](#bots-that-dont-come-online) says. A packet the library can't read is counted by its name in the same way ([ADR-0062](adr/0062-a-packet-azalea-cant-read.md)).
  - **A kick whose reason couldn't be read** no longer brings the bot straight back: it waits 5 minutes, and the third in a row stops the bot as Failed with "Kicked, the reason couldn't be read". Reset it once you know why the server kicks it.
  - **Texts with a dark shadow are read.** Many servers use them in their sidebar, menus and messages; an agent of 0.4.1 lost the whole packet such a text came in ([ADR-0064](adr/0064-azaleas-pin-at-the-shadow-colours-fix-and-ring.md)).

  What a script does differently, without a new script API level (the release's notes list every point):
  - **A farm that holds its button** keeps holding it when a server's screen opens at the wrong moment ([ADR-0061](adr/0061-a-servers-screen-and-a-script-without-a-hook-for-it.md)).
  - **A click is refused as `screen_unsure`** while the bot can't be sure what its screen shows, because a packet that changes it couldn't be read; a new opening makes it sure again.
  - **A chat line or command right behind a close or a click** waits for the server's answer to that, a second at most. **While a proxy moves a bot between its servers** a line is refused as not in a world; before, it was lost and shown as sent.
  - **The hotbar slot a script selected is the one the server uses** for a drop, an attack, a swap of the hands and the start of mining right behind it, and after a death. The drop keys count at once in `inventory` and `bot.held`.
  - **On Paper, `inventory` no longer holds outdated armor or an outdated offhand item** after a screen was open.
- **0.5.1 fixes faults in the bots** and changes nothing else: no setting, no file a host gets and no migration, and the Minecraft version stays 26.4.1. Update in the usual order:
  1. **The server.** An agent of 0.5.0 beside it runs its bots as before, on every mode, and sends their live values.
  2. **Every agent**, those on other hosts too. The fixes below are the agent's, so a bot has them once its agent is updated.
  3. **The app.** Only its version changes: an app of 0.5.0 works with a server of 0.5.1 as before, and an app of 0.5.1 with a server of 0.5.0.

  What an operator sees differently:
  - **Behind a Velocity or Gate proxy a bot reads why the server kicked it** ([Bots on a server behind a proxy](#bots-on-a-server-behind-a-proxy), [ADR-0066](adr/0066-a-kick-in-a-proxys-words.md)): a ban, an IP ban or the whitelist stops it as Failed, and a second login with its account pauses it. Up to 0.5.0 it kept coming back. So a bot that has been coming back for one of these stops or pauses after the update: Reset or Resume it once the reason is gone.

  What a script does differently, without a new script API level ([Scripted modes](scripting.md) has every case, and the release's notes list the points):
  - **A chat line or command behind `hotbar.select`** goes out once the server has said that it has the new slot, about one trip there and back, or it isn't sent: after a second without that word, and where the bot is on another slot by then. The script's log says which. Up to 0.5.0 the server could run the command with the item of the slot before. A login lobby that keeps no hotbar still gets its `/login`.
  - **What a script or a mode asked for on one server isn't done on the next** when a proxy moves the bot: a chat line, a hotbar selection, a press, a look, a drop, a use or a mount that the move overtakes isn't sent, and the script's log says "the bot wasn't in a world". Letting go of a key or a button is always done.
  - **The bundled auction lister** can no longer list the item of the slot before, and it collects its expired listings on a server that lists without a confirm screen too. A script that sends its command from a short timer, as 0.5.0's notes advised, can send it right behind `hotbar.select` again; the timer does no harm.
- **Going back from the release after 0.5.1 to 0.5.1 needs the restore of the backup `update` took.** On the changed database 0.5.1's server doesn't start: "the database has migration 22, which this server doesn't know: a newer server migrated it".

  **What's lost** is everything since that backup: accounts linked, bots and their settings, modes, users, grants, chat and the audit log. An account whose refresh token Microsoft renewed since may say that it has to be linked again.
  1. **Every agent on another host that was updated:** the agent's line below into its folder's `.env`, then the start there. Success: every service healthy.
     ```ini
     AFKFLEET_SERVER_IMAGE=<the server's image, from v0.5.1's release page>
     AFKFLEET_AGENT_IMAGE=<the agent's image, from v0.5.1's release page>
     ```
     ```sh
     docker compose up --detach --wait
     ```
  2. **The server's host:** both lines into `.env`, the images v0.5.1's release page names under "Server images:". **If [Bedrock accounts](#bedrock-accounts) are turned on, take their two lines (`AFKFLEET_SERVER__BEDROCK__…`) out of it:** 0.5.1 doesn't know them, and neither its restore nor its server starts beside a setting it doesn't know. Don't start anything yet.
  3. **The restore,** with the backup's name. It stops the server, puts the backup in place and starts afkfleet from the two images. Success: `ok: afkfleet runs on afkfleet-backup-….db`.
     ```sh
     sh setup.sh restore afkfleet-backup-YYYYMMDDTHHMMSSZ.db
     ```
     If the new server wasn't running when you began, it ends with the server stopped and says what to do before you start it ([Restoring a backup](#restoring-a-backup), **After a crash**).
  - **"the backup is from a newer server than this one"** means the backup was taken after the update: put the old database back with the command it prints, then restore an older backup. The same message, with "or can't be read", comes when `.env` still holds a setting 0.5.1 doesn't know: the lines above it name the setting. Then the backup is fine: put the old database back with the command it prints, take the line out of `.env`, and run the restore again. The new server isn't running by then, so it ends with the server stopped, as step 3 says.
  - **Then** redo in the app what [Restoring a backup](#restoring-a-backup) lists. Apps keep their version. To update again, remove the two lines and run `update`.
- **Going back from 0.5.1 to 0.5.0** needs no restore: no release from 0.1.0 to 0.5.1 has added a migration, and 0.5.1's compose files are 0.5.0's. It is the same steps as **Going back from 0.3.0 to 0.2.1** below, with two differences: no mode needs switching off and no bot needs a reset, and the two lines are the images v0.5.0's release page names:
  ```ini
  AFKFLEET_SERVER_IMAGE=ghcr.io/noah-gabel/afkfleet-server:0.5.0@sha256:5b903a66534905319a7203139defb59f801da5a3e90ffb14f2b430fea7181b7f
  AFKFLEET_AGENT_IMAGE=ghcr.io/noah-gabel/afkfleet-agent:0.5.0@sha256:9657f2edf13980f5ded844404a0c7b2bd8d35006c7ea8d1ca58c4ab8d41526ad
  ```
  The Minecraft servers stay as they are, and apps keep 0.5.1. The bots have 0.5.0's faults again: behind a proxy a banned bot keeps coming back, and a command behind `hotbar.select` can act on the item of the slot before unless it's sent from a short timer.
- **Going back from 0.5.0 to 0.4.1** needs no restore either: no release from 0.1.0 to 0.5.1 has added a migration, and 0.5.0's compose files are 0.4.1's. It is the same steps as **Going back from 0.3.0 to 0.2.1** below, with two differences: no mode needs switching off, but every bot that shows "Kicked, the reason couldn't be read" is reset first, as **Going back** in general says below; and the two lines are the images v0.4.1's release page names:
  ```ini
  AFKFLEET_SERVER_IMAGE=ghcr.io/noah-gabel/afkfleet-server:0.4.1@sha256:ab103bb5419765ef41b43b342842bc7ea4e55c7082d83871a32e27faf46992cb
  AFKFLEET_AGENT_IMAGE=ghcr.io/noah-gabel/afkfleet-agent:0.4.1@sha256:257c6ed9595083e7e0064decf865ddcac1e6f384fcfebec3fe326673d80fd0a4
  ```
  The Minecraft servers stay as they are. Apps keep 0.5.0 and say "No live values come for this bot."
- **Going back from 0.4.1 to 0.3.0** needs no restore either: no release from 0.1.0 to 0.5.1 has added a migration, and 0.4.1's compose files are 0.3.0's. It is the same steps as **Going back from 0.3.0 to 0.2.1** below, with three differences: switch the bots off every mode that uses level 3 first; move the Minecraft servers back to 26.1 with the agents; and the two lines are the images v0.3.0's release page names:
  ```ini
  AFKFLEET_SERVER_IMAGE=ghcr.io/noah-gabel/afkfleet-server:0.3.0@sha256:663de0e8dd21c4c82d558ac26ad6b6d22856bc4c33a7549102902d1c022dede5
  AFKFLEET_AGENT_IMAGE=ghcr.io/noah-gabel/afkfleet-agent:0.3.0@sha256:1c7cf7be2be73f9079e1305ce3b51fac6dd969c06be2e5b74aa6123eb46c5714
  ```
- **Going back from 0.3.0 to 0.2.1** needs no restore: no release from 0.1.0 to 0.5.1 has added a migration, so 0.2.1 reads the database as it is, and 0.3.0's compose files are 0.2.1's. `.env` names 0.2.1's images, in the update's reverse order:
  1. **In the app,** switch the bots off every mode that uses level 2: 0.2.1 reads such a mode as corrupt.
  2. **Every agent on another host that runs 0.3.0:** the agent's line below into its folder's `.env`, then the commands below.
  3. **The server's host:** both lines into `.env`, then the same commands.

  The two lines, the images v0.2.1's release page names under "Server images:":
  ```ini
  AFKFLEET_SERVER_IMAGE=ghcr.io/noah-gabel/afkfleet-server:0.2.1@sha256:ba9d4f17d228332c6a3d5dcc6065bd019a8f86bfb8282bd170f04927bf23ed05
  AFKFLEET_AGENT_IMAGE=ghcr.io/noah-gabel/afkfleet-agent:0.2.1@sha256:1978a000e3cc3b3585dec2719ae0f9fdb228a4304c4c121d8e485454295c6ce3
  ```
  Then the start and the list. Success: every service healthy, and afkfleet's images listed at `0.2.1`.
  ```sh
  docker compose up --detach --wait
  docker compose ps
  ```
  Apps keep their version, since an app never installs an older one: beside 0.2.1 they show an error where they ask for what it lacks, such as a bot's "What it sees". To update again, remove the lines and run `update` as above, on the server's host first.
- **Going back** in general is never an older `fetch`, which refuses: it's the older release's images named in `.env`, as above, and to 0.5.1 or older from a newer release the backup's restore with them. If [the translator](#the-translator-to-bedrock-edition) is on and you go back to 0.5.1 or older, turn it off first: the folder keeps the newer release's files, so it would run on beside an agent that doesn't know it. Take out of `.env` every setting the older release doesn't know, [Bedrock accounts](#bedrock-accounts)' two lines among them: with one left, its server doesn't start. A server rolled back past a mode feature reads such modes as corrupt: switch the bots off them, or delete them, before you go back. A server rolled back to 0.4.1 or older can't read a bot that failed with "Kicked, the reason couldn't be read" either, and answers its bots list with an error while one is stored: reset every such bot before you go back ([ADR-0062](adr/0062-a-packet-azalea-cant-read.md), U4).
- **When `fetch` stops halfway** it leaves `.afkfleet-fetch` for a look and says why; `RELEASE` still names the old release. Fix what it named, then remove the folder and fetch again. Success: as above.
  ```sh
  rm -r .afkfleet-fetch
  sh setup.sh fetch X.Y.Z
  ```

## Backups

The server backs up its database by itself, `backup_keep` copies (14 by default), one every `backup_interval_hours` (24 by default), at most 720 hours between them.

- **A backup** is one SQLite file, `afkfleet-backup-YYYYMMDDTHHMMSSZ.db`, named for the second it was taken (UTC), in the backups' folder: a consistent copy (`VACUUM INTO`), checked before it counts (this server's migrations, and SQLite's `quick_check`), readable only by the server's user, and never written over another file: when your `backup` command and the server's own schedule meet in the same second, the later one waits a second and takes the next name. While it's being written it's the dot file `.afkfleet-backup-YYYYMMDDTHHMMSSZ.db.partial`: never copy that one.
- **It holds every secret only sealed:** TOTP secrets and Microsoft refresh tokens under the vault's keys, passwords as Argon2id hashes, session tokens as SHA-256 hashes. In plain text, it holds usernames, the audit log (with the addresses users came from) and the bots' chat, including chat the retention deleted since, for up to `backup_keep` × `backup_interval_hours`. Treat a backup as private data.
- **Never the keys.** The vault key and the CA's key live on their own volume: no backup and no copy of the database's volume holds the key that opens it. [The keys' copy](#the-keys-copy) keeps them apart.

**Taking one now,** beside the running server. Success: it prints the new backup's path, `/backups/afkfleet-backup-….db` (the file of that name in the backups' folder). Exit 3 means it was written but older ones couldn't be removed.

```sh
docker compose exec -T server /usr/local/bin/afkfleet-server backup --config /etc/afkfleet/server.toml
```

**When backups fail,** the server logs `a backup failed; the next try is in an hour` at `error`, with why (a full disk, a folder that's missing or not writable), and [Metrics](#metrics)' last-success time stops moving. The backups' folder must be on a file system with hard links (not FAT or exFAT, not every network share): a finished backup is published by one.

## Keeping backups off the host

Your PC pulls the backups over SFTP, through an account on the host that can list and read them and do nothing else. Nothing on the host holds a credential for anywhere else, and no third party is involved. The pull deliberately doesn't carry the keys: [The keys' copy](#the-keys-copy) does that apart.

**Your PC's own key for it,** made once, apart from the key you log in to the host with: the backups' account can only read backups, so whoever gets this key reads backups and nothing else, and your own login's key never has to open a second door. In PowerShell (any other OpenSSH client works the same way); a passphrase keeps a copied key file useless. Success: it prints the key's fingerprint, and your `.ssh` folder holds `afkfleet-backup` and `afkfleet-backup.pub`.

> **Not run by afkfleet's tests:** it makes a key on your PC.
```powershell
ssh-keygen -t ed25519 -f "$HOME\.ssh\afkfleet-backup"
```

**Its public half to the host:** the `.pub` file is one line and isn't secret. Any of three ways, over your own login:
- copy it from your PC;
  > **Not run by afkfleet's tests:** it copies a file from your PC to the host.
  ```powershell
  scp "$HOME\.ssh\afkfleet-backup.pub" <you>@<your host>:afkfleet-backup.pub
  ```
- or, in your SSH session, open a new file in an editor, paste that one line and save it;
- or upload it with a graphical SFTP client.

Success, whichever way: the file on the host holds one line, starting with `ssh-ed25519`. Its path goes in for `/path/to/your_key.pub` below.

**On the host,** once, from the folder that holds `compose.yaml`:

```sh
sudo sh host/sftp-backups.sh install --key /path/to/your_key.pub
```

It adds the account `afkfleet-backup` (the server's uid and gid, 65532, the only ones that can read the backups; no shell, no home, no password), your key marked `restrict` (`/etc/ssh/afkfleet-backup.authorized_keys`), and one sshd drop-in (`/etc/ssh/sshd_config.d/10-afkfleet-backup.conf`) that gives that account alone keys only, a root confined to the backups' folder's parent, read-only SFTP, no TTY and no forwarding; it never edits `sshd_config`. It refuses, saying why and changing nothing, when it can't do that safely, and removes exactly what it added if a later step fails. Another backups' folder is given with `--backups /path/to/backups`. Success: `ok: the account afkfleet-backup reads … over SFTP, read-only`, then this host's key fingerprint. Keep your own SSH session open until a new login works.

`install` checks the account's settings for one test address. If an earlier sshd setting is tied to addresses (a `Match Address` block), check your PC's own address too. Success: `chrootdirectory` names the backups' folder's parent, then `forcecommand internal-sftp -R -d /backups`, `permittty no`, `allowtcpforwarding no` and `disableforwarding yes`; anything else means the earlier block wins for your address: change it, or uninstall.

```sh
sudo sshd -T -C user=afkfleet-backup,host=<your PC's name>,addr=<your PC's address> | grep -E '^(chrootdirectory|forcecommand|permittty|allowtcpforwarding|disableforwarding) '
```

**On your PC** (Windows' built-in OpenSSH client, or any other), with the key made above (`~/.ssh/afkfleet-backup` for `~/.ssh/your_key`), compare the host key's fingerprint with the one `install` printed at the first connection, then list and copy. Never copy a `.….db.partial` file: it's still being written. Writing, deleting, a shell or a tunnel is refused. Keep the copies as private as the backups.

```sh
sftp -i ~/.ssh/your_key afkfleet-backup@<your host>
```

```text
sftp> ls
sftp> get afkfleet-backup-20261101T000000Z.db
```

**Or a graphical SFTP client:** connect as `afkfleet-backup` to your host with that key (some clients convert it to their own format first), compare the host key's fingerprint at the first connection exactly as above, and download the finished `afkfleet-backup-….db` files, never a `.partial` one. Success: the files arrive with the sizes the listing shows.

**Removing the account:** it removes the account, then the drop-in and the key file, reloads sshd, and keeps the folders and the backups. While the account is logged in it removes nothing and says so: end its sessions and run it again. Success: `ok: the account, its key and the drop-in are gone; the backups' folders stay`.

```sh
sudo sh host/sftp-backups.sh uninstall
```

## The keys' copy

The vault key opens every TOTP secret and Microsoft token in the database; the CA's key and certificate are what every agent trusts. They live on the `keys` and `ca` volumes alone, never in a backup. Lose the host without a copy and every linked account must be linked again, and every agent enrolled again.

**Making the copy:** a root-only folder of root-only files, `/root/afkfleet-keys-<UTC time>` by default (or a folder you name, which must not exist, under folders only root can change, never the backups' folder). It prints the file names, never a key. Success: `ok: the keys' copy is in /root/afkfleet-keys-YYYYMMDDTHHMMSSZ: keys/ca.key keys/vault-key-1 ca/ca.crt`.

```sh
sudo sh setup.sh keys-backup
```

Make a new copy after every [vault key rotation](#rotating-the-vault-key).

**Getting it off the host,** through your own SSH login (never the backups' account), as one file that exists only for the transfer. On the host, a folder and a file that are yours alone before anything is written (mode 0700 and 0600), then the copy into it, its list and its SHA-256. `sudo` asks for your password on the session's terminal; the copy goes only into the file, never to the terminal or a command line. Paste one line at a time. If a pasted line arrives with stray characters in front, such as `200~` (the terminal's paste markers), clear it with Ctrl+C and type it instead: never run a line as it arrived.

> **Not run by afkfleet's tests:** they move the keys between your own SSH login on the host and your PC.
```sh
install -d -m 700 ~/afkfleet-keys-out
cd ~/afkfleet-keys-out
install -m 600 /dev/null afkfleet-keys.tar
sudo tar -C /root -cf - afkfleet-keys-YYYYMMDDTHHMMSSZ > afkfleet-keys.tar
tar -tvf afkfleet-keys.tar
sha256sum afkfleet-keys.tar
cd ~
```

Success: the first four print nothing (but `sudo`'s password prompt); `tar -tvf` lists `afkfleet-keys-YYYYMMDDTHHMMSSZ/keys/ca.key`, `…/keys/vault-key-1` (and any later vault key) and `…/ca/ca.crt`, with their folders; `sha256sum` prints one hash and the file's name: note the hash. A list without those files is an empty or partial copy (an empty tar is 10240 bytes too, so its size proves nothing): run the fourth line again, then the two after it.

On your PC, in PowerShell, fetch it over the same login and take its SHA-256. Success: `scp` shows the file at 100%, and `Get-FileHash` prints the same hash as the host's `sha256sum` (capital or small letters don't matter). If they differ, fetch it again; never go on with a copy whose hash differs.

> **Not run by afkfleet's tests:** they move the keys between your own SSH login on the host and your PC.
```powershell
scp <you>@<your host>:afkfleet-keys-out/afkfleet-keys.tar .
Get-FileHash afkfleet-keys.tar
```

Only then, on the host, remove the file and its folder. Success: no output, and the folder is gone.

> **Not run by afkfleet's tests:** they move the keys between your own SSH login on the host and your PC.
```sh
rm ~/afkfleet-keys-out/afkfleet-keys.tar
rmdir ~/afkfleet-keys-out
```

**Keep it offline,** apart from the backups, as the updater's key is kept: two copies on two offline media (two USB drives in different places, say), never in a cloud folder, an email or a chat. On your PC, copy it to each medium and take each copy's SHA-256 (put each medium's drive, such as `E:`, for `<first medium>` and `<second medium>`). Success: both print the host's hash.

> **Not run by afkfleet's tests:** they handle the keys on your PC and its offline media.
```powershell
Copy-Item afkfleet-keys.tar <first medium>\afkfleet-keys.tar
Copy-Item afkfleet-keys.tar <second medium>\afkfleet-keys.tar
Get-FileHash <first medium>\afkfleet-keys.tar
Get-FileHash <second medium>\afkfleet-keys.tar
```

Only once both match, delete the PC's copy: the keys live on the two media alone. Success: no output, and the file is gone.

> **Not run by afkfleet's tests:** they handle the keys on your PC and its offline media.
```powershell
Remove-Item afkfleet-keys.tar
```

The root-only folder on the host can stay; once the offline copies are made, you may remove it as root ([Uninstalling](#uninstalling) gives the command).

**Bringing it back** to a new host, for [Restoring a backup on a new host](#on-a-new-host), the same way in reverse, before anything else. On the new host, the folder and the file, yours alone (0700 and 0600) before anything is written. Success: no output.

> **Not run by afkfleet's tests:** they move the keys between your own SSH login on the host and your PC.
```sh
install -d -m 700 ~/afkfleet-keys-in
install -m 600 /dev/null ~/afkfleet-keys-in/afkfleet-keys.tar
```

On your PC, the copy from one of the media, over your login to the new host, and its SHA-256. Success: `scp` shows the file at 100%, and `Get-FileHash` prints the hash you noted when it left the old host.

> **Not run by afkfleet's tests:** they move the keys between your own SSH login on the host and your PC.
```powershell
Copy-Item <first medium>\afkfleet-keys.tar afkfleet-keys.tar
scp afkfleet-keys.tar <you>@<new host>:afkfleet-keys-in/afkfleet-keys.tar
Get-FileHash afkfleet-keys.tar
```

On the new host, its SHA-256, before anything else. Success: the same hash as `Get-FileHash` printed (capital or small letters don't matter). If they differ, stop and copy it again.

> **Not run by afkfleet's tests:** they move the keys between your own SSH login on the host and your PC.
```sh
sha256sum ~/afkfleet-keys-in/afkfleet-keys.tar
```

Once they match, delete the PC's copy (the media keep theirs). Success: no output, and the file is gone.

> **Not run by afkfleet's tests:** they handle the keys on your PC and its offline media.
```powershell
Remove-Item afkfleet-keys.tar
```

Only then, unpack it as root, where `keys-restore` reads it: the files keep their root owner and owner-only modes. Success: no output, and `/root/afkfleet-keys-YYYYMMDDTHHMMSSZ` exists.

> **Not run by afkfleet's tests:** they move the keys between your own SSH login on the host and your PC.
```sh
sudo tar -C /root -xf ~/afkfleet-keys-in/afkfleet-keys.tar
```

Then `keys-restore` ([On a new host](#on-a-new-host)), and right after it remove the staged file and its folder. Success: no output, and the folder is gone.

> **Not run by afkfleet's tests:** they move the keys between your own SSH login on the host and your PC.
```sh
rm ~/afkfleet-keys-in/afkfleet-keys.tar
rmdir ~/afkfleet-keys-in
```

## Restoring a backup

`restore` puts a backup in place of the database, with the server stopped. The database, its `-wal` and its `-shm` move aside under a time stamp, never deleted (so a leftover `-wal` is never replayed onto the backup); it migrates the backup, checks every secret opens with this host's vault keys, and lists the agents. With a healthy server when it starts, it also disables again every agent you disabled since the backup was taken, and starts afkfleet. Success: `ok: afkfleet runs on afkfleet-backup-….db`, the reminders below, and the `forget-aside` command.

```sh
sh setup.sh restore afkfleet-backup-YYYYMMDDTHHMMSSZ.db
```

- **After a crash** (the server wasn't running), it ends with the server stopped: disable every agent you disabled since the backup ([Incident response](#incident-response), with `maintenance` for `exec server`, as it prints), then start afkfleet. Success: every service healthy.
  ```sh
  docker compose up --detach --wait
  ```
- **When a step after the stop fails** (a backup from a newer server, refused at the migration, or one whose secrets need a vault key this host doesn't configure, at the vault check), the server stays stopped, and it says how to put the old database back. Success: `put back: afkfleet.db`, and the server starts again on the old database.
  ```sh
  docker compose run --rm files put-back YYYYMMDDTHHMMSSZ
  docker compose up --detach --wait
  ```
- **What's aside is never deleted halfway:** `forget-aside` refuses a stamp whose restore didn't finish (the backup in place and migrated), whatever the server's health, since the old database aside may then be the only copy. `put-back` marks its stamp finished too.
- **Then, in the app,** redo what was done after the backup was taken: disable users again, end sessions and revoke grants again; whoever changed their password or 2FA since must change it once more (the old ones work again).
- **Agents:** an agent may still run bots the restored database doesn't give it: they're fenced (`bot.stray`) until it removes them. Right after the start nothing new is placed until every enabled agent is back or 90 s have passed. An agent enrolled after the backup isn't in it: it's refused at its next connect (exit 5) and enrolls again.
- **Once all is well,** delete what's aside: without a stamp it lists what's aside; with one, it deletes exactly that stamp's files, only once the stamp is marked finished and while the server is healthy. Success: `ok: what was aside under … is gone`.
  ```sh
  sh setup.sh forget-aside
  sh setup.sh forget-aside YYYYMMDDTHHMMSSZ
  ```

### On a new host

The old host is gone, and you have a backup (pulled by your PC) and [the keys' copy](#the-keys-copy). On the new host, follow [Installing](#installing) up to its step 4 (files, `.env`, with the same settings and the same `AFKFLEET_GRPC_NAMES`), bring the keys' copy back, then:

1. **The keys and the CA,** into new volumes as the server's user, and a server certificate from that CA for this host's names: agents keep their identities. It refuses unless nothing of the project exists yet, and makes the backups' folder as `init` would. Success: `ok: a server certificate from the same CA`, then the next steps.
   ```sh
   sudo sh setup.sh keys-restore /root/afkfleet-keys-YYYYMMDDTHHMMSSZ
   ```
2. **The backup,** staged as the keys' copy is, then into the backups' folder as the server's user, owner-only, and the staged copy deleted. On the new host, the folder and the file, yours alone (0700 and 0600). Success: no output.
   > **Not run by afkfleet's tests:** they move a backup between your own SSH login on the host and your PC.
   ```sh
   install -d -m 700 ~/afkfleet-backup-in
   install -m 600 /dev/null ~/afkfleet-backup-in/afkfleet-backup-YYYYMMDDTHHMMSSZ.db
   ```
   On your PC, the copy over your login. Success: `scp` shows the file at 100%.
   > **Not run by afkfleet's tests:** they move a backup between your own SSH login on the host and your PC.
   ```powershell
   scp afkfleet-backup-YYYYMMDDTHHMMSSZ.db <you>@<new host>:afkfleet-backup-in/afkfleet-backup-YYYYMMDDTHHMMSSZ.db
   ```
   On the new host, into the backups' folder. Success: no output.
   ```sh
   sudo install -o 65532 -g 65532 -m 600 ~/afkfleet-backup-in/afkfleet-backup-YYYYMMDDTHHMMSSZ.db /srv/afkfleet-backups/backups/
   ```
   Then the staged copy and its folder deleted. Success: no output, and the folder is gone.
   > **Not run by afkfleet's tests:** they move a backup between your own SSH login on the host and your PC.
   ```sh
   rm ~/afkfleet-backup-in/afkfleet-backup-YYYYMMDDTHHMMSSZ.db
   rmdir ~/afkfleet-backup-in
   ```
3. **The restore,** which ends with no server running (there was none). Success: as above, ending with `Then: sudo sh setup.sh init`; start afkfleet no other way here, since `init` enrolls this host's agent.
   ```sh
   sh setup.sh restore afkfleet-backup-YYYYMMDDTHHMMSSZ.db
   ```
4. **The old host's local agent** is still enabled in the backup and holds the name `local`: disable it, which frees the name for this host's. Success: `agent list` shows it, then `disable` says it's disabled.
   ```sh
   docker compose run --rm maintenance agent list --config /etc/afkfleet/server.toml
   docker compose run --rm maintenance agent disable --config /etc/afkfleet/server.toml --id <its id>
   ```
5. **`init`** sees the restored keys, CA and database, makes no key and no PKI, starts the server, enrolls this host's agent and starts the rest. Success: `ok: afkfleet is running`. Then point your domain's record at the new host, and in the app log in as before.
   ```sh
   sudo sh setup.sh init
   ```

## Metrics

The server and the agent answer `GET /metrics` in Prometheus' text format, each on a port of its own, on the project's `fleet` network alone: nothing publishes either, and no proxy reaches them. (With [the translator](#the-translator-to-bedrock-edition) on, it reaches the agent's too, over the network the two share.) The server's listens on its fixed address there (`AFKFLEET_SERVER_FLEET_ADDRESS`, `172.30.0.10` by default) port 9480, the agent's on 9481. The `probe` service (Caddy's pinned image and its `wget`, as the nonroot user) reads them from inside. Success: `# HELP afkfleet_…` and `# TYPE …` lines, then a line per series, such as `afkfleet_refresh_token_reuses_total 0`.

```sh
docker compose run --rm probe
docker compose run --rm probe http://agent:9481/metrics
```

A scraper of your own joins the `fleet` network the same way; never give it `edge`, and never publish either port: neither asks for a login. Every series starts at 0 with its process. Every label's values are fixed: none holds a name, an address, an ID, a token or chat, and none is per user, per bot or per agent.

Each port serves only `/metrics` (another path is 404, another method 405), and the API's own port answers 404 there. The server's has the API's per-IP limit and request timeout; the agent's is a small responder of its own (at most 4 connections, 5 s each, a 2 KiB request head; a malformed or oversized request is 400) that logs nothing from a request.

**What to watch,** as examples for alerts:
- **Any refresh-token reuse** (`afkfleet_refresh_token_reuses_total` above 0): a refresh token came back after its rotation, and its session was revoked. It may have been stolen: the audit log's `security.refresh_token_reuse` entry shows whose ([Incident response](#incident-response)).
- **The last backup older than `backup_interval_hours` plus an hour** (`time() - afkfleet_backup_last_success_timestamp_seconds`): backups fail, and the logs say why ([Backups](#backups)).
- **The retention's last success older than 10 minutes** (`afkfleet_retention_last_success_timestamp_seconds`): it runs every minute, so it fails every run or has stopped; `afkfleet_retention_phase_failures_total` names the phase.
- **Any agent's certificate ending soon** (`afkfleet_agent_certificates{state="expiring"}` above 0): it didn't renew, and has at most 14 days left ([Agents' certificates](#agents-certificates)). `state="expired"` above 0: an agent can't connect any more.
- **The server's certificate within 30 days of its end** (`afkfleet_server_certificate_not_after_timestamp_seconds - time()` below 2592000): [Renewing the server certificate](#renewing-the-server-certificate).
- **Agent connect refusals rising** (`afkfleet_agent_connects_refused_total`): an agent with a revoked, expired or unknown certificate keeps trying, or something probes the gRPC port; the `reason` label says which.
- **Logins refused rising** (`afkfleet_rate_limit_refusals_total{limit="login"}`, `afkfleet_login_lockout_refusals_total`): someone is guessing passwords.
- **On an agent,** `afkfleet_outbox_refused_total` rising: its stream to the server keeps ending on a full outbox.

The key metrics (all counters end in `_total`; times are Unix seconds, 0 until the first):

| Metric | Labels | What it shows |
|---|---|---|
| **Server** | | |
| `afkfleet_refresh_token_reuses_total` | | Refresh tokens presented again after their rotation, each revoking its session: any is a possible token theft |
| `afkfleet_rate_limit_refusals_total` | `limit`: `per_ip`, `per_user`, `login`, `refresh`, `register`, `enroll`, `connect`, `bot_actions`, `chat_per_bot`, `chat_per_user`, `grants_by_name`, `grant_candidates`, `screen_reads`, `facts_watches`, `facts_sessions`, `ws_connections`, `fresh_sessions` | Requests a rate limit refused |
| `afkfleet_login_lockout_refusals_total` | `reason`: `locked`, `in_flight` | Logins the per-username lockout refused |
| `afkfleet_agent_connects_refused_total` | `reason`: `revoked`, `expired`, `disabled`, `san_mismatch`, `name_mismatch`, `unknown_certificate`, `no_certificate`, `already_connected` | Agent connections refused, past the audit log's daily cap too |
| `afkfleet_agent_identity_conflicts_total` | | Two processes found holding one agent's identity, every time |
| `afkfleet_agent_certificate_renewals_total` | | Agents' certificates the server renewed |
| `afkfleet_agent_certificates` | `state`: `expiring`, `expired` | Enabled agents whose latest certificate ends within 14 days, or has ended; read every minute |
| `afkfleet_server_certificate_not_after_timestamp_seconds` | | When the server's own certificate ends |
| `afkfleet_agent_reports_dropped_total` | | Agent reports about bots the agent doesn't hold |
| `afkfleet_session_grants_total` | `kind`: `online`, `offline`, `bedrock`; `fresh`: `true`, `false` | Minecraft sessions granted to agents; a `bedrock` one is a login for one connection |
| `afkfleet_session_denials_total` | `reason`: why, one of 26 fixed values | Session requests denied (the fresh-session limit counts as `limit="fresh_sessions"` above) |
| `afkfleet_ingest_chat_dropped_total` | `reason`: `stream_full`, `queue_full`, `closed` | Chat from agents the ingest didn't take |
| `afkfleet_ingest_rows_total` | `outcome`: `stored`, `skipped`, `lost` | The ingest's chat rows |
| `afkfleet_script_reports_dropped_total` | `kind`: `status`, `log` | Reports about a bot's script past what the server takes from one bot (a status 10 at once and one more every 10 s, a log line 30 at once and one more a second), dropped: an agent that sends more is broken or hostile |
| `afkfleet_retention_runs_total` | `outcome`: `success`, `failed`, `stopped` | Retention runs, once a minute |
| `afkfleet_retention_phase_failures_total` | `phase`: `sessions`, `invites`, `enrollment_tokens`, `chat_by_age`, `chat_by_size`, `audit` | Retention phases that failed |
| `afkfleet_retention_rows_deleted_total` | `kind`: `sessions`, `rotations`, `invites`, `enrollments`, `chat_by_age`, `chat_by_size`, `audit_entries` | Rows the retention deleted |
| `afkfleet_retention_last_success_timestamp_seconds`, `afkfleet_retention_last_run_duration_seconds`, `afkfleet_retention_last_run_batches` | | When the last successful run ended; the last run's duration and batches |
| `afkfleet_backup_last_success_timestamp_seconds` | | When the newest finished backup in the backups' folder was taken, read at the start and at each check, so the `backup` command's count too |
| `afkfleet_backup_failures_total`, `afkfleet_backup_prune_failures_total` | | Scheduled backups that failed; backups whose pruning failed |
| `afkfleet_backup_last_duration_seconds`, `afkfleet_backup_last_size_bytes` | | The last scheduled backup's duration and size |
| **Agent** | | |
| `afkfleet_bots` | `state`: each bot state | The fleet's bots in each state |
| `afkfleet_bot_reconnects_total`, `afkfleet_watchdog_trips_total` (`kind`: `tick` for a session that hung, `packet` for a server that went silent, `world` for a bot its server kept in no world), `afkfleet_actor_restarts_total` | | The bots' own reconnects, the watchdog's trips, the supervisor's restarts |
| `afkfleet_script_hooks_total`, `afkfleet_script_hook_microseconds_total` (both `hook`: `on_join`, `on_world_change`, `on_death`, `on_respawn`, `on_timer`, `on_chat`, `on_stop`) | | The hooks the bots' scripts ran and the time they took together; their quotient is a hook's mean time. A script may take 5 ms a hook and 20 ms a second |
| `afkfleet_script_refused_actions_total` | `reason`: what a script reads as a result's reason (`too_soon`, `leashed`, `block_guard`, …) | What scripts asked for and weren't given |
| `afkfleet_scripts_stopped_total` | `reason`: `limit`, `error`, `misuse`, `state`, `refused`, `crashed` | Scripts that stopped running: by their own doing, refused by this agent's engine, or `crashed` for a fault of the agent's own, which is worth a report |
| `afkfleet_script_chat_dropped_total` (`reason`: `queue`, `gap`), `afkfleet_script_log_dropped_total` | | Chat lines a script never got (more than its queue holds, or an any-time pattern's second match within a second), and log lines about refusals beyond 20 a minute |
| `afkfleet_mc_unread_packets_total` | | Packets a server sent that the Minecraft library couldn't read and dropped. Many servers send some all the time; a screen such a packet belonged to takes no click until it's opened anew or, where only its content was lost, its whole content came again |
| `afkfleet_mc_abandoned_threads_total`, `afkfleet_mc_host_threads`, `afkfleet_mc_worlds`, `afkfleet_mc_dropped_chat_total`, `afkfleet_mc_ignored_action_bar_total` | | The Minecraft adapter's numbers, sampled every 5 s |
| `afkfleet_outbox_chat_dropped_total`, `afkfleet_outbox_refused_total`, `afkfleet_outbox_session_requests_dropped_total` | | A managed agent's outbox: chat dropped for newer chat, items refused full (each ends the stream), session requests replaced or dropped unsent; sampled every 5 s |
| `afkfleet_identity_not_after_timestamp_seconds`, `afkfleet_identity_renewals_total` (`outcome`: `renewed`, `failed`) | | When the agent's certificate ends, and its attempts to renew it |

## Agents on other hosts

An agent on another host dials the server's gRPC port, 7443, over mTLS. **On the server's host,** add `compose.grpc.yaml` to `COMPOSE_FILE` (before any `compose.override.yaml`), and name what remote agents dial, which the server's certificate must hold:

```ini
COMPOSE_FILE=compose.yaml:compose.edge.yaml:compose.caddy.yaml:compose.grpc.yaml
AFKFLEET_GRPC_NAMES=fleet.example.com
AFKFLEET_GRPC_PUBLISH=7443
```

`init` gives these names to the certificate; on an installed host, renew it for them ([Renewing the server certificate](#renewing-the-server-certificate)). Limit 7443 to the agents' addresses ([The firewall](#the-firewall)), then publish the port and copy the CA's certificate out (it's public: agents pin it). Success: every service healthy, compose saying `Successfully copied` for `ca.crt`, which now lies beside `.env`.

```sh
docker compose up --detach --wait
docker compose cp server:/ca/ca.crt ./ca.crt
```

**On the agent's host,** unpack the same release's files into a folder of their own (`~/afkfleet-agent`, as in [Installing](#installing)'s steps 1–3), put `ca.crt` beside them, and give it to the agent's user once, as root (the agent refuses a CA file others can read). Success: no output, and `ls -n ca.crt` shows `-rw-------` and `65532 65532`.

```sh
sudo chown 65532:65532 ca.crt
sudo chmod 600 ca.crt
```

That folder's `.env` holds the agent's own lines:

```ini
COMPOSE_FILE=compose.agent.yaml
AFKFLEET_AGENT__NAME=agent-2
AFKFLEET_AGENT__CONTROL_PLANE__URL=https://fleet.example.com:7443
AFKFLEET_CA_CERT_FILE=./ca.crt
```

**Enroll it** with a token from the server's host, piped from there, so the bundle exists only in the pipe: it's single-use and expires in 15 minutes. Success: `enrolled as agent <its ID> (agent-2)`, then when its certificate expires. Exit 3 means the server enrolled an agent this host didn't store: disable it on the server's host ([Incident response](#incident-response)) and enroll again with a new token.

> **Not run by afkfleet's tests:** it crosses two hosts over your SSH login; the same token-to-enroll pipe runs in one host's tests.
```sh
ssh <you>@<server host> 'cd ~/afkfleet && docker compose exec -T server /usr/local/bin/afkfleet-server agent create-enrollment-token --config /etc/afkfleet/server.toml' | docker compose run --rm -T --no-deps agent enroll --config /etc/afkfleet/agent.toml
```

Then start it. Success: healthy, and **Admin › Agents** in the app shows it online.

```sh
docker compose up --detach --wait
```

**Updating it,** after the server's host ([Updating](#updating)): the same two commands, in the agent's folder. There `update` takes no backup (the server's host keeps the database): it refuses while a fetch didn't finish or the running agent is newer than the folder's release, pulls the agent's new image and starts it. Success: `ok: this folder holds release X.Y.Z's files`, then `ok: the agent is updated`, and **Admin › Agents** shows it online again.

```sh
sh setup.sh fetch X.Y.Z
sh setup.sh update
```

## An agent next to a local Minecraft server

The agent's bots dial public addresses, never a private network the agent doesn't list. For a Minecraft server in a container on this host, list its network and let the agent join it:

1. Find that network's subnet, and list exactly it, the narrowest, in `.env`: every network listed opens to every Manage holder of a bot on this agent (the threat model's accepted risk). At most 32 networks, each inside a private range. Success: one subnet in CIDR form, the address and its prefix length, which goes into the list.
   > **Not run by afkfleet's tests:** they need a Minecraft server's network on this host.
   ```sh
   docker network inspect --format '{{range .IPAM.Config}}{{.Subnet}} {{end}}' <its network>
   ```
   ```ini
   AFKFLEET_AGENT__CONTROL_PLANE__PRIVATE_TARGETS=["<its subnet>"]
   ```
2. Let the agent join that network in a `compose.override.yaml` beside `.env`, and add `:compose.override.yaml` to the end of `COMPOSE_FILE`. Success: `COMPOSE_FILE` ends with `:compose.override.yaml`, and the file holds exactly these lines with your network's name:
   ```yaml
   services:
     agent:
       networks: [fleet, minecraft]
   networks:
     minecraft:
       name: <its network>
       external: true
   ```
3. Apply it. Success: the agent healthy; a bot pointed at the server's address comes online. A bot whose last disconnect is `connect_failed` with `blocked` points at an address its agent refuses: the network isn't listed, or another subnet.
   > **Not run by afkfleet's tests:** they need a Minecraft server's network on this host.
   ```sh
   docker compose up --detach --wait agent
   ```

## Agents' certificates

An agent's certificate lasts 60 days, and the agent renews it by itself: once 40 days have passed, it asks the server for the next one over its open connection, stores it in place of the old one on its data volume, and connects again with it. Its bots stay online; the server's log says "an agent's certificate was renewed", the agent's "the agent's certificate was renewed", and the audit log holds an `agent.cert_renew` entry. An agent that was off at that moment renews at its next connection, as long as its certificate is still valid. Nothing is needed from you.

**When one doesn't renew,** it shows before it ends:
- **In the app,** under **Admin › Agents**: "Expires in N days. It renews once connected on 0.1.2 or later." in the last 14 days.
- **In the server's log,** once a day in those 14 days: "an agent's certificate expires soon and wasn't renewed", with the agent's name and the days left.
- **In the agent's log,** once a day: "this agent's certificate ends soon and isn't renewed yet". "the server doesn't renew certificates yet" means the server is older than 0.1.2: update it. "the certificate's renewal failed" names a `cause`: `store` means the agent can't write its data volume.
- **In the metrics:** [Metrics](#metrics).

It didn't renew because the agent is older than 0.1.2, the server is, or the agent hasn't been connected since day 40. Update both ([Updating](#updating)) and start the agent: it renews at its first connection.

**Once it has ended,** the agent can't connect and exits; the app shows it as Expired, and the server's log says "an agent's certificate has expired" once a day. Disable it, release its bots and enroll its host again ([When a service won't start or keeps restarting](#when-a-service-wont-start-or-keeps-restarting)).

**After restoring a backup,** an agent that renewed its certificate since that backup was taken is unknown to the restored server: the server logs "a certificate the CA signed but the server doesn't know was refused", and the agent stops. Disable it and enroll it again.

## Renewing the server certificate

The server's certificate, which agents check, lasts 365 days; after that every agent fails to connect. It isn't renewed by itself. In its last 30 days the server's log says "the server certificate expires soon" at every start and once a day ([Metrics](#metrics) has its end too). Renew it before (once a year, or after changing `AFKFLEET_GRPC_NAMES`): it stops the server, moves the old pair aside, issues a new one from the same CA for `server` and `AFKFLEET_GRPC_NAMES`' names, and starts afkfleet; if the new one fails, it puts the old one back. The CA stays, so no agent enrolls again; their streams end at the stop and come back. Success: `ok: the server's certificate is new, from the same CA`, then the `forget-aside` command for the old pair, once the agents are back online.

```sh
sh setup.sh renew-cert
sh setup.sh forget-aside YYYYMMDDTHHMMSSZ
```

## Rotating the vault key

A rotation seals every secret again under a new vault key, with the server stopped, for when a key may have leaked or a host was compromised. Each step one command, with `.env` edits between them:

1. **A backup** with the old key, beside the running server. Success: the new backup's path, `/backups/afkfleet-backup-….db`.
   ```sh
   docker compose exec -T server /usr/local/bin/afkfleet-server backup --config /etc/afkfleet/server.toml
   ```
2. **The new key's file,** named in `.env` first, then made inside the server's image (never printed). Success: `created /keys/vault-key-2`.
   ```ini
   AFKFLEET_SERVER__VAULT__MASTER_KEY_FILES__2=/keys/vault-key-2
   ```
   ```sh
   docker compose run --rm setup vault create-key --config /etc/afkfleet/server.toml --id 2
   ```
3. **The new key active,** only now (a server recreated before the file exists would refuse to start). Nothing runs yet: the server still uses key 1.
   ```ini
   AFKFLEET_SERVER__VAULT__ACTIVE_KEY_ID=2
   ```
4. **The secrets sealed again,** with the server stopped, then the status: success is key 2 sealing everything, key 1 nothing.
   ```sh
   docker compose stop agent server
   docker compose run --rm maintenance vault rotate-key --config /etc/afkfleet/server.toml
   docker compose run --rm maintenance vault status --config /etc/afkfleet/server.toml
   ```
5. **Start,** then **a new keys' copy:** the old one lacks key 2. Success: every service healthy, then `ok: the keys' copy is in …` naming `keys/vault-key-2`; move it off the host as [The keys' copy](#the-keys-copy) says.
   ```sh
   docker compose up --detach --wait
   sudo sh setup.sh keys-backup
   ```

Key 1 stays configured and on the volume (`prod/server.toml` names it, and `.env` can't remove a key), which is harmless: nothing is sealed with it any more. Keep the old keys' copy offline as long as a backup from before the rotation exists: those backups are sealed with key 1.

- **A backup from before the rotation** restores as any other (key 1 is still here), but its secrets come back sealed with key 1: with the server stopped, run step 4's three commands again, then start.
- **On a new host** whose keys' copy predates the rotation, `restore` refuses a newer backup at its vault check (it needs key 2): bring the newer keys' copy instead.
- **Every username's lockout streak** starts again with a new active key, since the lockout's key derives from it.

## After a crash or a full disk

afkfleet needs no repair after either. To be sure of the database, ask SQLite itself: the check reads every page and changes nothing, beside the running server. Success: `the database passes SQLite's integrity check`.

```sh
docker compose exec server /usr/local/bin/afkfleet-server database check --config /etc/afkfleet/server.toml
```

- **With the server stopped,** the same through the `maintenance` service:
  ```sh
  docker compose run --rm maintenance database check --config /etc/afkfleet/server.toml
  ```
- **"the database is damaged"** (exit 3), with SQLite's findings below it: stop afkfleet and restore the newest backup ([Restoring a backup](#restoring-a-backup)). The findings name tables, pages and row numbers, never a row's content.
- **While the disk is full,** the app still shows everything, and whatever would change something fails with the server's generic error and a request ID, which the server's log names at `error`. The bots stay online. Retention and the backups fail, and say so in their metrics: `afkfleet_retention_runs_total` with `outcome="failed"`, and `afkfleet_backup_failures_total` ([Metrics](#metrics)). Free some room, and everything goes on by itself: nothing needs a restart or a repair. The log then says once, at `warn`, "the database's write connection was replaced"; the schedule tries a failed backup again within the hour.
- **After a kill** (the host lost power, the kernel ran out of memory, a container was killed): start afkfleet as usual. A backup that was being written is left as its dot file ending in `.partial`, which never counts as a backup and is removed a day later. An agent that was renewing its certificate comes back on its old one or its new one.

## When a service won't start or keeps restarting

The first shows each service's state, the second a service's last lines, which say why:

```sh
docker compose ps
docker compose logs --tail 50 agent
```

- **The agent shows `Restarting (5)`:** the server refused it for good (its certificate unknown, revoked or expired, the agent disabled, or its name not the enrolled one). It loops at Docker's backoff, at most once a minute. Stop it, read `refusal` in its log, fix it (disable it on the server's host and enroll it again, or fix its name), then start it.
  ```sh
  docker compose stop agent
  ```
- **The agent exits 1 at the start:** its config or its identity's files (its key, its certificate, the CA): the log line names the file and what's wrong.
- **An agent whose certificate expired** enrolls again: disable it first, which frees its name, and release its bots ([Incident response](#incident-response) has both commands). It expires only if it never renewed ([Agents' certificates](#agents-certificates)).
- **The server exits 1 at the start:** its config, the vault's keys, the PKI, an address or the database, named in the log. Exit 4: it, or the reconciler placing the bots, ended unasked; the log before it says why.
- **The server exits 1 with "the database /data/afkfleet.db doesn't exist, and this command never creates one":** its data volume isn't the one it ran on: a changed `COMPOSE_PROJECT_NAME`, a removed volume, or a new host without a restore. The server never creates a database, since an empty one would run as a fleet that knows no user and refuses every agent. Don't run `migrate` to get past it: that makes exactly that empty database. If `.env` changed, put its project name back; otherwise restore the newest backup ([Restoring a backup](#restoring-a-backup)).
- **The server's certificate expired** (after 365 days, every agent fails to connect): [Renewing the server certificate](#renewing-the-server-certificate).

## Bots that don't come online

- **`Failed` with `session_denied`:** the server refused the bot's Minecraft session for good (the account needs linking again, or Microsoft refused it): the server's log line "a session request was denied" names the reason. Fix the account in the app (link it again), then Reset the bot.
- **"a granted session expires within the connect timeout"** on an agent: its clock or the server's is off by minutes ([Time](#time)).
- **"session-token refreshes were still running…"** at a shutdown, then `reauth_required`: a rotated refresh token was lost; link the account again.
- **Backing off while the minute's summary shows `fresh_sessions` refusals:** the bot asked for more fresh sessions than its hourly limit allows.
- **"the server didn't confirm a respawn; retrying"** at `warn`: the Minecraft server ignored a respawn request for 5 s; twelve in a row end the session `respawn_failed`, and the bot joins again.
- **"azalea wrote lines the log holds back"** at `info`: azalea, the agent's Minecraft client, had something to say, and the agent's log keeps only where (`place`, `place_level`, `place_line`) and how often (`count`), at most once a minute for each place. Nothing to do about it: what a bot meets is in the agent's own lines, a refused connection or a kick among them. azalea's own lines can carry a server's text, a kick's text and the bot's own chat or command, of any length, so they're written only where the filter names their target: for a bug report, set the agent's `[log] filter` to `info,azalea_client=warn`, or to the target the line named, as a line in `.env` ([Settings](#settings) says how a config key is written there), apply it, and take it out again once you have the lines. The agent warns at its start while such a directive is there. Read the lines before you share them.
- **A bot on a scripted mode that waits for an agent** while agents are online: none of them runs scripts yet. Update the agents (see [Updating](#updating)).
- **`connect_failed` with `blocked`:** the bot points at an address its agent refuses ([An agent next to a local Minecraft server](#an-agent-next-to-a-local-minecraft-server)).
- **`Failed` with `wrong_version`** ("Server runs another Minecraft version" in the app, and "the bot failed; Reset connects it again" at `error` in its agent's log): the Minecraft server refused the bot's Minecraft version at login. An agent speaks exactly one, its release's: every release up to 0.3.0 speaks 26.1, and every release since (0.4.1, 0.5.0, 0.5.1) 26.4.1. So an agent of 0.3.0 is refused by a server on 26.4.1, and a newer agent by a server on 26.1. Bring the two together: update the agents ([Updating](#updating)), or run the Minecraft server on the agents' version, or give it a translation plugin (ViaVersion, with ViaBackwards for older clients). Then Reset each such bot: `Failed` stays until a Reset, on whichever agent the bot runs. A server behind a proxy may refuse with a text of its own rather than vanilla's: then the kick reads as transient, and the bot backs off and tries again rather than failing ([Bots on a server behind a proxy](#bots-on-a-server-behind-a-proxy) says which kicks are read there); the Minecraft server's or the proxy's log names the version it wants.
- **`Failed` with `connection_hung`** ("Stopped responding several times within an hour" in the app): the bot's session hung three times within an hour, and the bot stays stopped until you reset it ([ADR-0069](adr/0069-a-bot-whose-session-keeps-hanging-stops.md)). A server that's down or silent never leads to this, and a host that stood still for a while doesn't either; a host that gives the agent no processor time for half a minute at a stretch, again and again, can. The count holds across an agent's restart; a Reset or a Start begins it anew.
- **`Failed` with `kicked`, a Bedrock bot alone** ("Kicked by the server: Reset to try again" in the app; [ADR-0082](adr/0082-how-a-bedrock-bots-session-ends.md)): unlike a Java bot it never comes back from a kick by itself, so find out why before you reset it. **Last disconnect** shows the kick's text. Where the server sent the bot to another address, the Owner and Admins see that address there, and everyone else a kick without a text. A server that said it was shutting down gets its bot back by itself, in three tries 5 minutes apart; after the third the bot stays stopped.
- **`Failed` with `server_bans_translators`** ("This server is known to ban accounts that play the way a Bedrock bot does, so the bot didn't join." in the app): the translator knows the server as one that bans such accounts. The bot was never there, and a Reset ends the same way.
- **`connect_failed` with `translator_unavailable`** ("Couldn't connect: the translator on the bot's machine isn't ready." in the app): the translator beside a Bedrock bot's agent gave no answer, or it's from another release than the agent. The agent's log says which. The bot goes on trying.

### Bots on a server behind a proxy

Many networks put a proxy in front of their Minecraft servers, most often Velocity. It passes a server's kick on with a sentence of its own in front: "You were kicked from lobby: You are banned from this server".

- **What a bot reads there** ([ADR-0066](adr/0066-a-kick-in-a-proxys-words.md)): behind Velocity with its own texts, and behind Gate, what the server said, as without a proxy. A ban, an IP ban or the whitelist stops the bot, and it rests as Failed until you Reset it. A second login with the bot's account that the *server* sees (through another proxy of the same network) pauses it. Up to 0.5.0 all of these read as a passing fault, and the bot kept coming back.
- **Two networks where that isn't so:**
  - **Several proxies linked by a plugin** (ValioBungee, once RedisBungee). By default the plugin itself puts the older session off, in words: "You logged in from another location!". The bot reads a passing fault, comes back, and the plugin then puts *you* off. Put exactly that text, with its exclamation mark, on the list of conflict texts (below) before you play on such a network.
  - **A Velocity whose owner rewrote its kick sentence with one part in another colour.** The server's key can then sit too deep to be read, and every kick is a passing fault as before. A second login can go on the list of conflict texts, as the whole message; a ban can't, and a banned bot goes on trying until you stop it.
- **Behind BungeeCord and Waterfall** the same holds for a bot that is on. A login the server refuses ("Kicked whilst connecting to lobby: …") arrives as words alone, so a bot that was banned or taken off the whitelist while it was off goes on trying. Stop it, or have it let in.
- **You can't get in with the bot's account while the bot is on.** Such a proxy turns the second login away ("You are already connected to this proxy!"; Gate says "… to this server!"), and the bot hears nothing of it. Stop the bot first, then log in. The exception is a proxy set to put the older session off (Velocity's `kick-existing-players`, with real accounts only, and Gate's setting like it): there your login puts the bot off with Minecraft's own message, and it pauses. **And stop the bot before you play even if it's off the server:** a bot that keeps trying while you play gets in the moment your connection drops, and then you are the one turned away.
- **When to use conflict texts there** (**Minecraft servers** in the app, for Admins and the Owner; `conflict_texts` for a standalone agent's bot): when the network puts the *bot* off for your login with words of its own. Copy that message from the bot's **Last disconnect**. "You were kicked from lobby: You logged in from another location" needs no entry any more; one you already have does no harm.
- **Think twice about "You are already connected to this proxy!".** Listed, it keeps a bot that starts while you play from trying again and again. But after a dropped connection the proxy can still hold the bot's own old session for a while. The bot's next try then gets this very message, and it pauses for someone who isn't there, until you Resume it.
- **A network with a second server to fall back on** sends no kick: it moves the bot there and says why in chat. The bot stays Online, standing somewhere else.

## Incident response

**People:** in the app, as an Admin or the Owner: disable a user (every session of theirs ends at once), revoke their grants, or end a session from their sessions list. A refresh-token reuse ([Metrics](#metrics)) already ended the session it hit; the audit log's `security.refresh_token_reuse` entry says whose: have them change their password.

**Agents,** on the server's host beside the running server (with the server stopped, `run --rm maintenance` in place of `exec server`): list them, disable a lost or stolen one for good (its certificates are revoked, its stream ends within 10 s), and once its host and its bots are stopped, release its bots, which the server places on other agents within 30 s. Nothing moves them by time.

```sh
docker compose exec server /usr/local/bin/afkfleet-server agent list --config /etc/afkfleet/server.toml
docker compose exec server /usr/local/bin/afkfleet-server agent disable --config /etc/afkfleet/server.toml --id <its id>
docker compose exec server /usr/local/bin/afkfleet-server agent release --config /etc/afkfleet/server.toml --id <its id>
```

After an agent was compromised, every account whose bot it held counts as exposed for as long as the last thing it was given works. That's counted from the bot's last `bot.unassign`, `bot.detach` or `agent.disable`; the server's "a session was granted" lines narrow it where they're kept.

- **A Java account's session** works for about 24 hours.
- **A Bedrock account's login** works until its token ends, **30 days at most**: its line (`kind` is `bedrock`) has the service's word for it in `expires_at`. Count 30 days where the lines are gone, or to be sure.

Link those accounts again (their Microsoft tokens rotate). Nothing ends what the agent already has, a new link neither: it works until its time is up.

**All public dialling off** at once (U10): set it to `false` in `.env`, then recreate the agent. Its bots then dial no public Minecraft server until you set it back. Success: compose says the agent is `Recreated`, then `Started`; a bot pointed at a public server then ends with `connect_failed` and `blocked`.

```ini
AFKFLEET_AGENT__CONTROL_PLANE__PUBLIC_TARGETS=false
```

```sh
docker compose up --detach agent
```

**A compromised host:** stop afkfleet, then rebuild elsewhere from a backup and the keys' copy ([On a new host](#on-a-new-host)), rotate the vault key there ([Rotating the vault key](#rotating-the-vault-key)), and have every user change their password and replace their authenticator. Success: every container `Stopped`.

```sh
docker compose stop
```

## Uninstalling

Removes everything afkfleet added ([What afkfleet adds to a host](#what-afkfleet-adds-to-a-host)) and nothing else; never Docker's `system prune`, which would touch the host's other projects. **First make sure you have what you want to keep:** the backups and the keys' copy, off the host.

The project, by its label: its containers, networks and volumes (the database, the keys, the CA, the agent's identity: gone for good). Then the SFTP account. Success: compose says `Removed` for each container, network and volume, then `ok: the account, its key and the drop-in are gone; the backups' folders stay`.

```sh
docker compose down --volumes --remove-orphans
sudo sh host/sftp-backups.sh uninstall
```

Then the server's and the agent's images, still from the folder: they were pulled by digest, so they carry no tag, and each goes by the digest reference `RELEASE` names. Success: for each, an `Untagged:` line with its `…@sha256:` reference, then `Deleted:` lines.

```sh
docker image rm "$(sed -n 's/^server_image=\([^:@]*\):[^@]*@/\1@/p' RELEASE)" "$(sed -n 's/^agent_image=\([^:@]*\):[^@]*@/\1@/p' RELEASE)"
```

And the translator's, if you ever turned it on. Success: the same for it; "No such image" means that it was never pulled.

```sh
docker image rm "$(sed -n 's/^translator_image=\([^:@]*\):[^@]*@/\1@/p' RELEASE)"
```

Then the folders, the keys' copies under `/root` (each by its name) and the dynamic-DNS update if you made one. Success: no output.

> **Not run by afkfleet's tests:** they delete the host's backups, folders and keys' copies.
```sh
cd ~
rm -r ~/afkfleet
sudo rm -r /srv/afkfleet-backups
sudo rm -r /root/afkfleet-keys-YYYYMMDDTHHMMSSZ
sudo systemctl disable --now afkfleet-dns.timer
sudo rm /etc/systemd/system/afkfleet-dns.service /etc/systemd/system/afkfleet-dns.timer
sudo rm -r /etc/afkfleet-dns
```

Close the firewall openings you made ([The firewall](#the-firewall)).
