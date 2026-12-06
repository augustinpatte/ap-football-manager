-- What an imported source records of a player's career before the game began: JSON of
-- domain::career_background::CareerBackground. Shown on a profile; nothing simulated reads it.
-- A save from before this column has NULL, which loads as no recorded past.
ALTER TABLE players ADD COLUMN background TEXT;
