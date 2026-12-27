# Threat model and target route policy

Scope covers the current browser, CLI, MCP bridge, HTTP listener, UDP relay, SMTP integration, persisted ledgers and release pipeline. Protect account secrets, tenant membership, media, messages, recordings, signing keys and audit data. Untrusted inputs include browser identities, network packets, uploaded data, forwarded headers, backup media and pull requests.

## Target policy for legacy routes

The legacy dispatcher at src/http.rs matches paths after OPTIONS handling. These methods and policies are migration requirements. They are not enforced by this inventory. Reject unknown methods with 405. For all protected routes require a valid session, active tenant membership and server-derived role. For meeting operations check the same meeting and current roster. Self always means the authenticated principal. Admin means tenant administrator except for operational endpoints, which require an installation operator.

| Method and path | Minimum authority | Extra check |
|---|---|---|
| GET /api/health | Public | Liveness only |
| GET /api/docs | Operator | Internal network |
| GET /api/openapi.json | Operator | Generated contract |
| GET /api/status | Operator | Redacted diagnostics |
| GET /api/stats | Operator | Aggregate metrics |
| GET /api/peers | Participant | Current room |
| POST /api/peers/join | Member | Invitation and lobby policy |
| GET /api/peers/status | Self | Pending or admitted |
| POST /api/peers/admit | Moderator or host | Target pending in this room |
| POST /api/peers/profile | Self | Validate display fields |
| POST /api/room/settings | Host | Versioned update |
| POST /api/peers/heartbeat | Self | Active participant |
| POST /api/peers/leave | Self | Invalidate roster revision |
| POST /api/consensus/request | Host | Recording enabled |
| POST /api/consensus/vote | Participant | Unique voter and open ballot |
| POST /api/consensus/revoke | Participant | Stop matching job |
| GET /api/consensus/status | Participant | Same meeting |
| POST /api/signal/send | Participant | Derive sender and restrict recipient |
| GET /api/signal/poll | Participant | Own queue only |
| RETIRED /api/anticapture/status | Deny | Replace with honest recording state |
| RETIRED /api/quit | Deny | Local process supervisor only |
| GET /api/smtp/status | Admin | Redact secrets |
| POST /api/smtp/config | Admin | Approved destination and audit |
| POST /api/smtp/test | Admin | Destination and send quotas |
| POST /api/auth/register | Public | Tenant invitation and throttling |
| POST /api/auth/verify | Public | Expiring single-use challenge and attempt limit |
| POST /api/auth/login | Public | Throttle by principal and source |
| GET /api/auth/me | Self | No credential fields |
| POST /api/auth/logout | Self | Revoke current session |
| RETIRED /api/cloud/sync | Deny | No external backup |
| RETIRED /api/cloud/status | Deny | Replace with local storage status |
| GET /api/admin/overview | Admin | Tenant aggregates only |
| POST /api/smtp/invite | Host | Authorised meeting and recipient quota |

Apply the matrix equally to MCP. Remove the cloud sync tool and replace legacy signalling with LiveKit after parity. Limit OPTIONS to explicit origins and methods. Reject credentials in query strings. Require CSRF protection for cookie mutations, typed input, per-principal and per-source bounds, deadlines and content limits. Use 401 for absent credentials and 403 or opaque 404 for disallowed resources. Default deny on dependency failure.

## Verification priorities

| Threat | Control and negative test |
|---|---|
| Cross-tenant object access | Composite tenant keys and request scoping. Substitute another tenant in every identifier and expect no row or side effect |
| Stolen challenges or stale sessions | Single-use digests and expiry. Race two requests, revoke during reconnect and verify no second grant |
| Forged votes or silent capture | One vote per roster member. Revoke during startup and verify no retained media. Refuse server processing under inaccessible E2EE |
| Resource exhaustion and data escape | Bound queues and sizes. Reject oversized requests, unauthorised SMTP destinations and external model calls with WAN blocked |
| Recovery from compromised backups | Reject legacy stores, rotate credentials and invalidate restored sessions. Verify a clean restore before reopening |
| Supply chain or privileged CI | Read-only builds, pinned actions and reviewed releases. Check history, dependencies and images before publication |

Residual risks include compromised participant devices, external recording, malicious infrastructure administrators and operator error. Require independent assessment and incident response drills.
