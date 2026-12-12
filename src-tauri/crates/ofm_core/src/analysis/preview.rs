//! What is known of an opponent before a match: recent form, its figures against its own league,
//! who has been deciding its matches, and a few optional suggestions.
//!
//! **Before kickoff only.** Every figure comes from matches dated before the fixture. **Public
//! only.** Results, recorded performances, the registered formation and style, and injuries (every
//! profile shows them). No ability, potential, attribute, internal AI decision or unannounced
//! selection is read.

use std::cmp::Ordering;

use domain::league::{Fixture, FixtureStatus};
use domain::stats::{PlayerMatchStatsRecord, TeamMatchStatsRecord};
use serde::Serialize;

use super::cohort::{self, Benchmark};
use super::fixtures::{held, late_goals};
use super::identity::CompetitionIndex;
use super::insight::{Insight, InsightKind};
use super::players::{PlayerRow, measured_sides, rows_of};
use super::summary::{Summary, summarise};
use super::team::{self, Direction, Rank, chronological, key_of};
use super::{CompetitionScope, CurrentEditions, Outcome, outcome_of};
use crate::game::Game;

/// Matches the recent form covers.
const FORM_MATCHES: usize = 5;
/// Players named as dangers.
const KEY_PLAYERS: usize = 3;
/// Matches before a figure of theirs is worth a suggestion.
const SUGGESTION_MIN_MATCHES: u32 = 5;
const SUGGESTIONS_MAX: usize = 4;

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpcomingFixture {
    pub fixture_id: String,
    pub date: String,
    pub competition_id: String,
    pub home_team_id: String,
    pub away_team_id: String,
    /// Played on neither club's ground (a final): neither side's home record applies.
    pub neutral: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FormMatch {
    pub fixture_id: String,
    pub date: String,
    pub competition_id: Option<String>,
    pub home: bool,
    pub opponent_id: String,
    pub goals_for: u8,
    pub goals_against: u8,
    pub outcome: Outcome,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LeaguePlace {
    pub competition_id: String,
    pub position: u32,
    pub played: u32,
    pub points: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Danger {
    pub player: PlayerRow,
    pub injured: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OpponentReport {
    pub team_id: String,
    /// The manager's next match against this club, when it is the next one.
    pub fixture: Option<UpcomingFixture>,
    /// The day the figures stop before.
    pub as_of: String,
    pub form: Vec<FormMatch>,
    pub season: Summary,
    pub home: Summary,
    pub away: Summary,
    pub league: Option<LeaguePlace>,
    /// Registered today; it may differ at kickoff.
    pub formation: String,
    pub play_style: String,
    /// Where it stands in its league, on the figures with a standing.
    pub ranks: Vec<Rank>,
    /// The metrics of `ranks` in its league's best third, and in its worst.
    pub strengths: Vec<String>,
    pub weaknesses: Vec<String>,
    /// Goals scored and conceded late in the form matches that kept a timeline, and how many did.
    pub late_goals_for: u32,
    pub late_goals_against: u32,
    pub timelines: u32,
    pub dangers: Vec<Danger>,
    pub suggestions: Vec<Insight>,
}

/// The manager's next competitive fixture still to be played, from today.
pub fn next_fixture(game: &Game) -> Option<&Fixture> {
    let club = game.manager.team_id.as_deref()?;
    let today = crate::career_memory::today_of(game);
    game.competitions_in_play()
        .iter()
        .flat_map(|c| c.fixtures.iter())
        .filter(|f| f.status == FixtureStatus::Scheduled && f.is_competitive())
        .filter(|f| f.home_team_id == club || f.away_team_id == club)
        .filter(|f| f.date >= today)
        .min_by(|a, b| (&a.date, a.matchday, &a.id).cmp(&(&b.date, b.matchday, &b.id)))
}

fn is_neutral(game: &Game, fixture: &Fixture) -> bool {
    game.competitions_in_play()
        .iter()
        .any(|c| crate::league_phase::is_neutral_venue(c, &fixture.id))
}

struct Window<'a> {
    /// The club's competitive matches before the day, oldest first, any season.
    all: Vec<&'a TeamMatchStatsRecord>,
    /// Those of the editions under way.
    season: Vec<&'a TeamMatchStatsRecord>,
}

fn window_of<'a>(
    lines: &'a [TeamMatchStatsRecord],
    club: &str,
    before: &str,
    current: &CurrentEditions<'_>,
) -> Window<'a> {
    let mut all: Vec<&TeamMatchStatsRecord> = lines
        .iter()
        .filter(|l| {
            l.team_id == club
                && l.date.as_str() < before
                && CompetitionScope::Competitive.admits(&l.competition)
        })
        .collect();
    all.sort_by(|a, b| chronological(a, b));
    let season = all
        .iter()
        .copied()
        .filter(|l| current.holds(&l.competition_id, l.season, &l.date))
        .collect();
    Window { all, season }
}

fn form_of(window: &Window<'_>, index: &CompetitionIndex) -> Vec<FormMatch> {
    window
        .all
        .iter()
        .rev()
        .take(FORM_MATCHES)
        .map(|l| FormMatch {
            fixture_id: l.fixture_id.clone(),
            date: l.date.clone(),
            competition_id: index.resolve(key_of(l)).map(str::to_string),
            home: l.home_team_id == l.team_id,
            opponent_id: l.opponent_team_id.clone(),
            goals_for: l.goals_for,
            goals_against: l.goals_against,
            outcome: outcome_of(l),
        })
        .collect()
}

/// The club's figures against its own league, over the same days.
fn league_ranks(
    lines: &[TeamMatchStatsRecord],
    index: &CompetitionIndex,
    window: &Window<'_>,
    current: &CurrentEditions<'_>,
    (club, before): (&str, &str),
) -> Vec<Rank> {
    let own: Vec<_> = window
        .season
        .iter()
        .map(|l| (&l.competition, index.resolve(key_of(l))))
        .collect();
    let Ok(cohort) = cohort::choose(&own, CompetitionScope::League, None, Benchmark::Competition)
    else {
        return Vec::new();
    };
    let clubs = team::cohort_clubs(
        lines.iter().filter(|l| {
            l.date.as_str() < before && current.holds(&l.competition_id, l.season, &l.date)
        }),
        index,
        &cohort,
    );
    clubs
        .iter()
        .find(|c| c.team_id == club)
        .map(|ours| team::ranks_of(&clubs, &ours.summary))
        .unwrap_or_default()
}

/// Whether a rank is in the best, or the worst, third of those compared.
fn third(rank: &Rank) -> Option<bool> {
    if rank.of < 6 {
        None
    } else if rank.rank * 3 <= rank.of {
        Some(true)
    } else if rank.rank * 3 > rank.of * 2 {
        Some(false)
    } else {
        None
    }
}

/// Those who scored or made the most for the club this season.
fn dangers(
    game: &Game,
    player_lines: &[PlayerMatchStatsRecord],
    lines: &[TeamMatchStatsRecord],
    current: &CurrentEditions<'_>,
    (club, before): (&str, &str),
) -> Vec<Danger> {
    let theirs = || {
        player_lines.iter().filter(move |l| {
            l.team_id == club
                && l.date.as_str() < before
                && current.holds(&l.competition_id, l.season, &l.date)
                && CompetitionScope::Competitive.admits(&l.competition)
        })
    };
    let measured: std::collections::HashSet<(&str, &str)> = theirs()
        .map(|l| l.season)
        .collect::<std::collections::BTreeSet<_>>()
        .into_iter()
        .flat_map(|season| measured_sides(lines, season))
        .collect();
    let mut rows = rows_of(game, theirs(), &measured);
    // Only players still at the club can hurt anyone in this match.
    rows.retain(|r| {
        r.goals + r.assists > 0
            && game
                .players
                .iter()
                .any(|p| p.id == r.player_id && p.team_id.as_deref() == Some(club))
    });
    rows.sort_by(|a, b| {
        (b.goals + b.assists)
            .cmp(&(a.goals + a.assists))
            .then_with(|| b.goals.cmp(&a.goals))
            .then_with(|| {
                b.average_rating
                    .partial_cmp(&a.average_rating)
                    .unwrap_or(Ordering::Equal)
            })
            .then_with(|| a.player_id.cmp(&b.player_id))
    });
    rows.into_iter()
        .take(KEY_PLAYERS)
        .map(|player| {
            let injured = game
                .players
                .iter()
                .any(|p| p.id == player.player_id && p.injury.is_some());
            Danger { player, injured }
        })
        .collect()
}

struct Facts<'a> {
    report: &'a OpponentReport,
    /// Whether the club in question plays this match at home.
    at_home: Option<bool>,
}

