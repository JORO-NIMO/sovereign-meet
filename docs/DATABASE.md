# PostgreSQL foundation

Run python scripts/test_postgres.py with PG_BIN pointing to a complete PostgreSQL 16 bin directory. The harness creates a temporary local cluster under the current unprivileged OS account, assigns a random password and port, runs transactional migration and rollback, reapplies the schema and checks synthetic restrictions. It dumps to a temporary file and restores into another database in the same disposable cluster. It ignores connection variables from the caller. Never use customer data for this test.

The 0001 migration is additive and has no import from JSON. Only run migrations as a dedicated schema owner in an isolated environment. Apply each direction inside one transaction. Down refuses populated stores. For populated data use a tested snapshot and forward correction. The automated rollback test uses a disposable bootstrap superuser.

## Application contract

Provision a separate runtime account without ownership, role creation, superuser or BYPASSRLS. Grant USAGE on meet and only the needed table actions. Audit events should permit insert only for the application writer. Use a separate audit reader. Keep schema creation off the application role.

Begin a transaction, establish tenant identity in trusted middleware and bind it using SELECT set_config('meet.org_id', $1, true). Execute all work on the same transaction and return pooled connections only after commit or rollback. Never accept the tenant context from unverified request data. Row policies guard against missing filters. A role allowed arbitrary SQL can set a session variable, so these policies do not replace authentication, query parameterisation or permission checks.

All timestamps are timezone-aware. Store credential digests only. Active membership, disabled status, expiries and revocation must be checked at request time. Lock the meeting before changing the roster or consent. A foreign key proves ballot eligibility, not unanimous approval. No worker may begin recording on database metadata alone. Invalidate live sessions and jobs after disaster recovery. Restore drills against an independent host remain outstanding.

## SQLx identity boundary

Build with --features identity. The library is intentionally separate from the legacy server. Construct one Identity per process with a restricted PgPool. Use verified TLS and a customer trust root for remote databases. Only the disposable loopback test uses sslmode=disable. Set pool acquisition and statement timeouts and limit concurrent callers at the service edge. A role with superuser, schema creation or row-security bypass is rejected at construction.

The caller must derive the organisation from trusted routing, check admission before enrollment, enforce request limits and deliver challenge tokens privately to the verified owner. Never put a challenge in an API response or URL log. Use uniform public responses for reset and enrollment. Account recovery requires verified ownership and cannot import a compromised password hash. The library alone does not supply HTTP middleware, rate limits, tenant routing, cookies, invitations or mail transport.

The PostgreSQL job provisions an isolated login, tests transactions against real policies and verifies pooled scope cleanup. To reproduce, run python scripts/test_postgres.py with Cargo and the native TLS build requirements installed. Running the Rust integration test outside the harness skips it deliberately to avoid touching a configured database.
