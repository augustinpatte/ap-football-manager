//! Players' recorded performance: what each did in the matches of a selection, per 90 minutes and
//! against the players of his position in the same competition.
//!
//! **Attribution.** A line says which club the player played for that day, so a transfer, a loan or
//! a retirement moves nothing: a club's table holds the matches played for that club, whoever he
//! plays for now. His position is the one the game holds today (positions are not recorded per
//! match).
//!
//! **Coverage.** Shots, passes, tackles and interceptions are counted only in matches a match engine
//! measured; `detail_minutes` is what their rates are over. The managed 2D engine records no
//! per-player passes (in matches played before this build) and no tackles at all, so a side's passes
//! count only where its player lines hold any, and its tackles only where its team line does
//! (`tackle_minutes`): an engine's missing counter is not a player who never tried. Pass figures are
//! the engines' recorded events, which the two engines count very differently, so passing is never
//! ranked. Only recorded performance is shown: no rating of ability.

use std::cmp::Ordering;
use std::collections::{BTreeMap, HashMap, HashSet};

use domain::league::FixtureCompetition;
use domain::player::Position;
use domain::stats::{PassFamily, PlayerMatchStatsRecord, TeamMatchStatsRecord};
use serde::{Deserialize, Serialize};

use super::cohort::{self, Benchmark, Cohort, NoStanding};
use super::identity::{CompetitionIndex, LineKey};
use super::percentile::{self, Direction};
use super::{CompetitionScope, is_measured, ratio, rounded};
use crate::game::Game;
use crate::slices::search_text::{contains_folded, fold_needle};

/// Minutes before a rate per 90 minutes is given: a shorter spell says more about the spell.
pub const PER_90_MIN_MINUTES: u32 = 270;
/// Minutes, and players with them, before a percentile is given (see [`percentile`]).
pub const PERCENTILE_MIN_MINUTES: u32 = percentile::MIN_MINUTES;
/// Minutes on the pitch for a match without conceding to be a goalkeeper's.
const CLEAN_SHEET_MINUTES: u8 = 60;
/// Ratings shown as recent form, newest last.
const RECENT_RATINGS: usize = 5;
/// Rows of one page at most.
pub const PAGE_MAX: usize = 100;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PositionGroup {
    Goalkeeper,
    Defender,
    Midfielder,
    Forward,
}

impl PositionGroup {
    pub fn of(position: &Position) -> Self {
        match position.to_group_position() {
            Position::Goalkeeper => Self::Goalkeeper,
            Position::Defender => Self::Defender,
            Position::Forward => Self::Forward,
            _ => Self::Midfielder,
        }
    }
}

/// Which players a question is about.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Population {
    /// Those who played for one club, their matches for it.
    #[default]
    Team,
    /// Everyone who played in one competition.
    Competition,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SortKey {
    Name,
    #[default]
    Contributions,
    Goals,
    Assists,
    Minutes,
    Appearances,
    Rating,
    GoalsPer90,
    AssistsPer90,
    Shots,
    PassAccuracy,
    Tackles,
    Interceptions,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct PlayerStatsQuery {
    pub team_id: String,
    pub population: Population,
    pub season: Option<u32>,
    pub competition: CompetitionScope,
    pub competition_id: Option<String>,
    pub position: Option<PositionGroup>,
    pub min_minutes: u32,
    /// Part of a name, whatever its case.
    pub search: String,
    pub sort: SortKey,
    pub ascending: bool,
    pub offset: usize,
    /// 0 asks for a page of [`PAGE_MAX`].
    pub limit: usize,
}

/// One figure against the players of the same position in the cohort.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Percentile {
    pub metric: String,
    pub value: f32,
    /// Share of the peers below, ties counted half, 0 to 100.
    pub percentile: u8,
    /// Players compared, him among them.
    pub peers: u32,
}

