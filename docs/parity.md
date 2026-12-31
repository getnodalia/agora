# Ágora parity matrix

Status: revision 4, 2026-12-22. Revision 1 audited Ágora 0.10.1 at commit `926adda`; revision 2 added the post-quantum row (0.12.0); revision 3 adds downgrade detection, the suite indicator and `require_post_quantum` (0.13.0); revision 4 adds profiles, voice messages, polls, quotes, forwarding, do not disturb and notification levels (0.15.0). Maintained in the same
pull request as any capability change.

Levels, never percentages:

| | |
|---|---|
| 0 | Does not exist |
| 1 | Prototype |
| 2 | Basic working implementation |
| 3 | Usable and tested |
| 4 | Professional |
| 5 | Demonstrable parity for the defined scope |
| 6 | Demonstrable superiority (benchmark, user test or an objective differentiator) |

A level is given for what a person can finish end to end, not for the existence of a screen. Every
row names its evidence or says there is none. "Reference" is the product the row is measured
against; this revision grades Ágora's own side from the code and tests and has **not** yet
re-verified each reference product against its current vendor documentation. Do that before
anyone quotes a row as a comparison.

## Architectural constraint that shapes the matrix

Messages, files and calls are end-to-end encrypted (MLS, RFC 9420). The server holds ciphertext,
order and metadata. Whatever needs message text on the server (server-side search, bots that read
messages, moderation, retention by content, server-side AI, meeting transcripts) either runs on a
device that holds the keys or is not available in the default mode. Rows say which. A
server-readable mode would be an explicit, separate, visible security mode; it has not been
designed, and nothing may weaken the encrypted mode to get these features.

## Messaging

| Capability | Reference | Level | Evidence | Limits | Next |
|---|---|---|---|---|---|
| Workspaces, public and private channels, direct messages | Slack, Mattermost | 3 | `tests/mvp.rs` | No group DMs verified in this audit, no teams or departments, no shared channels between organizations | Group DMs check, teams (metadata) |
| Threads, reactions, edits, deletions, mentions | Slack | 3 | `tests/mvp.rs`, `agora-storage` tests; desktop `mention` tests for the Mentions section | Reactions are plain emoji and visible to the server; no custom emoji, no user-group mentions | Custom emoji (needs encrypted media), group mentions |
| Unread counts, read and delivered receipts | Slack, Teams | 3 | `tests/receipts.rs` | Receipts visible to every member; no setting to hide them | Per-workspace receipt policy |
| Pins and saved messages | Slack | 3 | `tests/pins.rs` | | |
| Rich text: Markdown subset, code, math | Slack, Teams | 1 | desktop renderer (small Markdown subset) | No syntax highlighting or formulas | Code highlighting |
| Quote and forward a message | Slack, WhatsApp | 2 | `agora-core` `content` tests, desktop | A quote is text, not a link to the original; only text is forwarded, not files, and the author named is what the forwarder's device says | Jump to the original, forward files |
| Polls | Teams, WhatsApp | 2 | `agora-core` `content` and desktop `poll` tests | Up to 10 answers, one or several choices; a vote is a reaction, so it is not secret and the server sees which number each person chose (never the question or answers); no closing date | Close a poll |
| Voice messages | WhatsApp, Slack | 2 | desktop `voice` tests, checked by hand on Linux with virtual sound devices | Mono 16 kHz µ-law; up to 10 minutes, no transcript, no "listened" mark; not yet tried on real macOS and Windows microphones | A better codec, transcripts on the device |
| Profiles: picture, banner, title, about, colour | Slack, Discord | 3 | `tests/profiles.rs`, desktop `people` tests | Not end-to-end encrypted; one profile per account, not per workspace; no animated pictures, pronouns or time zone | Per-workspace name |
| Custom status and do not disturb | Slack | 3 | `tests/profiles.rs`, desktop `model` tests | Clears after a chosen time; do not disturb silences this person's own devices; no schedule or working hours | Quiet hours |
| Scheduled messages, synced drafts, reminders, working hours | Slack, Teams | 0 | none | | P2; drafts and schedules must be sealed or device-local |
| Typing and presence | Slack | 2 | server limits and events | No away rules | |
| Notifications | Slack | 2 | `notify.rs` | Generic, opt-in, one per ten seconds; can be limited to direct messages; each conversation can notify everything, mentions only or nothing (`tests/profiles.rs`); no mobile push, no app badge | Badge |
| Message permalinks, conversation tracking, inbox of pending items | Slack | 0 | none | | |
| Translation | Teams | 0 | none | Optional by design; on device | |

## Search and knowledge

| Capability | Reference | Level | Evidence | Limits | Next |
|---|---|---|---|---|---|
| Search over messages | Slack | 2 | device-local search over the decrypted copy; server search respects access (`agora-storage` `search_respects_what_a_user_can_read`) | Only what the device has decrypted and kept (the same holds for the Mentions and Files sections, which read from it, newest 50); a new device searches nothing before it joined; no saved searches or operators verified | Local index with filters and operators |
| File and document search, OCR, semantic search | Slack, Teams | 0 | none | | |
| Wikis, canvases, shared documents, CRDT editing | Slack Canvas, Teams | 0 | none | | Evaluate CRDT with Letra and Celdas |

