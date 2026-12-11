//! A team's performance read from the match lines the game recorded: results, scoring, what the
//! match engine measured, a rolling trend, and where the team stands among the clubs of the same
//! competition. Read-only and pure: it adds no statistic and writes nothing.
//!
//! **What is and is not measured.** Every match writes a team line, but only a match a match engine
//! played measures shots, passes, tackles, interceptions and fouls: the dormant world's lightweight
//! report carries goals, cards and ninety minutes only, and its line holds zeros for the rest. A zero
//! there is *not measured*, not a measured zero. A line is taken as measured when any of its detail
//! counters is non-zero (the rule `PlayerSeasonStats::backfill_detail_minutes` already uses for
//! player seasons); a rate over detail is taken only over the measured matches, with the measured
//! count beside it, and is absent when none was measured.
//!
//! **Scope.** A line records the kind of competition (`FixtureCompetition`), not its id, so a
//! scope is a kind: two cups of one kind in a season are one scope. A score is the score after
//! normal and extra time; a penalty shoot-out is not in the line, so a drawn knockout is a draw
//! here. Points are counted for domestic league matches only.

use std::cmp::Ordering;
use std::collections::BTreeMap;

use domain::league::FixtureCompetition;
use domain::stats::TeamMatchStatsRecord;
use serde::{Deserialize, Serialize};

/// Matches listed in an answer (the newest): the rest are in the summary, never in the payload.
pub const MATCHES_LISTED: usize = 40;
/// The rolling trend averages this many matches, and starts once it has them all.
pub const TREND_WINDOW: usize = 5;
/// Trend points returned (the newest).
pub const TREND_POINTS: usize = 40;
/// A club is ranked only with this many matches in the scope (and this many measured, for a rate
/// over detail): fewer is a sample, not a standing.
pub const MIN_RANKED_MATCHES: u32 = 5;

/// Which competitions a question is about.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum CompetitionScope {
    /// Every match played for something: not friendlies, friendly cups or preseason tournaments.
    #[default]
    Competitive,
    League,
    Cup,
    /// Club competitions between nations.
    Continental,
}

impl CompetitionScope {
    fn admits(self, kind: &FixtureCompetition) -> bool {
        match self {
            Self::Competitive => !matches!(
                kind,
                FixtureCompetition::Friendly
                    | FixtureCompetition::FriendlyCup
                    | FixtureCompetition::PreseasonTournament
            ),
            Self::League => matches!(kind, FixtureCompetition::League),
            Self::Cup => matches!(kind, FixtureCompetition::Cup),
            Self::Continental => matches!(
                kind,
                FixtureCompetition::ContinentalClub | FixtureCompetition::InternationalClub
            ),
        }
    }

