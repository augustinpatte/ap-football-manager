-- What the game remembers of a career beyond its seasons: milestones, development history and
-- season reviews. One row per part, the JSON of its domain type; a save from before it existed
-- has none and loads every part empty.
CREATE TABLE career_memory_parts (
    part        TEXT PRIMARY KEY,
    state_json  TEXT NOT NULL
);
