use crate::league::FixtureCompetition;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Seasons of match-by-match lines a career keeps (the current one and the four before it).
///
/// A line costs about 500 bytes of memory and 45 on disk, and a season plays some 50,000 of them
/// in a populated world; kept for every season, thirty seasons hold over 800 MB. What the screens
/// read of older seasons is only what they add up to, which [`StatsState::fold_old_seasons`]
/// keeps; the recent matches they list are never older than this.
pub const SEASONS_OF_LINES_KEPT: u32 = 5;

/// The most recent lines of one player or team kept whatever their age, so "recent matches" of
/// someone who has not played for years still lists his last ones.
pub const LATEST_LINES_KEPT_PER_SUBJECT: usize = 5;

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct StatsState {
    pub player_matches: Vec<PlayerMatchStatsRecord>,
    pub team_matches: Vec<TeamMatchStatsRecord>,
    /// What the lines of seasons no longer kept add up to, per player.
    pub player_totals: Vec<PlayerStatsTotals>,
    /// What the lines of seasons no longer kept add up to, per team.
    pub team_totals: Vec<TeamStatsTotals>,
    /// How many times lines have been folded into the totals. The file keeps the epoch its totals
    /// were written at; a memory that is ahead of it is saved in full, because a fold removes lines
    /// from anywhere in the history, not just its end.
    pub totals_epoch: u64,
    /// The newest season a line has been appended for: when a newer one arrives, the seasons that
    /// fall out of the window are folded. Not saved; the first append after a load sets it.
    #[serde(skip)]
    pub newest_season: u32,
}

/// A player's passes under one definition of a pass, over the minutes they were recorded in.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct PassSums {
    pub minutes: u32,
    pub completed: u32,
    pub attempted: u32,
}

impl PassSums {
    /// Adds what one player line recorded.
    pub fn add(&mut self, record: &PlayerMatchStatsRecord) {
        self.minutes += u32::from(record.minutes_played);
        self.completed += u32::from(record.passes_completed);
        self.attempted += u32::from(record.passes_attempted);
    }

    /// Adds another set of sums of the same definition.
    pub fn merge(&mut self, other: PassSums) {
        self.minutes += other.minutes;
        self.completed += other.completed;
        self.attempted += other.attempted;
    }
}

/// The sums the statistics overviews read, over lines that are no longer kept one by one.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct PlayerStatsTotals {
    pub player_id: String,
    pub minutes_played: u32,
    pub shots: u32,
    pub shots_on_target: u32,
    pub passes_completed: u32,
    pub passes_attempted: u32,
    pub tackles_won: u32,
    pub interceptions: u32,
    pub fouls_committed: u32,
    /// Of `passes_completed` and `passes_attempted`, what was counted under each definition of a
    /// pass, with the minutes it was recorded over (schema v081). Folded lines lose their team
    /// line's provenance, so it is kept here: passes of different definitions are never one
    /// quantity. What the three leave out of the pooled total (a line no definition could claim, or
    /// totals folded before this was kept) has no recorded definition.
    pub chain_passes: PassSums,
    pub spatial_passes: PassSums,
    pub unknown_passes: PassSums,
}

impl PlayerStatsTotals {
    /// [`Self::add`], and the passes filed under `family` when the match's provenance says which
    /// definition they follow (`None`: no definition can claim them).
    pub fn add_with_pass_family(
        &mut self,
        record: &PlayerMatchStatsRecord,
        family: Option<PassFamily>,
    ) {
        self.add(record);
        match family {
            Some(PassFamily::Chain) => self.chain_passes.add(record),
            Some(PassFamily::Spatial) => self.spatial_passes.add(record),
            Some(PassFamily::Unknown) => self.unknown_passes.add(record),
            None => {}
        }
    }

    pub fn add(&mut self, record: &PlayerMatchStatsRecord) {
        self.minutes_played += u32::from(record.minutes_played);
        self.shots += u32::from(record.shots);
        self.shots_on_target += u32::from(record.shots_on_target);
        self.passes_completed += u32::from(record.passes_completed);
        self.passes_attempted += u32::from(record.passes_attempted);
        self.tackles_won += u32::from(record.tackles_won);
        self.interceptions += u32::from(record.interceptions);
        self.fouls_committed += u32::from(record.fouls_committed);
    }
}

/// The sums the team overview reads, over lines that are no longer kept one by one.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct TeamStatsTotals {
    pub team_id: String,
    pub matches_played: u32,
    /// Matches among them whose engine counted no tackles (the managed 2D engine). Absent in
    /// totals folded before it was kept, which then count every match.
    #[serde(default)]
    pub matches_without_tackles: u32,
    pub goals_for: u32,
    pub goals_against: u32,
    pub possession_total: u32,
    pub shots: u32,
    pub shots_on_target: u32,
    pub passes_completed: u32,
    pub passes_attempted: u32,
    pub tackles_won: u32,
    pub interceptions: u32,
    pub fouls_committed: u32,
}

