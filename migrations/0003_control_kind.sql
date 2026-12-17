-- Control frames: text frames whose payload starts with a firmware tag ({CET} time beacons,
-- {SET} hop settings, {MCP} remote commands). Not chat; stored apart from messages.
DO $$
DECLARE
    c TEXT;
BEGIN
    FOR c IN
        SELECT conname FROM pg_constraint
        WHERE conrelid = 'receptions'::regclass AND contype = 'c'
          AND pg_get_constraintdef(oid) LIKE '%kind%'
    LOOP
        EXECUTE format('ALTER TABLE receptions DROP CONSTRAINT %I', c);
    END LOOP;
END $$;

ALTER TABLE receptions ADD CONSTRAINT receptions_kind_check
    CHECK (kind IN ('message', 'position', 'hey', 'control', 'other'));

UPDATE receptions SET kind = 'control'
WHERE kind = 'message' AND left(text, 5) IN ('{CET}', '{SET}', '{MCP}', '{mcp}');
