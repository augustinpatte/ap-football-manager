-- V78: which competition a recorded match belongs to.
--
-- A match's row carried only the kind of competition, so two leagues of two countries could not be
-- told apart. NULL means not recorded: every row written before this version, and a friendly. No
-- row is filled in here; a reader establishes an old match's competition only from an exact record
-- of its fixture (live competitions and archived editions).
ALTER TABLE match_stat_fixtures ADD COLUMN competition_ref INTEGER;
