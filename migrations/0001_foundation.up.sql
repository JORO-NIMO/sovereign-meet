CREATE SCHEMA meet;
REVOKE ALL ON SCHEMA meet FROM PUBLIC;

CREATE TABLE meet.organizations (
    org_id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    name text NOT NULL CHECK (length(btrim(name)) BETWEEN 1 AND 160),
    disabled_at timestamptz,
    recording_enabled boolean NOT NULL DEFAULT false,
    inference_enabled boolean NOT NULL DEFAULT false
);

CREATE TABLE meet.users (
    org_id uuid NOT NULL REFERENCES meet.organizations,
    user_id uuid NOT NULL DEFAULT gen_random_uuid(),
    email text NOT NULL CHECK (email = lower(btrim(email)) AND length(email) BETWEEN 3 AND 254),
    password_phc text CHECK (password_phc LIKE '$argon2id$%'),
    verified_at timestamptz,
    disabled_at timestamptz,
    PRIMARY KEY (org_id, user_id),
    UNIQUE (org_id, email)
);

CREATE TYPE meet.org_role AS ENUM ('member', 'administrator');
CREATE TABLE meet.memberships (
    org_id uuid NOT NULL,
    user_id uuid NOT NULL,
    role meet.org_role NOT NULL DEFAULT 'member',
    revoked_at timestamptz,
    PRIMARY KEY (org_id, user_id),
    FOREIGN KEY (org_id, user_id) REFERENCES meet.users
);

CREATE TABLE meet.sessions (
    org_id uuid NOT NULL,
    session_id uuid NOT NULL DEFAULT gen_random_uuid(),
    user_id uuid NOT NULL,
    token_digest bytea NOT NULL UNIQUE CHECK (octet_length(token_digest) = 32),
    issued_at timestamptz NOT NULL DEFAULT now(),
    expires_at timestamptz NOT NULL CHECK (expires_at > issued_at),
    revoked_at timestamptz,
    PRIMARY KEY (org_id, session_id),
    FOREIGN KEY (org_id, user_id) REFERENCES meet.memberships
);
CREATE INDEX active_sessions ON meet.sessions (org_id, user_id) WHERE revoked_at IS NULL;

CREATE TABLE meet.challenges (
    org_id uuid NOT NULL,
    challenge_id uuid NOT NULL DEFAULT gen_random_uuid(),
    user_id uuid NOT NULL,
    purpose text NOT NULL CHECK (purpose IN ('verify','reset')),
    token_digest bytea NOT NULL UNIQUE CHECK (octet_length(token_digest) = 32),
    attempts smallint NOT NULL DEFAULT 0 CHECK (attempts BETWEEN 0 AND 5),
    issued_at timestamptz NOT NULL DEFAULT now(),
    expires_at timestamptz NOT NULL CHECK (expires_at > issued_at AND expires_at <= issued_at + interval '30 minutes'),
    consumed_at timestamptz,
    PRIMARY KEY (org_id, challenge_id),
    FOREIGN KEY (org_id, user_id) REFERENCES meet.users
);
CREATE UNIQUE INDEX single_challenge ON meet.challenges (org_id, user_id, purpose) WHERE consumed_at IS NULL;

CREATE TABLE meet.media_nodes (
    org_id uuid NOT NULL REFERENCES meet.organizations,
    node_id uuid NOT NULL DEFAULT gen_random_uuid(),
    site text NOT NULL CHECK (btrim(site) <> ''),
    last_seen timestamptz,
    draining boolean NOT NULL DEFAULT true,
    PRIMARY KEY (org_id, node_id)
);

CREATE TABLE meet.meetings (
    org_id uuid NOT NULL,
    meeting_id uuid NOT NULL DEFAULT gen_random_uuid(),
    host_id uuid NOT NULL,
    home_node uuid,
    roster_revision bigint NOT NULL DEFAULT 0 CHECK (roster_revision >= 0),
    created_at timestamptz NOT NULL DEFAULT now(),
    ended_at timestamptz CHECK (ended_at >= created_at),
    PRIMARY KEY (org_id, meeting_id),
    FOREIGN KEY (org_id, host_id) REFERENCES meet.memberships,
    FOREIGN KEY (org_id, home_node) REFERENCES meet.media_nodes
);

CREATE TABLE meet.invitations (
    org_id uuid NOT NULL,
    meeting_id uuid NOT NULL,
    invitation_id uuid NOT NULL DEFAULT gen_random_uuid(),
    issued_by uuid NOT NULL,
    token_digest bytea NOT NULL UNIQUE CHECK (octet_length(token_digest) = 32),
    issued_at timestamptz NOT NULL DEFAULT now(),
    expires_at timestamptz NOT NULL CHECK (expires_at > issued_at),
    consumed_at timestamptz,
    revoked_at timestamptz,
    PRIMARY KEY (org_id, invitation_id),
    FOREIGN KEY (org_id, meeting_id) REFERENCES meet.meetings,
    FOREIGN KEY (org_id, issued_by) REFERENCES meet.memberships
);

