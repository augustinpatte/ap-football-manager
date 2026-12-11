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

use domain::career_memory::{MilestoneKind, SubjectKind};
use domain::league::{CompetitionType, Fixture, FixtureStatus};
use domain::player::{Player, PlayerMovementKind};
use domain::season_review::{
    CompetitionResult, DivisionMove, LeagueResult, MatchLine, MilestoneLine, MoveLine,
    ObjectiveResult, PlayerLine, PreviousSeason, SeasonReview, SquadChange, Transfers,
};

use crate::end_of_season::{EndOfSeasonSummary, UserDivisionMove};
use crate::game::{Game, ObjectiveType};

/// A season average counts for the "best rated" line only from this many rated matches, or this
/// share of the club's matches, whichever is more: a few brilliant matches are not a season.
const BEST_RATED_MIN_MATCHES: u32 = 5;
const BEST_RATED_MIN_SHARE: f64 = 0.4;
/// A player's rating points gained over the season count as "most improved" from this many.
const MOST_IMPROVED_MIN_GAIN: i32 = 3;
/// Milestones kept on a review.
const MILESTONES_KEPT: usize = 12;
/// An academy breakthrough has to have played at least this many matches.
const BREAKTHROUGH_MIN_APPEARANCES: u32 = 5;

fn is_the_clubs(player: &Player, club: &str) -> bool {
    player.team_id.as_deref() == Some(club)
}

/// The player with the most `of`, ties to the fewer appearances and then the id, so the answer is
/// the same however the roster is ordered.
fn leader(game: &Game, club: &str, of: impl Fn(&Player) -> u32, min: u32) -> Option<PlayerLine> {
    game.players
        .iter()
        .filter(|p| is_the_clubs(p, club) && of(p) >= min.max(1))
        .max_by(|a, b| {
            of(a)
                .cmp(&of(b))
                .then_with(|| b.stats.appearances.cmp(&a.stats.appearances))
                .then_with(|| b.id.cmp(&a.id))
        })
        .map(|p| PlayerLine {
            player_id: p.id.clone(),
            name: p.match_name.clone(),
            value: f64::from(of(p)),
            appearances: p.stats.appearances,
        })
}

fn best_rated(game: &Game, club: &str, club_matches: u32) -> Option<PlayerLine> {
    let floor =
        BEST_RATED_MIN_MATCHES.max((BEST_RATED_MIN_SHARE * f64::from(club_matches)).ceil() as u32);
    game.players
        .iter()
        .filter(|p| {
            is_the_clubs(p, club)
                && crate::match_rating::is_rated(p.stats.avg_rating)
                && p.stats.rated_appearances >= floor
        })
        .max_by(|a, b| {
            a.stats
                .avg_rating
                .total_cmp(&b.stats.avg_rating)
                .then_with(|| b.id.cmp(&a.id))
        })
        .map(|p| PlayerLine {
            player_id: p.id.clone(),
            name: p.match_name.clone(),
            value: f64::from(p.stats.avg_rating),
            appearances: p.stats.rated_appearances,
        })
}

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

