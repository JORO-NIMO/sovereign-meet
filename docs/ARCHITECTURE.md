# Sovereign Meet architecture

## Current boundary

The Rust binary initializes a local test store, starts a UDP relay and serves the browser and application API. src/http.rs dispatches by path. web/grafana_web.js negotiates browser peer connections. The console, relay binary and MCP server are additional entry points. Keep all of them isolated. The JSON store, manual HTTP server, relay, recording format and client-side capture claims are scheduled for retirement.

## Target ownership

| Owner | Durable state and interface | Failure behaviour |
|---|---|---|
| Identity and meeting API | PostgreSQL organisations, roles, accounts, sessions, invites, meetings and policy. Typed HTTPS and generated OpenAPI. Start in Axum and transfer endpoints to Go after parity. | No grants on stale identity or unavailable policy |
| Rust real-time service | Versioned WebSocket membership events and diagnostics. PostgreSQL membership is authoritative. | Revalidate on reconnect and discard obsolete roster revisions |
| LiveKit and TURN | Official SDK handles WebRTC signalling. API grants bounded to tenant, meeting, permissions and server-issued participant ID. | Refresh grants on rejoin. Never fall back to UDP relay |
| Recording worker | Consent-authorised Egress job and private object key with database metadata | Stop on roster change, revocation or unknown policy. Reconcile uncertain jobs before restart |
| Local AI | Separately authorised audio, labelled source transcript and derived translations | No input without explicit organisation and participant approval |
| Clients | React and TypeScript, later Tauri. Session cookie and short-lived media grant only | Display disconnect, permissions and recording state. Never assert capture prevention |

## Join and leave

Resolve the opaque session, active membership and invitation in one transaction. Allocate a participant under the meeting key. Increment the roster revision, invalidate active ballots and enqueue audited side effects before issuing media access. Clients only receive a scoped grant after admission. On removal revoke media access, invalidate outstanding admission decisions and require a fresh join. Keep provider keys off clients and out of logs.

Run on one site first with customer-managed DNS, TLS, PostgreSQL, private storage and TURN. Introduce Redis for coordinated placement across healthy nodes. Each room has one home. Re-establish the room after node failure with a new generation and fresh consent. Federation requires bilateral trust and an explicit metadata policy. See [decisions](DECISIONS.md) and [threat model](THREAT_MODEL.md).