    /// Whether the scope is one competition kind, so that clubs' figures in it can be compared.
    fn is_comparable(self) -> bool {
        self != Self::Competitive
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Venue {
    #[default]
    Any,
    Home,
    Away,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct AnalysisQuery {
    pub team_id: String,
    /// The season (as its lines carry it); the latest one the team has lines for when absent.
    pub season: Option<u32>,
    pub competition: CompetitionScope,
    pub venue: Venue,
    /// Only the team's latest this many matches of the filtered set.
    pub last: Option<usize>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Outcome {
    Win,
    Draw,
    Loss,
}

fn outcome_of(line: &TeamMatchStatsRecord) -> Outcome {
    match line.goals_for.cmp(&line.goals_against) {
        Ordering::Greater => Outcome::Win,
        Ordering::Equal => Outcome::Draw,
        Ordering::Less => Outcome::Loss,
    }
}

/// Whether a match engine measured the line's detail (see the module's note).
fn is_measured(line: &TeamMatchStatsRecord) -> bool {
    line.shots > 0
        || line.shots_on_target > 0
        || line.passes_attempted > 0
        || line.tackles_won > 0
        || line.interceptions > 0
        || line.fouls_committed > 0
}

fn is_league(line: &TeamMatchStatsRecord) -> bool {
    matches!(line.competition, FixtureCompetition::League)
}

fn points_of(outcome: Outcome) -> u32 {
    match outcome {
        Outcome::Win => 3,
        Outcome::Draw => 1,
        Outcome::Loss => 0,
    }
}

fn rounded(value: f64) -> f32 {
    ((value * 100.0).round() / 100.0) as f32
}

fn ratio(numerator: u32, denominator: u32) -> Option<f32> {
    (denominator > 0).then(|| rounded(f64::from(numerator) / f64::from(denominator)))
}

/// What the match engine measured, over the measured matches only.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Detail {
    /// Matches of the set whose detail was measured; every figure below is over these.
    pub measured_matches: u32,
    pub shots: u32,
    pub shots_on_target: u32,
    /// Goals scored in the measured matches, the numerator of `conversion`.
    pub goals_in_measured: u32,
    pub passes_completed: u32,
    pub passes_attempted: u32,
    pub tackles_won: u32,
    pub interceptions: u32,
    pub shots_per_match: Option<f32>,
    /// Goals per shot.
    pub conversion: Option<f32>,
    /// Shots on target per shot.
    pub accuracy: Option<f32>,
    /// Average possession, in percent.
    pub possession: Option<f32>,
    pub pass_accuracy: Option<f32>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Summary {
    pub played: u32,
    pub wins: u32,
    pub draws: u32,
    pub losses: u32,
    pub goals_for: u32,
    pub goals_against: u32,
    pub clean_sheets: u32,
    pub goals_for_per_match: Option<f32>,
    pub goals_against_per_match: Option<f32>,
    /// Domestic league matches among them, and the points they earned: a cup result is not a point.
    pub league_played: u32,
    pub league_points: u32,
    pub points_per_league_match: Option<f32>,
    pub detail: Detail,
}

fn summarise(lines: &[&TeamMatchStatsRecord]) -> Summary {
    let mut s = Summary {
        played: lines.len() as u32,
        ..Summary::default()
    };
    let mut possession_total = 0u32;
    for line in lines {
        let outcome = outcome_of(line);
        match outcome {
            Outcome::Win => s.wins += 1,
            Outcome::Draw => s.draws += 1,
            Outcome::Loss => s.losses += 1,
        }
        s.goals_for += u32::from(line.goals_for);
        s.goals_against += u32::from(line.goals_against);
        s.clean_sheets += u32::from(line.goals_against == 0);
        if is_league(line) {
            s.league_played += 1;
            s.league_points += points_of(outcome);
        }
        if is_measured(line) {
            let d = &mut s.detail;
            d.measured_matches += 1;
            d.shots += u32::from(line.shots);
            d.shots_on_target += u32::from(line.shots_on_target);
            d.goals_in_measured += u32::from(line.goals_for);
            d.passes_completed += u32::from(line.passes_completed);
            d.passes_attempted += u32::from(line.passes_attempted);
            d.tackles_won += u32::from(line.tackles_won);
            d.interceptions += u32::from(line.interceptions);
            possession_total += u32::from(line.possession_pct);
        }
    }
    s.goals_for_per_match = ratio(s.goals_for, s.played);
    s.goals_against_per_match = ratio(s.goals_against, s.played);
    s.points_per_league_match = ratio(s.league_points, s.league_played);
    let d = &mut s.detail;
    d.shots_per_match = ratio(d.shots, d.measured_matches);
    d.conversion = ratio(d.goals_in_measured, d.shots);
    d.accuracy = ratio(d.shots_on_target, d.shots);
    d.possession = ratio(possession_total, d.measured_matches);
    d.pass_accuracy = ratio(d.passes_completed * 100, d.passes_attempted);
    s
}

/// One match of the list, with its detail only where it was measured.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MatchRow {
    pub fixture_id: String,
    pub season: u32,
    pub date: String,
    pub competition: FixtureCompetition,
    pub home: bool,
    pub opponent_id: String,
    pub goals_for: u8,
    pub goals_against: u8,
    pub outcome: Outcome,
    /// Points the match earned, for a domestic league match; `None` for any other.
    pub points: Option<u8>,
    pub measured: bool,
    pub shots: Option<u16>,
    pub shots_on_target: Option<u16>,
    pub possession: Option<u8>,
}

fn row_of(line: &TeamMatchStatsRecord) -> MatchRow {
    let outcome = outcome_of(line);
    let measured = is_measured(line);
    MatchRow {
        fixture_id: line.fixture_id.clone(),
        season: line.season,
        date: line.date.clone(),
        competition: line.competition.clone(),
        home: line.home_team_id == line.team_id,
        opponent_id: line.opponent_team_id.clone(),
        goals_for: line.goals_for,
        goals_against: line.goals_against,
        outcome,
        points: is_league(line).then(|| points_of(outcome) as u8),
        measured,
        shots: measured.then_some(line.shots),
        shots_on_target: measured.then_some(line.shots_on_target),
        possession: measured.then_some(line.possession_pct),
    }
}

/// An average of the last [`TREND_WINDOW`] matches ending at `date`.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TrendPoint {
    pub date: String,
    pub goals_for: f32,
    pub goals_against: f32,
    /// Points a match, only when all the window's matches were domestic league ones.
    pub points: Option<f32>,
    /// Shots a match, only when all the window's matches were measured.
    pub shots: Option<f32>,
}

fn trend_of(chronological: &[&TeamMatchStatsRecord]) -> Vec<TrendPoint> {
    let window = TREND_WINDOW;
    let mut points: Vec<TrendPoint> = chronological
        .windows(window)
        .map(|run| {
            let n = window as f64;
            let sum =
                |f: &dyn Fn(&TeamMatchStatsRecord) -> f64| run.iter().map(|l| f(l)).sum::<f64>();
            let all_league = run.iter().all(|l| is_league(l));
            let all_measured = run.iter().all(|l| is_measured(l));
            TrendPoint {
                date: run[window - 1].date.clone(),
                goals_for: rounded(sum(&|l| f64::from(l.goals_for)) / n),
                goals_against: rounded(sum(&|l| f64::from(l.goals_against)) / n),
                points: all_league
                    .then(|| rounded(sum(&|l| f64::from(points_of(outcome_of(l)))) / n)),
                shots: all_measured.then(|| rounded(sum(&|l| f64::from(l.shots)) / n)),
            }
        })
        .collect();
    if points.len() > TREND_POINTS {
        points.drain(..points.len() - TREND_POINTS);
    }
    points
}

/// Which way is better for a ranked figure.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Direction {
    HigherIsBetter,
    LowerIsBetter,
}

/// Where the team stands on one figure among the clubs that have enough matches in the same
/// competition kind and season. `rank` is 1 for the best; clubs with an equal figure share a rank.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Rank {
    pub metric: String,
    pub value: f32,
    pub rank: u32,
    /// Clubs compared, the team among them.
    pub of: u32,
    pub direction: Direction,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Standing {
    pub ranks: Vec<Rank>,
    /// Matches a club needs in the scope to be compared.
    pub min_matches: u32,
}

/// Why no standing is given, as a key the screen words.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum NoStanding {
    /// Competitions of different kinds are not comparable (choose one).
    ScopeMixed,
    /// A window of the latest matches is not a period every club shares.
    WindowIsPartial,
    /// A home or away split is not what the other clubs were measured on.
    VenueSplit,
    /// The team has too few matches in the scope.
    TooFewMatches,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TeamAnalysis {
    pub team_id: String,
    pub season: u32,
    /// Seasons the team has lines for, newest first.
    pub seasons_available: Vec<u32>,
    /// The newest [`MATCHES_LISTED`] matches, newest first.
    pub matches: Vec<MatchRow>,
    pub summary: Summary,
    /// The same, for the home and for the away matches of the set the venue filter has not cut.
    pub home: Summary,
    pub away: Summary,
    pub trend: Vec<TrendPoint>,
    pub standing: Option<Standing>,
    pub no_standing: Option<NoStanding>,
}

/// The order a team's lines are read in: by date, then matchday, then fixture, so a tie never
/// depends on how the lines were stored.
fn chronological(a: &TeamMatchStatsRecord, b: &TeamMatchStatsRecord) -> Ordering {
    (&a.date, a.matchday, &a.fixture_id).cmp(&(&b.date, b.matchday, &b.fixture_id))
}

struct RankedFigure {
    metric: &'static str,
    direction: Direction,
    value: fn(&Summary) -> Option<f32>,
    /// Needs the matches to have been measured.
    measured: bool,
}

const RANKED: [RankedFigure; 6] = [
    RankedFigure {
        metric: "goalsForPerMatch",
        direction: Direction::HigherIsBetter,
        value: |s| s.goals_for_per_match,
        measured: false,
    },
    RankedFigure {
        metric: "goalsAgainstPerMatch",
        direction: Direction::LowerIsBetter,
        value: |s| s.goals_against_per_match,
        measured: false,
    },
    RankedFigure {
        metric: "pointsPerLeagueMatch",
        direction: Direction::HigherIsBetter,
        value: |s| s.points_per_league_match,
        measured: false,
    },
    RankedFigure {
        metric: "shotsPerMatch",
        direction: Direction::HigherIsBetter,
        value: |s| s.detail.shots_per_match,
        measured: true,
    },
    RankedFigure {
        metric: "possession",
        direction: Direction::HigherIsBetter,
        value: |s| s.detail.possession,
        measured: true,
    },
    RankedFigure {
        metric: "passAccuracy",
        direction: Direction::HigherIsBetter,
        value: |s| s.detail.pass_accuracy,
        measured: true,
    },
];

/// The team among the clubs of the same scope and season, each with at least
/// [`MIN_RANKED_MATCHES`] matches (and as many measured, for a figure over detail).
fn standing_of(
    all: &[TeamMatchStatsRecord],
    team_id: &str,
    season: u32,
    scope: CompetitionScope,
) -> Option<Standing> {
    let mut by_club: BTreeMap<&str, Vec<&TeamMatchStatsRecord>> = BTreeMap::new();
    for line in all
        .iter()
        .filter(|l| l.season == season && scope.admits(&l.competition))
    {
        by_club.entry(line.team_id.as_str()).or_default().push(line);
    }
    let summaries: Vec<(&str, Summary)> = by_club
        .iter()
        .map(|(club, lines)| (*club, summarise(lines)))
        .filter(|(_, s)| s.played >= MIN_RANKED_MATCHES)
        .collect();
    let ours = summaries
        .iter()
        .find(|(club, _)| *club == team_id)?
        .1
        .clone();
    let mut ranks = Vec::new();
    for figure in &RANKED {
        let enough =
            |s: &Summary| !figure.measured || s.detail.measured_matches >= MIN_RANKED_MATCHES;
        if !enough(&ours) {
            continue;
        }
        let Some(value) = (figure.value)(&ours) else {
            continue;
        };
        let peers: Vec<f32> = summaries
            .iter()
            .filter(|(_, s)| enough(s))
            .filter_map(|(_, s)| (figure.value)(s))
            .collect();
        let better = peers
            .iter()
            .filter(|peer| match figure.direction {
                Direction::HigherIsBetter => **peer > value,
                Direction::LowerIsBetter => **peer < value,
            })
            .count();
        ranks.push(Rank {
            metric: figure.metric.to_string(),
            value,
            rank: better as u32 + 1,
            of: peers.len() as u32,
            direction: figure.direction,
        });
    }
    Some(Standing {
        ranks,
        min_matches: MIN_RANKED_MATCHES,
    })
}

/// The analysis of one team over the lines `all` holds (every club's, so a standing can be read).
/// `None` when the team has no line at all.
pub fn analyse(all: &[TeamMatchStatsRecord], query: &AnalysisQuery) -> Option<TeamAnalysis> {
    let team: Vec<&TeamMatchStatsRecord> =
        all.iter().filter(|l| l.team_id == query.team_id).collect();
    let mut seasons: Vec<u32> = team.iter().map(|l| l.season).collect();
    seasons.sort_unstable_by(|a, b| b.cmp(a));
    seasons.dedup();
    let season = query.season.or_else(|| seasons.first().copied())?;

    let mut in_scope: Vec<&TeamMatchStatsRecord> = team
        .into_iter()
        .filter(|l| l.season == season && query.competition.admits(&l.competition))
        .collect();
    in_scope.sort_by(|a, b| chronological(a, b));
    let at = |l: &&TeamMatchStatsRecord, home: bool| (l.home_team_id == l.team_id) == home;
    let venue_cut: Vec<&TeamMatchStatsRecord> = in_scope
        .iter()
        .copied()
        .filter(|l| match query.venue {
            Venue::Any => true,
            Venue::Home => at(l, true),
            Venue::Away => at(l, false),
        })
        .collect();
    let window: Vec<&TeamMatchStatsRecord> = match query.last {
        Some(n) if n < venue_cut.len() => venue_cut[venue_cut.len() - n..].to_vec(),
        _ => venue_cut.clone(),
    };
    let home_lines: Vec<&TeamMatchStatsRecord> =
        in_scope.iter().copied().filter(|l| at(l, true)).collect();
    let away_lines: Vec<&TeamMatchStatsRecord> =
        in_scope.iter().copied().filter(|l| at(l, false)).collect();

    let (standing, no_standing) = if !query.competition.is_comparable() {
        (None, Some(NoStanding::ScopeMixed))
    } else if query.last.is_some() {
        (None, Some(NoStanding::WindowIsPartial))
    } else if query.venue != Venue::Any {
        (None, Some(NoStanding::VenueSplit))
    } else {
        match standing_of(all, &query.team_id, season, query.competition) {
            Some(standing) => (Some(standing), None),
            None => (None, Some(NoStanding::TooFewMatches)),
        }
    };
    Some(TeamAnalysis {
        team_id: query.team_id.clone(),
        season,
        seasons_available: seasons,
        matches: window
            .iter()
            .rev()
            .take(MATCHES_LISTED)
            .map(|l| row_of(l))
            .collect(),
        summary: summarise(&window),
        home: summarise(&home_lines),
        away: summarise(&away_lines),
        trend: trend_of(&window),
        standing,
        no_standing,
    })
}

#[cfg(test)]
mod tests;
