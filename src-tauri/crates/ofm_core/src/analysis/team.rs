//! A team's performance read from the match lines the game recorded: results, scoring, what the
//! match engine measured, a rolling trend, and where the team stands among the clubs of the same
//! competition and edition.
//!
//! A score is the score after normal and extra time; a penalty shoot-out is not in the line, so a
//! drawn knockout is a draw here. Points are counted for domestic league matches only.

use std::cmp::Ordering;
use std::collections::BTreeMap;

use domain::league::FixtureCompetition;
use domain::stats::TeamMatchStatsRecord;
use serde::{Deserialize, Serialize};

use super::cohort::{self, Benchmark, Cohort, NoStanding};
use super::identity::{CompetitionIndex, LineKey};
use super::summary::{Summary, is_league, points_of, summarise};
use super::{CompetitionScope, Outcome, Venue, is_measured, outcome_of, rounded};

/// Matches listed in an answer (the newest): the rest are in the summary, never in the payload.
pub const MATCHES_LISTED: usize = 40;
/// The rolling trend averages this many matches, and starts once it has them all.
pub const TREND_WINDOW: usize = 5;
/// Trend points returned (the newest).
pub const TREND_POINTS: usize = 40;
/// A club is ranked only with this many matches in the scope (and this many measured, for a rate
/// over detail): fewer is a sample, not a standing.
pub const MIN_RANKED_MATCHES: u32 = 5;

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct AnalysisQuery {
    pub team_id: String,
    /// The season (as its lines carry it); the latest one the team has lines for when absent.
    pub season: Option<u32>,
    pub competition: CompetitionScope,
    /// One competition of that season, when the question is about it alone.
    pub competition_id: Option<String>,
    pub benchmark: Benchmark,
    pub venue: Venue,
    /// Only the team's latest this many matches of the filtered set.
    pub last: Option<usize>,
}

/// One match of the list, with its detail only where it was measured.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MatchRow {
    pub fixture_id: String,
    pub season: u32,
    pub date: String,
    pub competition: FixtureCompetition,
    /// The competition itself, when the records say it.
    pub competition_id: Option<String>,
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

pub(crate) fn key_of(line: &TeamMatchStatsRecord) -> LineKey<'_> {
    LineKey {
        recorded: &line.competition_id,
        season: line.season,
        fixture_id: &line.fixture_id,
        home: &line.home_team_id,
        away: &line.away_team_id,
    }
}

