---
name: sovereign-meet
description: Resume the Sovereign Meet migration in JORO-NIMO/sovereign-meet, implement the next gated change, verify evidence, or review release readiness.
---

Read docs/HANDOFF.md and its linked project records in the repository root. Inspect git status, remotes, relevant source and existing checks before changing anything. Preserve unrelated work. Never print account records, secret matches, environment values or raw historical diffs containing the vault.

Start at the earliest open gate. Advance explicitly authorised independent foundation work on synthetic data while incident evidence is pending. Never promote across an open gate. Resolve independent work within that stage while external evidence is pending. For each slice write a failing regression test where applicable, implement, rerun targeted and integration checks and review the staged diff. Use small scoped commits and reviewable PRs. Do not push from a stale clone or include unrelated edits. History changes require explicit procedure approval and a confirmed freeze for that incident.

Keep existing workflows usable until replacements pass. Update contracts, clients, migration, rollback and operations together. Enforce identity, tenancy and consent on the server. LiveKit owns WebRTC signalling. Never route production media through the legacy relay. Keep recording and inference off when policy or consent is uncertain.

Update docs/HANDOFF.md and docs/GOAL.md with created, changed and retired files, architecture and security effects, migrations, deployment effects, exact test results, evidence links, blockers and next action. Report each stage before moving on. Missing, skipped or failing evidence keeps a gate open. Stop on verified completion, a user stop, or a blocker with no independent work left. Do not repeatedly retry an unchanged external blocker.
