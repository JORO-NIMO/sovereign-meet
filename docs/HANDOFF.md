# Resume Sovereign Meet

Start from the latest origin/main in a clean worktree. Preserve dirty checkouts. Check pending PRs and scheduled runs before choosing a task. Read [goal and results](GOAL.md), [incident](INCIDENT.md), [architecture](ARCHITECTURE.md), [decisions](DECISIONS.md), [route matrix](THREAT_MODEL.md), [backlog](BACKLOG.md), [gates](RELEASE_GATES.md) and [implementation plan](IMPLEMENTATION.md).

The history rewrite is finished. Never repeat it or mirror-push an old clone. Keep deployments offline pending operator evidence. Continue the first unfinished independent backlog item on synthetic data. Update this file and GOAL.md before finishing each slice.

Run python -m unittest discover -s scripts, python scripts/check_sensitive.py --history, cargo fmt --check, cargo clippy --locked --all-targets -- -D warnings and cargo test --locked --all-targets. Use the GNU Windows toolchain when MSVC is unavailable. Check the actual PR head and merged main CI. Never log secrets or raw scanner matches.

Check the PostgreSQL CI result and [database contract](DATABASE.md). Next implement Argon2id and opaque session primitives behind typed interfaces, then exercise SQLx transactions and revocation against the disposable cluster. The application still uses the legacy test store.
