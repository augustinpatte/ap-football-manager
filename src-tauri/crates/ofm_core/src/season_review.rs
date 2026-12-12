//! Writing the season review (`domain::season_review`).
//!
//! Two steps, both inside the one rollover (`end_of_season::process_end_of_season`) and nowhere else:
//!
//! 1. [`capture`] runs once the final table is known and **before** the season's statistics are
//!    reset and before any new-season transaction, so every figure is the season's own.
//! 2. [`seal`] runs once the competitions have been renewed, and adds only what the renewal decides
//!    (the division the club starts the next season in, and the cups' results from the archive).
//!
//! A review is written once per club and season; a second call changes nothing. Nothing here
//! touches a random stream, a statistic, a contract or a result, so a career with and without it is
//! the same career.

mod finances;
mod leaders;
mod ledger;
mod transfers;

use domain::career_memory::{MilestoneKind, SubjectKind};
use domain::league::{CompetitionType, Fixture, FixtureStatus};
use domain::season_review::{
    ClubSeasonLedger, CompetitionResult, DivisionMove, LeaderScope, LeagueResult, MatchLine,
    MilestoneLine, ObjectiveResult, PlayerLine, PreviousSeason, SeasonReview, SquadChange,
};

use crate::end_of_season::{EndOfSeasonSummary, UserDivisionMove};
use crate::game::{Game, ObjectiveType};

/// A player's rating points gained over the season count as "most improved" from this many.
const MOST_IMPROVED_MIN_GAIN: i32 = 3;
/// Days before its first league match that a career's first review reaches back to: the summer,
/// when most of a squad's business is done.
const CLOSE_SEASON_DAYS: i64 = 92;
/// Milestones kept on a review.
const MILESTONES_KEPT: usize = 12;
/// An academy breakthrough has to have played at least this many matches.
const BREAKTHROUGH_MIN_APPEARANCES: u32 = 5;

/// The club's biggest win of the season in a competitive match it played, the earliest on a tie.
fn largest_win(game: &Game, club: &str) -> Option<MatchLine> {
    let mut best: Option<(u32, &Fixture, u32, u32)> = None;
    // A game from before competitions were a list keeps its one league in the legacy slot.
    let legacy = game.league.iter().filter(|_| game.competitions.is_empty());
    for competition in game.competitions.iter().chain(legacy) {
        for fixture in competition.fixtures.iter().filter(|f| {
            f.status == FixtureStatus::Completed
                && f.is_competitive()
                && (f.home_team_id == club || f.away_team_id == club)
        }) {
            let Some(result) = &fixture.result else {
                continue;
            };
            let (mine, theirs) = if fixture.home_team_id == club {
                (u32::from(result.home_goals), u32::from(result.away_goals))
            } else {
                (u32::from(result.away_goals), u32::from(result.home_goals))
            };
            if mine <= theirs {
                continue;
            }
            let margin = mine - theirs;
            let better = best.as_ref().is_none_or(|(held, held_fixture, _, _)| {
                margin > *held
                    || (margin == *held
                        && (fixture.date.as_str(), fixture.id.as_str())
                            < (held_fixture.date.as_str(), held_fixture.id.as_str()))
            });
            if better {
                best = Some((margin, fixture, mine, theirs));
            }
        }
    }
    best.map(|(_, f, mine, theirs)| MatchLine {
        fixture_id: f.id.clone(),
        competition_id: f.competition_id.clone(),
        date: f.date.clone(),
        opponent_id: if f.home_team_id == club {
            f.away_team_id.clone()
        } else {
            f.home_team_id.clone()
        },
        goals_for: mine,
        goals_against: theirs,
        home: f.home_team_id == club,
    })
}

/// The owned player who gained the most rating points over the season's readings (at least
/// [`MOST_IMPROVED_MIN_GAIN`]), read from the club's own development history.
fn most_improved(game: &Game, club: &str, from: &str) -> Option<PlayerLine> {
    game.players
        .iter()
        .filter(|p| p.contract_club_id() == Some(club))
        .filter_map(|p| {
            let inside: Vec<_> = game
                .development
                .of(&p.id)
                .iter()
                .filter(|s| s.date.as_str() >= from)
                .collect();
            let (first, last) = (inside.first()?, inside.last()?);
            (inside.len() >= 2).then(|| (p, i32::from(last.ovr) - i32::from(first.ovr)))
        })
        .filter(|(_, gain)| *gain >= MOST_IMPROVED_MIN_GAIN)
        .max_by(|a, b| a.1.cmp(&b.1).then_with(|| b.0.id.cmp(&a.0.id)))
        .map(|(p, gain)| PlayerLine {
            player_id: p.id.clone(),
            name: p.match_name.clone(),
            value: f64::from(gain),
            appearances: p.stats.appearances,
        })
}

