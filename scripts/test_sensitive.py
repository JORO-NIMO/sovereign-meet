import unittest

from check_sensitive import account_fields, forbidden


class GuardTests(unittest.TestCase):
    def test_paths(self) -> None:
        for path in ("DATA/x", "nested/Old_Vault.json.bak", "x/.env.local",
                     "a.sqlite3-wal", "dump.sql.gz", "migrations/0001_dump.sql", "migrations/0001_x.up.sql.gz", "a.pem", "recordings/raw",
                     "x.mp4", "backups/a", "secret.key", "a.tar.gz"):
            with self.subTest(path=path):
                self.assertTrue(forbidden(path))
        for path in (".env.example", "src/auth.rs", "Cargo.lock", "migrations/0001_foundation.up.sql", "web/index.html"):
            self.assertFalse(forbidden(path))

    def test_renamed_account_data(self) -> None:
        for field in ("password_hash", "verification_code", "session_token"):
            self.assertTrue(account_fields(f'{{"{field}" : "synthetic"}}'.encode()))
        self.assertFalse(account_fields(b'{"enabled":false}'))


if __name__ == "__main__":
    unittest.main()
