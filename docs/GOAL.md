# Sovereign Meet goal

Deliver a self-hosted conferencing platform that passes every gate in IMPLEMENTATION.md. Preserve local control of identity, media, storage and optional intelligence. No release claim until independent review and reproducible evidence are available.

## Stage 0 open | 2026-12-27
GitHub renamed to JORO-NIMO/sovereign-meet. Approved, coordinated purge removed data/grafana_vault.json from main and both release tags. 13 of 21 commits changed. Verified fresh mirror at main 34d193c, matching non-vault trees, unchanged test-push and zero Gitleaks findings after two prior matches. Release workflow restored. Replace stale clones. Old objects may persist in local reflogs or caches.

Added repository skill, implementation and incident plans, scripts/check_sensitive.py, scripts/test_sensitive.py and .github/workflows/security.yml. Updated Git and Docker exclusions and DEPLOYMENT.md clone URL. No runtime, schema or deployment migration. Legacy binaries remain unsafe to expose.

Baseline working tree included pre-existing edits to auth, consensus, HTTP and browser JS plus untracked packaging. Cargo check offline all targets passed. Default MSVC lacked link.exe. GNU Windows cargo test --locked --offline --all-targets passed 26 tests. Skill validation, two guard tests, index scan, staged Gitleaks and diff checks passed.

Next verify CI on the PR, audit released artifacts and complete INCIDENT.md with deployment owners. Actual use, external sync, account resets, revocations, backups and cached copies remain unverified. Keep this stage open until evidence is recorded. Do not repeat the completed rewrite. Stages 1 through 7 remain pending.

## Verification update
PR #1 passed the push and pull request scans and GitGuardian at 0394b44. The clean checkout passed 26 GNU Windows tests. The local Codex checkpoint still retains the vault outside normal refs. Never mirror-push this checkout. Use a fresh clone for distribution.

Both release installer hashes matched GitHub metadata. Static LZMA inspection found neither the ledger nor its password hashes. Both contain the legacy administrator address and a matching fixed verification value present in the tagged bootstrap source (src/auth.rs lines 208 and 219). Treat these builds as unsafe. One administrator record had backup data and sync enabled. No transfer is established. Check destination logs and revoke challenges before any reuse. Preserve the existing local auth edits separately from this PR.

## Stage 0 containment follow-up

PR #1 merged at 2f6ee76. Work continues in the security/incident-containment worktree under target/containment. The original checkout has separate uncommitted edits. Do not overwrite them or push from its older branch.

Changed src/auth.rs to remove the default administrator challenge and automatic sync opt-in. Verification rejects administrators and already verified accounts, consumes the challenge and saves before issuing a session. No schema change. Existing ledgers, sessions, deployments and backups still require manual containment. Do not roll back to the legacy bootstrap build.

Added scripts/test_repository_guard.py and extended scripts/check_sensitive.py plus security and release workflows. Scan index by default, add --history for complete branch and tag coverage. Shallow history and blobs over 32 MiB fail closed. Historical path exceptions apply only to the exact original objects in f5ddcce. The WAV matches synthetic samples, the recording matches the original C banner and the ZIP is a compiler archive. No file type is exempt from account-field checks.

Verified both retained GitHub Actions ZIP digests and their sole installer payloads against the releases. GitHub reported zero Actions caches, deployments, environments and repository Actions secrets. This inventory cannot establish off-platform use. Local Docker daemon unavailable. Three new history checks and two verification tests failed before fixes. After fixes six Python tests, branch/tag scan, 28 Windows GNU Rust tests, formatting and strict Clippy passed. No services deployed or retired. Next verify CI and obtain deployment-side evidence per INCIDENT.md.

## Stage 0 restore containment

