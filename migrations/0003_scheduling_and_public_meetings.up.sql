ALTER TABLE meet.meetings
    ADD COLUMN title text NOT NULL DEFAULT 'Sovereign Meet' CHECK (length(btrim(title)) BETWEEN 1 AND 160),
    ADD COLUMN scheduled_for timestamptz,
    ADD COLUMN is_public boolean NOT NULL DEFAULT false,
    ADD COLUMN waiting_room boolean NOT NULL DEFAULT false;