/// The season's milestones of the club's people and the club itself, most significant first.
fn milestone_lines(game: &Game, club: &str, season: u32) -> Vec<MilestoneLine> {
    let memory = &game.career_memory;
    let mut found: Vec<&domain::career_memory::Milestone> = memory
        .milestones
        .iter()
        .filter(|m| m.season == season)
        .filter(|m| match m.subject {
            SubjectKind::Club | SubjectKind::Manager => m.club_id == club || m.subject_id == club,
            SubjectKind::Player => m.club_id == club && m.kind.is_notable(),
        })
        .collect();
    found.sort_by(|a, b| {
        b.kind
            .weight()
            .cmp(&a.kind.weight())
            .then_with(|| a.date.cmp(&b.date))
            .then_with(|| a.key.cmp(&b.key))
    });
    let name_of = |m: &domain::career_memory::Milestone| -> String {
        match m.subject {
            SubjectKind::Player => game
                .players
                .iter()
                .map(|p| (&p.id, &p.match_name))
                .chain(game.retired_players.iter().map(|p| (&p.id, &p.match_name)))
                .find(|(id, _)| **id == m.subject_id)
                .map(|(_, name)| name.clone())
                .unwrap_or_default(),
            SubjectKind::Club => game
                .teams
                .iter()
                .find(|t| t.id == m.subject_id)
                .map(|t| t.name.clone())
                .unwrap_or_default(),
            SubjectKind::Manager => {
                format!("{} {}", game.manager.first_name, game.manager.last_name)
            }
        }
    };
    found
        .into_iter()
        .take(MILESTONES_KEPT)
        .map(|m| MilestoneLine {
            key: m.key.clone(),
            kind: crate::serde_name::serde_name(&m.kind),
            subject: crate::serde_name::serde_name(&m.subject),
            subject_id: m.subject_id.clone(),
            subject_name: name_of(m),
            date: m.date.clone(),
            competition_id: m.competition_id.clone(),
            value: m.value,
            detail: m.detail.clone(),
        })
        .collect()
}

/// The objective's own name, as the objectives screen words it (`boardObjectives.objective.<name>`).
fn objective_name(kind: &ObjectiveType) -> &'static str {
    match kind {
        ObjectiveType::LeaguePosition => "LeaguePosition",
        ObjectiveType::Wins => "Wins",
        ObjectiveType::GoalsScored => "GoalsScored",
        ObjectiveType::FinancialStability => "FinancialStability",
    }
}

/// The club's review of the season before this one.
fn previous_review<'a>(game: &'a Game, club: &str, season: u32) -> Option<&'a SeasonReview> {
    game.season_reviews.find(club, season.checked_sub(1)?)
}

fn day_after(date: &str) -> Option<chrono::NaiveDate> {
    chrono::NaiveDate::parse_from_str(date, "%Y-%m-%d")
        .ok()
        .and_then(|date| date.succ_opt())
}

/// The first day a season's review covers. The close season between two seasons belongs to the
/// one that follows, so it starts where the club's previous review stopped: on that very day when
/// that review recorded what it had counted of it, else the day after. A club the manager did not
/// review last season starts in the summer before its first league match, never before the career
/// began, and after his last review wherever he was: what a new club earned before that is its own
/// previous season's.
fn window_start(game: &Game, club: &str, season: u32, season_start: &str) -> String {
    if let Some(previous) = previous_review(game, club, season) {
        if previous.closing_day_posts.is_some() {
            return previous.ended_on.clone();
        }
        if let Some(start) = day_after(&previous.ended_on) {
            return start.format("%Y-%m-%d").to_string();
        }
    }
    let Ok(first_match) = chrono::NaiveDate::parse_from_str(season_start, "%Y-%m-%d") else {
        return season_start.to_string();
    };
    let summer = first_match - chrono::Duration::days(CLOSE_SEASON_DAYS);
    let after_the_last_review = game
        .season_reviews
        .reviews
        .iter()
        .filter_map(|review| day_after(&review.ended_on))
        .filter(|day| *day <= first_match)
        .max();
    after_the_last_review
        .map_or(summer, |day| day.max(summer))
        .max(game.clock.start_date.date_naive())
        .min(first_match)
        .format("%Y-%m-%d")
        .to_string()
}