/// A player's passes under one definition of a pass, over the minutes they were recorded in.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PassFigures {
    /// `chain`, `spatial` or `unknown` (a match from before provenance was recorded).
    pub family: String,
    pub minutes: u32,
    pub completed: u32,
    pub attempted: u32,
    pub accuracy: Option<f32>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayerRow {
    pub player_id: String,
    /// Empty when the game no longer holds him.
    pub name: String,
    pub position: Option<PositionGroup>,
    pub retired: bool,
    /// The clubs these matches were played for, the latest last.
    pub team_ids: Vec<String>,
    pub appearances: u32,
    pub minutes: u32,
    pub rated_matches: u32,
    pub average_rating: Option<f32>,
    pub goals: u32,
    pub assists: u32,
    /// Minutes in measured matches: what every figure below is over.
    pub detail_minutes: u32,
    /// Minutes of matches in which his side recorded tackles.
    pub tackle_minutes: u32,
    pub shots: Option<u32>,
    pub shots_on_target: Option<u32>,
    /// Passes under one definition of a pass: given only where every counted match follows the
    /// same one (`pass_family`). With two definitions in the selection they are withheld, and
    /// `pass_split` holds each beside its own sample, because a classic chain-of-play log and the
    /// managed engine's every-pass count are different quantities and are never added together.
    pub passes_completed: Option<u32>,
    pub passes_attempted: Option<u32>,
    pub pass_accuracy: Option<f32>,
    /// `chain`, `spatial` or `unknown` when the passes shown follow one definition.
    pub pass_family: Option<String>,
    /// The passes by definition, one entry per family present, in family order.
    pub pass_split: Vec<PassFigures>,
    pub tackles_won: Option<u32>,
    pub interceptions: Option<u32>,
    pub fouls_committed: Option<u32>,
    pub goals_per_90: Option<f32>,
    pub assists_per_90: Option<f32>,
    pub shots_per_90: Option<f32>,
    pub shots_on_target_per_90: Option<f32>,
    pub fouls_per_90: Option<f32>,
    pub tackles_per_90: Option<f32>,
    pub interceptions_per_90: Option<f32>,
    /// Matches of 60 minutes or more in which his side conceded nothing (goalkeepers only).
    pub clean_sheets: Option<u32>,
    pub recent_ratings: Vec<f32>,
    pub percentiles: Vec<Percentile>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayerStatistics {
    pub season: u32,
    pub seasons_available: Vec<u32>,
    pub rows: Vec<PlayerRow>,
    /// Players that pass the filters; `rows` is one page of them.
    pub total: u32,
    /// Matches of the selection, and how many of them were measured.
    pub matches: u32,
    pub measured_matches: u32,
    /// The competition percentiles are read in, or why there are none.
    pub cohort: Option<Cohort>,
    pub no_cohort: Option<NoStanding>,
    pub per_90_min_minutes: u32,
    pub percentile_min_minutes: u32,
}

fn key_of(line: &PlayerMatchStatsRecord) -> LineKey<'_> {
    LineKey {
        recorded: &line.competition_id,
        season: line.season,
        fixture_id: &line.fixture_id,
        home: &line.home_team_id,
        away: &line.away_team_id,
    }
}

/// A rate per 90 minutes, under the one minimum every screen uses.
pub fn per_90(count: u32, minutes: u32) -> Option<f32> {
    (minutes >= PER_90_MIN_MINUTES).then(|| rounded(f64::from(count) * 90.0 / f64::from(minutes)))
}

/// The match and side pairs a match engine measured.
/// Which sides of a season's matches, as (fixture, club), recorded which counters.
#[derive(Default)]
pub(crate) struct Coverage<'a> {
    measured: HashSet<(&'a str, &'a str)>,
    /// The sides whose players' passes were recorded, and the definition those passes follow.
    passing: HashMap<(&'a str, &'a str), PassFamily>,
    tackling: HashSet<(&'a str, &'a str)>,
}

impl<'a> Coverage<'a> {
    pub(crate) fn of(
        team_lines: &'a [TeamMatchStatsRecord],
        player_lines: &'a [PlayerMatchStatsRecord],
        season: u32,
    ) -> Self {
        let mut coverage = Self::default();
        coverage.add(team_lines, player_lines, season);
        coverage
    }

