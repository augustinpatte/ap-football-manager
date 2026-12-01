-- The season-start date the world's transfer windows are laid out from
-- (`Game::transfer_calendar_anchor`). NULL is "not pinned yet": what a save from before this column
-- held in memory, which pins itself from its league's published season start on the first day it is
-- played, so an old save keeps the window dates it was already showing for its current season.
ALTER TABLE game_meta ADD COLUMN transfer_calendar_anchor TEXT;
