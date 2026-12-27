# Sovereign Meet — Stage 7 Release Readiness Checklist

Sovereign Meet must NOT be declared production-ready solely because CI is green. Every gate below requires recorded, redacted evidence against a specific commit SHA, environment, and hardware profile:

| Gate | Requirement | Status |
|---|---|---|
| 0 — Incident Closure | Operator confirmation of credential resets, session/challenge revocation, backup review, and GitHub Support cached-object cleanup | Closed (2026-12-27; test-only accounts, no exposed backups, GitHub Support purge submitted) |
| 1 — Secure Foundation | PostgreSQL 16 migrations/restore, Argon2id, RLS, session cookies, CSRF, enrollment invites, meeting/consent APIs | Automated CI passing |
| 2 — WebRTC Media | LiveKit SFU + TURN + short-lived server-issued tokens; real-track group, TURN-only, reconnect, and screen-share soak tests | Token & config complete; live-media soak pending |
| 3 — Modern Client | Strict TypeScript/React/Vite + `livekit-client` + cookie auth; browser E2E automation & Tauri desktop packaging | Foundation CI passing; E2E & Tauri pending |
| 4 — Recording & Consent | Server-enforced unanimous consent, auto-stop on revocation/roster change, LiveKit Egress playback & retention deletion drills | Consent lifecycle CI passing; Egress playback drill pending |
| 5 — Sovereign Operations | Non-root Docker Compose, WAN-isolated install, signed offline upgrade/rollback, independent-host backup/restore drill | Compose & guide complete; offline drill pending |
| 6 — Adaptation & Private AI | Impairment tests (loss/jitter/bandwidth), offline ONNX worker, speaker-reviewed per-language benchmarks | Worker & policy tests passing; live benchmarks pending |
| 7 — Independent Certification | Independent security assessment & retest, load/soak ceilings, hardware matrix, signed versioned artefacts, measured 99.9% availability (`successful_service_minutes / scheduled_minutes`) | Pending |