    /// Whether the side's players' passes were recorded in that match.
    #[cfg(test)]
    pub(crate) fn is_passing(&self, fixture: &str, club: &str) -> bool {
        self.passing.contains_key(&(fixture, club))
    }

    pub(crate) fn add(
        &mut self,
        team_lines: &'a [TeamMatchStatsRecord],
        player_lines: &'a [PlayerMatchStatsRecord],
        season: u32,
    ) {
        // The sides with a player line holding a pass: all that can be said of a match from
        // before provenance, whose passes are then of a definition nobody can name.
        let sides_with_passes: HashSet<(&'a str, &'a str)> = player_lines
            .iter()
            .filter(|l| l.season == season && l.passes_attempted > 0)
            .map(|l| (l.fixture_id.as_str(), l.team_id.as_str()))
            .collect();
        for line in team_lines.iter().filter(|l| l.season == season) {
            let side = (line.fixture_id.as_str(), line.team_id.as_str());
            if is_measured(line) {
                self.measured.insert(side);
            }
            if line.counts_tackles() {
                self.tackling.insert(side);
            }
            // The one rule that files a match's passes under a definition, shared with the fold.
            if let Some(family) = line.player_pass_family(sides_with_passes.contains(&side)) {
                self.passing.insert(side, family);
            }
        }
    }
}

/// One player's passes over every match on record, by the definition they were counted in, in
/// family order: the career line's own figures. Lines still kept are filed by the season's join
/// (`Coverage`), so a match's definition is the one its own club's team line recorded, and a line
/// whose team line is gone or says its engine recorded no passes is in no definition. What the
/// fold already removed keeps its definitions in the totals (`PlayerStatsTotals`), filed by the
/// same rule before either line was dropped. Nothing is added across definitions; what no
/// definition can claim (and passes folded before definitions were kept) is the caller's to
/// account for.
pub fn career_pass_figures(stats: &domain::stats::StatsState, player_id: &str) -> Vec<PassFigures> {
    let mut coverage = Coverage::default();
    let seasons: std::collections::BTreeSet<u32> = stats
        .player_matches
        .iter()
        .filter(|line| line.player_id == player_id)
        .map(|line| line.season)
        .collect();
    for season in seasons {
        coverage.add(&stats.team_matches, &stats.player_matches, season);
    }
    let mut by_family: BTreeMap<PassFamily, (u32, u32, u32)> = BTreeMap::new();
    if let Some(folded) = stats
        .player_totals
        .iter()
        .find(|t| t.player_id == player_id)
    {
        for (family, sums) in [
            (PassFamily::Chain, folded.chain_passes),
            (PassFamily::Spatial, folded.spatial_passes),
            (PassFamily::Unknown, folded.unknown_passes),
        ] {
            let held = by_family.entry(family).or_default();
            held.0 += sums.minutes;
            held.1 += sums.completed;
            held.2 += sums.attempted;
        }
    }
    for line in stats
        .player_matches
        .iter()
        .filter(|line| line.player_id == player_id)
    {
        let side = (line.fixture_id.as_str(), line.team_id.as_str());
        if let Some(family) = coverage.passing.get(&side) {
            let held = by_family.entry(*family).or_default();
            held.0 += u32::from(line.minutes_played);
            held.1 += u32::from(line.passes_completed);
            held.2 += u32::from(line.passes_attempted);
        }
    }
    by_family
        .into_iter()
        .filter(|(_, (minutes, _, _))| *minutes > 0)
        .map(|(family, (minutes, completed, attempted))| PassFigures {
            family: family.label().to_string(),
            minutes,
            completed,
            attempted,
            accuracy: ratio(completed * 100, attempted),
        })
        .collect()
}

