CREATE TABLE meet.enrollment_invitations (
    org_id uuid NOT NULL REFERENCES meet.organizations,
    invitation_id uuid NOT NULL DEFAULT gen_random_uuid(),
    issued_by uuid NOT NULL,
    email text NOT NULL CHECK (email = lower(btrim(email)) AND length(email) BETWEEN 3 AND 254),
    role meet.org_role NOT NULL DEFAULT 'member',
    token_digest bytea NOT NULL UNIQUE CHECK (octet_length(token_digest) = 32),
    issued_at timestamptz NOT NULL DEFAULT now(),
    expires_at timestamptz NOT NULL CHECK (expires_at > issued_at AND expires_at <= issued_at + interval '7 days'),
    consumed_at timestamptz,
    revoked_at timestamptz,
    PRIMARY KEY (org_id, invitation_id),
    FOREIGN KEY (org_id, issued_by) REFERENCES meet.memberships
);

CREATE UNIQUE INDEX active_enrollment_invite
    ON meet.enrollment_invitations (org_id, email)
    WHERE consumed_at IS NULL AND revoked_at IS NULL;

ALTER TABLE meet.enrollment_invitations ENABLE ROW LEVEL SECURITY;
ALTER TABLE meet.enrollment_invitations FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant_scope ON meet.enrollment_invitations
    USING (org_id = nullif(current_setting('meet.org_id', true), '')::uuid)
    WITH CHECK (org_id = nullif(current_setting('meet.org_id', true), '')::uuid);
