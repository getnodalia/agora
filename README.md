<div align="center">
  <a href="https://getnodalia.com">
    <img src="https://raw.githubusercontent.com/danielmigueltejedor/nodalia-web/main/assets/brand/nodalia-wordmark-badge.svg" width="150" alt="Nodalia">
  </a>
  <br><br>
  <img src="assets/icons/hicolor/512x512/apps/dev.danielmiguelt.Agora.png" width="192" alt="Ágora">
  <h1>Ágora</h1>
  <p><strong>The self-hosted, end-to-end encrypted team chat of the Nodalia suite.</strong></p>

  <p>
    <a href="https://github.com/getnodalia/agora/releases/latest"><img src="https://img.shields.io/github/v/release/getnodalia/agora?label=version&color=0F7C80&include_prereleases" alt="Latest version"></a>
    <img src="https://img.shields.io/badge/status-early-orange" alt="Early">
    <img src="https://img.shields.io/badge/Rust-native-dea584?logo=rust&logoColor=black" alt="Native Rust">
    <img src="https://img.shields.io/badge/encryption-MLS%20(RFC%209420)-0F7C80" alt="End-to-end encrypted with MLS">
    <img src="https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-2ea44f" alt="MIT OR Apache-2.0">
  </p>

  <p>
    <a href="https://getnodalia.com/agora">Website</a> ·
    <a href="#screenshots">Screenshots</a> ·
    <a href="#features">Features</a> ·
    <a href="#download">Download</a> ·
    <a href="#build-it">Build</a> ·
    <a href="#security">Security</a> ·
    <a href="#license-and-credits">License</a>
  </p>
</div>

<p align="center">
  <img src="docs/screenshots/two-clients.png" width="100%" alt="Two Ágora clients side by side in the dark theme: a message, a reaction and a thread arrive in real time">
  <br><sub>Two people in <code>#general</code>: a message, a reaction and a thread arrive in the other window at once.</sub>
</p>

---

## Overview