#[derive(Default)]
struct Tally {
    teams: Vec<(String, String)>,
    ratings: Vec<(String, f32)>,
    appearances: u32,
    minutes: u32,
    goals: u32,
    assists: u32,
    detail_minutes: u32,
    tackle_minutes: u32,
    shots: u32,
    on_target: u32,
    /// Minutes, passes completed and attempted, by the definition of a pass they were counted in.
    passes: BTreeMap<PassFamily, (u32, u32, u32)>,
    tackles: u32,
    interceptions: u32,
    fouls: u32,
    clean_sheets: u32,
}

impl Tally {
    fn add(&mut self, line: &PlayerMatchStatsRecord, coverage: &Coverage<'_>) {
        let side = (line.fixture_id.as_str(), line.team_id.as_str());
        self.appearances += 1;
        self.minutes += u32::from(line.minutes_played);
        self.goals += u32::from(line.goals);
        self.assists += u32::from(line.assists);
        if crate::match_rating::is_rated(line.rating) {
            self.ratings.push((line.date.clone(), line.rating));
        }
        self.teams.push((line.date.clone(), line.team_id.clone()));
        let conceded = if line.team_id == line.home_team_id {
            line.away_goals
        } else {
            line.home_goals
        };
        self.clean_sheets += u32::from(conceded == 0 && line.minutes_played >= CLEAN_SHEET_MINUTES);
        if let Some(family) = coverage.passing.get(&side) {
            let held = self.passes.entry(*family).or_default();
            held.0 += u32::from(line.minutes_played);
            held.1 += u32::from(line.passes_completed);
            held.2 += u32::from(line.passes_attempted);
        }
        if coverage.tackling.contains(&side) {
            self.tackle_minutes += u32::from(line.minutes_played);
            self.tackles += u32::from(line.tackles_won);
        }
        if coverage.measured.contains(&side) {
            self.detail_minutes += u32::from(line.minutes_played);
            self.shots += u32::from(line.shots);
            self.on_target += u32::from(line.shots_on_target);
            self.interceptions += u32::from(line.interceptions);
            self.fouls += u32::from(line.fouls_committed);
        }
    }

    fn into_row(mut self, player_id: &str, person: Option<&Person<'_>>) -> PlayerRow {
        self.teams.sort();
        let mut team_ids: Vec<String> = Vec::new();
        for (_, team) in self.teams {
            team_ids.retain(|held| *held != team);
            team_ids.push(team);
        }
        self.ratings.sort_by(|a, b| a.0.cmp(&b.0));
        let rated = self.ratings.len() as u32;
        let average = (rated > 0).then(|| {
            rounded(self.ratings.iter().map(|r| f64::from(r.1)).sum::<f64>() / f64::from(rated))
        });
        let recent = self.ratings.len().saturating_sub(RECENT_RATINGS);
        let measured = |figure: u32| (self.detail_minutes > 0).then_some(figure);
        let pass_split: Vec<PassFigures> = self
            .passes
            .iter()
            .filter(|(_, (minutes, _, _))| *minutes > 0)
            .map(|(family, (minutes, completed, attempted))| PassFigures {
                family: family.label().to_string(),
                minutes: *minutes,
                completed: *completed,
                attempted: *attempted,
                accuracy: ratio(completed * 100, *attempted),
            })
            .collect();
        // One definition: its figures stand for the player. Two: none is chosen for him.
        let single = match pass_split.as_slice() {
            [only] => Some(only.clone()),
            _ => None,
        };
        let tackled = |figure: u32| (self.tackle_minutes > 0).then_some(figure);
        let position = person.map(|p| p.group);
        PlayerRow {
            player_id: player_id.to_string(),
            name: person.map(|p| p.name.to_string()).unwrap_or_default(),
            position,
            retired: person.is_some_and(|p| p.retired),
            team_ids,
            appearances: self.appearances,
            minutes: self.minutes,
            rated_matches: rated,
            average_rating: average,
            goals: self.goals,
            assists: self.assists,
            detail_minutes: self.detail_minutes,
            tackle_minutes: self.tackle_minutes,
            shots: measured(self.shots),
            shots_on_target: measured(self.on_target),
            passes_completed: single.as_ref().map(|p| p.completed),
            passes_attempted: single.as_ref().map(|p| p.attempted),
            pass_accuracy: single.as_ref().and_then(|p| p.accuracy),
            pass_family: single.as_ref().map(|p| p.family.clone()),
            pass_split,
            tackles_won: tackled(self.tackles),
            interceptions: measured(self.interceptions),
            fouls_committed: measured(self.fouls),
            goals_per_90: per_90(self.goals, self.minutes),
            assists_per_90: per_90(self.assists, self.minutes),
            shots_per_90: per_90(self.shots, self.detail_minutes),
            shots_on_target_per_90: per_90(self.on_target, self.detail_minutes),
            fouls_per_90: per_90(self.fouls, self.detail_minutes),
            tackles_per_90: per_90(self.tackles, self.tackle_minutes),
            interceptions_per_90: per_90(self.interceptions, self.detail_minutes),
            clean_sheets: (position == Some(PositionGroup::Goalkeeper))
                .then_some(self.clean_sheets),
            recent_ratings: self
                .ratings
                .split_off(recent)
                .into_iter()
                .map(|r| r.1)
                .collect(),
            percentiles: Vec::new(),
        }
    }
}