/// The registered moves in or out of the club since `from`, read from the players' movement
/// ledgers: the one record of a move that was completed, never a rumour or a deal still pending.
fn transfers(game: &Game, club: &str, from: &str) -> Transfers {
    let mut arrivals = Vec::new();
    let mut departures = Vec::new();
    for player in &game.players {
        for movement in player
            .movement_history
            .iter()
            .filter(|m| m.date.as_str() >= from)
        {
            let permanent = matches!(
                movement.kind,
                PlayerMovementKind::PermanentTransfer | PlayerMovementKind::FreeAgentSigning
            );
            let loan = movement.kind == PlayerMovementKind::LoanStart;
            if !permanent && !loan {
                continue;
            }
            let line = |other: &Option<String>| MoveLine {
                player_id: player.id.clone(),
                name: player.match_name.clone(),
                date: movement.date.clone(),
                other_club_id: other.clone().unwrap_or_default(),
                fee: movement.fee,
                loan,
            };
            if movement.to_team_id.as_deref() == Some(club) {
                arrivals.push(line(&movement.from_team_id));
            } else if movement.from_team_id.as_deref() == Some(club) {
                departures.push(line(&movement.to_team_id));
            }
        }
    }
    let by_date =
        |a: &MoveLine, b: &MoveLine| (&a.date, &a.player_id).cmp(&(&b.date, &b.player_id));
    arrivals.sort_by(by_date);
    departures.sort_by(by_date);
    let fees = |lines: &[MoveLine]| -> i64 {
        lines
            .iter()
            .filter(|l| !l.loan)
            .filter_map(|l| l.fee)
            .map(|f| i64::try_from(f).unwrap_or(i64::MAX))
            .sum()
    };
    Transfers {
        net_fees_received: fees(&departures) - fees(&arrivals),
        arrivals,
        departures,
    }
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
            kind: serde_json::to_value(m.kind)
                .ok()
                .and_then(|v| v.as_str().map(str::to_string))
                .unwrap_or_default(),
            subject: serde_json::to_value(m.subject)
                .ok()
                .and_then(|v| v.as_str().map(str::to_string))
                .unwrap_or_default(),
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

/// Step 1: the season as it stands when the table is final. Called once per rollover; a second
/// call for the same club and season changes nothing.
pub fn capture(game: &mut Game, summary: &EndOfSeasonSummary, division_id: &str) {
    let Some(club) = game.manager.team_id.clone() else {
        return;
    };
    let season = summary.season;
    if game.season_reviews.find(&club, season).is_some() {
        return;
    }
    let season_start = game.season_context.season_start.clone();
    let club_name = game
        .teams
        .iter()
        .find(|t| t.id == club)
        .map(|t| t.name.clone())
        .unwrap_or_default();
    let mut unavailable: Vec<String> = Vec::new();

    let manager_from = game
        .manager
        .career_history
        .iter()
        .find(|e| e.team_id == club && e.end_date.is_none())
        .map(|e| e.start_date.clone())
        .filter(|from| {
            season_start
                .as_deref()
                .is_some_and(|start| from.as_str() > start)
        });
    let club_matches = summary.user_won + summary.user_drawn + summary.user_lost;
    let from = season_start.clone().unwrap_or_default();

    let transfers = if season_start.is_some() {
        Some(transfers(game, &club, &from))
    } else {
        unavailable.push("transfers".into());
        None
    };
    let arrived = transfers.as_ref().map_or(0, |t| t.arrivals.len() as u32);
    let left = transfers.as_ref().map_or(0, |t| t.departures.len() as u32);

    let promoted: Vec<&domain::career_memory::Milestone> = game
        .career_memory
        .milestones
        .iter()
        .filter(|m| {
            m.season == season && m.kind == MilestoneKind::FirstTeamPromotion && m.club_id == club
        })
        .collect();
    let breakthrough = promoted
        .iter()
        .filter_map(|m| game.players.iter().find(|p| p.id == m.subject_id))
        .filter(|p| p.stats.appearances >= BREAKTHROUGH_MIN_APPEARANCES)
        .max_by(|a, b| {
            a.stats
                .minutes_played
                .cmp(&b.stats.minutes_played)
                .then_with(|| b.id.cmp(&a.id))
        })
        .map(|p| PlayerLine {
            player_id: p.id.clone(),
            name: p.match_name.clone(),
            value: f64::from(p.stats.appearances),
            appearances: p.stats.appearances,
        });
    if !game.career_memory.is_tracking() {
        unavailable.push("academyBreakthrough".into());
    }
    if !game.development.is_tracking() {
        unavailable.push("mostImproved".into());
    }
    let best = best_rated(game, &club, club_matches);
    if best.is_none() {
        unavailable.push("bestRated".into());
    }

    let previous = game
        .season_reviews
        .previous_of(&club, season)
        .and_then(|r| {
            r.league.as_ref().map(|l| PreviousSeason {
                season: r.season,
                position: l.position,
                points: l.points,
                goals_for: l.goals_for,
                goals_against: l.goals_against,
            })
        });

    let review = SeasonReview {
        season,
        club_id: club.clone(),
        club_name,
        manager_id: game.manager.id.clone(),
        manager_name: format!("{} {}", game.manager.first_name, game.manager.last_name),
        partial_tenure: manager_from.is_some(),
        manager_from,
        league: Some(LeagueResult {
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
        }),
        objectives: game
            .board_objectives
            .iter()
            .map(|o| ObjectiveResult {
                objective_type: objective_name(&o.objective_type).to_string(),
                target: o.target,
                met: o.met,
            })
            .collect(),
        top_scorer: leader(game, &club, |p| p.stats.goals, 1),
        assist_leader: leader(game, &club, |p| p.stats.assists, 1),
        best_rated: best,
        academy_breakthrough: breakthrough,
        most_improved: most_improved(game, &club, &from),
        largest_win: largest_win(game, &club),
        milestones: milestone_lines(game, &club, season),
        transfers,
        squad: SquadChange {
            arrived,
            left,
            promoted_from_academy: promoted.len() as u32,
        },
        previous,
        unavailable,
        ..SeasonReview::default()
    };
    game.season_reviews.record(review);
}

/// Step 2: what the renewal decides. A sealed review is left as it is.
pub fn seal(game: &mut Game, summary: &EndOfSeasonSummary) {
    let Some(club) = game.manager.team_id.clone() else {
        return;
    };
    let season = summary.season;
    let mut competitions: Vec<CompetitionResult> = summary
        .user_cup_results
        .iter()
        .map(|c| CompetitionResult {
            competition_id: c.competition_id.clone(),
            name: c.competition_name.clone(),
            champion_id: c.champion_id.clone(),
            champion_name: c.champion_name.clone(),
            won: c.user_won,
        })
        .collect();
    // The club's continental and international club competitions, from the immutable archive.
    for edition in game
        .edition_archive
        .iter()
        .filter(|e| e.season == season && e.participant_ids.contains(&club))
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
            champion_name: game
                .teams
                .iter()
                .find(|t| t.id == edition.champion_id)
                .map(|t| t.name.clone())
                .unwrap_or_default(),
            won: edition.champion_id == club,
        });
    }
    competitions.sort_by(|a, b| a.competition_id.cmp(&b.competition_id));
    let division_move = match summary.user_division_move {
        UserDivisionMove::Stayed => DivisionMove::Stayed,
        UserDivisionMove::Promoted => DivisionMove::Promoted,
        UserDivisionMove::Relegated => DivisionMove::Relegated,
    };
    let Some(review) = game.season_reviews.find_mut(&club, season) else {
        return;
    };
    if review.sealed {
        return;
    }
    review.competitions = competitions;
    review.division_move = division_move;
    review.next_division_id = summary.user_next_league_id.clone();
    review.next_division_name = summary.user_next_league_name.clone();
    review.sealed = true;
}

/// A club's list for the screen: every season the game holds a review of it for, newest first,
/// with the club's name as it was.
pub fn season_review_seasons(game: &Game, club_id: &str) -> Vec<(u32, String)> {
    let mut list: Vec<(u32, String)> = game
        .season_reviews
        .reviews
        .iter()
        .filter(|r| r.club_id == club_id)
        .map(|r| (r.season, r.club_name.clone()))
        .collect();
    list.sort_by_key(|listing| std::cmp::Reverse(listing.0));
    list
}

#[cfg(test)]
mod tests;
