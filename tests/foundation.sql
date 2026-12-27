INSERT INTO meet.organizations (org_id,name) VALUES
('10000000-0000-4000-8000-000000000001','North'),
('10000000-0000-4000-8000-000000000002','South');
INSERT INTO meet.users (org_id,user_id,email)
SELECT org_id,org_id,'person@example.invalid' FROM meet.organizations;
INSERT INTO meet.memberships (org_id,user_id) SELECT org_id,user_id FROM meet.users;
INSERT INTO meet.meetings (org_id,meeting_id,host_id) SELECT org_id,org_id,user_id FROM meet.memberships;
INSERT INTO meet.participants (org_id,meeting_id,user_id,admitted_at)
SELECT org_id,meeting_id,host_id,now() FROM meet.meetings;
INSERT INTO meet.ballots (org_id,meeting_id,ballot_id,roster_revision)
SELECT org_id,meeting_id,meeting_id,roster_revision FROM meet.meetings;
INSERT INTO meet.ballot_voters SELECT org_id,meeting_id,ballot_id,org_id FROM meet.ballots;
INSERT INTO meet.consent_decisions (org_id,meeting_id,ballot_id,user_id,approved)
SELECT org_id,meeting_id,ballot_id,user_id,true FROM meet.ballot_voters ORDER BY org_id LIMIT 1;

DO $constraints$
DECLARE
    north uuid := '10000000-0000-4000-8000-000000000001';
    south uuid := '10000000-0000-4000-8000-000000000002';
BEGIN
    BEGIN
        INSERT INTO meet.meetings (org_id,host_id) VALUES (north,south);
        RAISE EXCEPTION 'Cross-tenant host accepted';
    EXCEPTION WHEN foreign_key_violation THEN NULL;
    END;
    BEGIN
        INSERT INTO meet.consent_decisions SELECT * FROM meet.consent_decisions;
        RAISE EXCEPTION 'Duplicate voter accepted';
    EXCEPTION WHEN unique_violation THEN NULL;
    END;
    BEGIN
        INSERT INTO meet.consent_decisions (org_id,meeting_id,ballot_id,user_id,approved)
        VALUES (south,south,south,north,true);
        RAISE EXCEPTION 'Unknown voter accepted';
    EXCEPTION WHEN foreign_key_violation THEN NULL;
    END;
    BEGIN
        INSERT INTO meet.sessions (org_id,user_id,token_digest,expires_at)
        VALUES (north,north,decode(repeat('01',32),'hex'),now());
        RAISE EXCEPTION 'Expired session accepted';
    EXCEPTION WHEN check_violation THEN NULL;
    END;
END
$constraints$;

CREATE ROLE meet_fixture NOLOGIN NOSUPERUSER NOBYPASSRLS;
GRANT USAGE ON SCHEMA meet TO meet_fixture;
GRANT SELECT, INSERT ON ALL TABLES IN SCHEMA meet TO meet_fixture;
SET LOCAL ROLE meet_fixture;
DO $scope$
BEGIN
    IF EXISTS (SELECT FROM meet.users) THEN RAISE EXCEPTION 'Unscoped read'; END IF;
    PERFORM set_config('meet.org_id','10000000-0000-4000-8000-000000000001',true);
    IF (SELECT count(*) FROM meet.users) <> 1 THEN RAISE EXCEPTION 'Tenant scope broken'; END IF;
    BEGIN
        INSERT INTO meet.users (org_id,email)
        VALUES ('10000000-0000-4000-8000-000000000002','another@example.invalid');
        RAISE EXCEPTION 'Cross-tenant write accepted';
    EXCEPTION WHEN insufficient_privilege THEN NULL;
    END;
END
$scope$;
RESET ROLE;