struct Person<'a> {
    name: &'a str,
    group: PositionGroup,
    retired: bool,
}

fn people(game: &Game) -> HashMap<&str, Person<'_>> {
    let active = game.players.iter().map(|p| {
        (
            p.id.as_str(),
            Person {
                name: p.match_name.as_str(),
                group: PositionGroup::of(&p.natural_position),
                retired: false,
            },
        )
    });
    let retired = game.retired_players.iter().map(|p| {
        (
            p.id.as_str(),
            Person {
                name: p.match_name.as_str(),
                group: PositionGroup::of(&p.natural_position),
                retired: true,
            },
        )
    });
    retired.chain(active).collect()
}

/// One row per player over the lines given.
pub(crate) fn rows_of<'a>(
    game: &Game,
    lines: impl Iterator<Item = &'a PlayerMatchStatsRecord>,
    coverage: &Coverage<'_>,
) -> Vec<PlayerRow> {
    let mut tallies: BTreeMap<&str, Tally> = BTreeMap::new();
    for line in lines {
        tallies
            .entry(line.player_id.as_str())
            .or_default()
            .add(line, coverage);
    }
    let people = people(game);
    tallies
        .into_iter()
        .map(|(id, tally)| tally.into_row(id, people.get(id)))
        .collect()
}

struct PeerFigure {
    metric: &'static str,
    value: fn(&PlayerRow) -> Option<f32>,
    /// The minutes his figure is over: all of them, or those in which it was recorded.
    minutes: fn(&PlayerRow) -> u32,
    direction: Direction,
}

const fn figure(metric: &'static str, value: fn(&PlayerRow) -> Option<f32>) -> PeerFigure {
    PeerFigure {
        metric,
        value,
        minutes: |r| r.minutes,
        direction: Direction::HigherIsBetter,
    }
}

const fn detailed(metric: &'static str, value: fn(&PlayerRow) -> Option<f32>) -> PeerFigure {
    PeerFigure {
        metric,
        value,
        minutes: |r| r.detail_minutes,
        direction: Direction::HigherIsBetter,
    }
}

const RATING: PeerFigure = figure("rating", |r| r.average_rating);
const GOALS: PeerFigure = figure("goalsPer90", |r| r.goals_per_90);
const ASSISTS: PeerFigure = figure("assistsPer90", |r| r.assists_per_90);
const SHOTS: PeerFigure = detailed("shotsPer90", |r| r.shots_per_90);
const ON_TARGET: PeerFigure = detailed("shotsOnTargetPer90", |r| r.shots_on_target_per_90);
const TACKLES: PeerFigure = PeerFigure {
    minutes: |r| r.tackle_minutes,
    ..detailed("tacklesPer90", |r| r.tackles_per_90)
};
const INTERCEPTIONS: PeerFigure = detailed("interceptionsPer90", |r| r.interceptions_per_90);
const FOULS: PeerFigure = PeerFigure {
    direction: Direction::LowerIsBetter,
    ..detailed("foulsPer90", |r| r.fouls_per_90)
};