## Voice, video, meetings

| Capability | Reference | Level | Evidence | Limits | Next |
|---|---|---|---|---|---|
| Voice and video calls in a channel or DM, up to 12, sealed end to end | Teams, Discord, Zoom | 2 | `tests/calls.rs` | Relay of sealed frames through the server (no SFU, no simulcast); JPEG video; no TURN or STUN, no screen sharing, no noise or echo cancellation, no waiting rooms, no recording; tested on loopback only, never under packet loss or on mobile networks | A measured quality baseline under simulated loss and latency before any further claim |
| Persistent voice channels, huddles, guests by link, calendar integration, captions | Discord, Slack | 0 | none | | |

## Files

| Capability | Reference | Level | Evidence | Limits | Next |
|---|---|---|---|---|---|
| Encrypted files and image previews | Slack | 3 | `tests/files.rs`, desktop; a Files section lists what this device has decrypted | 100 MB default, stored in the database; no resumable transfer, versioning, retention, quotas by organization or malware scanning (the server cannot scan ciphertext; scanning would be on devices) | Files outside the database, resumable upload |

## Automation and integrations

| Capability | Reference | Level | Evidence | Limits | Next |
|---|---|---|---|---|---|
| Inbound signed webhooks into a channel, GitHub events, Hito notices | Slack, Mattermost | 3 | `tests/integrations.rs`, `tests/github_inbox.rs` | Notices are server-readable and labelled so; one-way only | |
| Public versioned API | Slack | 1 | `/api/v1` is versioned, but it is the client protocol: no tokens for third parties, no documented stability promise | | Scoped API tokens |
| Bots, slash commands, interactive components, forms, OAuth apps | Slack | 0 | none | Bots that read messages cannot exist in the encrypted mode without being members with keys | Bot-as-device design |
| Automation builder | Slack Workflow Builder | 0 | none | | |
| Hito: view projects and my tasks | Teams + Planner | 2 | `apps/agora-desktop/src/integrations.rs` | Read only; see docs for the integration matrix | See the integration matrix |
| AI: summaries, search, agents, Lumbre | Slack AI | 0 | none | Optional, on device or a local model, permission-aware | |

## Security and administration

| Capability | Reference | Level | Evidence | Limits | Next |
|---|---|---|---|---|---|
| Passwords: Argon2id, same time for unknown accounts | any | 4 | `auth.rs`, `tests/mvp.rs` | | |
| TOTP two-step verification with recovery codes, secrets sealed at rest | any | 3 | `tests/mfa.rs`, `mfa_crypto.rs` | Optional; no server-wide requirement; no passkeys or WebAuthn | Mandatory MFA policy, passkeys |
| Password recovery without email | any | 3 | `tests/password_recovery.rs` | | |
| Sessions, devices, revoke, close sockets on logout | any | 3 | `tests/mvp.rs`, `tests/mfa.rs` | | |
| Rate limits | any | 3 | `limiter.rs` | In process memory; per process | Shared limiter for multi-process |
| Post-quantum hybrid key agreement (ML-KEM-768 + X25519) | Signal (PQXDH), Apple iMessage (PQ3) | 3 | `agora-e2e` tests, `tests/post_quantum.rs` | New conversations only, when every device can; a server that stops accepting hybrid keys is flagged, the conversation shows its suite, `require_post_quantum` refuses new classical ones; existing conversations stay classical; the MLS suite is an Internet-Draft with provisional code points; device signatures are still Ed25519; the desktop's TLS is classical | Migrate existing groups, ML-DSA signatures, TLS with `X25519MLKEM768` |
| End-to-end encryption with MLS | none in the references | 3 | `agora-e2e`, `tests/e2e.rs` | A server can add a device unnoticed (fingerprints are listed, not verified); new devices cannot read old history except by member sharing; no independent audit | Verified identities, safety numbers, external review (this is the differentiator to prove) |
| SSO (OIDC, SAML), SCIM | Slack, Teams | 0 | none | | P2 |
| Audit log, retention, legal hold, export, DLP | enterprise suites | 0 | none | Retention and DLP by content are incompatible with encrypted mode; metadata retention is possible | Metadata audit log first |
| Organizations (experimental) | Teams | 1 | `tests/organizations.rs` | Experimental API; no removal or ownership transfer | |
| Workspace administration (roles, archive, rename, remove, delete) | Slack | 3 | `tests/administration.rs`, `tests/workspace_delete.rs` | No custom roles | |
| Importers from Slack, Mattermost, Teams | | 0 | none | Imported history cannot be sealed retroactively without the members' devices | |
| Storage: SQLite | | 3 | `agora-storage` | PostgreSQL does not exist | PostgreSQL backend with migration tests |
| Deployment: .deb, .rpm, tarball, systemd, self-update with rollback | | 3 | `docs/deployment.md`, `self_update.rs` | No container image, no HA, no scheduled encrypted backup | Container image |
| Health and observability | | 1 | `/healthz` | No metrics endpoint | |

## Platforms

Desktop for Linux, macOS and Windows: level 3. Web, Android, iOS: level 0 (a web client from the
same Rust code is planned; it would need its own key storage design).