impl TeamStatsTotals {
    pub fn add(&mut self, record: &TeamMatchStatsRecord) {
        self.matches_played += 1;
        self.matches_without_tackles += u32::from(!record.counts_tackles());
        self.goals_for += u32::from(record.goals_for);
        self.goals_against += u32::from(record.goals_against);
        self.possession_total += u32::from(record.possession_pct);
        self.shots += u32::from(record.shots);
        self.shots_on_target += u32::from(record.shots_on_target);
        self.passes_completed += u32::from(record.passes_completed);
        self.passes_attempted += u32::from(record.passes_attempted);
        self.tackles_won += u32::from(record.tackles_won);
        self.interceptions += u32::from(record.interceptions);
        self.fouls_committed += u32::from(record.fouls_committed);
    }
}

impl StatsState {
    /// A history of exactly these lines, with nothing folded.
    pub fn with_lines(
        player_matches: Vec<PlayerMatchStatsRecord>,
        team_matches: Vec<TeamMatchStatsRecord>,
    ) -> Self {
        Self {
            player_matches,
            team_matches,
            ..Self::default()
        }
    }

    /// Adds `other`'s lines (a capture: its totals and epoch are not carried over); when they reach a newer season than any before, the seasons that have
    /// fallen out of the window of [`SEASONS_OF_LINES_KEPT`] are folded into the totals.
    pub fn append(&mut self, other: StatsState) {
        let newest = other
            .player_matches
            .iter()
            .map(|r| r.season)
            .chain(other.team_matches.iter().map(|r| r.season))
            .max()
            .unwrap_or(0);
        self.player_matches.extend(other.player_matches);
        self.team_matches.extend(other.team_matches);
        if newest > self.newest_season {
            self.newest_season = newest;
            self.fold_old_seasons(newest);
        }
    }

    /// The definition each player line's passes follow, in line order: the one its own club's team
    /// line for the match recorded (`None` when that is not kept or says no player passes were
    /// recorded). Read before either set of lines is thinned.
    fn pass_families_of_player_lines(&self) -> Vec<Option<PassFamily>> {
        let sides_with_passes: std::collections::HashSet<(&str, &str)> = self
            .player_matches
            .iter()
            .filter(|record| record.passes_attempted > 0)
            .map(|record| (record.fixture_id.as_str(), record.team_id.as_str()))
            .collect();
        let team_lines: HashMap<(&str, &str), &TeamMatchStatsRecord> = self
            .team_matches
            .iter()
            .map(|line| ((line.fixture_id.as_str(), line.team_id.as_str()), line))
            .collect();
        self.player_matches
            .iter()
            .map(|record| {
                let side = (record.fixture_id.as_str(), record.team_id.as_str());
                team_lines
                    .get(&side)
                    .and_then(|team| team.player_pass_family(sides_with_passes.contains(&side)))
            })
            .collect()
    }