/// The figures the Data Hub ranks a player of each position on.
fn figures_of(group: PositionGroup) -> &'static [PeerFigure] {
    match group {
        PositionGroup::Goalkeeper => &[RATING],
        PositionGroup::Defender => &[RATING, TACKLES, INTERCEPTIONS],
        PositionGroup::Midfielder => &[RATING, ASSISTS, TACKLES, INTERCEPTIONS, GOALS],
        PositionGroup::Forward => &[RATING, GOALS, ASSISTS, SHOTS],
    }
}

/// The figures the profile card ranks, whatever the position: what that card shows.
const PROFILE_FIGURES: &[PeerFigure] = &[SHOTS, ON_TARGET, TACKLES, INTERCEPTIONS, FOULS];

fn eligible_peer(row: &PlayerRow, group: PositionGroup, figure: &PeerFigure) -> bool {
    row.position == Some(group)
        && row.minutes >= percentile::MIN_MINUTES
        && (figure.minutes)(row) >= percentile::MIN_MINUTES
}

fn percentiles_of(
    row: &PlayerRow,
    cohort: &[PlayerRow],
    figures: &[PeerFigure],
) -> Vec<Percentile> {
    let Some(group) = row.position else {
        return Vec::new();
    };
    let Some(ours) = cohort.iter().find(|r| r.player_id == row.player_id) else {
        return Vec::new();
    };
    figures
        .iter()
        .filter(|f| eligible_peer(ours, group, f))
        .filter_map(|f| {
            let value = (f.value)(ours)?;
            let peers: Vec<f32> = cohort
                .iter()
                .filter(|r| eligible_peer(r, group, f))
                .filter_map(f.value)
                .collect();
            Some(Percentile {
                metric: f.metric.to_string(),
                value,
                percentile: percentile::midrank(&peers, value, f.direction)?,
                peers: peers.len() as u32,
            })
        })
        .collect()
}

/// A player's season in one competition edition and where it stands among his position there: the
/// same population and the same percentiles as the Data Hub's players table for that competition.
pub struct Standing {
    pub row: PlayerRow,
    /// Players of his position with the minutes to be ranked, himself included when he has them.
    pub peers: u32,
}

/// `None` when he has no recorded match in that edition.
pub fn standing_of(
    game: &Game,
    player_lines: &[PlayerMatchStatsRecord],
    team_lines: &[TeamMatchStatsRecord],
    index: &CompetitionIndex,
    player_id: &str,
    competition_id: &str,
    season: u32,
) -> Option<Standing> {
    let lines = player_lines.iter().filter(|l| {
        l.season == season
            && matches!(l.competition, FixtureCompetition::League)
            && index.resolve(key_of(l)) == Some(competition_id)
    });
    let coverage = Coverage::of(team_lines, player_lines, season);
    let peers = rows_of(game, lines, &coverage);
    let mut row = peers.iter().find(|r| r.player_id == player_id)?.clone();
    row.percentiles = percentiles_of(&row, &peers, PROFILE_FIGURES);
    let ranked = row.position.map_or(0, |group| {
        peers
            .iter()
            .filter(|r| eligible_peer(r, group, &SHOTS))
            .count() as u32
    });
    Some(Standing { row, peers: ranked })
}

fn figures_of_row(row: &PlayerRow) -> &'static [PeerFigure] {
    row.position.map_or(&[], figures_of)
}

