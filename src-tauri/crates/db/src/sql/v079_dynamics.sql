-- V79: matches among a club's folded totals whose match engine counted no tackles (the managed 2D
-- engine), so that a tackles-per-match average divides by the matches that could have had one. Totals
-- folded before this version keep 0 and are averaged over every match, as before.
ALTER TABLE team_stat_totals ADD COLUMN matches_without_tackles INTEGER NOT NULL DEFAULT 0;
