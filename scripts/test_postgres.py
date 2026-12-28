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
            up2 = "migrations/0002_enrollment_invitations.up.sql"
            down2 = "migrations/0002_enrollment_invitations.down.sql"
            up3 = "migrations/0003_scheduling_and_public_meetings.up.sql"
            down3 = "migrations/0003_scheduling_and_public_meetings.down.sql"
            sql("-f", up)
            sql("-f", up2)
            sql("-f", up3)
            sql("-f", down3)
            sql("-f", down2)
            sql("-f", down)
            sql("-f", up)
            sql("-f", up2)
            sql("-f", up3)
            sql("-f", "tests/foundation.sql")
            runtime_secret = secrets.token_hex(32)
            admin_token = "tok_" + secrets.token_hex(32)
            # Pass the generated role credential only over stdin, never command arguments.
            setup = f"""CREATE ROLE meet_runtime LOGIN PASSWORD '{runtime_secret}' NOSUPERUSER NOBYPASSRLS;
                GRANT USAGE ON SCHEMA meet TO meet_runtime;
                GRANT SELECT ON meet.organizations, meet.users, meet.memberships,
                    meet.challenges, meet.sessions, meet.enrollment_invitations,
                    meet.meetings, meet.participants, meet.ballots,
                    meet.ballot_voters, meet.consent_decisions, meet.recordings TO meet_runtime;
                GRANT UPDATE (name) ON meet.organizations TO meet_runtime;
                GRANT UPDATE (revoked_at) ON meet.memberships TO meet_runtime;
                GRANT INSERT (org_id,user_id,role) ON meet.memberships TO meet_runtime;
                GRANT INSERT, UPDATE ON meet.users, meet.challenges, meet.sessions,
                    meet.enrollment_invitations, meet.meetings, meet.participants,
                    meet.ballots, meet.consent_decisions, meet.recordings TO meet_runtime;
                GRANT INSERT ON meet.ballot_voters, meet.audit_events TO meet_runtime;
                UPDATE meet.organizations SET recording_enabled = true
                    WHERE org_id = '10000000-0000-4000-8000-000000000001';
                UPDATE meet.users SET verified_at = now()
                    WHERE org_id = '10000000-0000-4000-8000-000000000001'
                    AND user_id = '10000000-0000-4000-8000-000000000001';
                UPDATE meet.memberships SET role = 'administrator'
                    WHERE org_id = '10000000-0000-4000-8000-000000000001'
                    AND user_id = '10000000-0000-4000-8000-000000000001';
                INSERT INTO meet.sessions (org_id, user_id, token_digest, expires_at)
                    VALUES ('10000000-0000-4000-8000-000000000001',
                            '10000000-0000-4000-8000-000000000001',
                            sha256('{admin_token}'::bytea),
                            now() + interval '1 hour');"""
            client = binaries / ("psql.exe" if os.name == "nt" else "psql")
            subprocess.run([str(client), "-X", "-1", "-v", "ON_ERROR_STOP=1"],
                           input=setup, text=True, env=env, check=True, timeout=30)
            identity_env = {key: value for key, value in env.items() if not key.startswith("PG")}
            identity_env["MEET_FIXTURE_DATABASE"] = (
                f"postgres://meet_runtime:{runtime_secret}@127.0.0.1:{port}/postgres?sslmode=disable"
            )
            identity_env["MEET_FIXTURE_ADMIN_TOKEN"] = admin_token
            subprocess.run(["cargo", "test", "--locked", "--features", "identity",
                            "--test", "identity", "--", "--ignored", "--exact", "identity_lifecycle"],
                           env=identity_env, cwd=ROOT, check=True, timeout=600)
            subprocess.run(["cargo", "test", "--locked", "--features", "identity",
                            "--test", "meetings", "--", "--ignored", "--exact", "meetings_consent_lifecycle"],
                           env=identity_env, cwd=ROOT, check=True, timeout=600)
            subprocess.run(["cargo", "test", "--locked", "--features", "session-api",
                            "--test", "session_http", "--", "--ignored", "--exact", "session_http_contract"],
                           env=identity_env, cwd=ROOT, check=True, timeout=600)
            snapshot = str(base / "backup")
            run("pg_dump", "-Fc", "-f", snapshot, "postgres")
            run("createdb", "restored")
            run("pg_restore", "--exit-on-error", "-d", "restored", snapshot)
            sql("-d", "restored", "-c", "DO $$ BEGIN IF (SELECT count(*) FROM meet.organizations) <> 2 OR (SELECT count(*) FROM meet.consent_decisions) <> 4 THEN RAISE EXCEPTION 'restore mismatch'; END IF; END $$;")
            print("Fresh migration, rollback, tenant checks and restore passed.")
        finally:
            if (data / "postmaster.pid").exists():
                run("pg_ctl", "-D", str(data), "-m", "fast", "-w", "stop")


if __name__ == "__main__":
    main()
