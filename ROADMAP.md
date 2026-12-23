# Roadmap

Where Ágora is and what comes next. Only what is under "Done" exists; everything else is a plan. How Ágora compares with the products it measures itself against, capability by capability and graded 0 to 6, is in [docs/parity.md](docs/parity.md).

## Done: first release (0.1.0)

- Server: accounts, sessions, workspaces with roles and invitations, public and private channels,
  direct messages, threads, reactions, mentions, edits and deletions, unread markers, search,
  real time over an authenticated WebSocket, limits. SQLite with migrations.
- Desktop app for Linux, macOS and Windows: the whole flow above in three panes, NDL, light, dark
  and high-contrast themes, Spanish and English, sessions kept between launches.
- End-to-end encryption of every channel and direct message with MLS (RFC 9420) through OpenMLS:
  per-device keys, the server keeps only ciphertext and the order, local search, device lists
  with fingerprints. Tests against a real server check that no text reaches the database.
- End-to-end tests of the MVP against a real server (two people, restarts, isolation, private
  channels, retries, invalid sessions).
- Packages for every release, built and started on clean systems by CI: AppImage, .deb, .rpm and
  a tarball for Linux, a universal DMG and a server zip for macOS, a portable zip for Windows.
  The Linux server ships on its own too (tarball with `install.sh`, `.deb`, `.rpm`), with a systemd
  service, its user and its configuration. Merging a version bump with its notes releases it.

## Done in 0.2.0

- Two-step verification (TOTP with recovery codes) and a security dialog with the account's
  devices; signing out and back in on the same computer keeps the same device and its history.
- Sent, delivered and read ticks, with who has read a message.
- Files of any kind, encrypted on the device with their own key (100 MB by default, stored in the
  database for now), sent by picking or dropping them.
- Sharing earlier messages with people who joined a conversation later, by choice of a member.
- Integrations: other apps (Hito, or any signed webhook) post notices to a channel, added by
  admins from the channel's details.
- The Linux global menu over D-Bus: Ágora's commands in the top bar of desktops that show one.
- Voice and video calls in a channel or a direct message, up to 12 people: microphone, speaker
  and camera on the device, sealed end to end with a key from the conversation's MLS group, relayed
  by a server that cannot open the frames. Tested on loopback and without real hardware; audio and
  video devices still need testing on macOS and Windows.

## Done in 0.5.0

- Quick switcher (Ctrl+K and the main menu): channels, direct messages and people by typing a few
  letters, with unread counts and a "Join" entry for channels you are not in yet.
- `@` completion in the composer, and an emoji picker in the composer and in reactions.

## Done in 0.6.0

- Pinned messages per channel (up to 50) and saved ("later") messages per person (up to 500). The
  server stores ids only; each device decrypts the text.
- Workspace administration in the app: rename, change roles, remove people, leave, and archive or
  bring back channels.
- Account settings: display name, sign out other sessions, delete account.
- Video calls can fill the whole screen.

## Done in 0.7.0

- A calmer interface: the channel opens with its name and a short introduction, earlier messages
  this device cannot read fold into one notice instead of a wall of padlocks, the composer's emoji
  button is an NDL icon aligned with the field, and the Details panel groups the channel, its
  actions, its people and the encryption (devices listed by person, fingerprints one click away).

## Done in 0.8.0

- Scrolling that stays put: sending a message follows you to the newest one, loading earlier
  messages keeps what you were reading in place, and a "Jump to latest" button (with a count of new
  messages) shows while you read further up. Every side panel keeps its own scroll position.

## Done in 0.8.1

- Lists and side bars stop at their ends: a trackpad no longer stretches them past the top or bottom.

## Done in 0.9.0

- Image previews in messages: a PNG, JPEG, GIF or WebP up to 12 MB shows as a thumbnail in the
  message once the device has fetched and decrypted it, with its name and size under it; a click
  saves the original. The bytes are decoded with hard limits on dimensions and memory, off the
  window thread, and anything that cannot be decoded stays a file card.

## Done in 0.15.0

- Profiles: picture, banner, title, about, colour, custom status that can clear itself, and do not
  disturb.
- Voice messages: record, pause, discard or send; a waveform to seek in, and 1×, 1.5× and 2× that
  keep the pitch. They are encrypted like any file.
- Polls, quoting, forwarding and copying a message.
- Notifications per conversation: everything, mentions only, or nothing.

## Done (next release)

- Nodalia's own icon set in every button and list, and a redrawn app icon.

## Next: usable by a small team

- Call polish: screen sharing, noise suppression, echo cancellation, a better video codec than JPEG
  and a ringing signal for direct messages.
- A Windows installer (MSI) and the app's own icon on `agora.exe`.
- A container image for the server, and server packages for ARM (Raspberry Pi).
- Unread indicators on the app icon. Linux, macOS and Windows have an opt-in generic notification for
  live messages; the macOS and Windows ones are checked by tests on those systems' build machines,
  and nobody has yet watched them appear on a real desktop.
- Files stored outside the database.

## Later

- PostgreSQL as a second storage backend (the storage crate keeps SQL in one place for this).
- A web client from the same Rust code (WebAssembly), and mobile apps.
- Single sign-on, and a server-wide requirement for two-step verification.
- Verified identities for end-to-end encryption (cross-signed devices, a safety number per
  person), so a server cannot add a device unnoticed; reading old messages on a new device by
  handing keys over from another of one's own devices; reactions encrypted too.
- An independent review of how Ágora uses MLS.
- Federation between servers.
