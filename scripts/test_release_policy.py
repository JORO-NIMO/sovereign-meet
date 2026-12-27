"""Check contract coverage and prevent packaging from publishing during the hold."""

from pathlib import Path
import re
import unittest

ROOT = Path(__file__).resolve().parents[1]


class PolicyTests(unittest.TestCase):
    def test_route_inventory(self) -> None:
        code = (ROOT / "src/http.rs").read_text(encoding="utf8")
        routes = set(re.findall(r'"(/api/[^"]+)"\s*=>', code))
        matrix = (ROOT / "docs/THREAT_MODEL.md").read_text(encoding="utf8")
        declared = re.findall(r"^\| (GET|POST|RETIRED) (\/api/\S+) \| ([^|]+) \|", matrix, re.M)
        self.assertTrue(routes)
        self.assertEqual(len(routes), len(declared))
        self.assertEqual(routes, {path for _, path, _ in declared})

    def test_incident_build_is_read_only(self) -> None:
        release = (ROOT / ".github/workflows/release.yml").read_text(encoding="utf8")
        self.assertIn("contents: read", release)
        self.assertIn("uses: ./.github/workflows/security.yml", release)
        for forbidden in ("contents: write", "action-gh-release", "upload-artifact", "gh release", "docker push"):
            self.assertNotIn(forbidden, release)


if __name__ == "__main__":
    unittest.main()
