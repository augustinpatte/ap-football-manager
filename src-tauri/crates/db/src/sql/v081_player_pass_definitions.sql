-- V81: which definition of a pass a folded player total was counted in.
--
-- The classic engine logs the moves that make up a chain of play, the managed engine counts every
-- pass, and a match from before provenance was recorded cannot say: three quantities that are never
-- added together. Folding old seasons into `player_stat_totals` used to pool them. Each total now
-- also keeps, per definition, the minutes the passes were recorded over, the passes completed and
-- the passes attempted. Rows written before this version hold 0 in all nine: their passes stay in
-- the pooled `passes_*` columns with no recorded definition, and nothing is reconstructed.
ALTER TABLE player_stat_totals ADD COLUMN chain_pass_minutes INTEGER NOT NULL DEFAULT 0;
ALTER TABLE player_stat_totals ADD COLUMN chain_passes_completed INTEGER NOT NULL DEFAULT 0;
ALTER TABLE player_stat_totals ADD COLUMN chain_passes_attempted INTEGER NOT NULL DEFAULT 0;
ALTER TABLE player_stat_totals ADD COLUMN spatial_pass_minutes INTEGER NOT NULL DEFAULT 0;
ALTER TABLE player_stat_totals ADD COLUMN spatial_passes_completed INTEGER NOT NULL DEFAULT 0;
ALTER TABLE player_stat_totals ADD COLUMN spatial_passes_attempted INTEGER NOT NULL DEFAULT 0;
ALTER TABLE player_stat_totals ADD COLUMN unknown_pass_minutes INTEGER NOT NULL DEFAULT 0;
ALTER TABLE player_stat_totals ADD COLUMN unknown_passes_completed INTEGER NOT NULL DEFAULT 0;
ALTER TABLE player_stat_totals ADD COLUMN unknown_passes_attempted INTEGER NOT NULL DEFAULT 0;
