"""Inspect the Git index without logging paths, matches or credential values."""

import re
import subprocess
import sys


def forbidden(path: str) -> bool:
    *folders, name = path.casefold().split("/")
    if set(folders) & {"data", "backups", "recordings", "secrets"}:
        return True
    if name == ".env.example":
        return False
    return bool(re.search(
        r"^\.env(?:\.|$)|vault.*\.json|^id_(?:rsa|ed25519)$|"
        r"\.(?:db|sqlite3?|sql|bak|dump|tar|zip|7z|pem|key|p12|pfx|"
        r"rec|wav|mp4|webm|mkv|ogg|m4a|mp3|flac|mov)(?:$|[.~-])",
        name,
    ))


def account_fields(blob: bytes) -> bool:
    return bool(re.search(
        rb'"(?:password_hash|verification_code|session_token)"\s*:\s*"[^"]+"',
        blob, re.IGNORECASE,
    ))


def main() -> int:
    entries = subprocess.check_output(["git", "ls-files", "-sz"]).split(b"\0")
    for entry in filter(None, entries):
        header, path = entry.split(b"\t", 1)
        mode, oid, stage = header.split()
        if stage != b"0" or mode == b"160000" or forbidden(path.decode("utf8", "replace")):
            return 1
        if account_fields(subprocess.check_output(["git", "cat-file", "blob", oid.decode()])):
            return 1
    return 0


if __name__ == "__main__":
    if main():
        sys.exit("Blocked sensitive path, account data or unsupported index entry.")
