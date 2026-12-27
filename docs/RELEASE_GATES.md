# Release evidence

Record commit, environment, test command, result and redacted evidence for each gate in GOAL.md. An unknown, skipped or failing check leaves the gate open. Publication requires independent review. The packaging workflow has no publishing or upload step during the incident hold. This restriction does not remove existing downloads or change old tags.

| Gate | Required proof |
|---|---|
| 0 Incident | Verified ref inventory and scans, operator confirmation of account resets, revoked challenges and sessions, backup review, distribution and cache disposition |
| 1 Foundation | Clean database migration and restore, no JSON or legacy password path, authenticated route coverage, tenant isolation, consent races, generated contracts, Linux and Windows CI |
| 2 Media | Real tracks in group and concurrent rooms, TURN-only, reconnect, screen sharing and denied publishers. No custom relay on production path |
| 3 Client | Browser automation for all initial meeting tasks, keyboard and responsive checks, permission denial and recovery |
| 4 Recording | Playable local output only within approved intervals. Zero retained media outside consent. Storage failure, revocation, retention and access tests |
| 5 Operations | Clean offline install, signed upgrade and rollback, restore, failover, capacity and outage drills with documented recovery times |
| 6 Intelligence | WAN-blocked inference, disabled-mode silence, withdrawal and deletion, speaker-reviewed per-language metrics, loss and jitter evidence |
| 7 Release | Independent threat review and retest, load and soak limits, hardware matrix, versioned signed builds and measured service availability |

Target availability is 99.9%. Report measured successful service minutes divided by scheduled minutes over a declared observation window. Do not infer availability from CI.
