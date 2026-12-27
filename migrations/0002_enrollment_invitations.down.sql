-- Rollback is permitted only when no enrollment invitations exist.
LOCK TABLE meet.enrollment_invitations IN ACCESS EXCLUSIVE MODE;
SET LOCAL row_security = off;
DO $guard$
BEGIN
    IF EXISTS (SELECT FROM meet.enrollment_invitations) THEN
        RAISE EXCEPTION 'Restore the last verified snapshot instead of dropping enrollment invitations';
    END IF;
END
$guard$;
DROP TABLE meet.enrollment_invitations;
