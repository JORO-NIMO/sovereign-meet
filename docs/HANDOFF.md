# Resume Sovereign Meet

Start from the latest origin/main in a clean worktree. Preserve dirty checkouts. Check pending PRs and scheduled runs before choosing a task. Read [goal and results](GOAL.md), [incident](INCIDENT.md), [architecture](ARCHITECTURE.md), [decisions](DECISIONS.md), [route matrix](THREAT_MODEL.md), [backlog](BACKLOG.md), [gates](RELEASE_GATES.md) and [implementation plan](IMPLEMENTATION.md).

The history rewrite is finished. Never repeat it or mirror-push an old clone. Keep deployments offline pending operator evidence. Continue the first unfinished independent backlog item on synthetic data. Update this file and GOAL.md before finishing each slice.

Run python -m unittest discover -s scripts, python scripts/check_sensitive.py --history, cargo fmt --check, cargo clippy --locked --all-targets -- -D warnings and cargo test --locked --all-targets. Use the GNU Windows toolchain when MSVC is unavailable. Check the actual PR head and merged main CI. Never log secrets or raw scanner matches.

Read the [database contract](DATABASE.md) and verify the credential PR checks. Next integrate SQLx transactions, reset and revocation with the disposable PostgreSQL cluster. The version 3 test store, browser bearer tokens, manual HTTP parser and unbounded login paths remain isolated. Do not expose these to real users.

[PR #13](https://github.com/JORO-NIMO/sovereign-meet/pull/13) merged at bf9232c. Added consent-gated recording lifecycle (`start_recording`/`stop_recording`, auto-stop on revocation/roster change) and sovereign Docker Compose + LiveKit Egress deployment configs (`deploy/docker-compose.sovereign.yml`, `deploy/egress.yaml`, `docs/SOVEREIGN_DEPLOY.md`). Next implement Stage 6 (opt-in local Python/ONNX AI worker and multilingual evaluation programme for English, Luganda, Runyankole-Rukiga, Acholi, Ateso, Lusoga, Swahili) and Stage 7 release-readiness checklists.