    /// Folds the lines older than the window ending at `current_season` into the totals, except the
    /// latest [`LATEST_LINES_KEPT_PER_SUBJECT`] of each player and team. What the overviews add up
    /// is unchanged by it; the lines it removes are the ones no screen lists.
    pub fn fold_old_seasons(&mut self, current_season: u32) {
        let first_kept = current_season.saturating_sub(SEASONS_OF_LINES_KEPT - 1);
        if first_kept == 0 {
            return;
        }
        let lines_before = self.player_matches.len() + self.team_matches.len();
        let mut seen: HashMap<&str, usize> = HashMap::new();
        let mut folded_players = vec![false; self.player_matches.len()];
        for (index, record) in self.player_matches.iter().enumerate().rev() {
            let latest = seen.entry(record.player_id.as_str()).or_default();
            *latest += 1;
            folded_players[index] =
                record.season < first_kept && *latest > LATEST_LINES_KEPT_PER_SUBJECT;
        }
        // A team line also says which definition of a pass its side's player lines follow, so one
        // that a kept player line still needs is kept too (bounded: at most the latest lines kept
        // per player); otherwise the definition is lost when that player line is folded later.
        let needed_by_kept_players: std::collections::HashSet<(&str, &str)> = self
            .player_matches
            .iter()
            .zip(&folded_players)
            .filter(|(_, folded)| !**folded)
            .map(|(record, _)| (record.fixture_id.as_str(), record.team_id.as_str()))
            .collect();
        let mut seen: HashMap<&str, usize> = HashMap::new();
        let mut folded_teams = vec![false; self.team_matches.len()];
        for (index, record) in self.team_matches.iter().enumerate().rev() {
            let latest = seen.entry(record.team_id.as_str()).or_default();
            *latest += 1;
            folded_teams[index] = record.season < first_kept
                && *latest > LATEST_LINES_KEPT_PER_SUBJECT
                && !needed_by_kept_players
                    .contains(&(record.fixture_id.as_str(), record.team_id.as_str()));
        }

        let families = self.pass_families_of_player_lines();
        let mut players: HashMap<String, PlayerStatsTotals> = self
            .player_totals
            .drain(..)
            .map(|totals| (totals.player_id.clone(), totals))
            .collect();
        let mut index = 0;
        self.player_matches.retain(|record| {
            let fold = folded_players[index];
            let family = families[index];
            index += 1;
            if fold {
                players
                    .entry(record.player_id.clone())
                    .or_insert_with(|| PlayerStatsTotals {
                        player_id: record.player_id.clone(),
                        ..PlayerStatsTotals::default()
                    })
                    .add_with_pass_family(record, family);
            }
            !fold
        });
        let mut teams: HashMap<String, TeamStatsTotals> = self
            .team_totals
            .drain(..)
            .map(|totals| (totals.team_id.clone(), totals))
            .collect();
        let mut index = 0;
        self.team_matches.retain(|record| {
            let fold = folded_teams[index];
            index += 1;
            if fold {
                teams
                    .entry(record.team_id.clone())
                    .or_insert_with(|| TeamStatsTotals {
                        team_id: record.team_id.clone(),
                        ..TeamStatsTotals::default()
                    })
                    .add(record);
            }
            !fold
        });
        if self.player_matches.len() + self.team_matches.len() != lines_before {
            self.totals_epoch += 1;
        }
        // Sorted, so the same history always saves the same bytes.
        self.player_totals = players.into_values().collect();
        self.player_totals
            .sort_by(|a, b| a.player_id.cmp(&b.player_id));
        self.team_totals = teams.into_values().collect();
        self.team_totals.sort_by(|a, b| a.team_id.cmp(&b.team_id));
    }

    /// The totals of each of `player_ids` that has any history: what was folded plus every line
    /// still kept. A player with no history at all is not in the result.
    pub fn player_history_totals(
        &self,
        player_ids: &std::collections::HashSet<String>,
    ) -> HashMap<String, PlayerStatsTotals> {
        let mut totals: HashMap<String, PlayerStatsTotals> = self
            .player_totals
            .iter()
            .filter(|t| player_ids.contains(&t.player_id))
            .map(|t| (t.player_id.clone(), t.clone()))
            .collect();
        for record in &self.player_matches {
            if player_ids.contains(&record.player_id) {
                totals
                    .entry(record.player_id.clone())
                    .or_insert_with(|| PlayerStatsTotals {
                        player_id: record.player_id.clone(),
                        ..PlayerStatsTotals::default()
                    })
                    .add(record);
            }
        }
        totals
    }

    /// The totals of `team_id`: what was folded plus every line still kept. `None` when the team
    /// has no history at all.
    pub fn team_history_totals(&self, team_id: &str) -> Option<TeamStatsTotals> {
        let mut totals = self
            .team_totals
            .iter()
            .find(|t| t.team_id == team_id)
            .cloned();
        for record in self.team_matches.iter().filter(|r| r.team_id == team_id) {
            totals
                .get_or_insert_with(|| TeamStatsTotals {
                    team_id: team_id.to_string(),
                    ..TeamStatsTotals::default()
                })
                .add(record);
        }
        totals
    }
}

/// Whether one player's cards in one match sent him off: a red card, or a second yellow. The two
/// engines record a second yellow differently (one also counts a red, one only two yellows), and
/// lines already saved keep whichever it was, so the dismissal is read from both counters. Only
/// meaningful for a single match: two yellows of a season's total send nobody off.
pub fn is_dismissal(yellow_cards: u8, red_cards: u8) -> bool {
    red_cards > 0 || yellow_cards >= 2
}