/// Feeds the club-season ledger from a finished competitive match of the manager's club. Called by
/// `career_memory::observe_match`, the one stage every finished fixture passes through.
pub(crate) fn record_club_match(
    game: &mut Game,
    club: &str,
    fixture_id: &str,
    (competition_id, season, date): (&str, u32, &str),
    (home_team_id, away_team_id): (&str, &str),
    report: &engine::MatchReport,
) {
    ledger::record_match(
        game,
        club,
        &ledger::LedgerMatch {
            fixture_id,
            competition_id,
            season,
            date,
            home_team_id,
            away_team_id,
        },
        report,
    );
}

/// The academy players promoted to the first team this season who then played for the club in at
/// least [`BREAKTHROUGH_MIN_APPEARANCES`] matches; the one with the most matches, then the lower id.
fn academy_breakthrough(
    game: &Game,
    club: &str,
    season: u32,
    ledger: Option<&ClubSeasonLedger>,
) -> (Option<PlayerLine>, u32) {
    let promoted: Vec<&str> = game
        .career_memory
        .milestones
        .iter()
        .filter(|m| {
            m.season == season && m.kind == MilestoneKind::FirstTeamPromotion && m.club_id == club
        })
        .map(|m| m.subject_id.as_str())
        .collect();
    let best = ledger.and_then(|ledger| {
        ledger
            .players
            .iter()
            .filter(|l| promoted.contains(&l.player_id.as_str()))
            .filter(|l| l.appearances >= BREAKTHROUGH_MIN_APPEARANCES)
            .max_by(|a, b| {
                a.appearances
                    .cmp(&b.appearances)
                    .then_with(|| b.player_id.cmp(&a.player_id))
            })
            .map(|l| PlayerLine {
                player_id: l.player_id.clone(),
                name: l.name.clone(),
                value: f64::from(l.appearances),
                appearances: l.appearances,
            })
    });
    (best, promoted.len() as u32)
}

/// When the manager took charge, if that was after the season began.
fn manager_from(game: &Game, club: &str, season_start: Option<&str>) -> Option<String> {
    game.manager
        .career_history
        .iter()
        .find(|e| e.team_id == club && e.end_date.is_none())
        .map(|e| e.start_date.clone())
        .filter(|from| season_start.is_some_and(|start| from.as_str() > start))
}

fn previous_season(game: &Game, club: &str, season: u32) -> Option<PreviousSeason> {
    game.season_reviews.previous_of(club, season).and_then(|r| {
        r.league.as_ref().map(|l| PreviousSeason {
            season: r.season,
            position: l.position,
            points: l.points,
            goals_for: l.goals_for,
            goals_against: l.goals_against,
        })
    })
}

fn league_result(summary: &EndOfSeasonSummary, division_id: &str) -> LeagueResult {
    LeagueResult {
        competition_id: division_id.to_string(),
        name: summary.league_name.clone(),
        position: summary.user_position,
        teams: summary.total_teams,
        points: summary.user_points,
        won: summary.user_won,
        drawn: summary.user_drawn,
        lost: summary.user_lost,
        goals_for: summary.user_goals_for,
        goals_against: summary.user_goals_against,
        champion_id: summary.champion_id.clone(),
        champion_name: summary.champion_name.clone(),
    }
}

