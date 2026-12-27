# Isolated session service

Build with cargo build --locked --features session-api --bin meet-session-api. This is an integration target for synthetic tenants only. The legacy application does not call it. Never point the legacy application at the same identity data or expose either service publicly during the hold.

## Configuration

Use a restricted pool role as described in [DATABASE.md](DATABASE.md). Supply MEET_DATABASE_URL through the process secret manager. The binary forces TLS with server name verification. Trust the installation CA. Set MEET_ORG_ID to the provisioned tenant UUID, MEET_ORIGIN to one exact HTTPS origin without a path, and optionally MEET_PORT (default 8081). The service binds IPv4 loopback and expects a same-host reverse proxy at that origin. Strip incoming forwarding headers and reject unexpected hosts at the proxy. Limit request lines, headers, total body sizes, idle connections and source rates there. Never log cookies or request bodies.

## Contract

Send same-origin credentials. The service rejects query strings and Authorization headers. POST requires the exact Origin and X-Meet-CSRF set to 1. No cross-origin access is granted. All responses carry no-store.

| Operation | Request | Response |
|---|---|---|
| GET /api/health | None | 204 liveness only |
| POST /api/auth/register | application/json object with invite_token, email and password only | 204 after atomic single-use invite redemption (never returns verification challenge) |
| POST /api/auth/verify | application/json object with token only | 204 after consuming verification challenge |
| POST /api/auth/reset/confirm | application/json object with token and password only | 204 after consuming reset challenge and revoking sessions |
| POST /api/auth/login | application/json object with email and password only | 204 and a Secure, HttpOnly, SameSite=Strict host-only session cookie |
| GET /api/auth/me | Session cookie | 200 with user_id and administrator |
| POST /api/auth/logout | Session cookie | 204 after revocation and cookie removal |
| POST /api/meetings | Session cookie | 201 with meeting_id (host admitted as moderator) |
| POST /api/peers/join | Session cookie + meeting_id | 204 (pending lobby entry) |
| POST /api/peers/admit | Session cookie (host/mod) + meeting_id, user_id | 200 with roster_revision (closes open consent ballots) |
| POST /api/peers/leave | Session cookie + meeting_id | 200 with roster_revision (closes open consent ballots) |
| POST /api/consensus/request | Session cookie (host, org recording_enabled) + meeting_id | 201 with ballot_id |
| POST /api/consensus/vote | Session cookie (eligible voter) + meeting_id, ballot_id, approved | 204 (duplicate votes rejected; veto closes ballot) |
| POST /api/consensus/revoke | Session cookie (voter) + meeting_id, ballot_id | 204 (revokes vote and closes ballot) |
| GET /api/meetings/{meeting_id}/consensus/status | Session cookie (admitted participant) | 200 with honest consent status (no anti-capture claims) |
| POST /api/meetings/{meeting_id}/media-token | Session cookie (admitted participant) | 200 with short-lived LiveKit SFU JWT and wss:// URL (503 if media unconfigured) |
| POST /api/meetings/{meeting_id}/recordings/start | Session cookie (host, unanimous open ballot) | 201 with recording_id (fails closed if org recording disabled or consent not unanimous) |
| POST /api/meetings/{meeting_id}/recordings/stop | Session cookie (admitted participant) | 204 (also stopped automatically on consent revocation or roster change) |
| RETIRED /api/anticapture/status, /api/quit, /api/cloud/* | Any | 410 Gone |

A missing session returns 401. Disallowed browser origin or missing mutation header returns 403. Oversized login JSON returns 413. The process admits 32 concurrent requests and 600 non-health requests per minute, including at most five login attempts per normalised address. A limit returns 429 or 503. Database failures return 503. The handler deadline is ten seconds. These are single-process limits. Add coordinated quotas before horizontal deployment.

The eight-hour database session outlives an individual HTTP request. No password, grant or session token is returned in JSON. There is no registration, recovery, mail or meeting endpoint in this service yet. Never forward unmatched requests to the legacy service. Test with python scripts/test_postgres.py. To roll back stop this process and keep ingress closed. It adds no schema changes.