/// A side's dismissals in one match: the players its timeline sends off (a red card or a second
/// yellow), once each, and never fewer than the engine's own red-card total.
pub fn dismissal_total<'a>(reported: u8, sent_off: impl Iterator<Item = Option<&'a str>>) -> u8 {
    let players: std::collections::BTreeSet<Option<&str>> = sent_off.collect();
    reported.max(u8::try_from(players.len()).unwrap_or(u8::MAX))
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct PlayerMatchStatsRecord {
    pub fixture_id: String,
    pub season: u32,
    pub matchday: u32,
    pub date: String,
    pub competition: FixtureCompetition,
    /// The competition itself (schema v078). Empty for a line recorded before, or a friendly.
    #[serde(default)]
    pub competition_id: String,
    pub player_id: String,
    pub team_id: String,
    pub opponent_team_id: String,
    pub home_team_id: String,
    pub away_team_id: String,
    pub home_goals: u8,
    pub away_goals: u8,
    pub minutes_played: u8,
    pub goals: u8,
    pub assists: u8,
    pub shots: u8,
    pub shots_on_target: u8,
    pub passes_completed: u8,
    pub passes_attempted: u8,
    pub tackles_won: u8,
    pub interceptions: u8,
    pub fouls_committed: u8,
    pub yellow_cards: u8,
    pub red_cards: u8,
    pub rating: f32,
}

/// What a match engine measured for one side of one match (schema v080).
///
/// A zero in a team line is ambiguous on its own: an engine that never counts tackles and one
/// whose side made none both write 0. The engine that wrote the line says which counters it
/// measures, so a measured zero is told from an unavailable figure by provenance, not by guessing
/// from the value. `0` is a line written before this was recorded: it is read by the older
/// inference (any detail counter non-zero means measured; zero tackles means not counted).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct MatchCoverage(u16);

impl MatchCoverage {
    pub const SHOTS: u16 = 1 << 0;
    pub const PASSES: u16 = 1 << 1;
    /// Each player's own passes are recorded, so they add up to the team's.
    pub const PLAYER_PASSES: u16 = 1 << 2;
    pub const TACKLES: u16 = 1 << 3;
    pub const INTERCEPTIONS: u16 = 1 << 4;
    pub const FOULS: u16 = 1 << 5;
    pub const POSSESSION: u16 = 1 << 6;
    /// The line carries provenance at all.
    const RECORDED: u16 = 1 << 7;
    /// Passes are the classic engine's log of the moves that make up a chain of play (about 26 a
    /// side), not every touch: a different quantity from the managed engine's pass count.
    pub const CHAIN_PASSES: u16 = 1 << 8;
    /// The managed spatial engine wrote the line.
    pub const SPATIAL_ENGINE: u16 = 1 << 9;

    /// The classic engine, instant or live: everything is counted, passes as the chain log.
    pub const CLASSIC: Self = Self(
        Self::RECORDED
            | Self::SHOTS
            | Self::PASSES
            | Self::PLAYER_PASSES
            | Self::TACKLES
            | Self::INTERCEPTIONS
            | Self::FOULS
            | Self::POSSESSION
            | Self::CHAIN_PASSES,
    );
    /// The managed spatial engine: no tackle event exists in it, so tackles are not measured.
    pub const SPATIAL: Self = Self(
        Self::RECORDED
            | Self::SHOTS
            | Self::PASSES
            | Self::PLAYER_PASSES
            | Self::INTERCEPTIONS
            | Self::FOULS
            | Self::POSSESSION
            | Self::SPATIAL_ENGINE,
    );

    pub const fn bits(self) -> u16 {
        self.0
    }

    pub const fn from_bits(bits: u16) -> Self {
        Self(bits)
    }

    /// Whether the writer of the line said what it measured.
    pub const fn is_recorded(self) -> bool {
        self.0 & Self::RECORDED != 0
    }

    /// Whether the engine measured `metric` (one of the associated bit constants): `None` for a
    /// line that predates provenance.
    pub const fn measures(self, metric: u16) -> Option<bool> {
        if self.is_recorded() {
            Some(self.0 & metric != 0)
        } else {
            None
        }
    }

    /// The family of the line's pass counts, which are only comparable within a family.
    pub const fn pass_family(self) -> PassFamily {
        if self.0 & Self::CHAIN_PASSES != 0 {
            PassFamily::Chain
        } else if self.0 & Self::SPATIAL_ENGINE != 0 {
            PassFamily::Spatial
        } else {
            PassFamily::Unknown
        }
    }
}

/// Which definition of a pass a line's pass counts follow.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PassFamily {
    /// The classic engine's chain-of-play log.
    Chain,
    /// The managed engine's pass count.
    Spatial,
    /// A line from before provenance: the family is not known.
    Unknown,
}