PR #2 merged at 0c1b3a7 after Linux and Windows checks passed. The next change replaces permissive ledger parsing in src/auth.rs and moves initialization before listeners in src/main.rs. Cargo.toml and Cargo.lock add Serde, serde_json and tempfile. README.md, DEPLOYMENT.md and INCIDENT.md describe quarantine, version 2 test storage, Rust API changes and rollback. No production accounts migrated. The old parser is retired. Failed account mutations roll back. Tests in src/auth.rs and tests/startup.rs cover rejection, failed writes and pre-listener refusal. Windows GNU passed 30 unit tests and one startup integration test. GitHub still resolves old commit metadata. Support cleanup, credential rotation and operator evidence remain open. Continue from current origin/main in an isolated worktree. Never overwrite the original local edits.

## Foundation planning and release hold

The six project records linked in HANDOFF.md describe service boundaries, decisions, route policies, evidence and work order. The skill now requires a handoff update. Added scripts/test_release_policy.py and changed release.yml to validate packaging with read-only permissions. Automatic GitHub publication and uploaded installers are suspended. Existing downloads remain affected. No runtime or database changes. Both new checks failed before implementation and all eight Python tests passed afterwards. Stage 0 remains open. Next test PostgreSQL migrations using a temporary cluster.

## Isolated database foundation

PR #4 merged at 67e4267. Added reversible 0001 migrations, tests/foundation.sql, scripts/test_postgres.py and DATABASE.md. The security workflow runs a disposable PostgreSQL 16 job. Narrow Git and scanner exceptions permit migration sources and one fixture. Generic dumps stay blocked. No runtime changes or customer data migration. Two sensitive-path tests passed locally. Windows PostgreSQL initialization stopped at missing dict_snowball. Require the Linux postgres job before merging and retain its results. Live identity and incident remediation remain pending.

## Credential primitives and isolated test store

PR #5 merged at 9eff62c after the [PostgreSQL CI run](https://github.com/JORO-NIMO/sovereign-meet/actions/runs/52094929456) checked schema creation, empty-store rollback, duplicate votes, unknown voters, cross-tenant access, dump and restoration. No application database cutover yet.

Added src/credentials.rs and updated the Cargo manifest and lockfile, lib, auth, HTTP validation message, web registration and login, README, INCIDENT and HANDOFF. Removed home-grown password hashing and timestamp token generation. Version 3 refuses earlier JSON files. Use independent resets only. Passwords and six-digit challenges use salted Argon2id, opaque sessions use OS randomness and in-memory digests. Two new regression tests failed before implementation. Afterwards 32 Rust unit tests and one startup integration test passed on GNU Windows. Clippy and browser JS syntax checks passed. No production deployment. Next connect SQLx, secure cookies, block unbounded requests and implement independently verified resets.

## SQLx identity boundary

PR #6 merged at c263f49 after [credential checks](https://github.com/JORO-NIMO/sovereign-meet/actions/runs/52095734150). Added feature-gated src/identity.rs and tests/identity.rs. Updated Cargo, lib.rs, PostgreSQL harness, DATABASE.md and security CI for bounded Argon2 work, scoped transactions, recovery, audit and revocation. No schema change or runtime cutover. Local formatting and Python compilation succeeded. Local all-feature Clippy stopped while building ring because gcc.exe was missing. Require the dedicated postgres job plus Linux and Windows all-feature checks. Keep incident hold in force.

## Session service integration

PR #7 merged at 057d730. The [dedicated database job](https://github.com/JORO-NIMO/sovereign-meet/actions/runs/52096514593/job/161087294367) executed identity_lifecycle successfully, including the concurrent reset test. Merged-main Ubuntu, Windows, PostgreSQL and scanner checks passed. Local MinGW lacks cc1, so use the actual native CI builds for TLS features.

Added src/session_api.rs, src/bin/meet_session_api.rs, tests/session_http.rs and SESSION_API.md. Updated Cargo, lib.rs and the database harness to exercise a separate Axum cookie boundary with real PostgreSQL. No migration or browser cutover. The legacy bearer-token path and production release hold remain. Require the PostgreSQL job to exercise session_http_contract and both native builds before merge. Next complete private registration and recovery delivery and migrate browser auth.

