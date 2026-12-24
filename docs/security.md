# Security model

What Ágora protects, how, and what it does not do. Report a vulnerability as
[SECURITY.md](../SECURITY.md) says, never in a public issue.

## End-to-end encryption

Every message in every channel and direct message is encrypted on the sender's device and
decrypted on the readers' devices. The server stores and relays only ciphertext and cannot read
the text, and neither can whoever gets a copy of its database or backups.

- **Protocol**: Messaging Layer Security (MLS, [RFC 9420](https://www.rfc-editor.org/rfc/rfc9420)),
  through the [OpenMLS](https://github.com/openmls/openmls) library (MIT; its HPKE dependency
  `hpke-rs` is MPL-2.0, used unmodified), with one of two ciphersuites chosen when a
  conversation's group is created: the post-quantum hybrid
  `MLS_128_MLKEM768X25519_AES256GCM_SHA384_Ed25519` or the classical
  `MLS_128_DHKEMX25519_AES128GCM_SHA256_Ed25519` (see [Post-quantum cryptography](#post-quantum-cryptography)).
  Nothing in Ágora is a cryptographic algorithm of its own; `crates/agora-e2e` only decides when
  to create, join, add, remove and encrypt.
- **One group per conversation**, one member per device. A device is a session: signing in on a
  laptop adds a new device with its own keys, and logging out removes it at the next message.
  Handshake and application messages are encrypted (`PURE_CIPHERTEXT`).
- **The server keeps the order.** Each conversation has a log of commits and messages with a
  sequence number. A commit is accepted only at the current epoch, which moves the group to the
  next one atomically; a message only at the current epoch (`stale_epoch` otherwise, and the
  client catches up and tries again).
- **Who can read.** Before sending, a device removes from the group every device that may no
  longer read the conversation (someone left, a session ended) and adds those that may, from the
  key packages they published, with a Welcome they pick up when they come online. Someone who
  leaves cannot read what is said after; back in the channel, they still cannot read what was
  said while they were out.
- **New devices read from when they were added.** A laptop signed in today cannot decrypt last
  week's messages: it never had those keys. The desktop app says so in place of the text.
- **Forward secrecy.** MLS deletes message keys once used and keeps no past epochs. To show
  history again, a device keeps the text it decrypted in its own device file
  (`device-*.json` in the config folder, mode `0600`, written atomically). Without "Keep me signed
  in" the device lives in memory only. Log out deletes the file.
- **Checks on what arrives.** A decrypted message must come from a device of the account the server
  says wrote it, and an edit must name the message it edits; otherwise it is shown as unreadable.
- **Files** are encrypted on the sending device with a new AES-256-GCM key each, and that key
  travels only inside the end-to-end encrypted message. The server stores and serves bytes it
  cannot open; it sees each file's encrypted size, when it was sent and in which conversation.
  A saved file is written next to its target first and then renamed into place.
- **Earlier messages for newcomers.** Someone who joins a conversation cannot read what came
  before. A member can choose to share the newest 25, 50 or 100 messages they can read: their
  device sends them again as one new encrypted message, which everyone in the conversation now
  can read (files included, since their keys travel with them). Nothing is shared without that
  choice.
- **Calls.** Audio and video are sealed on the device with AES-256-GCM, under a key each
  device derives from the conversation's MLS group (an exported secret of its current epoch), so
  the server relays frames it cannot open and a device removed from the conversation cannot
  follow the next epoch's calls. Each frame is bound to its conversation, sender and kind, and
  carries a sequence number so a replayed frame is dropped.
- **Search** runs on the device, over its decrypted copy. The server's search finds nothing in
  encrypted messages.

### What the server still sees

End-to-end encryption hides the text, not the rest:

- who is in which workspace and channel, channel names and topics, who sent a message when, its
  size, which thread it belongs to, and whom it mentions (the sender's device tells the server,
  so it can count unread mentions);
- reactions (the emoji, in clear), read markers, typing and presence;
- delivery and read receipts: how far each member has received and read each conversation. Every
  member who can read a conversation sees everyone's receipts in it (the ticks beside a message);
  there is no setting to hide them yet.
- the devices of each person and when they change.
- profiles: name, title, biography, colour, custom status, do not disturb, picture and banner are
  stored without end-to-end encryption, and are shown only to people who share a workspace with
  you. The desktop app re-encodes pictures before sending them, so the photo's own metadata (such
  as where it was taken) does not travel;
- how each person wants to be notified about each conversation;
- votes in a poll: a vote is a reaction with the number of an answer, so the server sees who chose
  which number. It does not see the question or the answers.
- voice messages are encrypted files: the server sees their size, which hints at their length, but
  not the sound, the exact length or the waveform.
- workspace icons: optional PNG images are stored without end-to-end encryption and are visible
  to workspace members and the server. The icon API is not yet connected to the desktop app.
- GitHub event metadata in the optional server-side inbox is server-readable and visible to all
  members of the configured workspace. It is separate from encrypted messages. See
  [github-webhook.md](github-webhook.md) for its limits and replay markers.
- calls: who joins which call and when, whether their microphone and camera are on, and the
  size and timing of every audio and video frame;
- notices from integrations (another app posting to a channel) are server-readable and stored
  with the channel; the server keeps each integration's key to check signatures. See
  [integrations.md](integrations.md).

### What it does not protect against

- **A server that lies about devices.** The server says which devices may read a conversation, so
  a malicious server could add a device of its own to a person's account and be let in. Ágora
  makes this visible rather than impossible: the conversation's details list every device that
  can read it with its fingerprint, and a new device of someone else's in the open conversation
  is announced. Compare fingerprints in person to be sure. Verified identities are planned.
- **What a sharer shows.** A shared history is what the sharer's device says was written. It is
  shown as theirs, quoting others, and a member who already had those messages can compare.
- **A compromised device.** Whoever controls a device reads what it reads, including its device
  file.
- **No independent audit** of Ágora's use of MLS yet.
- **Conversations created before 0.12.0 are classical** (X25519 key agreement). See
  [Post-quantum cryptography](#post-quantum-cryptography).

## Post-quantum cryptography

The threat is **harvest now, decrypt later**: someone records ciphertext today (a server's
database, a backup, traffic) and opens it once a large quantum computer can break elliptic-curve
key agreement. Ágora stores every message and file forever as ciphertext on the server, so that
is the case that matters. State as of version 0.12.0:

| What | Algorithm | Quantum-safe? | Notes |
|---|---|---|---|
| Message and file keys, call keys (MLS key agreement) | **ML-KEM-768 + X25519 hybrid** in new conversations; X25519 alone in older ones | Hybrid: yes. Classical: no | Hybrid means an attacker must break both. |
| Message, file and call encryption | AES-256-GCM (hybrid suite), AES-128-GCM (classical suite) | Yes (AES-256) / acceptable margin (AES-128) | Grover's algorithm only halves symmetric key strength. |
| Device signatures (MLS) | Ed25519 | **No** | A future quantum computer could forge a device's signature then, but cannot decrypt anything recorded earlier. Authenticity needs an attacker with a quantum computer *at the time of the attack*, so it is the less urgent half. ML-DSA suites exist in the draft and in OpenMLS; moving to them is planned. |
| Passwords | Argon2id | Yes | Memory-hard hash. |
| Session tokens, invitation codes | Random 256-bit, stored as SHA-256 | Yes | |
| Two-step verification | HMAC-SHA1 (RFC 6238), secret sealed with AES-256-GCM | Yes | |
| Transport (client to server) | TLS 1.3 at the reverse proxy | **Depends on the proxy and on the client** | The desktop app's TLS library (rustls with `ring`) offers classical key exchange only. A proxy that supports `X25519MLKEM768` (Cloudflare's edge does) does not help until the client offers it too. Everything sensitive is end-to-end encrypted inside TLS, so a broken TLS exposes metadata (see above) and session tokens, not message text. |

**How the hybrid suite is chosen.** Each device publishes key packages for both suites (the
server keeps them apart and counts them separately). When a conversation's group is first
created, the creating device asks the server which devices may read it, and creates a **hybrid**
group only if every one of them has hybrid key packages; otherwise the group is classical and
everything works as before. A group's suite cannot change afterwards (MLS has no way to), so:

- **Existing conversations stay classical** until they are migrated; this release does not
  migrate them. The ciphertext already stored for them is protected by X25519 only. Migrating
  needs a new group per conversation with the history re-sealed, and is the next step.
- **An older client cannot join a hybrid conversation.** It does not know the suite and says it
  cannot join. Upgrade every device before relying on hybrid conversations, and the server first
  (an older server refuses hybrid key packages and the new client falls back to classical).

**Noticing a downgrade (0.13.0).** A device remembers, in its device file, that its server once
accepted its hybrid key packages. If the same server later refuses them, that is not an old
server (which refused from the start) but one that was rolled back or that someone is standing
in front of; the app then says so in the conversation's Encryption section and with a notice, and
the client keeps working classically instead of failing. Each conversation also shows its key
agreement (post-quantum or classical), and a classical one is flagged when the server reports
every device that may read it could join a hybrid group. That hint comes from the server, so it
can be withheld by a dishonest one; it is a prompt to upgrade, not a proof. What this does *not*
catch: a server that lies from the very first connection of a brand-new device, or one that
hides hybrid-capable devices from the creator of a group so it is created classical. Those need
the device list to be verified, which is planned together with safety numbers.

**Requiring it (0.13.0).** `require_post_quantum = true` in `agora.toml` (or
`AGORA_REQUIRE_POST_QUANTUM=1`) makes the server refuse to start a conversation's group in the
classical suite, with a message that tells people to update their devices. Conversations that
already exist are classical and keep working; this only stops new ones from being created
classical. Turn it on once every device is on 0.12.0 or later.

**What is standard and what is not.** The hybrid suite is in
[`draft-ietf-mls-pq-ciphersuites`](https://datatracker.ietf.org/doc/draft-ietf-mls-pq-ciphersuites/),
an Internet-Draft in progress: its code points are still placeholders, and OpenMLS uses
provisional values (0x004E here). The suite is spoken only between Ágora clients, so a later
renumbering would need a migration, not an interoperability fix. The primitives are
[ML-KEM](https://csrc.nist.gov/pubs/fips/203/final) (FIPS 203) through RustCrypto's `ml-kem`
crate and X25519, both inside `hpke-rs` as OpenMLS uses them; Ágora implements none of them.
There is no independent audit of these crates' post-quantum code, and OpenMLS offers a
`libcrux` provider (formally verified ML-KEM) that Ágora may move to.

**RUSTSEC-2026-0330 and -0331.** `cargo audit` reports these panics in `libcrux-kem 0.0.9`
because `Cargo.lock` names that crate: `hpke-rs` lists its `libcrux` backend as an optional
dependency. Ágora does not turn it on and no build compiles it
(`cargo tree -i libcrux-kem --target all` finds nothing to print), so the advisories do not apply. The
hybrid key agreement is RustCrypto's `x-wing`, which answers a key of the wrong length with an
error; a test checks that. The lockfile entry goes away, or moves to a fixed version, with
OpenMLS 0.10. That release also renumbers the hybrid suite (0x004E to 0x0011), so taking it
needs a plan for the hybrid conversations that already exist.

## What Ágora is not

- **No transport encryption of its own.** The server speaks plain HTTP and WebSocket and expects a
  TLS reverse proxy in front of it ([deployment.md](deployment.md)). It refuses to listen on a
  non-loopback address unless `trust_proxy` (a TLS proxy is in front) or
  `allow_insecure_public_bind` (an isolated lab network) is set, and the desktop app warns on the
  sign-in screen when the address is `http://` and not on this computer.

## Accounts and sessions

- Passwords are hashed with **Argon2id** (the `argon2` crate's defaults: 19 MiB, 2 passes, a
  random salt each), on Tokio's blocking pool so hashing never stalls the server. Passwords are
  10 to 256 characters.
- A sign-in that names an unknown account still verifies against a dummy hash, so the response
  time does not tell which usernames exist.
- **Session tokens** are 32 random bytes from the operating system (`OsRng`). The database keeps
  only their SHA-256; a stolen database cannot be used to sign in. Sessions expire
  (`session_days`, 30 by default), and **Log out** deletes the session and closes its WebSockets
  at once. The client API can revoke an account's other sessions after password
  reauthentication, preserving the current session. The server also requests closure of their
  WebSockets; a socket rechecks its session periodically if immediate delivery fails.
- **Invitation codes** are random too, stored as SHA-256, limited in uses and time.
  Registration with an invitation consumes it, creates the account and grants workspace
  membership in a single database transaction; a failure rolls all three back.
- The desktop app keeps a session only when "Keep me signed in" is ticked, in `session.json` in
  its config folder, created with mode `0600` on Unix and written atomically. Log out deletes it.

## Authorisation and isolation

- Every HTTP request but registration, sign-in and server info needs `Authorization: Bearer`.
- The WebSocket at `/api/v1/ws` authenticates with its first frame within a few seconds (a web
  client cannot set headers on a WebSocket). Until then nothing is sent; a bad token gets one
  error and close code 4001. The session is checked again every minute.
- Every read and write checks membership: a workspace's channels, members and messages are only
  visible to its members, and a private channel or direct message only to its members. A request
  for something you cannot see answers 404, the same as for something that does not exist.
  Real-time events go only to the people who could read the same thing over HTTP.
- Roles (owner, admin, member, guest) decide who may create channels, invite, archive and delete
  other people's messages. The rules live in one place, `agora_core::roles`, with tests.

## Input and output

- Every input is validated (`agora_core::validate`): names, lengths, Unicode control characters.
  Message bodies are at most 8000 characters, request bodies 1 MiB (a large conversation's
  GroupInfo is big), WebSocket frames 16 KiB. The server validates ciphertext as MLS before
  storing it; the client validates the decrypted text with the same rules.
- All SQL goes through SQLx with bound parameters; no query is built from strings.
- Messages are stored encrypted. The desktop app renders a small Markdown subset
  itself and never interprets HTML; links open only on a click. Responses carry
  `X-Content-Type-Options: nosniff` and `Cache-Control: no-store`, ready for a web client.
- A message carries a client nonce: a retry after a lost reply returns the stored message instead of
  posting it twice.

## Abuse limits

Per minute: sign-in and registration attempts per address (10), writes per account (120), reads
per account (1200), typing notices (30); at most 16 WebSockets per account; 12 people per call
and 1 MiB per second of call media per connection. All are in
`agora.toml` (`[limits]`). Behind a proxy, set `trust_proxy = true` so the address comes from
the last address in `X-Forwarded-For`; without a proxy that header is ignored. Limits are held in
process memory and reset on restart; they are not shared between server processes. `trust_proxy`
does not check the connecting peer: restrict access to the server port to a proxy you control,
and configure that proxy to overwrite or safely append the header. Otherwise a direct client can
forge its address and evade per-address limits. Check the complete proxy chain's header behavior;
a tunnel alone does not make arbitrary direct connections to the server port trustworthy.

## Desktop notifications

On Linux, macOS and Windows, an opt-in notification can be sent to the operating system's
notification service for a new message in a joined channel that is not currently visible. The notification contains only a generic
message; it does not include the sender, channel or decrypted content. Notifications are limited to
one every ten seconds. The service and the operating system may retain or display these alerts.
There is no notification for messages received while the app is closed, and there is no taskbar
badge yet. On Windows the app registers its own application id (a name under
`HKEY_CURRENT_USER\Software\Classes\AppUserModelId`, which needs no administrator rights) so the
toast carries Ágora's name.

## Logs

The server logs events with ids (`account created user=2`), never passwords, tokens, invitation
codes, keys or message text (which it does not have). At `debug` level the HTTP trace prints request paths, which include search
terms; keep production at `info` (the default).

## Forgotten passwords

Nothing needs email, so a server can run offline. There are two ways back into an account:

- **A recovery key** the person makes in Security and devices (new accounts are offered one
  right away). It is 160 random bits, shown once and stored only as a SHA-256 bound to the
  account. On the sign-in screen, "Forgot your password?" takes the username, the key and a new
  password. A used key stops working and the reset hands out a replacement.
- **A one-use code from whoever runs the server**: `agora-server reset-password USERNAME`
  prints one, valid for an hour. `--remove-two-step` also turns the account's second factor off.

A reset signs out every session of the account. An account with two-step verification still
needs a code from the authenticator (or one of its recovery codes) with the recovery key; only
the operator's code can lift it, because the operator already controls the server. Attempts are
rate-limited per address and per username, and a wrong code, an expired one and an unknown
account all answer the same. The device's encryption keys do not depend on the password, so a
reset does not lose anyone's conversations. People can also change their password while signed
in (it asks the old one and signs out the other sessions).

## Two-step verification

An account can turn on a second factor: a six-digit TOTP code from any authenticator app
(RFC 6238, SHA-1, 30 seconds, one step of clock skew). Turning it on needs the password and a
code from the new secret, signs out every other session, and shows ten single-use recovery codes
once. Sign-in then needs the password and a code or a recovery code; each code is accepted once,
checked and spent in the same transaction that creates the session. Attempts are rate-limited
per address and per account. Turning it off needs the password and a current code.

The server keeps each TOTP secret sealed with AES-256-GCM, bound to its account, under a key in
a separate file (`agora.db.mfa-key` beside the database, owner-only, created on first start;
`mfa_key_file` or `AGORA_MFA_KEY_FILE` move it). A copy of the database alone does not reveal
the secrets. Recovery codes are stored as SHA-256 hashes only. Losing the key file disables
every authenticator: people then sign in with a recovery code, turn the factor off and on again.

## Devices and signing out

A device is the encryption key one computer holds for one account. It outlives its session:
logging out and back in on the same computer is the same device, still in its conversations,
with what it already decrypted. A signed-out device keeps counting for 90 days after it was
last seen, then the others take it out of each conversation. People see their devices and can
remove any of them (which also signs it out); "Log out and forget this computer" removes the
device and deletes its keys and decrypted text from the computer.

## Known limits

- No password reset by email (see "Forgotten passwords") or account deletion yet. Two-step verification (TOTP) is optional
  per account; a server-wide requirement for it does not exist yet.
- Rate limits are kept in memory per server process.
- A server administrator can see metadata and could try to add a device: see "End-to-end
  encryption".

## Organizations

The experimental organization API separates organization membership from workspace and channel
permissions. Membership in an organization alone does not grant access to its workspaces; workspace
and channel membership checks remain in force. Only the organization owner can add or change
organization roles, create its workspaces or issue invitations to them. An invitation to a company
workspace also admits the invitee to that organization; it does not change an existing organization
role. Roles at the two levels are independent, and changing an organization role does not revoke
access already granted in a workspace. Removing members and transferring ownership are not yet
implemented. Organization names and roles are server-readable metadata, not MLS messages.

## Previous workspace task data

The experimental server-readable task API is disabled pending an end-to-end encrypted replacement.
Existing task rows are preserved as stored: titles and metadata remain readable to anyone with
database access. Disabling the endpoints does not retroactively encrypt or delete them. A deliberate,
tested migration or export will be required before handling those rows; do not delete them silently.
