"""Exercise migrations against a disposable, password-protected local cluster."""

import os
from pathlib import Path
import secrets
import socket
import subprocess
from tempfile import TemporaryDirectory

ROOT = Path(__file__).resolve().parents[1]


def postgres_bin() -> Path:
    if configured := os.environ.get("PG_BIN"):
        return Path(configured).resolve(strict=True)
    if os.name == "nt":
        return Path(os.environ["ProgramFiles"]) / "PostgreSQL" / "16" / "bin"
    return Path(subprocess.check_output(["pg_config", "--bindir"], text=True).strip())


def main() -> None:
    binaries = postgres_bin()
    env = {k: v for k, v in os.environ.items() if not k.startswith("PG")}
    with TemporaryDirectory(prefix="meet-pg-") as tmp:
        base = Path(tmp)
        data = base / "cluster"
        password = base / "init"
        secret = secrets.token_urlsafe(32)
        password.write_text(secret + "\n", encoding="ascii")
        with socket.socket() as probe:
            probe.bind(("127.0.0.1", 0))
            port = str(probe.getsockname()[1])

        def run(tool: str, *args: str) -> None:
            binary = binaries / (tool + ".exe" if os.name == "nt" else tool)
            subprocess.run([str(binary), *args], cwd=ROOT, env=env, check=True, timeout=120)

        run("initdb", "-D", str(data), "-U", "meet_test", "--pwfile", str(password),
            "--auth=scram-sha-256", "--encoding=UTF8", "--locale=C", "--no-sync")
        password.unlink()
        env.update(PGUSER="meet_test", PGHOST="127.0.0.1", PGPORT=port,
                   PGPASSWORD=secret, PGDATABASE="postgres", PGCONNECT_TIMEOUT="5")
        options = f"-h 127.0.0.1 -p {port}"
        if os.name != "nt":
            options += " -c unix_socket_directories=''"
        try:
            run("pg_ctl", "-D", str(data), "-l", str(base / "postgres.log"),
                "-o", options, "-w", "start")

            def sql(*args: str) -> None:
                run("psql", "-X", "-v", "ON_ERROR_STOP=1", "-1", *args)

            up = "migrations/0001_foundation.up.sql"
            down = "migrations/0001_foundation.down.sql"
            sql("-f", up)
            sql("-f", down)
            sql("-f", up)
            sql("-f", "tests/foundation.sql")
            runtime_secret = secrets.token_hex(32)
            # Pass the generated role credential only over stdin, never command arguments.
            setup = f"""CREATE ROLE meet_runtime LOGIN PASSWORD '{runtime_secret}' NOSUPERUSER NOBYPASSRLS;
                GRANT USAGE ON SCHEMA meet TO meet_runtime;
                GRANT SELECT ON meet.organizations, meet.users, meet.memberships,
                    meet.challenges, meet.sessions TO meet_runtime;
                GRANT UPDATE (name) ON meet.organizations TO meet_runtime;
                GRANT UPDATE (revoked_at) ON meet.memberships TO meet_runtime;
                GRANT INSERT (org_id,user_id) ON meet.memberships TO meet_runtime;
                GRANT INSERT, UPDATE ON meet.users, meet.challenges, meet.sessions TO meet_runtime;
                GRANT INSERT ON meet.audit_events TO meet_runtime;"""
            client = binaries / ("psql.exe" if os.name == "nt" else "psql")
            subprocess.run([str(client), "-X", "-1", "-v", "ON_ERROR_STOP=1"],
                           input=setup, text=True, env=env, check=True, timeout=30)
            identity_env = {key: value for key, value in env.items() if not key.startswith("PG")}
            identity_env["MEET_FIXTURE_DATABASE"] = (
                f"postgres://meet_runtime:{runtime_secret}@127.0.0.1:{port}/postgres?sslmode=disable"
            )
            subprocess.run(["cargo", "test", "--locked", "--features", "identity",
                            "--test", "identity", "--", "--ignored", "--exact", "identity_lifecycle"],
                           env=identity_env, cwd=ROOT, check=True, timeout=600)
            subprocess.run(["cargo", "test", "--locked", "--features", "session-api",
                            "--test", "session_http", "--", "--ignored", "--exact", "session_http_contract"],
                           env=identity_env, cwd=ROOT, check=True, timeout=600)
            snapshot = str(base / "backup")
            run("pg_dump", "-Fc", "-f", snapshot, "postgres")
            run("createdb", "restored")
            run("pg_restore", "--exit-on-error", "-d", "restored", snapshot)
            sql("-d", "restored", "-c", "DO $$ BEGIN IF (SELECT count(*) FROM meet.organizations) <> 2 OR (SELECT count(*) FROM meet.consent_decisions) <> 1 THEN RAISE EXCEPTION 'restore mismatch'; END IF; END $$;")
            print("Fresh migration, rollback, tenant checks and restore passed.")
        finally:
            if (data / "postmaster.pid").exists():
                run("pg_ctl", "-D", str(data), "-m", "fast", "-w", "stop")


if __name__ == "__main__":
    main()