fn suggestion(key: &str, params: Vec<(&'static str, String)>, sample: u32) -> Insight {
    Insight::new(InsightKind::Suggestion, key, params).over(sample)
}

fn from_ranks(facts: &Facts<'_>) -> impl Iterator<Item = Insight> {
    let played = facts.report.season.played;
    facts.report.ranks.iter().filter_map(move |rank| {
        let key = match (rank.metric.as_str(), third(rank)?) {
            ("goalsAgainstPerMatch", false) => "attackWeakDefence",
            ("goalsForPerMatch", true) => "guardStrongAttack",
            ("goalsForPerMatch", false) => "bluntAttack",
            ("possession", true) => "expectLessBall",
            ("possession", false) => "expectMoreBall",
            _ => return None,
        };
        debug_assert!(rank.direction == Direction::HigherIsBetter || key == "attackWeakDefence");
        Some(suggestion(
            key,
            vec![
                ("value", rank.value.to_string()),
                ("rank", rank.rank.to_string()),
                ("of", rank.of.to_string()),
            ],
            played,
        ))
    })
}

fn from_form(facts: &Facts<'_>) -> Vec<Insight> {
    let report = facts.report;
    let mut found = Vec::new();
    for (count, key) in [
        (report.late_goals_against, "pressLate"),
        (report.late_goals_for, "stayAlertLate"),
    ] {
        if count >= 3 {
            found.push(suggestion(
                key,
                vec![("count", count.to_string())],
                report.timelines,
            ));
        }
    }
    if let Some(top) = report.dangers.first()
        && report.season.goals_for >= 5
        && top.player.goals * 10 >= report.season.goals_for * 4
        && !top.injured
    {
        found.push(suggestion(
            "watchScorer",
            vec![
                ("player", top.player.name.clone()),
                ("goals", top.player.goals.to_string()),
                ("total", report.season.goals_for.to_string()),
            ],
            report.season.played,
        ));
    }
    let venue = facts.at_home.map(|at_home| {
        if at_home {
            (&report.home, "strongAtHome", "weakAtHome")
        } else {
            (&report.away, "strongAway", "weakAway")
        }
    });
    if let Some((split, strong, weak)) = venue
        && split.played >= SUGGESTION_MIN_MATCHES
    {
        let points = f64::from(split.wins * 3 + split.draws) / f64::from(split.played);
        let key = if points >= 2.0 {
            Some(strong)
        } else if points <= 0.8 {
            Some(weak)
        } else {
            None
        };
        if let Some(key) = key {
            found.push(suggestion(
                key,
                vec![
                    ("wins", split.wins.to_string()),
                    ("draws", split.draws.to_string()),
                    ("losses", split.losses.to_string()),
                ],
                split.played,
            ));
        }
    }
    found
}

/// At most four optional suggestions; when too little is recorded, one that says so.
fn suggestions(facts: &Facts<'_>) -> Vec<Insight> {
    let played = facts.report.season.played;
    let mut found: Vec<Insight> = if played >= SUGGESTION_MIN_MATCHES {
        from_ranks(facts).chain(from_form(facts)).collect()
    } else {
        Vec::new()
    };
    found.truncate(SUGGESTIONS_MAX);
    if found.is_empty() {
        let key = if played < SUGGESTION_MIN_MATCHES {
            "littleRecorded"
        } else {
            "nothingStandsOut"
        };
        // The statement names its own count, so it carries no sample to repeat it.
        found.push(Insight::new(
            InsightKind::Suggestion,
            key,
            [("matches", played)],
        ));
    }
    found
}

/// The report on `club`. `None` when the game has no such club.
pub fn report_on(
    game: &Game,
    lines: &[TeamMatchStatsRecord],
    player_lines: &[PlayerMatchStatsRecord],
    index: &CompetitionIndex,
    club: &str,
) -> Option<OpponentReport> {
    let team = game.teams.iter().find(|t| t.id == club)?;
    let today = crate::career_memory::today_of(game);
    let next = next_fixture(game).filter(|f| f.home_team_id == club || f.away_team_id == club);
    let before = next.map_or(today, |f| f.date.clone());
    let current = CurrentEditions::of(game);
    let window = window_of(lines, club, &before, &current);
    let form = form_of(&window, index);
    let summary = |home: Option<bool>| {
        let of: Vec<&TeamMatchStatsRecord> = window
            .season
            .iter()
            .copied()
            .filter(|l| home.is_none_or(|h| (l.home_team_id == l.team_id) == h))
            .collect();
        summarise(&of)
    };
    let ranks = league_ranks(lines, index, &window, &current, (club, &before));
    let named = |best: bool| {
        ranks
            .iter()
            .filter(|r| third(r) == Some(best))
            .map(|r| r.metric.clone())
            .collect::<Vec<_>>()
    };
    let mut late = (0, 0, 0);
    let recent: Vec<&str> = form.iter().map(|m| m.fixture_id.as_str()).collect();
    for fixture in held(game).filter(|f| recent.contains(&f.id.as_str())) {
        if let Some((scored, conceded)) = late_goals(fixture, club) {
            late = (late.0 + scored, late.1 + conceded, late.2 + 1);
        }
    }
    let mut report = OpponentReport {
        team_id: club.to_string(),
        fixture: next.map(|f| UpcomingFixture {
            fixture_id: f.id.clone(),
            date: f.date.clone(),
            competition_id: f.competition_id.clone(),
            home_team_id: f.home_team_id.clone(),
            away_team_id: f.away_team_id.clone(),
            neutral: is_neutral(game, f),
        }),
        as_of: before.clone(),
        season: summary(None),
        home: summary(Some(true)),
        away: summary(Some(false)),
        league: crate::slices::teams::query_club_league_standing(game, club).map(|s| LeaguePlace {
            competition_id: s.competition_id,
            position: s.league_pos,
            played: s.standing.played,
            points: s.standing.points,
        }),
        formation: team.formation.clone(),
        play_style: crate::serde_name::serde_name(&team.play_style),
        strengths: named(true),
        weaknesses: named(false),
        ranks,
        late_goals_for: late.0,
        late_goals_against: late.1,
        timelines: late.2,
        dangers: dangers(game, player_lines, lines, &current, (club, &before)),
        form,
        suggestions: Vec::new(),
    };
    let at_home = next
        .filter(|f| !is_neutral(game, f))
        .map(|f| f.home_team_id == club);
    report.suggestions = suggestions(&Facts {
        report: &report,
        at_home,
    });
    Some(report)
}

#[cfg(test)]
mod tests;
