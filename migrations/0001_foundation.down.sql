-- Rollback is permitted only before the first tenant has been provisioned.
LOCK TABLE meet.organizations IN ACCESS EXCLUSIVE MODE;
SET LOCAL row_security = off;
DO $guard$
BEGIN
    IF EXISTS (SELECT FROM meet.organizations) THEN
        RAISE EXCEPTION 'Restore the last verified snapshot instead of dropping tenant data';
    END IF;
END
$guard$;
DROP TABLE meet.audit_events, meet.recordings, meet.consent_decisions,
    meet.ballot_voters, meet.ballots, meet.participants, meet.invitations,
    meet.meetings, meet.media_nodes, meet.challenges, meet.sessions,
    meet.memberships, meet.users, meet.organizations;
DROP TYPE meet.org_role;
DROP SCHEMA meet;