fn by_sort_key(key: SortKey, a: &PlayerRow, b: &PlayerRow) -> Ordering {
    // Larger first; a figure that does not exist after every one that does.
    let figure = |x: Option<f32>, y: Option<f32>| match (x, y) {
        (Some(x), Some(y)) => y.total_cmp(&x),
        (Some(_), None) => Ordering::Less,
        (None, Some(_)) => Ordering::Greater,
        (None, None) => Ordering::Equal,
    };
    let count = |x: u32, y: u32| y.cmp(&x);
    let measured =
        |x: Option<u32>, y: Option<u32>| figure(x.map(|v| v as f32), y.map(|v| v as f32));
    match key {
        SortKey::Name => a.name.to_lowercase().cmp(&b.name.to_lowercase()),
        SortKey::Contributions => count(a.goals + a.assists, b.goals + b.assists),
        SortKey::Goals => count(a.goals, b.goals),
        SortKey::Assists => count(a.assists, b.assists),
        SortKey::Minutes => count(a.minutes, b.minutes),
        SortKey::Appearances => count(a.appearances, b.appearances),
        SortKey::Rating => figure(a.average_rating, b.average_rating),
        SortKey::GoalsPer90 => figure(a.goals_per_90, b.goals_per_90),
        SortKey::AssistsPer90 => figure(a.assists_per_90, b.assists_per_90),
        SortKey::Shots => measured(a.shots, b.shots),
        SortKey::PassAccuracy => figure(a.pass_accuracy, b.pass_accuracy),
        SortKey::Tackles => measured(a.tackles_won, b.tackles_won),
        SortKey::Interceptions => measured(a.interceptions, b.interceptions),
    }
}

/// Sorted by the key, larger first unless ascending; ties by minutes, then name, then id, so the
/// order never depends on how the lines were stored. A missing figure stays last either way.
fn sort_rows(rows: &mut [PlayerRow], key: SortKey, ascending: bool) {
    let absent = |r: &PlayerRow| match key {
        SortKey::Rating => r.average_rating.is_none(),
        SortKey::GoalsPer90 => r.goals_per_90.is_none(),
        SortKey::AssistsPer90 => r.assists_per_90.is_none(),
        SortKey::Shots => r.shots.is_none(),
        SortKey::PassAccuracy => r.pass_accuracy.is_none(),
        SortKey::Tackles => r.tackles_won.is_none(),
        SortKey::Interceptions => r.interceptions.is_none(),
        _ => false,
    };
    rows.sort_by(|a, b| {
        absent(a)
            .cmp(&absent(b))
            .then_with(|| {
                let order = by_sort_key(key, a, b);
                // A name reads A to Z first; a number reads largest first.
                if ascending { order.reverse() } else { order }
            })
            .then_with(|| b.minutes.cmp(&a.minutes))
            .then_with(|| a.name.cmp(&b.name))
            .then_with(|| a.player_id.cmp(&b.player_id))
    });
}

/// The season a question is about: the one asked for; else the latest of the competition asked
/// about (whose calendar may run ahead of the club's), else the latest the club has lines for.
pub fn season_for(lines: &[PlayerMatchStatsRecord], query: &PlayerStatsQuery) -> Option<u32> {
    let of_competition = || {
        let chosen = query.competition_id.as_deref()?;
        if query.population != Population::Competition {
            return None;
        }
        lines
            .iter()
            .filter(|l| l.competition_id == chosen)
            .map(|l| l.season)
            .max()
    };
    query.season.or_else(of_competition).or_else(|| {
        lines
            .iter()
            .filter(|l| l.team_id == query.team_id)
            .map(|l| l.season)
            .max()
    })
}

struct Selection<'a> {
    lines: Vec<&'a PlayerMatchStatsRecord>,
    cohort: Result<Cohort, NoStanding>,
}

