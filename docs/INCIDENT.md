# Stage 0 response

The public ledger contained two user records with password hashes and populated verification codes. Both historical scanner matches were in that ledger. No separate archive was identified by the Git path inventory. External copies remain unknown. Never post account identifiers or raw scanner reports.

1. Keep public login, verification, registration and sync offline. Identify owners privately from authorised deployment records. Notify through verified channels. Disable both accounts and invalidate codes, reset links and sessions across replicas. Stop legacy processes to clear memory and quarantine persisted ledgers outside application paths. Rotate reused credentials and downstream access. Verify old sessions and challenges fail.
2. Require independently verified resets with new Argon2id credentials before reactivation. Never import legacy hashes or codes. Preserve only approved non-secret metadata. Record counts and operator sign-off privately.
3. Check configured vault paths, the cloud sync destination in src/http.rs, temporary payloads, SMTP traces, clones, CI caches, release installers, container layers and snapshots. Quarantine copies, assess access, confirm purge or restricted retention with owners and test clean restoration.
4. Freeze pushes, inventory refs, remove the exact ledger path with git-filter-repo in a fresh mirror, verify unrelated trees and scan all history. Require explicit approval and exact leases on affected branches and tags. Prevent release republishing. Verify from a new clone. Coordinate fresh clones, invalidate old archives and request GitHub Support review of cached objects. Never merge old history back. Follow https://docs.github.com/en/authentication/keeping-your-account-and-data-secure/removing-sensitive-data-from-a-repository
5. Run python scripts/test_sensitive.py and python scripts/check_sensitive.py before commits. Require Sensitive data checks before merge. Keep actual secrets outside the checkout and Docker context.

## Quarantine and test-only restart

Stop every replica before touching storage. Block inbound public access and outgoing backup traffic. Identify GRAFANA_VAULT_PATH or default data/grafana_vault.json and all volume snapshots. Restrict access and preserve evidence outside the checkout. Never edit a version number to bypass quarantine. Do not restore an old binary against either version of the store.

The transitional binary exits with status 2 before starting listeners on version 1, malformed, unreadable, oversized (over 16 MiB) or unsupported account files. A missing path permits new bootstrap. Confirm the volume is mounted and path is correct before starting. Use a separate empty, access-controlled directory and fresh ADMIN_PASSWORD exclusively for isolated tests. Keep one process per store. No existing accounts are migrated. Version 2 is a temporary test schema. Legacy password hashing and token generation still require replacement.

Rust callers must handle AuthRegistry::open() returning io::Result. Explicit with_vault_path also returns a Result and never seeds environment credentials. Only the application bootstrap reads ADMIN_PASSWORD. Sessions remain in memory. Keep original stores quarantined for independently verified resets. During rollback stop the test instance and keep affected accounts disabled.
