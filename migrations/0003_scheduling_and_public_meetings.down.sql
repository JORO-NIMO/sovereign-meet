ALTER TABLE meet.meetings
    DROP COLUMN IF EXISTS waiting_room,
    DROP COLUMN IF EXISTS is_public,
    DROP COLUMN IF EXISTS scheduled_for,
    DROP COLUMN IF EXISTS title;