/// The lines the question is about, and the cohort their percentiles are read in.
fn select<'a>(
    season_lines: &[&'a PlayerMatchStatsRecord],
    index: &CompetitionIndex,
    query: &PlayerStatsQuery,
) -> Selection<'a> {
    let chosen = query.competition_id.as_deref();
    let in_scope = |l: &&&'a PlayerMatchStatsRecord| match chosen {
        Some(id) => index.resolve(key_of(l)) == Some(id),
        None => query.competition.admits(&l.competition),
    };
    let own_club = |l: &&&'a PlayerMatchStatsRecord| l.team_id == query.team_id;
    let own: Vec<(&FixtureCompetition, Option<&str>)> = season_lines
        .iter()
        .filter(own_club)
        .filter(in_scope)
        .map(|l| (&l.competition, index.resolve(key_of(l))))
        .collect();
    // The competition asked about, or the only one the club's matches of the scope belong to. A
    // competition population may be asked of a competition the club does not play in.
    let cohort = match (chosen, own.is_empty()) {
        (Some(id), true) => season_lines
            .iter()
            .find(|l| index.resolve(key_of(l)) == Some(id))
            .ok_or(NoStanding::TooFewMatches)
            .map(|l| Cohort {
                worldwide: false,
                kind: CompetitionScope::of(&l.competition),
                competition_id: Some(id.to_string()),
            }),
        _ => cohort::choose(&own, query.competition, chosen, Benchmark::Competition),
    };
    let lines = season_lines
        .iter()
        .filter(|l| match query.population {
            Population::Team => own_club(l) && in_scope(l),
            Population::Competition => cohort
                .as_ref()
                .is_ok_and(|c| c.admits(&l.competition, index.resolve(key_of(l)))),
        })
        .copied()
        .collect();
    Selection { lines, cohort }
}

/// The players' table. `None` when nobody of the population has a line.
pub fn analyse(
    game: &Game,
    player_lines: &[PlayerMatchStatsRecord],
    team_lines: &[TeamMatchStatsRecord],
    index: &CompetitionIndex,
    query: &PlayerStatsQuery,
) -> Option<PlayerStatistics> {
    let season = season_for(player_lines, query)?;
    let mut seasons: Vec<u32> = player_lines
        .iter()
        .filter(|l| l.team_id == query.team_id)
        .map(|l| l.season)
        .collect::<HashSet<_>>()
        .into_iter()
        .collect();
    seasons.sort_unstable_by(|a, b| b.cmp(a));
    let season_lines: Vec<&PlayerMatchStatsRecord> =
        player_lines.iter().filter(|l| l.season == season).collect();
    let selection = select(&season_lines, index, query);
    let coverage = Coverage::of(team_lines, player_lines, season);
    let matches: HashSet<&str> = selection
        .lines
        .iter()
        .map(|l| l.fixture_id.as_str())
        .collect();
    let measured_matches = selection
        .lines
        .iter()
        .filter(|l| {
            coverage
                .measured
                .contains(&(l.fixture_id.as_str(), l.team_id.as_str()))
        })
        .map(|l| l.fixture_id.as_str())
        .collect::<HashSet<_>>()
        .len();

    let needle = fold_needle(query.search.trim());
    let mut rows = rows_of(game, selection.lines.iter().copied(), &coverage);
    rows.retain(|r| {
        r.minutes >= query.min_minutes
            && query.position.is_none_or(|p| r.position == Some(p))
            && (needle.is_empty() || contains_folded(&r.name, &needle))
    });
    sort_rows(&mut rows, query.sort, query.ascending);
    let total = rows.len() as u32;
    let limit = match query.limit {
        0 => PAGE_MAX,
        n => n.min(PAGE_MAX),
    };
    let mut rows: Vec<PlayerRow> = rows.into_iter().skip(query.offset).take(limit).collect();

    if let Ok(cohort) = &selection.cohort {
        let peers = rows_of(
            game,
            season_lines
                .iter()
                .copied()
                .filter(|l| cohort.admits(&l.competition, index.resolve(key_of(l)))),
            &coverage,
        );
        for row in &mut rows {
            row.percentiles = percentiles_of(row, &peers, figures_of_row(row));
        }
    }
    let (cohort, no_cohort) = match selection.cohort {
        Ok(cohort) => (Some(cohort), None),
        Err(why) => (None, Some(why)),
    };
    Some(PlayerStatistics {
        season,
        seasons_available: seasons,
        rows,
        total,
        matches: matches.len() as u32,
        measured_matches: measured_matches as u32,
        cohort,
        no_cohort,
        per_90_min_minutes: PER_90_MIN_MINUTES,
        percentile_min_minutes: PERCENTILE_MIN_MINUTES,
    })
}

#[cfg(test)]
mod tests;