## Distribution and session evidence

PR #8 merged at f430b4d. [Database logs](https://github.com/JORO-NIMO/sovereign-meet/actions/runs/52097531199/job/161090568133) confirmed both identity_lifecycle and session_http_contract ran and passed with migration, rollback and restore. [Merged main](https://github.com/JORO-NIMO/sovereign-meet/actions/runs/52097812021) passed all four jobs. Both vulnerable GitHub releases were made drafts with matching retained installer hashes, unchanged cleaned tags and zero affected entries in the public release listing. Public release and artifact upload steps remain suspended.

Updated the security and packaging workflows to the verified actions/checkout v7.0.1 commit using Node 24, and disabled credential persistence in packaging. No schema or deployment changes. GitHub Support submission remains blocked by the Windows browser runtime. Off-platform operations remain unverified. Never mark the incident closed from these checks alone.

## Enrollment invitations and registration/recovery endpoints

Added reversible `0002_enrollment_invitations` migration (RLS-enforced, single active invite per `(org_id, email)`, 7-day max TTL), `Identity::issue_enrollment_invite` (administrator-only) and `Identity::redeem_enrollment_invite` (atomic single-use consumption with concurrent-redemption test in `tests/identity.rs`). Exposed `POST /api/auth/register`, `POST /api/auth/verify` and `POST /api/auth/reset/confirm` in `src/session_api.rs` with negative HTTP contract tests in `tests/session_http.rs` and updated `scripts/test_postgres.py` and `docs/SESSION_API.md`. No verification or reset tokens are returned in HTTP responses. Next wire trusted private delivery for verification/reset challenges, then migrate remaining route matrix endpoints and browser auth.

## Meeting, participant and recording-consent domain APIs

PR #10 merged at a1bae66 after all PostgreSQL 16, Linux, Windows and security checks passed. Added `src/meetings.rs` (feature-gated under `identity`) implementing tenant-scoped meeting creation, lobby join, host/moderator admission, departure, host-only recording consent ballots (fail-closed when org `recording_enabled = false`), unique participant voting, veto/revocation ballot closure, and roster-change ballot invalidation. Exposed authenticated meeting/consent routes and explicit `410 Gone` denials for retired `/api/anticapture/status`, `/api/quit` and `/api/cloud/*` routes in `src/session_api.rs`. Added `tests/meetings.rs` (`meetings_consent_lifecycle`) and wired it into `scripts/test_postgres.py`. Next add OpenAPI generation, Stage 2 LiveKit SFU + TURN token issuance, and React client migration.

## Stage 2A — LiveKit SFU token issuance and self-hosted config

PR #11 merged at a4a915c after all PostgreSQL 16, Linux, Windows and security checks passed. Added `src/livekit.rs` (RFC 4231-verified HMAC-SHA256 HS256 JWT issuance with strict `wss://`, 32+ byte secret, 60–900s TTL validation, and redacted `Debug`), `Meetings::is_admitted` in `src/meetings.rs`, `POST /api/meetings/{meeting_id}/media-token` in `src/session_api.rs` (fail-closed `503` when unconfigured), `deploy/livekit.yaml` (Redis single-home room placement + embedded TURN/TLS template), and `docs/MEDIA.md`. Next build the Stage 3 React + TypeScript + Vite web client with official LiveKit SDK and cookie auth.

## Stage 3A — React, TypeScript and LiveKit web client foundation

PR #12 merged at 99bfee7 after all PostgreSQL 16, Linux, Windows and security checks passed. Added `web-app/` (strict TypeScript, React 19, Vite 6, official `livekit-client` SDK) with same-origin cookie auth (`web-app/src/api.ts`, zero `localStorage` bearer tokens, `X-Meet-CSRF: 1` on mutations), `ErrorBoundary`, Sovereign Meet branding, lobby, LiveKit SFU room (`adaptiveStream`, `dynacast`, simulcast, camera/mic/screen-share controls, connection quality badge), and server-enforced recording consent controls (`web-app/src/MeetingRoom.tsx`). Legacy `web/` remains untouched until parity. Next add Stage 4 Egress recording pipeline and Stage 5 non-root Docker Compose sovereign deployment.

