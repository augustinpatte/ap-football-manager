//! One finished match explained from what was recorded of it: the score and timeline, both sides'
//! figures, how they compare with each side's usual, and statements kept in three kinds. An
//! observation is recorded. An interpretation is one cautious reading of it, never a cause. A
//! suggestion is optional, concerns the manager's side, and changes nothing by itself.
//!
//! A figure nobody measured is absent, never zero, and the answer says which parts the match's
//! record holds.

use domain::interactions::{InteractionKind, ReactionBand};
use domain::league::{CompactMatchReport, Fixture, FixtureCompetition};
use domain::stats::{PlayerMatchStatsRecord, TeamMatchStatsRecord};
use serde::Serialize;

use super::fixtures::{LATE_MINUTE, held, is_goal};
use super::insight::{Insight, InsightKind};
use super::{CompetitionScope, is_measured, ratio};
use crate::game::Game;

/// Matches of a side before its usual figure is worth comparing with.
const USUAL_MIN_MATCHES: u32 = 5;
/// A conversion this far from a side's usual is worth saying.
const CONVERSION_GAP: f32 = 0.10;
/// Shots before one match's conversion is read at all.
const CONVERSION_MIN_SHOTS: u16 = 5;
/// Shots more, or fewer, than usual worth saying.
const SHOTS_GAP: f32 = 5.0;
const POSSESSION_GAP: u8 = 10;
const STANDOUT_RATING: f32 = 8.0;
const SUGGESTIONS_MAX: usize = 3;

