"""Validate Sovereign Meet deployment configs for security invariants."""

from pathlib import Path
import unittest

ROOT = Path(__file__).resolve().parents[1]
DEPLOY = ROOT / "deploy"


class DeployConfigTests(unittest.TestCase):
    def test_sovereign_dockerfile_runs_as_non_root(self) -> None:
        text = (DEPLOY / "Dockerfile.sovereign").read_text(encoding="utf-8")
        self.assertIn("USER 10001:10001", text)
        self.assertIn("--locked --features session-api --bin meet-session-api", text)

    def test_sovereign_compose_has_healthchecks_and_no_default_passwords(self) -> None:
        text = (DEPLOY / "docker-compose.sovereign.yml").read_text(encoding="utf-8")
        self.assertIn("healthcheck:", text)
        self.assertIn('user: "70:70"', text)
        self.assertNotIn("postgres123", text.lower())
        self.assertNotIn("changeme", text.lower())
        self.assertNotIn("default_password", text.lower())

    def test_caddyfile_strips_forwarded_headers_and_sets_hsts(self) -> None:
        text = (DEPLOY / "Caddyfile").read_text(encoding="utf-8")
        self.assertIn("Strict-Transport-Security", text)
        self.assertIn("header_up -X-Forwarded-For", text)


if __name__ == "__main__":
    unittest.main()
