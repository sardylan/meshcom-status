ALTER TABLE receptions
    ADD COLUMN header_flags SMALLINT,
    ADD COLUMN last_hw SMALLINT,
    ADD COLUMN route TEXT,
    ADD COLUMN gateway TEXT;

UPDATE receptions SET
    route = CASE
        WHEN hw = 0 THEN 'internet'
        WHEN cardinality(relays) = 0 THEN 'direct'
        ELSE 'relayed'
    END,
    gateway = CASE WHEN hw = 0 THEN relays[1] END;

ALTER TABLE receptions
    ALTER COLUMN route SET NOT NULL,
    ADD CONSTRAINT receptions_route_check CHECK (route IN ('direct', 'relayed', 'internet')),
    ADD CONSTRAINT receptions_gateway_check CHECK (gateway IS NULL OR route = 'internet');

CREATE INDEX receptions_internet ON receptions (received_at) WHERE route = 'internet' AND copy = 1;
