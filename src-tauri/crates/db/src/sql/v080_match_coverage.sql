-- V80: what the engine that wrote a team's match line measured.
--
-- A zero in a line cannot say whether the engine counts that figure at all (the managed engine
-- has no tackle event) or counted none. `coverage` is a bit set written by the engine's own
-- caller. 0 means "not recorded": every row written before this version. Nothing is filled in
-- here and nothing is reconstructed: a reader of an old row keeps using the inference it used.
ALTER TABLE team_match_lines ADD COLUMN coverage INTEGER NOT NULL DEFAULT 0;
