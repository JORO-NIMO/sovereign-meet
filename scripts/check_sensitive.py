"""Inspect the index and optionally branch and tag history without logging paths, matches or credential values."""

import argparse
import re
import subprocess
import sys


def forbidden(path: str) -> bool:
    if re.fullmatch(r"migrations/[0-9]{4}_[a-z_]+\.(up|down)\.sql", path) or path == "tests/foundation.sql":
        return False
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
    # UTF-16 and UTF-32 ledgers can be exported by Windows tools.
    if b"\x00" in blob:
        blob = blob.replace(b"\x00", b"")
    return bool(re.search(
        rb'"(?:password_hash|verification_code|session_token)"\s*:\s*"[^"]+"',
        blob, re.IGNORECASE,
    ))


def git(*args: str) -> bytes:
    return subprocess.check_output(
        ["git", "--no-replace-objects", *args], stderr=subprocess.DEVNULL
    )


# Removed example outputs and compiler archive. No exception for a re-addition.
REVIEWED_COMMIT = b"f5ddcce8b2affd27bc903d1027a2bc48c4f437dc"
REVIEWED_OBJECTS = {
    b"consensual_meeting.rec": b"6b86f07a870c2bedc6d57481b6660c446d4ba16c",
    b"test_solo_recording.wav": b"f26ffc95e9cfd64b4a57c5a9cdb67f3160966f37",
    b"tcc.zip": b"0e1923c661e22ef5c174fea4605929c7cb0de61e",
}


def collect_blobs(history: bool) -> set[bytes]:
    objects: set[bytes] = set()
    for entry in filter(None, git("ls-files", "-sz").split(b"\0")):
        header, path = entry.split(b"\t", 1)
        mode, oid, stage = header.split()
        if stage != b"0" or mode == b"160000" or forbidden(path.decode("utf8", "replace")):
            raise SensitiveData
        objects.add(oid)
    if history:
        if git("rev-parse", "--is-shallow-repository").strip() != b"false":
            raise ValueError("Incomplete repository")
        changes = git(
            "log", "--raw", "--root", "-m", "--no-renames", "--no-abbrev",
            "--format=commit:%H", "-z", "--diff-filter=AMT", "--branches", "--tags",
            "--remotes", "HEAD",
        )
        entries = iter(changes.split(b"\0"))
        commit = b""
        for header in entries:
            if header.startswith(b"commit:"):
                commit = header[7:]
                continue
            if not header:
                continue
            _, mode, _, oid, _ = header.split()
            path = next(entries)
            reviewed = commit == REVIEWED_COMMIT and REVIEWED_OBJECTS.get(path) == oid
            if mode == b"160000" or (not reviewed and forbidden(path.decode("utf8", "replace"))):
                raise SensitiveData
            objects.add(oid)
    return objects


class SensitiveData(Exception):
    """A policy violation. Never include the offending data in this exception."""


def scan(objects: set[bytes]) -> None:
    with subprocess.Popen(
        ["git", "--no-replace-objects", "cat-file", "--batch"],
        stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL,
    ) as proc:
        if proc.stdin is None or proc.stdout is None:
            raise OSError("Missing Git pipes")
        try:
            for oid in objects:
                proc.stdin.write(oid + b"\n")
                proc.stdin.flush()
                actual, kind, size = proc.stdout.readline().split()
                length = int(size)
                if actual != oid or kind != b"blob" or not 0 <= length <= 32 * 1024**2:
                    raise ValueError("Invalid or oversized blob")
                data = proc.stdout.read(length)
                if len(data) != length or proc.stdout.read(1) != b"\n":
                    raise ValueError("Incomplete blob")
                if account_fields(data):
                    raise SensitiveData
        finally:
            proc.stdin.close()
        if proc.wait() != 0:
            raise OSError("Git failed")


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--history", action="store_true", help="Also check all local branches, remote branches and tags")
    try:
        scan(collect_blobs(parser.parse_args().history))
    except SensitiveData:
        print("Blocked sensitive path, account data or unsupported index entry.", file=sys.stderr)
        return 1
    except (OSError, ValueError, StopIteration, subprocess.SubprocessError):
        print("Scan incomplete. Check full history and the 32 MiB per-file limit.", file=sys.stderr)
        return 2
    return 0


if __name__ == "__main__":
    sys.exit(main())