## Stage 4 & 5A — Consent-gated recording lifecycle & sovereign deployment

PR #13 merged at bf9232c after all web, PostgreSQL 16, Linux, Windows and security checks passed. Added `Meetings::start_recording` and `stop_recording` in `src/meetings.rs` (requiring org `recording_enabled = true`, host authority, open ballot matching current `roster_revision`, and 100% unrevoked approvals; automatically stopping active recordings on consent revocation, veto, or roster change), exposed `POST /api/meetings/{meeting_id}/recordings/start|stop` in `src/session_api.rs`, extended `tests/meetings.rs` and `scripts/test_postgres.py`, and added `deploy/egress.yaml`, `deploy/docker-compose.sovereign.yml`, and `docs/SOVEREIGN_DEPLOY.md`. Next add Stage 6 opt-in local Python/ONNX AI worker scaffold and multilingual evaluation framework.

## Stage 6 & 7A — Private AI worker & release-readiness gates

PR #14 squash-merged at f46541d after all PostgreSQL 16, Linux, Windows, web and scan checks passed. Added `ai-worker/worker.py` and `ai-worker/test_worker.py` (offline-only ONNX Runtime orchestration, fail-closed org/consent/E2EE policy gates, strict separation of source transcripts from clearly labelled machine translations, and speaker-reviewed benchmark gating for English, Luganda, Runyankole-Rukiga, Acholi, Ateso, Lusoga, and Swahili), wired `ai-worker` tests into `.github/workflows/security.yml`, and added `docs/PRIVATE_AI.md` and `docs/RELEASE_READINESS.md`. Production release remains gated on Stage 0 external incident closure and Stage 7 live-media, offline-install, and independent security drills.

## Sovereign runtime wiring, OpenAPI contract and non-root packaging

PR #15 merged at c0bad34 after all scan, web, PostgreSQL 16, Linux, Windows and GitGuardian checks passed. Wired optional `LIVEKIT_URL`/`LIVEKIT_API_KEY`/`LIVEKIT_API_SECRET`/`LIVEKIT_TTL_SECS` into `src/bin/meet_session_api.rs` (fail-closed startup validation), added administrator-only `GET /api/openapi.json` in `src/session_api.rs`, added multi-stage non-root `deploy/Dockerfile.sovereign` (`USER 10001:10001`), `deploy/Caddyfile` (HSTS + stripped forwarded headers), and `scripts/test_deploy_configs.py`.

## Stage 0 operator closure (2026-12-27)

PR #16 merged at 97faa2a. Configured GitHub Repository Ruleset `#30650495` protecting `main` (admin-only direct push, PR + 5 CI checks required). Operator (`JORO-NIMO`) confirmed: (1) private GitHub Support cached-object purge request submitted, (2) both historical accounts were test-only, and (3) no external backups or cloud-sync copies remain exposed. Recorded redacted closure evidence in `docs/INCIDENT.md` and marked Gate 0 closed in `docs/RELEASE_READINESS.md`. Remaining release gates are Stage 7 live-media, E2E browser, offline-install, and independent security assessment drills.

## Tauri v2 desktop packaging and Cloudflare docs portal

PR #18 merged at ca1271e closing Gate 0. Added `desktop-tauri/` (Rust + Tauri v2 native desktop wrapper targeting `web-app/dist` with strict CSP and Sovereign Meet branding), `docs-site/` (offline-capable technical & non-technical documentation portal covering online/offline setup, Tauri desktop, MCP support, and offline ONNX AI, configured for Cloudflare Workers Static Assets in `docs-site/wrangler.jsonc` with observability & tracing enabled), and extended `scripts/test_deploy_configs.py`.