impl PassFamily {
    /// The name the screens key their wording on (`chain`, `spatial`, `unknown`).
    pub const fn label(self) -> &'static str {
        match self {
            Self::Chain => "chain",
            Self::Spatial => "spatial",
            Self::Unknown => "unknown",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct TeamMatchStatsRecord {
    pub fixture_id: String,
    pub season: u32,
    pub matchday: u32,
    pub date: String,
    pub competition: FixtureCompetition,
    /// The competition itself (schema v078). Empty for a line recorded before, or a friendly.
    #[serde(default)]
    pub competition_id: String,
    pub team_id: String,
    pub opponent_team_id: String,
    pub home_team_id: String,
    pub away_team_id: String,
    pub goals_for: u8,
    pub goals_against: u8,
    pub possession_pct: u8,
    pub shots: u16,
    pub shots_on_target: u16,
    pub passes_completed: u16,
    pub passes_attempted: u16,
    pub tackles_won: u16,
    pub interceptions: u16,
    pub fouls_committed: u16,
    pub yellow_cards: u8,
    pub red_cards: u8,
    /// What the engine that wrote the line measured (schema v080); unrecorded for older lines.
    #[serde(default)]
    pub coverage: MatchCoverage,
}

impl TeamMatchStatsRecord {
    /// Whether the match engine counted tackles. A line that says what its engine measured is
    /// believed (a classic side with no tackle is a measured zero); an older line is read as
    /// before: a whole side tackling nobody is not a measurement.
    pub fn counts_tackles(&self) -> bool {
        self.coverage
            .measures(MatchCoverage::TACKLES)
            .unwrap_or(self.tackles_won > 0)
    }

    /// Whether a match engine measured the line's detail. A line that records its provenance says
    /// so itself (an engine that measured shots and the rest wrote it, whatever the values). An
    /// older line is read by the inference the game has always used: any detail counter is
    /// non-zero (the rule `PlayerSeasonStats::backfill_detail_minutes` already uses).
    pub fn is_measured(&self) -> bool {
        if self.coverage.is_recorded() {
            return [
                MatchCoverage::SHOTS,
                MatchCoverage::PASSES,
                MatchCoverage::TACKLES,
                MatchCoverage::INTERCEPTIONS,
                MatchCoverage::FOULS,
            ]
            .into_iter()
            .any(|metric| self.coverage.measures(metric) == Some(true));
        }
        self.shots > 0
            || self.shots_on_target > 0
            || self.passes_attempted > 0
            || self.tackles_won > 0
            || self.interceptions > 0
            || self.fouls_committed > 0
    }

    /// The definition of the passes this side's players recorded in the match, or `None` when they
    /// recorded none (the engine did not, or a line from before provenance whose players show no
    /// pass). The one rule the season's rows, the folded totals and the career line all file a
    /// match's passes by. `a_player_passed` says whether any of the side's player lines holds a
    /// pass: all that can be said for a line that predates provenance, whose passes are then of
    /// `Unknown` definition.
    pub fn player_pass_family(&self, a_player_passed: bool) -> Option<PassFamily> {
        match self.coverage.measures(MatchCoverage::PLAYER_PASSES) {
            Some(true) => Some(self.coverage.pass_family()),
            Some(false) => None,
            None => (self.is_measured() && a_player_passed).then_some(PassFamily::Unknown),
        }
    }

    /// Whether the engine counted passes, and in which family. Only a line that records its
    /// provenance can say; an older line's passes are used where present and are of unknown family.
    pub fn counts_passes(&self) -> bool {
        self.coverage
            .measures(MatchCoverage::PASSES)
            .unwrap_or(self.passes_attempted > 0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    fn line(player: &str, season: u32, matchday: u32, minutes: u8) -> PlayerMatchStatsRecord {
        PlayerMatchStatsRecord {
            fixture_id: format!("{season}-{matchday}"),
            season,
            matchday,
            date: format!("{season}-09-{matchday:02}"),
            competition: FixtureCompetition::League,
            competition_id: String::new(),
            player_id: player.to_string(),
            team_id: "club".to_string(),
            opponent_team_id: "other".to_string(),
            home_team_id: "club".to_string(),
            away_team_id: "other".to_string(),
            home_goals: 1,
            away_goals: 0,
            minutes_played: minutes,
            goals: 0,
            assists: 0,
            shots: 2,
            shots_on_target: 1,
            passes_completed: 20,
            passes_attempted: 25,
            tackles_won: 1,
            interceptions: 1,
            fouls_committed: 1,
            yellow_cards: 0,
            red_cards: 0,
            rating: 6.5,
        }
    }

    fn team_line(team: &str, season: u32, matchday: u32) -> TeamMatchStatsRecord {
        TeamMatchStatsRecord {
            coverage: Default::default(),
            fixture_id: format!("{season}-{matchday}"),
            season,
            matchday,
            date: format!("{season}-09-{matchday:02}"),
            competition: FixtureCompetition::League,
            competition_id: String::new(),
            team_id: team.to_string(),
            opponent_team_id: "other".to_string(),
            home_team_id: team.to_string(),
            away_team_id: "other".to_string(),
            goals_for: 2,
            goals_against: 1,
            possession_pct: 55,
            shots: 12,
            shots_on_target: 5,
            passes_completed: 300,
            passes_attempted: 350,
            tackles_won: 10,
            interceptions: 7,
            fouls_committed: 9,
            yellow_cards: 1,
            red_cards: 0,
        }
    }

    /// Ten seasons of ten matches for two players and a team, one season at a time.
    fn ten_seasons() -> StatsState {
        let mut stats = StatsState::default();
        for season in 2030..2040 {
            for matchday in 1..=10 {
                stats.append(StatsState::with_lines(
                    vec![
                        line("regular", season, matchday, 90),
                        line("another", season, matchday, 45),
                    ],
                    vec![team_line("club", season, matchday)],
                ));
            }
        }
        stats
    }

    fn all(ids: &[&str]) -> HashSet<String> {
        ids.iter().map(|id| id.to_string()).collect()
    }

    /// Ten seasons of one match each for one player, the first five under `early` and the rest
    /// under `late` provenance, appended one season at a time (which folds the oldest five).
    fn seasons_under(early: MatchCoverage, late: MatchCoverage) -> StatsState {
        let mut stats = StatsState::default();
        for season in 2030..2040 {
            let mut team = team_line("club", season, 1);
            team.coverage = if season < 2035 { early } else { late };
            stats.append(StatsState::with_lines(
                vec![line("regular", season, 1, 90)],
                vec![team],
            ));
        }
        stats
    }

    /// Given five seasons of classic matches followed by five of managed ones, appended until the
    ///       oldest five are folded away,
    /// When the folded totals are read,
    /// Then the folded passes are kept under the definition they were counted in (not pooled with
    ///      the managed ones), with the minutes they were recorded over.
    #[test]
    fn folding_keeps_each_definition_of_a_pass_apart() {
        let stats = seasons_under(MatchCoverage::CLASSIC, MatchCoverage::SPATIAL);
        assert_eq!(
            stats.player_matches.len(),
            5,
            "the managed five are kept as lines"
        );

        let folded = &stats.player_totals[0];

        assert_eq!(
            folded.passes_attempted,
            5 * 25,
            "the pooled total is unchanged"
        );
        assert_eq!(
            (
                folded.chain_passes.minutes,
                folded.chain_passes.completed,
                folded.chain_passes.attempted
            ),
            (5 * 90, 5 * 20, 5 * 25)
        );
        assert_eq!(folded.spatial_passes, PassSums::default());
        assert_eq!(folded.unknown_passes, PassSums::default());
    }

    /// Given the same history with the engine tags swapped, Then the folded figures follow the tags.
    #[test]
    fn folding_follows_the_tags_not_the_order() {
        let stats = seasons_under(MatchCoverage::SPATIAL, MatchCoverage::CLASSIC);
        let folded = &stats.player_totals[0];
        assert_eq!(folded.spatial_passes.attempted, 5 * 25);
        assert_eq!(folded.chain_passes, PassSums::default());
    }

    /// Given matches from before provenance (their team lines say nothing of the engine) whose
    ///       players recorded passes,
    /// Then the folded passes are `unknown`: kept apart from the known definitions, not relabelled.
    #[test]
    fn folding_an_old_match_keeps_it_unknown() {
        let stats = seasons_under(MatchCoverage::default(), MatchCoverage::SPATIAL);
        let folded = &stats.player_totals[0];
        assert_eq!(folded.unknown_passes.attempted, 5 * 25);
        assert_eq!(folded.chain_passes, PassSums::default());
        assert_eq!(folded.spatial_passes, PassSums::default());
    }

    /// Given a folded line whose team line is gone, or whose team line says its engine recorded no
    ///       player passes,
    /// Then its passes stay in the pooled total but belong to no definition.
    #[test]
    fn folding_a_line_no_definition_can_claim_files_it_nowhere() {
        let no_player_passes =
            MatchCoverage::from_bits(MatchCoverage::SPATIAL.bits() & !MatchCoverage::PLAYER_PASSES);
        let mut stats = StatsState::default();
        for season in 2030..2040 {
            let mut team = team_line("club", season, 1);
            team.coverage = no_player_passes;
            // Two lines: one whose team line says no player passes were recorded, and one whose
            // team line was never kept at all.
            stats.append(StatsState::with_lines(
                vec![
                    line("regular", season, 1, 90),
                    line("regular", season, 2, 90),
                ],
                vec![team],
            ));
        }
        let folded = &stats.player_totals[0];
        assert!(
            folded.passes_attempted > 0,
            "the passes are still in the pooled total"
        );
        assert_eq!(folded.chain_passes, PassSums::default());
        assert_eq!(folded.spatial_passes, PassSums::default());
        assert_eq!(folded.unknown_passes, PassSums::default());
    }

    /// Given old seasons of three different definitions folded together in one go (two classic,
    ///       one managed, two with no provenance), each with its own numbers,
    /// Then each definition's totals are exactly its own seasons': a line filed under another
    ///      line's definition (an index slipping in the join) would show here.
    #[test]
    fn folding_mixed_definitions_files_each_line_under_its_own() {
        let mut stats = StatsState::default();
        let plan = [
            (2030, MatchCoverage::CLASSIC, 11u8, 13u8),
            (2031, MatchCoverage::CLASSIC, 11, 13),
            (2032, MatchCoverage::SPATIAL, 17, 19),
            (2033, MatchCoverage::default(), 23, 29),
            (2034, MatchCoverage::default(), 23, 29),
        ];
        // Appended in one go (one fold, with the later seasons arriving last), then the window moves on.
        let mut players = Vec::new();
        let mut teams = Vec::new();
        for (season, coverage, completed, attempted) in plan {
            let mut mine = line("regular", season, 1, 90);
            mine.passes_completed = completed;
            mine.passes_attempted = attempted;
            players.push(mine);
            let mut team = team_line("club", season, 1);
            team.coverage = coverage;
            teams.push(team);
        }
        stats.append(StatsState::with_lines(players, teams));
        // Five matches of the new season (a player's latest five lines are always kept), so every
        // old season falls out and is folded in this one fold.
        let (late_players, late_teams): (Vec<_>, Vec<_>) = (1..=5)
            .map(|matchday| {
                let mut team = team_line("club", 2040, matchday);
                team.coverage = MatchCoverage::SPATIAL;
                (line("regular", 2040, matchday, 90), team)
            })
            .unzip();
        stats.append(StatsState::with_lines(late_players, late_teams));
        let folded = stats
            .player_totals
            .iter()
            .find(|totals| totals.player_id == "regular")
            .expect("folded");

        let sums = |sums: &PassSums| (sums.minutes, sums.completed, sums.attempted);
        assert_eq!(sums(&folded.chain_passes), (180, 22, 26));
        assert_eq!(sums(&folded.spatial_passes), (90, 17, 19));
        assert_eq!(sums(&folded.unknown_passes), (180, 46, 58));
        assert_eq!(folded.passes_attempted, 26 + 19 + 58);
    }

    /// Given a fringe player whose old-season lines are kept by his own "latest lines" rule long
    ///       after the team lines of those matches would have aged out,
    /// When he later plays enough for those old lines to be folded,
    /// Then their passes are still filed under the definition their team line recorded: the team
    ///      line is not folded away while a player line that needs it is kept.
    #[test]
    fn a_kept_player_line_keeps_the_team_line_that_names_its_definition() {
        let mut stats = StatsState::default();
        // 2030: the club plays four matches under the classic engine; the fringe player is in three.
        for matchday in 1..=4 {
            let mut team = team_line("club", 2030, matchday);
            team.coverage = MatchCoverage::CLASSIC;
            let players = if matchday <= 3 {
                vec![
                    line("regular", 2030, matchday, 90),
                    line("fringe", 2030, matchday, 20),
                ]
            } else {
                vec![line("regular", 2030, matchday, 90)]
            };
            stats.append(StatsState::with_lines(players, vec![team]));
        }
        // Later seasons: the team lines of 2030 fall out of the window, the fringe player's three
        // lines are still among his latest five.
        for season in 2031..2040 {
            let mut team = team_line("club", season, 1);
            team.coverage = MatchCoverage::SPATIAL;
            stats.append(StatsState::with_lines(
                vec![line("regular", season, 1, 90)],
                vec![team],
            ));
        }
        assert!(
            stats
                .player_matches
                .iter()
                .any(|record| record.player_id == "fringe"),
            "his lines are still kept"
        );
        // A new season arrives with five matches of his: his 2030 lines leave his latest five and
        // are folded (a fold runs when a newer season arrives).
        let mut teams = Vec::new();
        for matchday in 1..=5 {
            let mut team = team_line("club", 2040, matchday);
            team.coverage = MatchCoverage::SPATIAL;
            teams.push(team);
        }
        stats.append(StatsState::with_lines(
            (1..=5)
                .map(|matchday| line("fringe", 2040, matchday, 90))
                .collect(),
            teams,
        ));
        let folded = stats
            .player_totals
            .iter()
            .find(|totals| totals.player_id == "fringe")
            .expect("his old lines were folded");

        assert_eq!(folded.passes_attempted, 3 * 25);
        assert_eq!(
            folded.chain_passes.attempted,
            3 * 25,
            "the folded passes kept their definition"
        );
    }

    /// Given a measured zero (the engine recorded passes and the player made none),
    /// Then the fold keeps his minutes under that definition with no attempts: measured, not absent.
    #[test]
    fn folding_keeps_a_measured_zero_as_minutes_without_attempts() {
        let mut stats = StatsState::default();
        for season in 2030..2040 {
            let mut none_made = line("regular", season, 1, 90);
            none_made.passes_completed = 0;
            none_made.passes_attempted = 0;
            let mut team = team_line("club", season, 1);
            team.coverage = MatchCoverage::SPATIAL;
            stats.append(StatsState::with_lines(vec![none_made], vec![team]));
        }
        let folded = &stats.player_totals[0];
        assert_eq!(
            (
                folded.spatial_passes.minutes,
                folded.spatial_passes.attempted
            ),
            (5 * 90, 0)
        );
    }

    /// Given each way a match can end for a player's cards
    /// Then a red card or a second yellow is a dismissal, and one yellow is not.
    #[test]
    fn a_red_or_a_second_yellow_is_a_dismissal() {
        assert!(!is_dismissal(0, 0));
        assert!(!is_dismissal(1, 0));
        assert!(is_dismissal(2, 0), "classic second yellow");
        assert!(is_dismissal(2, 1), "M12 second yellow");
        assert!(is_dismissal(0, 1), "straight red");
        assert!(is_dismissal(1, 1), "a booking, then a straight red");
    }

    /// Given ten seasons of match lines appended season by season,
    /// When the history is read as the overviews read it,
    /// Then the sums are those of every line ever played, though only five seasons of lines are kept.
    #[test]
    fn folding_old_seasons_changes_no_sum_an_overview_reads() {
        let kept = ten_seasons();
        let player = &kept.player_history_totals(&all(&["regular"]))["regular"];
        assert_eq!(player.minutes_played, 100 * 90);
        assert_eq!(player.shots, 100 * 2);
        assert_eq!(player.passes_attempted, 100 * 25);
        let team = kept.team_history_totals("club").unwrap();
        assert_eq!(team.matches_played, 100);
        assert_eq!(team.goals_for, 200);
        assert_eq!(team.possession_total, 5_500);

        assert_eq!(
            kept.player_matches.len(),
            2 * 5 * 10,
            "five seasons of lines are kept"
        );
        assert!(kept.player_matches.iter().all(|r| r.season >= 2035));
        assert_eq!(kept.team_matches.len(), 5 * 10);
    }

    /// Given a player whose last lines are all older than the window,
    /// When old seasons are folded,
    /// Then his latest five lines are kept, so "recent matches" still lists them.
    #[test]
    fn a_player_who_stopped_playing_keeps_his_latest_lines() {
        let mut stats = StatsState::default();
        for matchday in 1..=8 {
            stats.append(StatsState::with_lines(
                vec![line("retired", 2030, matchday, 90)],
                vec![],
            ));
        }
        stats.append(StatsState::with_lines(
            vec![line("regular", 2040, 1, 90)],
            vec![],
        ));

        let retired: Vec<u32> = stats
            .player_matches
            .iter()
            .filter(|r| r.player_id == "retired")
            .map(|r| r.matchday)
            .collect();
        assert_eq!(retired, vec![4, 5, 6, 7, 8]);
        assert_eq!(
            stats.player_history_totals(&all(&["retired"]))["retired"].minutes_played,
            8 * 90
        );
    }

    /// Given a season still being played,
    /// When more of its lines are appended,
    /// Then nothing is folded: folding happens when a newer season arrives, not on every match.
    #[test]
    fn lines_of_the_same_season_fold_nothing() {
        let mut stats = ten_seasons();
        let kept = stats.player_matches.len();
        stats.append(StatsState::with_lines(
            vec![line("regular", 2039, 99, 90)],
            vec![],
        ));
        assert_eq!(stats.player_matches.len(), kept + 1);
    }

    /// Given a history already folded,
    /// When it is folded again for the same season,
    /// Then nothing changes.
    #[test]
    fn folding_twice_is_folding_once() {
        let mut stats = ten_seasons();
        let before = (stats.player_matches.len(), stats.player_totals.clone());
        stats.fold_old_seasons(2039);
        assert_eq!(
            (stats.player_matches.len(), stats.player_totals.clone()),
            before
        );
    }

    /// Given a measured match in which the engine counted no tackle
    /// When it joins a side's totals
    /// Then the totals remember it, so that a tackle average can leave it out.
    #[test]
    fn totals_remember_a_match_without_counted_tackles() {
        let mut record = team_line("club", 2026, 1);
        record.tackles_won = 0;
        let mut totals = TeamStatsTotals::default();

        totals.add(&record);
        totals.add(&team_line("club", 2026, 2));

        assert_eq!(
            (totals.matches_played, totals.matches_without_tackles),
            (2, 1)
        );
    }
}
