-- What the manager has said to his players and to the press: one row, the JSON of
-- domain::interactions::InteractionLedger. A save from before it existed has no row and loads as
-- an empty ledger.
CREATE TABLE manager_interactions (
    id          INTEGER PRIMARY KEY CHECK (id = 1),
    state_json  TEXT NOT NULL
);
