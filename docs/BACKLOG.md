# Engineering backlog

Work in order. Independent foundation development can proceed on isolated synthetic environments during containment. An open gate blocks promotion.

1. Incident owner verifies credential resets, session and code revocation, backup disposition, old downloads and cached-object cleanup. Record redacted evidence under [incident response](INCIDENT.md).
2. Initial PostgreSQL migration, tenant constraints, duplicate votes and disposable restore passed. Test production-grade backup, independent host recovery and runtime cutover before promotion.
3. Argon2id, scoped sessions, atomic challenge consumption, recovery transactions and the isolated cookie API passed integration tests. Complete verified invitation and mail delivery, coordinated rate limiting and browser cutover. Retire legacy authentication.
4. API owner implements the [route matrix](THREAT_MODEL.md) with Axum, typed OpenAPI, access middleware and negative tests. Update web and MCP callers together.
5. Meeting owner implements audited consent, roster invalidation and revocation. Keep recording disabled. Remove unsupported capture claims.
6. Operations owner adds dependency and image checks, restricted network tests and recovery drills.
7. Media owner validates LiveKit, TURN and adaptive tracks. Client owner delivers React workflows and real browser tests before retiring mesh and UDP.
8. Follow [stages 4 through 7](IMPLEMENTATION.md) for recording, deployments, local intelligence and independent certification.
