ALTER TABLE receptions ADD COLUMN first_id UUID;

WITH ordered AS (
    SELECT id, msg_id, origin, received_at, copy,
        CASE WHEN received_at - lag(received_at) OVER w <= interval '10 minutes' THEN 0 ELSE 1 END AS starts
    FROM receptions
    WHERE msg_id IS NOT NULL
    WINDOW w AS (PARTITION BY msg_id, origin ORDER BY received_at, copy, id)
), grouped AS (
    SELECT id, msg_id, origin, received_at, copy,
        sum(starts) OVER (PARTITION BY msg_id, origin ORDER BY received_at, copy, id) AS grp
    FROM ordered
), numbered AS (
    SELECT id, first_value(id) OVER g AS first_id, row_number() OVER g AS n
    FROM grouped
    WINDOW g AS (PARTITION BY msg_id, origin, grp ORDER BY received_at, copy, id)
)
UPDATE receptions r SET first_id = numbered.first_id, copy = numbered.n
FROM numbered
WHERE r.id = numbered.id;

UPDATE receptions SET first_id = id, copy = 1 WHERE msg_id IS NULL;

ALTER TABLE receptions
    ALTER COLUMN first_id SET NOT NULL,
    ADD CONSTRAINT receptions_first_check CHECK ((copy = 1) = (first_id = id));

CREATE INDEX receptions_first_id ON receptions (first_id) WHERE copy > 1;