/// What the match's record holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Timeline {
    /// Goals, cards, injuries and substitutions.
    Full,
    /// Only who scored and when.
    GoalsOnly,
    /// Nothing beyond the score.
    None,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SideFigures {
    pub team_id: String,
    pub team_name: String,
    pub goals: u8,
    pub penalties: Option<u8>,
    pub shots: Option<u16>,
    pub shots_on_target: Option<u16>,
    pub possession: Option<u8>,
    pub passes_completed: Option<u16>,
    pub passes_attempted: Option<u16>,
    /// How the engine that played the match counted a pass: `chain` (the classic engine's log of
    /// the moves of a chain of play) or `spatial` (every pass). Absent for a line from before
    /// provenance, and where no passes were counted.
    pub pass_definition: Option<String>,
    pub tackles_won: Option<u16>,
    pub interceptions: Option<u16>,
    pub fouls: Option<u16>,
    pub corners: Option<u16>,
    pub yellow_cards: Option<u8>,
    pub red_cards: Option<u8>,
    /// Its own measured matches of the season before this one: the sample of the two below.
    pub usual_matches: u32,
    pub usual_shots: Option<f32>,
    pub usual_conversion: Option<f32>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Moment {
    pub minute: u8,
    /// `Goal`, `PenaltyGoal`, `PenaltyMiss`, `YellowCard`, `SecondYellow`, `RedCard`,
    /// `Injury` or `Substitution`.
    pub event: String,
    pub home: bool,
    pub player_id: Option<String>,
    pub player_name: String,
    /// The assist, or the player leaving for a substitution.
    pub other_player_id: Option<String>,
    pub other_name: String,
    pub own_goal: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Mark {
    pub player_id: String,
    pub name: String,
    pub home: bool,
    pub rating: f32,
    pub goals: u8,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MatchReview {
    pub fixture_id: String,
    pub date: String,
    pub competition_id: String,
    /// The kind of match: a friendly belongs to no competition the world holds.
    pub competition: FixtureCompetition,
    pub extra_time: bool,
    pub home: SideFigures,
    pub away: SideFigures,
    /// Whether the manager's club is the home side; absent for a match it did not play.
    pub manager_home: Option<bool>,
    /// Whether a match engine measured shots and the rest.
    pub measured: bool,
    pub timeline: Timeline,
    pub moments: Vec<Moment>,
    /// The marks of the players rated, kept only for the manager's own matches.
    pub marks: Vec<Mark>,
    pub insights: Vec<Insight>,
}

struct Records<'a> {
    fixture: Option<&'a Fixture>,
    team_lines: Vec<&'a TeamMatchStatsRecord>,
    player_lines: Vec<&'a PlayerMatchStatsRecord>,
}

impl Records<'_> {
    fn report(&self) -> Option<&CompactMatchReport> {
        self.fixture?.result.as_ref()?.report.as_ref()
    }
}

fn name_of(game: &Game, player_id: Option<&str>) -> String {
    let Some(id) = player_id else {
        return String::new();
    };
    game.players
        .iter()
        .map(|p| (&p.id, &p.match_name))
        .chain(game.retired_players.iter().map(|p| (&p.id, &p.match_name)))
        .find(|(held, _)| held.as_str() == id)
        .map(|(_, name)| name.clone())
        .unwrap_or_default()
}

/// The side's usual: its competitive matches of the season dated before this one.
fn usual_of(
    lines: &[TeamMatchStatsRecord],
    club: &str,
    (season, date): (u32, &str),
    side: &mut SideFigures,
) {
    let mut matches = 0;
    let (mut shots, mut goals) = (0, 0);
    for line in lines.iter().filter(|l| {
        l.team_id == club
            && l.season == season
            && l.date.as_str() < date
            && CompetitionScope::Competitive.admits(&l.competition)
            && is_measured(l)
    }) {
        matches += 1;
        shots += u32::from(line.shots);
        goals += u32::from(line.goals_for);
    }
    side.usual_matches = matches;
    if matches >= USUAL_MIN_MATCHES {
        side.usual_shots = ratio(shots, matches);
        side.usual_conversion = ratio(goals, shots);
    }
}

/// One side's figures: from its recorded line where the match was measured, else from the stored
/// report, else absent.
fn side_of(
    game: &Game,
    records: &Records<'_>,
    club: &str,
    (home, goals, penalties): (bool, u8, Option<u8>),
) -> SideFigures {
    let mut side = SideFigures {
        team_id: club.to_string(),
        team_name: game
            .teams
            .iter()
            .find(|t| t.id == club)
            .map(|t| t.name.clone())
            .unwrap_or_else(|| club.to_string()),
        goals,
        penalties,
        ..SideFigures::default()
    };
    let reported = records
        .report()
        .map(|r| if home { &r.home_stats } else { &r.away_stats });
    if let Some(stats) = reported.filter(|s| s.shots > 0 || s.fouls > 0) {
        side.shots = Some(stats.shots);
        side.shots_on_target = Some(stats.shots_on_target);
        side.possession = Some(stats.possession_pct);
        side.fouls = Some(stats.fouls);
        side.corners = Some(stats.corners);
    }
    if let Some(stats) = reported {
        side.yellow_cards = Some(stats.yellow_cards);
        side.red_cards = Some(stats.red_cards);
    }
    if let Some(line) = records.team_lines.iter().find(|l| l.team_id == club) {
        side.yellow_cards = Some(line.yellow_cards);
        side.red_cards = Some(line.red_cards);
        if is_measured(line) {
            side.shots = Some(line.shots);
            side.shots_on_target = Some(line.shots_on_target);
            side.possession = Some(line.possession_pct);
            if line.counts_passes() {
                side.passes_completed = Some(line.passes_completed);
                side.passes_attempted = Some(line.passes_attempted);
                side.pass_definition = pass_definition_of(line);
            }
            // Whether the engine counts tackles is its provenance's to say; for a line without
            // one, zero tackles by a whole side means none were counted, not that nobody tried.
            side.tackles_won = line.counts_tackles().then_some(line.tackles_won);
            side.interceptions = Some(line.interceptions);
            side.fouls = Some(line.fouls_committed);
        }
    }
    side
}

/// How the engine that wrote `line` counted a pass; `None` for a line without provenance.
pub(crate) fn pass_definition_of(line: &domain::stats::TeamMatchStatsRecord) -> Option<String> {
    match line.coverage.pass_family() {
        domain::stats::PassFamily::Chain => Some("chain".to_string()),
        domain::stats::PassFamily::Spatial => Some("spatial".to_string()),
        domain::stats::PassFamily::Unknown => None,
    }
}

/// The reported red-card total leaves out a second yellow, which the timeline beside it shows as a
/// sending-off: the figure counts whoever the timeline sends off, once each.
fn count_dismissals(side: &mut SideFigures, moments: &[Moment], home: bool) {
    let sent_off = moments
        .iter()
        .filter(|m| m.home == home && matches!(m.event.as_str(), "RedCard" | "SecondYellow"))
        .map(|m| m.player_id.as_deref());
    side.red_cards = side
        .red_cards
        .map(|reported| domain::stats::dismissal_total(reported, sent_off));
}

fn moments_of(game: &Game, records: &Records<'_>) -> (Timeline, Vec<Moment>) {
    let moment = |minute: u8, event: &str, home: bool, player: Option<&str>| Moment {
        minute,
        event: event.to_string(),
        home,
        player_id: player.map(str::to_string),
        player_name: name_of(game, player),
        other_player_id: None,
        other_name: String::new(),
        own_goal: false,
    };
    if let Some(report) = records.report() {
        let moments = report
            .events
            .iter()
            .map(|e| {
                let scorer = e.own_goal_by.as_deref().or(e.player_id.as_deref());
                Moment {
                    other_player_id: e.secondary_player_id.clone(),
                    other_name: name_of(game, e.secondary_player_id.as_deref()),
                    own_goal: e.own_goal_by.is_some(),
                    ..moment(e.minute, &e.event_type, e.side == "Home", scorer)
                }
            })
            .collect();
        return (Timeline::Full, moments);
    }
    let Some(result) = records.fixture.and_then(|f| f.result.as_ref()) else {
        return (Timeline::None, Vec::new());
    };
    let mut goals: Vec<Moment> = [(true, &result.home_scorers), (false, &result.away_scorers)]
        .into_iter()
        .flat_map(|(home, scorers)| {
            scorers
                .iter()
                .map(move |g| moment(g.minute, "Goal", home, Some(&g.player_id)))
        })
        .collect();
    goals.sort_by_key(|g| g.minute);
    let timeline = if goals.is_empty() {
        Timeline::None
    } else {
        Timeline::GoalsOnly
    };
    (timeline, goals)
}

fn marks_of(game: &Game, records: &Records<'_>, home_id: &str) -> Vec<Mark> {
    let mut marks: Vec<Mark> = records
        .player_lines
        .iter()
        .filter(|l| crate::match_rating::is_rated(l.rating))
        .map(|l| Mark {
            player_id: l.player_id.clone(),
            name: name_of(game, Some(&l.player_id)),
            home: l.team_id == home_id,
            rating: l.rating,
            goals: l.goals,
        })
        .collect();
    marks.sort_by(|a, b| {
        b.rating
            .total_cmp(&a.rating)
            .then_with(|| a.player_id.cmp(&b.player_id))
    });
    marks
}

fn observation<V: ToString>(
    key: &str,
    params: impl IntoIterator<Item = (&'static str, V)>,
) -> Insight {
    Insight::new(InsightKind::Observation, key, params)
}

fn percent(share: f32) -> String {
    format!("{:.0}", share * 100.0)
}

/// What one side's figures say against its own usual.
fn against_usual(side: &SideFigures) -> Vec<Insight> {
    let mut found = Vec::new();
    let team = side.team_name.clone();
    let (Some(shots), Some(usual_shots), Some(usual)) =
        (side.shots, side.usual_shots, side.usual_conversion)
    else {
        return found;
    };
    let gap = f32::from(shots) - usual_shots;
    if gap.abs() >= SHOTS_GAP {
        let key = if gap > 0.0 {
            "moreShotsThanUsual"
        } else {
            "fewerShotsThanUsual"
        };
        found.push(
            observation(
                key,
                [
                    ("team", team.clone()),
                    ("shots", shots.to_string()),
                    ("usual", format!("{usual_shots:.1}")),
                ],
            )
            .over(side.usual_matches),
        );
    }
    if shots >= CONVERSION_MIN_SHOTS {
        let rate = f32::from(side.goals) / f32::from(shots);
        if (rate - usual).abs() >= CONVERSION_GAP {
            let key = if rate > usual {
                "conversionAbove"
            } else {
                "conversionBelow"
            };
            found.push(
                observation(
                    key,
                    [
                        ("team", team),
                        ("rate", percent(rate)),
                        ("usual", percent(usual)),
                    ],
                )
                .over(side.usual_matches),
            );
        }
    }
    found
}

fn figures_observations(review: &MatchReview) -> Vec<Insight> {
    let (home, away) = (&review.home, &review.away);
    let mut found = Vec::new();
    if let (Some(hs), Some(ho), Some(as_), Some(ao)) = (
        home.shots,
        home.shots_on_target,
        away.shots,
        away.shots_on_target,
    ) {
        found.push(observation(
            "shots",
            [
                ("home", home.team_name.clone()),
                ("homeShots", hs.to_string()),
                ("homeOn", ho.to_string()),
                ("away", away.team_name.clone()),
                ("awayShots", as_.to_string()),
                ("awayOn", ao.to_string()),
            ],
        ));
    }
    if let (Some(hp), Some(ap)) = (home.possession, away.possession)
        && hp.abs_diff(ap) >= POSSESSION_GAP * 2
    {
        let (side, pct) = if hp > ap { (home, hp) } else { (away, ap) };
        found.push(observation(
            "possession",
            [("team", side.team_name.clone()), ("pct", pct.to_string())],
        ));
    }
    found.extend(against_usual(home));
    found.extend(against_usual(away));
    found
}

fn timeline_observations(review: &MatchReview) -> Vec<Insight> {
    let mut found = Vec::new();
    for side in [&review.home, &review.away] {
        let is_home = side.team_id == review.home.team_id;
        let team = side.team_name.clone();
        let late = review
            .moments
            .iter()
            .filter(|m| m.home == is_home && is_goal(&m.event) && m.minute >= LATE_MINUTE)
            .count();
        if late > 0 {
            found.push(observation(
                "lateGoals",
                [("team", team.clone()), ("count", late.to_string())],
            ));
        }
    }
    for m in &review.moments {
        let team = if m.home { &review.home } else { &review.away };
        let params = [
            ("team", team.team_name.clone()),
            ("player", m.player_name.clone()),
            ("minute", m.minute.to_string()),
        ];
        match m.event.as_str() {
            "RedCard" | "SecondYellow" => {
                let after = review
                    .moments
                    .iter()
                    .filter(|g| g.home != m.home && is_goal(&g.event) && g.minute > m.minute)
                    .count();
                let mut params: Vec<(&'static str, String)> = params.to_vec();
                params.push(("after", after.to_string()));
                found.push(observation("redCard", params));
            }
            "Injury" => found.push(observation("injury", params)),
            _ => {}
        }
    }
    found
}

fn player_observations(review: &MatchReview) -> Vec<Insight> {
    let mut found = Vec::new();
    for home in [true, false] {
        let team = if home { &review.home } else { &review.away };
        let side = || review.marks.iter().filter(move |m| m.home == home);
        for m in side().filter(|m| m.goals >= 2) {
            found.push(observation(
                "brace",
                [
                    ("player", m.name.clone()),
                    ("team", team.team_name.clone()),
                    ("goals", m.goals.to_string()),
                ],
            ));
        }
        // Marks are ordered best first.
        if let Some(best) = side().next().filter(|m| m.rating >= STANDOUT_RATING) {
            found.push(observation(
                "standout",
                [
                    ("player", best.name.clone()),
                    ("team", team.team_name.clone()),
                    ("rating", format!("{:.1}", best.rating)),
                ],
            ));
        }
    }
    found
}

/// The side with the more goals, then the other; `None` for a draw.
fn winner_and_loser(review: &MatchReview) -> Option<(&SideFigures, &SideFigures)> {
    match review.home.goals.cmp(&review.away.goals) {
        std::cmp::Ordering::Greater => Some((&review.home, &review.away)),
        std::cmp::Ordering::Less => Some((&review.away, &review.home)),
        std::cmp::Ordering::Equal => None,
    }
}

/// Far more shots on target: at least three more and half as many again.
fn clearly_more(a: u16, b: u16) -> bool {
    a >= b + 3 && u32::from(a) * 2 >= u32::from(b) * 3
}

fn interpretations(review: &MatchReview, observed: &[Insight]) -> Vec<Insight> {
    let say =
        |key: &str, team: &str| Insight::new(InsightKind::Interpretation, key, [("team", team)]);
    let mut found = Vec::new();
    if let Some((winner, loser)) = winner_and_loser(review)
        && let (Some(won), Some(lost)) = (winner.shots_on_target, loser.shots_on_target)
    {
        if clearly_more(lost, won) {
            found.push(say("againstShotCount", &loser.team_name));
        } else if clearly_more(won, lost) {
            found.push(say("shotCountWithResult", &winner.team_name));
        }
    }
    if observed.iter().any(|i| i.key.starts_with("conversion")) {
        found.push(say("oneMatchSample", ""));
    }
    if observed
        .iter()
        .any(|i| i.key == "redCard" && i.params.get("after").is_some_and(|a| a != "0"))
    {
        found.push(say("orderNotCause", ""));
    }
    found
}

/// Optional things the manager might look at, from his own side of the match.
fn suggestions(review: &MatchReview, observed: &[Insight]) -> Vec<Insight> {
    let Some(home) = review.manager_home else {
        return Vec::new();
    };
    let (ours, theirs) = if home {
        (&review.home, &review.away)
    } else {
        (&review.away, &review.home)
    };
    let about_us = |key: &str| {
        observed
            .iter()
            .any(|i| i.key == key && i.params.get("team") == Some(&ours.team_name))
    };
    let conceded_late = review
        .moments
        .iter()
        .filter(|m| m.home != home && is_goal(&m.event) && m.minute >= LATE_MINUTE)
        .count();
    let lost = ours.goals < theirs.goals;
    let kept_up = matches!(
        (ours.shots_on_target, theirs.shots_on_target),
        (Some(a), Some(b)) if a >= b
    );
    [
        (conceded_late >= 2, "lateDefending"),
        (about_us("redCard"), "discipline"),
        (about_us("injury"), "checkFitness"),
        (about_us("conversionBelow"), "reviewFinishing"),
        (ours.shots.is_some_and(|s| s <= 6), "createMore"),
        (lost && kept_up, "doNotOverreact"),
    ]
    .into_iter()
    .filter(|(applies, _)| *applies)
    .take(SUGGESTIONS_MAX)
    .map(|(_, key)| {
        Insight::new(
            InsightKind::Suggestion,
            key,
            [("team", ours.team_name.as_str())],
        )
    })
    .collect()
}

/// What the manager's words reached in this match, from the ledger: only a talk recorded as
/// reaching the pitch is mentioned, so a match played before talks did has nothing added to it.
fn talk_observations(game: &Game, competition_id: &str, fixture_id: &str) -> Vec<Insight> {
    let Some(club) = game.manager.team_id.as_deref() else {
        return Vec::new();
    };
    [
        (InteractionKind::PreMatchTalk, "talkBefore"),
        (InteractionKind::HalfTimeTalk, "talkAtHalfTime"),
    ]
    .into_iter()
    .filter_map(|(kind, key)| {
        let record = game
            .interactions
            .find_for(&kind.match_key(competition_id, fixture_id), club)?;
        record.match_effect?;
        let count = |band| record.reactions.iter().filter(|r| r.band == band).count();
        Some(observation(
            key,
            [
                ("positive", count(ReactionBand::Positive)),
                ("negative", count(ReactionBand::Negative)),
            ],
        ))
    })
    .collect()
}

fn insights(review: &MatchReview) -> Vec<Insight> {
    let mut observed = Vec::new();
    if !review.measured {
        observed.push(observation("notMeasured", [("", ""); 0]));
    }
    observed.extend(figures_observations(review));
    observed.extend(timeline_observations(review));
    observed.extend(player_observations(review));
    let read = interpretations(review, &observed);
    let optional = suggestions(review, &observed);
    observed.into_iter().chain(read).chain(optional).collect()
}

struct Header {
    date: String,
    season: Option<u32>,
    competition_id: String,
    competition: FixtureCompetition,
    home_id: String,
    away_id: String,
    score: (u8, u8),
    penalties: (Option<u8>, Option<u8>),
}

/// The match's own facts: the stored result, else the recorded lines. `None` for a match that was
/// not played or that nothing holds.
fn header_of(records: &Records<'_>) -> Option<Header> {
    let line = records.team_lines.first();
    if let Some(fixture) = records.fixture {
        let result = fixture.result.as_ref()?;
        return Some(Header {
            date: fixture.date.clone(),
            season: line.map(|l| l.season),
            competition_id: fixture.competition_id.clone(),
            competition: fixture.competition.clone(),
            home_id: fixture.home_team_id.clone(),
            away_id: fixture.away_team_id.clone(),
            score: (result.home_goals, result.away_goals),
            penalties: (result.home_penalties, result.away_penalties),
        });
    }
    let line = line?;
    let at_home = line.team_id == line.home_team_id;
    let score = if at_home {
        (line.goals_for, line.goals_against)
    } else {
        (line.goals_against, line.goals_for)
    };
    Some(Header {
        date: line.date.clone(),
        season: Some(line.season),
        competition_id: line.competition_id.clone(),
        competition: line.competition.clone(),
        home_id: line.home_team_id.clone(),
        away_id: line.away_team_id.clone(),
        score,
        penalties: (None, None),
    })
}

/// The analysis of a finished match. `None` when nothing holds such a result.
pub fn review_of(
    game: &Game,
    team_lines: &[TeamMatchStatsRecord],
    player_lines: &[PlayerMatchStatsRecord],
    fixture_id: &str,
) -> Option<MatchReview> {
    let records = Records {
        fixture: held(game).find(|f| f.id == fixture_id && f.result.is_some()),
        team_lines: team_lines
            .iter()
            .filter(|l| l.fixture_id == fixture_id)
            .collect(),
        player_lines: player_lines
            .iter()
            .filter(|l| l.fixture_id == fixture_id)
            .collect(),
    };
    let header = header_of(&records)?;
    let mut home = side_of(
        game,
        &records,
        &header.home_id,
        (true, header.score.0, header.penalties.0),
    );
    let mut away = side_of(
        game,
        &records,
        &header.away_id,
        (false, header.score.1, header.penalties.1),
    );
    if let Some(season) = header.season {
        for side in [&mut home, &mut away] {
            let club = side.team_id.clone();
            usual_of(team_lines, &club, (season, &header.date), side);
        }
    }
    let (timeline, moments) = moments_of(game, &records);
    count_dismissals(&mut home, &moments, true);
    count_dismissals(&mut away, &moments, false);
    let club = game.manager.team_id.as_deref();
    let manager_home = club
        .filter(|c| *c == header.home_id || *c == header.away_id)
        .map(|c| c == header.home_id);
    let talks = if manager_home.is_some() {
        talk_observations(game, &header.competition_id, fixture_id)
    } else {
        Vec::new()
    };
    let mut review = MatchReview {
        fixture_id: fixture_id.to_string(),
        date: header.date,
        competition_id: header.competition_id,
        competition: header.competition,
        extra_time: records.report().is_some_and(|r| r.went_to_extra_time()),
        measured: home.shots.is_some() && away.shots.is_some(),
        marks: marks_of(game, &records, &header.home_id),
        home,
        away,
        manager_home,
        timeline,
        moments,
        insights: Vec::new(),
    };
    review.insights = talks.into_iter().chain(insights(&review)).collect();
    Some(review)
}

#[cfg(test)]
mod tests;
