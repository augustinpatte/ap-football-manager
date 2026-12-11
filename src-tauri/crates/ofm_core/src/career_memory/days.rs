//! What a day's end adds to the memory: the facts that are states rather than events.

use domain::career_memory::{
    CareerMemory, DatePrecision, MAJOR_INJURY_DAYS, MilestoneKind, SubjectKind, tally_key,
};
use domain::edition_archive::CompletedEdition;
use domain::player::SquadRole;

use super::{
    Occasion, belongs_to_followed_club, ensure_baseline, milestone, recorded_before, today_of,
    with_memory,
};
use crate::game::Game;

/// Looks at the followed club's people and the archive once the day's football is over. Reads;
/// never changes anything but the memory.
pub fn observe_day(game: &mut Game, today: &str) {
    let today = if today.is_empty() {
        today_of(game)
    } else {
        today.to_string()
    };
    with_memory(game, |game, memory| {
        if ensure_baseline(game, memory, &today) {
            return;
        }
        let Some(club) = game.manager.team_id.clone() else {
            return;
        };
        let season = game.league.as_ref().map_or(0, |league| league.season);
        let moved = observe_manager_club(game, memory, &club, &today, season);
        observe_people(game, memory, &club, &today, season, moved);
        observe_editions(game, memory, &club);
        memory.forget_old_edition_tallies(season);
    });
    super::announce(game, &today);
}

fn day_of<'a>(season: u32, date: &'a str, club_id: &'a str) -> Occasion<'a> {
    Occasion {
        season,
        date,
        precision: DatePrecision::Observed,
        club_id,
        competition_id: "",
        fixture_id: "",
        value: 0,
        detail: "",
    }
}

/// The manager has taken charge of another club. Returns whether he just did.
fn observe_manager_club(
    game: &Game,
    memory: &mut CareerMemory,
    club: &str,
    today: &str,
    season: u32,
) -> bool {
    if memory.manager_club == club {
        return false;
    }
    let manager_id = game.manager.id.clone();
    memory.record(milestone(
        SubjectKind::Manager,
        &manager_id,
        MilestoneKind::ClubChange,
        format!("manager:{manager_id}:joined:{club}:{today}"),
        &Occasion {
            precision: DatePrecision::Day,
            ..day_of(season, today, club)
        },
    ));
    memory.manager_club = club.to_string();
    true
}

/// `just_moved`: the manager took charge today, so everyone already at the club is followed from
/// now without a story, the way the first look treats the first club.
fn observe_people(
    game: &Game,
    memory: &mut CareerMemory,
    club: &str,
    today: &str,
    season: u32,
    just_moved: bool,
) {
    for player in game
        .players
        .iter()
        .filter(|p| belongs_to_followed_club(club, p))
    {
        let id = player.id.as_str();
        let at = player.team_id.as_deref().unwrap_or(club);
        if memory.tracked_players.insert(id.to_string()) {
            // Followed from today. Someone who joins the academy is told apart from a signing by
            // the squad he joins, not by a guess about how he came.
            if let Some(playing_at) = player.team_id.as_deref() {
                memory
                    .tallies
                    .entry(tally_key(id, playing_at))
                    .or_insert_with(|| recorded_before(player, playing_at, false));
            }
            if player.squad_role == SquadRole::Youth && !just_moved {
                memory.record(milestone(
                    SubjectKind::Player,
                    id,
                    MilestoneKind::AcademyArrival,
                    format!("player:{id}:academy:{club}"),
                    &day_of(season, today, club),
                ));
            }
        }
        let role = format!("{:?}", player.squad_role);
        let previous = memory.last_role.insert(id.to_string(), role.clone());
        if previous.as_deref() == Some("Youth") && player.squad_role == SquadRole::Senior {
            memory.record(milestone(
                SubjectKind::Player,
                id,
                MilestoneKind::FirstTeamPromotion,
                format!("player:{id}:promoted:{club}"),
                &day_of(season, today, club),
            ));
        }
        if let Some(injury) = &player.injury
            && injury.days_remaining >= MAJOR_INJURY_DAYS
            && !memory.open_injuries.contains_key(id)
        {
            let key = format!("player:{id}:injury:{today}");
            memory.record(milestone(
                SubjectKind::Player,
                id,
                MilestoneKind::MajorInjury,
                key.clone(),
                &Occasion {
                    value: injury.days_remaining,
                    detail: &injury.name,
                    ..day_of(season, today, at)
                },
            ));
            memory.open_injuries.insert(id.to_string(), key);
        }
    }
}

/// Editions archived since the last look, from the day the memory began: the club's titles and
/// moves between divisions, and a trophy for each followed player who played for the winner.
fn observe_editions(game: &Game, memory: &mut CareerMemory, club: &str) {
    let fresh: Vec<&CompletedEdition> = game
        .edition_archive
        .iter()
        .filter(|e| {
            memory
                .editions_read
                .get(&e.competition_id)
                .is_none_or(|read| e.season > *read)
        })
        .collect();
    for edition in fresh {
        let read = memory
            .editions_read
            .entry(edition.competition_id.clone())
            .or_default();
        *read = (*read).max(edition.season);
        record_edition(memory, club, edition);
    }
}

fn record_edition(memory: &mut CareerMemory, club: &str, edition: &CompletedEdition) {
    let (competition_id, season) = (edition.competition_id.as_str(), edition.season);
    let date = edition.completed_on.as_str();
    let champion = edition.champion_id.as_str();
    fn ours<'a>(
        season: u32,
        date: &'a str,
        competition_id: &'a str,
        club_id: &'a str,
    ) -> Occasion<'a> {
        Occasion {
            precision: DatePrecision::Day,
            competition_id,
            ..day_of(season, date, club_id)
        }
    }
    if champion == club {
        memory.record(milestone(
            SubjectKind::Club,
            club,
            MilestoneKind::ClubTitle,
            format!("club:{club}:title:{competition_id}:{season}"),
            &ours(season, date, competition_id, club),
        ));
    }
    if let Some(movements) = &edition.movements {
        if movements.promoted().any(|id| id == club) {
            memory.record(milestone(
                SubjectKind::Club,
                club,
                MilestoneKind::Promotion,
                format!("club:{club}:promoted:{competition_id}:{season}"),
                &ours(season, date, competition_id, club),
            ));
        }
        if movements.relegated().any(|id| id == club) {
            memory.record(milestone(
                SubjectKind::Club,
                club,
                MilestoneKind::Relegation,
                format!("club:{club}:relegated:{competition_id}:{season}"),
                &ours(season, date, competition_id, club),
            ));
        }
    }
    // A trophy: he played for the winner in that edition (any minutes, any round). A player who
    // only sat on the bench, or who was on the final roster after leaving it, has none; one sold
    // mid-season who played for the winner before leaving has. Loans count for the playing club.
    let winners: Vec<String> = memory
        .tracked_players
        .iter()
        .filter(|id| {
            memory
                .edition_matches
                .get(&domain::career_memory::edition_key(
                    id,
                    competition_id,
                    season,
                    champion,
                ))
                .is_some_and(|played| *played > 0)
        })
        .cloned()
        .collect();
    for id in winners {
        memory.record(milestone(
            SubjectKind::Player,
            &id,
            MilestoneKind::TrophyWon,
            format!("player:{id}:trophy:{competition_id}:{season}"),
            &ours(season, date, competition_id, champion),
        ));
    }
}