CREATE TABLE meet.participants (
    org_id uuid NOT NULL,
    meeting_id uuid NOT NULL,
    user_id uuid NOT NULL,
    moderator boolean NOT NULL DEFAULT false,
    admitted_at timestamptz,
    left_at timestamptz CHECK (left_at >= admitted_at),
    PRIMARY KEY (org_id, meeting_id, user_id),
    FOREIGN KEY (org_id, meeting_id) REFERENCES meet.meetings,
    FOREIGN KEY (org_id, user_id) REFERENCES meet.memberships
);

CREATE TABLE meet.ballots (
    org_id uuid NOT NULL,
    meeting_id uuid NOT NULL,
    ballot_id uuid NOT NULL DEFAULT gen_random_uuid(),
    roster_revision bigint NOT NULL CHECK (roster_revision >= 0),
    opened_at timestamptz NOT NULL DEFAULT now(),
    closed_at timestamptz CHECK (closed_at >= opened_at),
    PRIMARY KEY (org_id, meeting_id, ballot_id),
    FOREIGN KEY (org_id, meeting_id) REFERENCES meet.meetings
);
CREATE UNIQUE INDEX single_ballot ON meet.ballots (org_id, meeting_id) WHERE closed_at IS NULL;

CREATE TABLE meet.ballot_voters (
    org_id uuid NOT NULL,
    meeting_id uuid NOT NULL,
    ballot_id uuid NOT NULL,
    user_id uuid NOT NULL,
    PRIMARY KEY (org_id, meeting_id, ballot_id, user_id),
    FOREIGN KEY (org_id, meeting_id, ballot_id) REFERENCES meet.ballots,
    FOREIGN KEY (org_id, meeting_id, user_id) REFERENCES meet.participants
);

CREATE TABLE meet.consent_decisions (
    org_id uuid NOT NULL,
    meeting_id uuid NOT NULL,
    ballot_id uuid NOT NULL,
    user_id uuid NOT NULL,
    approved boolean NOT NULL,
    decided_at timestamptz NOT NULL DEFAULT now(),
    revoked_at timestamptz CHECK (revoked_at IS NULL OR (approved AND revoked_at >= decided_at)),
    PRIMARY KEY (org_id, meeting_id, ballot_id, user_id),
    FOREIGN KEY (org_id, meeting_id, ballot_id, user_id) REFERENCES meet.ballot_voters
);

CREATE TABLE meet.recordings (
    org_id uuid NOT NULL,
    meeting_id uuid NOT NULL,
    ballot_id uuid NOT NULL,
    recording_id uuid NOT NULL DEFAULT gen_random_uuid(),
    object_key text UNIQUE,
    state text NOT NULL DEFAULT 'pending' CHECK (state IN ('pending','active','stopped','failed','deleted')),
    retain_until timestamptz NOT NULL,
    PRIMARY KEY (org_id, recording_id),
    UNIQUE (org_id, meeting_id, ballot_id),
    FOREIGN KEY (org_id, meeting_id, ballot_id) REFERENCES meet.ballots
);

CREATE TABLE meet.audit_events (
    org_id uuid NOT NULL REFERENCES meet.organizations,
    event_id uuid NOT NULL DEFAULT gen_random_uuid(),
    occurred_at timestamptz NOT NULL DEFAULT now(),
    actor_id uuid,
    event_type text NOT NULL CHECK (event_type ~ '^[a-z][a-z_.]{1,63}$'),
    subject_id uuid NOT NULL,
    PRIMARY KEY (org_id, event_id),
    FOREIGN KEY (org_id, actor_id) REFERENCES meet.users
);
CREATE INDEX audit_timeline ON meet.audit_events (org_id, occurred_at);

DO $policies$
DECLARE rel regclass;
BEGIN
    FOR rel IN SELECT oid::regclass FROM pg_class
        WHERE relnamespace = 'meet'::regnamespace AND relkind = 'r'
    LOOP
        EXECUTE format('ALTER TABLE %s ENABLE ROW LEVEL SECURITY', rel);
        EXECUTE format('ALTER TABLE %s FORCE ROW LEVEL SECURITY', rel);
        EXECUTE format($policy$CREATE POLICY tenant_scope ON %s
            USING (org_id = nullif(current_setting('meet.org_id', true), '')::uuid)
            WITH CHECK (org_id = nullif(current_setting('meet.org_id', true), '')::uuid)$policy$, rel);
    END LOOP;
END
$policies$;