/// Step 1: the season as it stands when the table is final. Called once per rollover; a second
/// call for the same club and season changes nothing.
///
/// Only the club the manager manages *now* is reviewed. A club he left part-way through the season
/// is not: the game never saw its end, and a review of it would be a made-up one. His earlier
/// reviews of it, and of every other club, stay.
pub fn capture(game: &mut Game, summary: &EndOfSeasonSummary, division_id: &str) {
    let Some(club) = game.manager.team_id.clone() else {
        return;
    };
    let season = summary.season;
    if game.season_reviews.find(&club, season).is_some() {
        return;
    }
    let ledger = game.season_reviews.take_ledger(&club, season);
    let season_start = game.season_context.season_start.clone();
    let from = season_start
        .as_deref()
        .map(|start| window_start(game, &club, season, start))
        .unwrap_or_default();
    let ended_on = game.clock.current_date.format("%Y-%m-%d").to_string();
    let mut unavailable: Vec<String> = Vec::new();

    let transfers = if season_start.is_some() {
        let counted = previous_review(game, &club, season)
            .filter(|previous| previous.closing_day_posts.is_some())
            .and_then(|previous| previous.transfers.as_ref());
        Some(transfers::collect(game, &club, (&from, &ended_on), counted))
    } else {
        unavailable.push("transfers".into());
        None
    };
    let arrived = transfers
        .as_ref()
        .map_or(0, |t| transfers::head_count(&t.arrivals));
    let left = transfers
        .as_ref()
        .map_or(0, |t| transfers::head_count(&t.departures));

    let (breakthrough, promoted) = academy_breakthrough(game, &club, season, ledger.as_ref());
    if !game.career_memory.is_tracking() {
        unavailable.push("academyBreakthrough".into());
    }
    if !game.development.is_tracking() {
        unavailable.push("mostImproved".into());
    }
    let leaders = ledger.as_ref().map(leaders::from_ledger);
    let league_matches = summary.user_won + summary.user_drawn + summary.user_lost;
    match &ledger {
        None => unavailable.push("leaders".into()),
        // The ledger began after the season did (the manager took over, or the save was upgraded
        // mid-season): the leaders are the ones of the matches it saw, and the review says so.
        Some(l) if l.matches < league_matches => unavailable.push("leadersCoverage".into()),
        Some(_) => {}
    }
    if leaders.as_ref().is_some_and(|l| l.best_rated.is_none()) {
        unavailable.push("bestRated".into());
    }
    let manager_from = manager_from(game, &club, season_start.as_deref());
    let club_name = game
        .teams
        .iter()
        .find(|t| t.id == club)
        .map(|t| t.name.clone())
        .unwrap_or_default();

    let review = SeasonReview {
        season,
        club_id: club.clone(),
        club_name,
        manager_id: game.manager.id.clone(),
        manager_name: format!("{} {}", game.manager.first_name, game.manager.last_name),
        partial_tenure: manager_from.is_some(),
        manager_from,
        league: Some(league_result(summary, division_id)),
        objectives: game
            .board_objectives
            .iter()
            .map(|o| ObjectiveResult {
                objective_type: objective_name(&o.objective_type).to_string(),
                target: o.target,
                met: o.met,
            })
            .collect(),
        leader_scope: LeaderScope::ClubCompetitive,
        leader_matches: ledger.as_ref().map_or(0, |l| l.matches),
        leader_from: ledger.as_ref().map(|l| l.from.clone()),
        top_scorer: leaders.as_ref().and_then(|l| l.top_scorer.clone()),
        assist_leader: leaders.as_ref().and_then(|l| l.assist_leader.clone()),
        best_rated: leaders.as_ref().and_then(|l| l.best_rated.clone()),
        academy_breakthrough: breakthrough,
        most_improved: most_improved(game, &club, &from),
        largest_win: largest_win(game, &club),
        milestones: milestone_lines(game, &club, season),
        transfers,
        started_on: from,
        ended_on,
        squad: SquadChange {
            arrived,
            left,
            promoted_from_academy: promoted,
        },
        previous: previous_season(game, &club, season),
        unavailable,
        ..SeasonReview::default()
    };
    game.season_reviews.record(review);
}

/// The last knockout round of the archived edition the club played, and whether that was the final
/// it lost. Nothing is said for an edition archived without rounds.
fn furthest_round(
    edition: &domain::edition_archive::CompletedEdition,
    club: &str,
) -> (String, String, bool) {
    let plays = |round: &domain::league::KnockoutRoundState| {
        edition
            .fixtures
            .iter()
            .filter(|f| round.fixture_ids.contains(&f.id))
            .any(|f| f.home_team_id == club || f.away_team_id == club)
    };
    let last = edition.knockout_rounds.iter().rposition(plays);
    match last {
        Some(at) => {
            let round = &edition.knockout_rounds[at];
            let is_final = at + 1 == edition.knockout_rounds.len();
            (
                round.id.clone(),
                round.name.clone(),
                is_final && edition.champion_id != club,
            )
        }
        None => (String::new(), String::new(), false),
    }
}

