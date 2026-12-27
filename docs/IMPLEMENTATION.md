# Sovereign Meet implementation plan

Each numbered release requires all previous gates. Keep rollback builds isolated from live accounts. Use a fresh test tenant and synthetic media. Archive redacted results against the tested commit, environment and hardware.

## 0. Contain and establish a baseline
Inventory every reachable branch, tag, account store, backup, installer and image. Quarantine old deployments. Follow INCIDENT.md. Test guards on clean and contaminated indexes and scan all rewritten refs. Gate on verified removal, credential and backup response, a green Rust baseline and CI enforcement. No production deployment.

## 1. Secure foundation
1. Inventory every HTTP method and path in src/http.rs and MCP callers. Generate OpenAPI from typed handlers. Contract-test the legacy browser during transition. Replace the TCP parser with Axum, Tokio and Serde. Enforce origin allowlists, CSRF protection, headers, limits, timeouts, redacted errors, tracing and minimal health responses.
2. Migrate PostgreSQL in dependency order. Organisations, users, memberships and roles precede sessions, invitations, meetings and participants. Add ballots, decisions, recording metadata, audit events and node registrations. Use tenant-scoped foreign keys, transactions and unique membership and ballot/voter keys. Test upgrades, rollback and restoration with isolated tenants.
3. Replace src/auth.rs using maintained Argon2id and OS randomness. Force reset after independent identity verification. Store expiring single-use token digests, throttle registration, login, challenges and resets, cap attempts, validate passwords, use constant-time verification and Secure HttpOnly SameSite cookies. Revoke sessions on logout, reset and admin action. No legacy hash fallback.
4. Derive principals from sessions. Default deny unknown routes. Public health, sign-in, recovery and registration only. Scope profile, heartbeat, leave, chat, signalling and votes to self and meeting. Moderators admit and remove, hosts change settings and request recording, admins manage SMTP and guarded shutdown. Require tenant membership throughout. Replace src/consensus.rs with durable authenticated decisions. Cancel on roster changes, restart uncertainty or revocation. Remove capture guarantees.
5. Extract room rules from engine and peer. Keep Rust for application events, diagnostics and presence. Transfer business endpoints to Go one contract at a time with parity tests and a single writer. Replace openapi.rs, retire obsolete protocol and net paths. Review SMTP, CLI, MCP, error and startup paths for bypasses. Add graceful shutdown.

Gate on generated route coverage including wrong tenant, role, room, forged sender, oversized input and throttling. Exercise duplicate accounts, expired and revoked credentials, failed resets, repeated votes, unknown voters, late joins, departure and restart. Reject recording until stage 4.

## 2. Media
Deploy self-hosted LiveKit, TLS and TURN. Issue short-lived meeting-scoped grants from server-held keys. Replace browser mesh with official SDK tracks, camera, microphone, screen sharing, simulcast and adaptive subscriptions. Retire src/sfu.rs and relay binary from production after parity. Gate on two-party, group, simultaneous rooms, TURN-only, refresh, interrupted audio, reconnect and forbidden publishing tests with actual tracks.

## 3. Client
Migrate web incrementally to strict TypeScript, React and Vite with typed API, error boundaries and accessible responsive layouts. Test registration, login, create/join, lobby, controls, roster, chat, moderation, sharing, quality and consent in browser automation. Replace legacy branding across screens, installer and release output. Package Tauri after browser parity. Test keyboard navigation, permission denial and room hardware.

## 4. Recording
Evaluate self-hosted Egress. Bind each run to a meeting, ballot, roster revision and policy. Audit timestamped decisions and notify everyone. Stop before admitting changed membership or on revocation or policy loss. Disable server processing for inaccessible E2EE media. Replace recorder with standard playable containers in private storage. Gate on playback, interruption recovery, storage failure, retention deletion, access isolation and zero media before consent or after withdrawal.

## 5. Sovereign operations
Ship non-root Linux and Compose profiles for development, staging and production. Include reverse proxy, TLS, API, real-time service, PostgreSQL, private storage, LiveKit, TURN, recording and Redis for distributed placement. Document ports, firewall, customer keys, health, metrics, logs, resource limits and shutdown. Test WAN isolation, signed offline updates and rollback, backup restoration, database and Redis restarts and disk exhaustion. Place each room on one healthy home node. Test regional placement, failure and rejoin. Require explicit trust and metadata policies before federation. Kubernetes optional.

## 6. Adaptation and intelligence
Record bandwidth, loss, jitter, RTT, stalls, CPU and resolution under reproducible impairment. Verify audio priority, layer pausing, recovery and visible diagnostics across constrained to 1080p-capable links. Use WebRTC congestion control. Add opt-in offline Python/ONNX workers for language identification, captions, transcripts, translation, summaries and authorised search. Keep originals, labelled derivatives and corrections distinct. Test disabled mode, consent withdrawal, retention and no external traffic. Publish licensed speaker-reviewed accuracy, latency and terminology evaluations per language before enabling English, Luganda, Runyankole-Rukiga, Acholi, Ateso, Lusoga and Swahili.

## 7. Release
Require Linux and Windows formatting, lint, unit, integration, API and browser tests, dependency, container and secret scans with least privilege and pinned actions. Review threat model, SSO/MFA, admin audit, device support and key rotation. Require independent assessment and retest, documented load ceilings and soak results, node failure and disaster recovery drills, clean offline installation and reproducible signed versioned artefacts. Measure successful service minutes over total scheduled minutes against the 99.9% target. Publish only demonstrated capacity and availability.
