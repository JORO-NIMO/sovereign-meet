from pathlib import Path
import subprocess
import sys
import tempfile
import unittest


class RepositoryGuardTests(unittest.TestCase):
    def setUp(self) -> None:
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        self.git("init", "-q")
        self.git("config", "user.name", "Guard tests")
        self.git("config", "user.email", "tests@example.invalid")
        self.file = self.root / "notes.txt"
        self.file.write_bytes(b"clean")
        self.git("add", ".")
        self.git("commit", "-qm", "baseline")

    def git(self, *args: str) -> None:
        subprocess.run(["git", *args], cwd=self.root, check=True, capture_output=True)

    def check_guard(self, expected: int, *args: str) -> None:
        result = subprocess.run(
            [sys.executable, str(Path(__file__).with_name("check_sensitive.py").resolve()), *args],
            cwd=self.root, capture_output=True, timeout=30,
        )
        self.assertEqual(result.returncode, expected)
        for marker in (b"synthetic", b"notes.txt", b"private.db"):
            self.assertNotIn(marker, result.stdout + result.stderr)

    def test_index_matches_staged_content(self) -> None:
        self.check_guard(0)
        self.file.write_bytes(b'{"verification_code":' + b' "synthetic"}')
        self.git("add", ".")
        self.file.write_bytes(b"clean")
        self.check_guard(1)

    def test_deleted_historical_database(self) -> None:
        self.check_guard(0, "--history")
        path = self.root / "private.db"
        path.write_bytes(b"synthetic")
        self.git("add", ".")
        self.git("commit", "-qm", "unexpected file")
        self.git("rm", "-q", path.name)
        self.git("commit", "-qm", "remove file")
        self.check_guard(0)
        self.check_guard(1, "--history")

    def test_transient_account_on_another_branch(self) -> None:
        self.git("checkout", "-qb", "other")
        self.file.write_text('{"password_hash":' + ' "synthetic"}', encoding="utf-16")
        self.git("add", ".")
        self.git("commit", "-qm", "unexpected account")
        self.git("checkout", "-q", "-")
        self.check_guard(1, "--history")

    def test_shallow_history_rejected(self) -> None:
        (self.root / ".git" / "shallow").write_bytes(subprocess.check_output(
            ["git", "rev-parse", "HEAD"], cwd=self.root
        ))
        self.check_guard(2, "--history")


if __name__ == "__main__":
    unittest.main()