fn row_of(line: &TeamMatchStatsRecord, index: &CompetitionIndex) -> MatchRow {
    let outcome = outcome_of(line);
    let measured = is_measured(line);
    MatchRow {
        fixture_id: line.fixture_id.clone(),
        season: line.season,
        date: line.date.clone(),
        competition: line.competition.clone(),
        competition_id: index.resolve(key_of(line)).map(str::to_string),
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

/// Where the team stands on one figure among the clubs of the cohort that have enough matches.
/// `rank` is 1 for the best; clubs with an equal figure share a rank.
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

/// One compared club's figures in the cohort.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ClubFigures {
    pub team_id: String,
    pub summary: Summary,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Standing {
    pub cohort: Cohort,
    pub ranks: Vec<Rank>,
    /// Every compared club of the competition, for the table and the scatter plot. Empty for the
    /// worldwide benchmark, whose hundreds of clubs are ranked and not listed.
    pub clubs: Vec<ClubFigures>,
    /// Matches a club needs in the cohort to be compared.
    pub min_matches: u32,
}

/// A competition the team has lines for in the season.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CompetitionPlayed {
    pub competition_id: String,
    pub kind: CompetitionScope,
    pub matches: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TeamAnalysis {
    pub team_id: String,
    pub season: u32,
    /// Seasons the team has lines for, newest first.
    pub seasons_available: Vec<u32>,
    /// The season's competitive competitions of the team, those the records name.
    pub competitions: Vec<CompetitionPlayed>,
    /// Competitive matches of the season whose competition the records do not say.
    pub unidentified_matches: u32,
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
pub(crate) fn chronological(a: &TeamMatchStatsRecord, b: &TeamMatchStatsRecord) -> Ordering {
    (&a.date, a.matchday, &a.fixture_id).cmp(&(&b.date, b.matchday, &b.fixture_id))
}

struct RankedFigure {
    metric: &'static str,
    direction: Direction,
    value: fn(&Summary) -> Option<f32>,
    /// Needs the matches to have been measured.
    measured: bool,
}

const fn higher(metric: &'static str, value: fn(&Summary) -> Option<f32>) -> RankedFigure {
    RankedFigure {
        metric,
        direction: Direction::HigherIsBetter,
        value,
        measured: false,
    }
}

const fn measured(figure: RankedFigure) -> RankedFigure {
    RankedFigure {
        measured: true,
        ..figure
    }
}

/// Passing is not ranked: the two match engines count passes very differently.
const RANKED: [RankedFigure; 5] = [
    higher("goalsForPerMatch", |s| s.goals_for_per_match),
    RankedFigure {
        metric: "goalsAgainstPerMatch",
        direction: Direction::LowerIsBetter,
        value: |s| s.goals_against_per_match,
        measured: false,
    },
    higher("pointsPerLeagueMatch", |s| s.points_per_league_match),
    measured(higher("shotsPerMatch", |s| s.detail.shots_per_match)),
    measured(higher("possession", |s| s.detail.possession)),
];

/// Every club of the cohort with at least [`MIN_RANKED_MATCHES`] matches among `lines` (one
/// season's, or the part of it a question may read).
pub(crate) fn cohort_clubs<'a>(
    lines: impl Iterator<Item = &'a TeamMatchStatsRecord>,
    index: &CompetitionIndex,
    cohort: &Cohort,
) -> Vec<ClubFigures> {
    let mut by_club: BTreeMap<&str, Vec<&TeamMatchStatsRecord>> = BTreeMap::new();
    for line in lines.filter(|l| cohort.admits(&l.competition, index.resolve(key_of(l)))) {
        by_club.entry(line.team_id.as_str()).or_default().push(line);
    }
    by_club
        .into_iter()
        .filter(|(_, lines)| lines.len() as u32 >= MIN_RANKED_MATCHES)
        .map(|(club, lines)| ClubFigures {
            team_id: club.to_string(),
            summary: summarise(&lines),
        })
        .collect()
}

/// The team's rank on each figure; a figure over detail only among clubs with as many measured.
pub(crate) fn ranks_of(clubs: &[ClubFigures], ours: &Summary) -> Vec<Rank> {
    let mut ranks = Vec::new();
    for figure in &RANKED {
        let enough =
            |s: &Summary| !figure.measured || s.detail.measured_matches >= MIN_RANKED_MATCHES;
        let Some(value) = (figure.value)(ours).filter(|_| enough(ours)) else {
            continue;
        };
        let peers: Vec<f32> = clubs
            .iter()
            .filter(|c| enough(&c.summary))
            .filter_map(|c| (figure.value)(&c.summary))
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
    ranks
}

fn standing_of(
    all: &[TeamMatchStatsRecord],
    index: &CompetitionIndex,
    season: u32,
    team_id: &str,
    cohort: Cohort,
) -> Result<Standing, NoStanding> {
    let clubs = cohort_clubs(all.iter().filter(|l| l.season == season), index, &cohort);
    let ours = clubs
        .iter()
        .find(|c| c.team_id == team_id)
        .ok_or(NoStanding::TooFewMatches)?;
    let ranks = ranks_of(&clubs, &ours.summary);
    Ok(Standing {
        ranks,
        clubs: if cohort.worldwide { Vec::new() } else { clubs },
        cohort,
        min_matches: MIN_RANKED_MATCHES,
    })
}

/// The season a question is about: the one asked for, else the latest the team has lines for.
pub fn season_for(
    all: &[TeamMatchStatsRecord],
    team_id: &str,
    requested: Option<u32>,
) -> Option<u32> {
    requested.or_else(|| {
        all.iter()
            .filter(|l| l.team_id == team_id)
            .map(|l| l.season)
            .max()
    })
}

fn competitions_played(
    season_lines: &[&TeamMatchStatsRecord],
    index: &CompetitionIndex,
) -> (Vec<CompetitionPlayed>, u32) {
    let mut found: BTreeMap<&str, (CompetitionScope, u32)> = BTreeMap::new();
    let mut unidentified = 0;
    for line in season_lines
        .iter()
        .filter(|l| CompetitionScope::Competitive.admits(&l.competition))
    {
        match index.resolve(key_of(line)) {
            Some(id) => {
                let entry = found
                    .entry(id)
                    .or_insert((CompetitionScope::of(&line.competition), 0));
                entry.1 += 1;
            }
            None => unidentified += 1,
        }
    }
    let played = found
        .into_iter()
        .map(|(id, (kind, matches))| CompetitionPlayed {
            competition_id: id.to_string(),
            kind,
            matches,
        })
        .collect();
    (played, unidentified)
}

/// The analysis of one team over the lines `all` holds (every club's, so a standing can be read).
/// `None` when the team has no line at all.
pub fn analyse(
    all: &[TeamMatchStatsRecord],
    index: &CompetitionIndex,
    query: &AnalysisQuery,
) -> Option<TeamAnalysis> {
    let team: Vec<&TeamMatchStatsRecord> =
        all.iter().filter(|l| l.team_id == query.team_id).collect();
    let mut seasons: Vec<u32> = team.iter().map(|l| l.season).collect();
    seasons.sort_unstable_by(|a, b| b.cmp(a));
    seasons.dedup();
    let season = query.season.or_else(|| seasons.first().copied())?;
    if seasons.is_empty() {
        return None;
    }

    let season_lines: Vec<&TeamMatchStatsRecord> =
        team.into_iter().filter(|l| l.season == season).collect();
    let (competitions, unidentified_matches) = competitions_played(&season_lines, index);
    let chosen = query.competition_id.as_deref();
    let mut in_scope: Vec<&TeamMatchStatsRecord> = season_lines
        .into_iter()
        .filter(|l| match chosen {
            Some(id) => index.resolve(key_of(l)) == Some(id),
            None => query.competition.admits(&l.competition),
        })
        .collect();
    in_scope.sort_by(|a, b| chronological(a, b));
    let at_home = |l: &TeamMatchStatsRecord| l.home_team_id == l.team_id;
    let venue_cut: Vec<&TeamMatchStatsRecord> = in_scope
        .iter()
        .copied()
        .filter(|l| query.venue.admits(at_home(l)))
        .collect();
    let window = match query.last {
        Some(n) if n < venue_cut.len() => &venue_cut[venue_cut.len() - n..],
        _ => &venue_cut[..],
    };
    let split = |home: bool| {
        let lines: Vec<&TeamMatchStatsRecord> = in_scope
            .iter()
            .copied()
            .filter(|l| at_home(l) == home)
            .collect();
        summarise(&lines)
    };

    let standing = if query.last.is_some() {
        Err(NoStanding::WindowIsPartial)
    } else if query.venue != Venue::Any {
        Err(NoStanding::VenueSplit)
    } else {
        let own: Vec<(&FixtureCompetition, Option<&str>)> = in_scope
            .iter()
            .map(|l| (&l.competition, index.resolve(key_of(l))))
            .collect();
        cohort::choose(&own, query.competition, chosen, query.benchmark)
            .and_then(|cohort| standing_of(all, index, season, &query.team_id, cohort))
    };
    let (standing, no_standing) = match standing {
        Ok(standing) => (Some(standing), None),
        Err(why) => (None, Some(why)),
    };
    Some(TeamAnalysis {
        team_id: query.team_id.clone(),
        season,
        seasons_available: seasons,
        competitions,
        unidentified_matches,
        matches: window
            .iter()
            .rev()
            .take(MATCHES_LISTED)
            .map(|l| row_of(l, index))
            .collect(),
        summary: summarise(window),
        home: split(true),
        away: split(false),
        trend: trend_of(window),
        standing,
        no_standing,
    })
}

#[cfg(test)]
mod tests;