/// The cups and continental competitions the club entered, as the immutable archive settled them.
fn competition_results(
    game: &Game,
    summary: &EndOfSeasonSummary,
    club: &str,
) -> Vec<CompetitionResult> {
    let name_of = |id: &str| {
        game.teams
            .iter()
            .find(|t| t.id == id)
            .map(|t| t.name.clone())
            .unwrap_or_default()
    };
    let mut competitions: Vec<CompetitionResult> = Vec::new();
    for cup in &summary.user_cup_results {
        let mut result = CompetitionResult {
            competition_id: cup.competition_id.clone(),
            name: cup.competition_name.clone(),
            champion_id: cup.champion_id.clone(),
            champion_name: cup.champion_name.clone(),
            won: cup.user_won,
            ..CompetitionResult::default()
        };
        if let Some(edition) = game
            .edition_archive
            .iter()
            .find(|e| e.is_edition_of(&cup.competition_id, summary.season))
        {
            (
                result.furthest_round_id,
                result.furthest_round_name,
                result.runner_up,
            ) = furthest_round(edition, club);
        }
        competitions.push(result);
    }
    for edition in game
        .edition_archive
        .iter()
        .filter(|e| e.season == summary.season && e.participant_ids.iter().any(|id| id == club))
    {
        let Some(competition) = game
            .competitions
            .iter()
            .find(|c| c.id == edition.competition_id)
        else {
            continue;
        };
        if !matches!(
            competition.kind,
            CompetitionType::ContinentalClub | CompetitionType::InternationalClub
        ) {
            continue;
        }
        competitions.push(CompetitionResult {
            competition_id: competition.id.clone(),
            name: competition.name.clone(),
            champion_id: edition.champion_id.clone(),
            champion_name: name_of(&edition.champion_id),
            won: edition.champion_id == club,
            ..CompetitionResult::default()
        });
    }
    competitions.sort_by(|a, b| a.competition_id.cmp(&b.competition_id));
    competitions
}

/// Step 2: what the renewal decides, and the money (the season's prize money is paid between the
/// two steps). A sealed review is left as it is.
pub fn seal(game: &mut Game, summary: &EndOfSeasonSummary) {
    let Some(club) = game.manager.team_id.clone() else {
        return;
    };
    let season = summary.season;
    let competitions = competition_results(game, summary, &club);
    let division_move = match summary.user_division_move {
        UserDivisionMove::Stayed => DivisionMove::Stayed,
        UserDivisionMove::Promoted => DivisionMove::Promoted,
        UserDivisionMove::Relegated => DivisionMove::Relegated,
    };
    let Some((started_on, ended_on)) = game
        .season_reviews
        .find(&club, season)
        .filter(|r| !r.sealed)
        .map(|r| (r.started_on.clone(), r.ended_on.clone()))
    else {
        return;
    };
    // Still the season being closed: the context is refreshed at the end of the rollover.
    let first_match = game
        .season_context
        .season_start
        .clone()
        .unwrap_or_else(|| started_on.clone());
    let counted = previous_review(game, &club, season)
        .and_then(|previous| previous.closing_day_posts.clone())
        .unwrap_or_default();
    let finances = finances::season_finances(
        game,
        &club,
        (&started_on, &first_match),
        &ended_on,
        &counted,
    );
    let closing_day_posts = game
        .cash_journal
        .iter()
        .filter(|p| p.club_id == club && p.date == ended_on)
        .map(|p| p.id.clone())
        .collect();
    let Some(review) = game.season_reviews.find_mut(&club, season) else {
        return;
    };
    review.competitions = competitions;
    review.division_move = division_move;
    review.next_division_id = summary.user_next_league_id.clone();
    review.next_division_name = summary.user_next_league_name.clone();
    if finances.is_none() {
        review.unavailable.push("finances".into());
    }
    review.finances = finances;
    review.closing_day_posts = Some(closing_day_posts);
    review.sealed = true;
}

/// Every season the game holds a review for, newest first, with the club as it was named then.
/// `club_id` limits the list to one club; `None` lists the whole career.
pub fn season_review_seasons(game: &Game, club_id: Option<&str>) -> Vec<ReviewListing> {
    let mut list: Vec<ReviewListing> = game
        .season_reviews
        .reviews
        .iter()
        .filter(|r| club_id.is_none_or(|club| r.club_id == club))
        .map(|r| ReviewListing {
            season: r.season,
            club_id: r.club_id.clone(),
            club_name: r.club_name.clone(),
            manager_name: r.manager_name.clone(),
            partial_tenure: r.partial_tenure,
            sealed: r.sealed,
        })
        .collect();
    list.sort_by(|a, b| {
        b.season
            .cmp(&a.season)
            .then_with(|| a.club_id.cmp(&b.club_id))
    });
    list
}

/// One retained review in the list a screen picks from. `(club_id, season)` is its identity.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReviewListing {
    pub season: u32,
    pub club_id: String,
    pub club_name: String,
    pub manager_name: String,
    pub partial_tenure: bool,
    pub sealed: bool,
}

#[cfg(test)]
mod tests;