**Ágora** is the team chat of [Nodalia](https://getnodalia.com): workspaces, public and private
channels, direct messages, threads, reactions, mentions, unread markers and search, on a server
you run yourself. The server is one Rust binary with a SQLite file and needs no outside service.
The desktop app is native (egui, no Electron, no Chromium, no web view) for Linux, macOS and
Windows, and wears Nodalia Design: rounded islands on the window colour, a hamburger menu, and
the suite's own window controls on Linux (macOS and Windows keep their native ones). It is part of
Nodalia **Enterprise**, the suite of tools for companies, with Hito.

Every channel and direct message is **end-to-end encrypted** with MLS (RFC 9420): the server
stores only ciphertext.

> [!IMPORTANT]
> **Ágora is at an early stage (0.2).** Everything under [Features](#features) is implemented and
> tested against a real server, but the protocol may still change before 1.0. The server still
> sees who talks to whom and when; [docs/security.md](docs/security.md) says what the encryption
> protects and what it does not. Use TLS for any server outside your own computer.

## Screenshots

<table>
  <tr>
    <td width="50%"><img src="docs/screenshots/light.png" alt="Ágora in its light theme, with a channel, its details and its people"></td>
    <td width="50%"><img src="docs/screenshots/encrypted.png" alt="Two clients in an end-to-end encrypted channel; the details panel lists the devices that can read it with their fingerprints"></td>
  </tr>
  <tr>
    <td><sub><b>Light theme</b>: the same islands in light; the theme is chosen in Preferences.</sub></td>
    <td><sub><b>End-to-end encryption</b>: the details panel lists the devices that can read a conversation, with fingerprints to compare in person.</sub></td>
  </tr>
  <tr>
    <td colspan="2"><img src="docs/screenshots/files-and-shared-history.png" alt="Someone who joined later reads earlier messages a member shared, and saves an encrypted file"><br><sub><b>Files and shared history</b>: files travel encrypted, and a member can share earlier messages with someone who joined later.</sub></td>
  </tr>
  <tr>
    <td colspan="2"><img src="docs/screenshots/image-previews.png" alt="A picture sent to a channel shows as a preview in the message, with its name, size and caption"><br><sub><b>Image previews</b>: a picture is decrypted on your device and drawn in the message; a click saves the original.</sub></td>
  </tr>
  <tr>
    <td colspan="2"><img src="docs/screenshots/voice-message.png" alt="A voice message playing in a direct conversation, beside the other person's profile with their picture, banner and status"><br><sub><b>Voice messages and profiles</b>: record from the composer, listen in the conversation; each person has a picture, a banner and a status.</sub></td>
  </tr>
  <tr>
    <td width="50%"><img src="docs/screenshots/profile.png" alt="The Your profile window with picture, banner, name, title, about, colour and status"></td>
    <td width="50%"><img src="docs/screenshots/poll.png" alt="A poll with three answers and their votes in a channel"></td>
  </tr>
  <tr>
    <td><sub><b>Your profile</b>: picture, banner, what you do, a colour, a status and do not disturb.</sub></td>
    <td><sub><b>Polls</b>: ask the channel, with one or several choices.</sub></td>
  </tr>
  <tr>
    <td width="50%"><img src="docs/screenshots/quick-switcher.png" alt="The quick switcher open over a channel, listing channels with their unread counts, direct messages and people"></td>
    <td width="50%"><img src="docs/screenshots/mentions.png" alt="Typing @ma in the composer offers Marta Iglesias to complete the mention"></td>
  </tr>
  <tr>
    <td><sub><b>Quick switcher</b>: Ctrl+K jumps to a channel, a conversation or a person by typing a few letters.</sub></td>
    <td><sub><b>Mentions</b>: typing <code>@</code> offers the people of the workspace; Up and Down choose, Enter or Tab complete.</sub></td>
  </tr>
  <tr>
    <td width="50%"><img src="docs/screenshots/pins.png" alt="The pinned messages of a channel in the side panel, with the pin and bookmark buttons in the channel header"></td>
    <td width="50%"><img src="docs/screenshots/workspace-admin.png" alt="The Manage this workspace window with the workspace name and each person's role"></td>
  </tr>
  <tr>
    <td><sub><b>Pinned messages</b>: pin what the channel should not lose; saved messages sit behind the bookmark.</sub></td>
    <td><sub><b>Administration</b>: rename the workspace, change roles and remove people from the app.</sub></td>
  </tr>
  <tr>
    <td colspan="2"><img src="docs/screenshots/integrations.png" alt="Notices from a Hito project between the messages of a channel, marked as not end-to-end encrypted"><br><sub><b>Integrations</b>: a Hito project posts its milestones and finished tasks to the team's channel.</sub></td>
  </tr>
  <tr>
    <td colspan="2"><img src="docs/screenshots/new-device.png" alt="A laptop signed in later: what was said before it joined stays encrypted, what follows it reads"><br><sub><b>A new device</b>: what was said before it joined stays encrypted, what follows it reads.</sub></td>
  </tr>
</table>

## Features

- **Accounts**: registration (open, by invitation or closed), sign-in, sign-out, sessions that
  expire, "keep me signed in" on the desktop.
- **Workspaces**: create, invite people with single- or multi-use codes that expire, join with a
  code, roles (owner, admin, member, guest). Workspaces are isolated from each other.
- **Channels**: public and private, topics, join and leave, archived channels are read-only.
- **Direct messages** between two people of a workspace.
- **Profiles**: your picture, a banner, what you do, a few lines about you and a colour, a custom
  status that can clear itself, and do not disturb. A click on a person opens their profile. The
  server can read profiles, unlike messages.
- **Voice messages**: record from the composer, pause, discard or send. They play in the
  conversation with a waveform to jump in and at 1×, 1.5× or 2× without changing the voice's pitch,
  encrypted like any other file.
- **Polls** with one or several choices, and **quote, forward or copy** any message.
- **Notifications per conversation**: everything, mentions only or nothing.
- **Messages**: sent once even when the client retries (idempotent with a client nonce), edited,
  deleted, with reactions, `@mentions`, threads, and a small Markdown subset (bold, italic,
  strike, code, code blocks, quotes, links). Nothing is ever rendered as HTML.
- **End-to-end encryption** of every channel and direct message with MLS (RFC 9420, through
  OpenMLS): the server keeps only ciphertext. Each device has its own keys and reads from when it
  was added; the details panel lists the devices that can read a conversation with their
  fingerprints.
- **Files of any kind**, encrypted on your device before they leave it: attach them or drop them
  on the window, and save them from the message. Pictures show as a preview in the conversation.
  The server keeps bytes it cannot open.
- **Earlier messages for newcomers**: someone who joins later cannot read what came before, so a
  member can choose to share the newest messages with everyone in the conversation now.
- **Sent, delivered and read** ticks on your messages, with who has read them.
- **Integrations**: a Hito project, a build server or any script can post notices to a channel
  through a signed address an admin adds. Notices are readable by the server and say so.
- **Calls**: talk and show your camera in a channel or a direct message (up to 12 people). Audio
  and video are sealed on your device with a key from the conversation's MLS group, so the server
  relays frames it cannot open.
- **Two-step verification** with an authenticator app and recovery codes, and the devices signed
  in to your account, which stay the same device when you sign out and back in.
- **Real time** over an authenticated WebSocket: new messages, edits, reactions, typing, presence,
  read markers across your devices; the client reconnects with backoff and catches up.
- **Quick switcher** (Ctrl+K): jump to any channel, direct message or person by typing a few
  letters of the name; channels you have not joined are offered with "Join".
- **`@` completion** in the composer: the people of the workspace whose username or name starts
  with what you typed, chosen with the keyboard or the mouse.
- **Emoji picker** in the composer and in reactions, in groups, besides the quick reactions.
- **Pinned and saved messages**: pin up to 50 per channel for everyone, and save your own for
  later across channels. The server keeps only the ids; the text stays encrypted.
- **Administration in the app**: rename a workspace, change roles, remove people, archive channels,
  change your name, sign out other sessions or delete your account.
- **Full screen video calls**, with every picture as large as the screen allows.
- **Unread counts and mentions** per channel and workspace, with a "New messages" line.
- **Search** in the messages you can read, on your own device.
- **Desktop app**: three panes (workspaces and channels, the conversation, a details/thread/search
  panel), light, dark and high-contrast themes, reduced motion, keyboard shortcuts, 30 languages,
  NDL window controls on Linux and native ones on macOS and Windows.

Not yet: screen sharing, a web client,
mobile apps, PostgreSQL, federation, verified device identities. See [ROADMAP.md](ROADMAP.md).

## Download

Every release is on the [releases page](https://github.com/getnodalia/agora/releases/latest) and
on [getnodalia.com/agora](https://getnodalia.com/agora):

| System | Files |
|---|---|
| Linux, the app | `agora-<version>-linux-x86_64.AppImage`, `.deb`, `.rpm` or `.tar.gz` |
| Linux, the server | `agora-server-<version>-linux-x86_64.tar.gz` with `install.sh`, or the `agora-server` `.deb` and `.rpm`: the server alone, with its systemd service |
| macOS 11+, Apple Silicon and Intel | `agora-<version>-macos-universal.dmg` (the app), `agora-server-<version>-macos-universal.zip` |
| Windows 10/11 x64 | `agora-<version>-windows-x64.zip`: `agora.exe` and `agora-server.exe`, portable |

The macOS app is signed ad hoc, not with an Apple Developer ID: open it the first time with
right-click > Open. Windows SmartScreen warns the first time the files run ("More info" > "Run
anyway"). Checksums are in `SHA256SUMS`, `SHA256SUMS-macos` and `SHA256SUMS-windows`.

### A server on your own machine

On any Linux with systemd (a Debian or Ubuntu server, a Proxmox container, a small VPS):

```sh
curl -LO https://github.com/getnodalia/agora/releases/latest/download/agora-server-linux-x86_64.tar.gz
tar xzf agora-server-linux-x86_64.tar.gz && cd agora-server-*-linux-x86_64/
sudo ./install.sh
```

It installs the server as the `agora-server` service, listening on `127.0.0.1:7878`. Put a
reverse proxy with TLS in front of it and use its address in the app.
[docs/deployment.md](docs/deployment.md) covers the proxy, Proxmox, backups and upgrades.

## Build it

You need Rust 1.91 or newer. On Linux the desktop app also needs the usual windowing libraries
(Debian/Ubuntu: `sudo apt install libxkbcommon-dev libwayland-dev libgl1-mesa-dev libx11-dev libfontconfig1-dev`).

```sh
# The server, on http://127.0.0.1:7878 with ./agora.db
cargo run --release -p agora-server

# The desktop app (in another terminal)
cargo run --release -p agora-desktop
```

On a fresh server, run `cargo run --release -p agora-server -- init-token` using the same
configuration and database as the running server. Enter the one-use token in the invitation
code field when creating the first account. It expires after 15 minutes. On the sign-in screen,
the server is `localhost:7878`. The account owns the workspaces it creates. Copy
[`agora.example.toml`](agora.example.toml) to set the address, the database, who may register and
the limits, and start the server with `agora-server --config agora.toml`.

### Two people on one computer

Each desktop client keeps its settings and session in its own folder when `AGORA_DESKTOP_DIR`
is set, so two can run side by side:

```sh
cargo run --release -p agora-server                                  # terminal 1
AGORA_DESKTOP_DIR=/tmp/agora-ana  cargo run --release -p agora-desktop  # terminal 2
AGORA_DESKTOP_DIR=/tmp/agora-luis cargo run --release -p agora-desktop  # terminal 3
```

1. In the first window, choose **Create an account** (for example `ana`, with a password of your
   own, at least 10 characters), then **Create a workspace** from the empty screen.
2. Open **Invite people** in the channel header and copy the code.
3. In the second window, create a second account and paste the code in **Invitation code**; or
   create the account first and use **Join a workspace** from the workspace menu.
4. Write in `#general`: the other window shows it at once. Reply in a thread, react, open a direct
   message from **People** in the details panel, close a window and open it again: the history is
   still there. **Log out** is in the main menu (☰).

No password or account is stored in this repository; you choose them when you register.

## Repository

| Path | What |
|---|---|
| `crates/agora-core` | Ids, roles and permissions, limits, validation, the message text format |
| `crates/agora-protocol` | The HTTP and WebSocket contract (versioned under `/api/v1`) |
| `crates/agora-storage` | SQLite storage with migrations (SQLx) |
| `crates/agora-client` | The client library: HTTP calls and the real-time connection |
| `apps/agora-server` | The server (Tokio, Axum) |
| `apps/agora-desktop` | The desktop app (egui, nodalia-theme) |
| `docs/` | [Architecture](docs/architecture.md), [protocol](docs/protocol.md), [security](docs/security.md), [deployment](docs/deployment.md) |

```sh
cargo test --workspace          # unit tests and the end-to-end server tests
cargo clippy --workspace --all-targets -- -D warnings
```

## Security

Passwords are hashed with Argon2id, sessions are random tokens stored only as hashes, every
request and the WebSocket are authenticated, workspaces and private channels are checked on every
read and write, inputs are validated and size- and rate-limited, and queries are parameterised.
The server refuses to listen on a public address without TLS in front of it unless you say so.
[docs/security.md](docs/security.md) has the whole model and its limits, and
[SECURITY.md](SECURITY.md) how to report a vulnerability.

## Contributing

Issues and pull requests are welcome. New contributors and AI agents start with
[`AGENTS.md`](AGENTS.md), then [`docs/`](docs/); what is planned is in [ROADMAP.md](ROADMAP.md),
and what is still moving to Nodalia Design is in [`NODALIA_MIGRATION.md`](NODALIA_MIGRATION.md).
`main` changes only through pull requests, which pass formatting, Clippy and the whole test suite.

## App icon

Alexander Graham Bell, who made the voice travel down a wire and so started the long history of
talking at a distance. The icon is an original drawing by Nodalia;
Preferences offers two more. Sizes and licence are in
[ATTRIBUTION.md](ATTRIBUTION.md).

## The Nodalia suite

Ágora is one of the applications of [Nodalia](https://getnodalia.com)
([GitHub](https://github.com/getnodalia)), an independent software project developed in public
by [Daniel Miguel Tejedor](https://danielmigueltejedor.com). It belongs to the Enterprise suite and shares the Nodalia Design
Language from [nodalia-design](https://github.com/getnodalia/nodalia-design) and Nodalia's
engineering rules from [getnodalia/foundation](https://github.com/getnodalia/foundation).

The [Nodalia Development Fund](https://getnodalia.com/sponsor/) supports maintenance, testing and distribution across the suite. Sponsorship is voluntary.

## License and credits

Ágora is dual-licensed under [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE), at your option.
Every asset keeps its own open licence and is listed with its author, source and licence in
[ATTRIBUTION.md](ATTRIBUTION.md).
