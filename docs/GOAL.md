# Sovereign Meet goal

Deliver a self-hosted conferencing platform that passes every gate in IMPLEMENTATION.md. Preserve local control of identity, media, storage and optional intelligence. No release claim until independent review and reproducible evidence are available.

## Stage 0 open | 2026-12-27
GitHub renamed to JORO-NIMO/sovereign-meet. Approved, coordinated purge removed data/grafana_vault.json from main and both release tags. 13 of 21 commits changed. Verified fresh mirror at main 34d193c, matching non-vault trees, unchanged test-push and zero Gitleaks findings after two prior matches. Release workflow restored. Replace stale clones. Old objects may persist in local reflogs or caches.

Added repository skill, implementation and incident plans, scripts/check_sensitive.py, scripts/test_sensitive.py and .github/workflows/security.yml. Updated Git and Docker exclusions and DEPLOYMENT.md clone URL. No runtime, schema or deployment migration. Legacy binaries remain unsafe to expose.

Baseline working tree included pre-existing edits to auth, consensus, HTTP and browser JS plus untracked packaging. Cargo check offline all targets passed. Default MSVC lacked link.exe. GNU Windows cargo test --locked --offline --all-targets passed 26 tests. Skill validation, two guard tests, index scan, staged Gitleaks and diff checks passed.

Next verify CI on the PR, audit released artifacts and complete INCIDENT.md with deployment owners. Actual use, external sync, account resets, revocations, backups and cached copies remain unverified. Keep this stage open until evidence is recorded. Do not repeat the completed rewrite. Stages 1 through 7 remain pending.
