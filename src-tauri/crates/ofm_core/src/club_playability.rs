//! Whether a club offers a manager a career: a domestic league whose seasons the game can play.
//!
//! The world may hold clubs that exist only to feed competitions and markets: a continental
//! side whose own country has no league in the loaded world, say. They can be scouted, traded
//! with and drawn against, but a manager placed there has no table to be judged on, no
//! promotion or relegation and no domestic season to end. Every way into a job (the new-career
//! pick, an application, an unsolicited offer, an accepted offer, a direct appointment) asks the
//! one question here, and the answer is read from the competitions the world actually holds,
//! never from a country name, a reputation or a list of clubs.

use crate::end_of_season::club_league_table;
use crate::game::Game;
use domain::league::{CompetitionFormat, CompetitionScope, CompetitionType, League};

/// What the world offers a manager at one club.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ClubPlayability {
    /// The club contests a domestic league table. Taking the job puts that division in the
    /// simulation scope (`refresh_user_competition_scope`), so a league the scope had left out is
    /// activated by the appointment itself.
    Playable { league_id: String },
    /// No domestic league table lists the club.
    NoDomesticLeague,
}

impl ClubPlayability {
    pub fn is_playable(&self) -> bool {
        matches!(self, Self::Playable { .. })
    }
}

fn is_domestic_league_table(competition: &League) -> bool {
    competition.scope == CompetitionScope::Domestic
        && competition.kind == CompetitionType::League
        && competition.rules.format == CompetitionFormat::LeagueTable
}

/// The playability of `club_id` in the world as it stands.
///
/// A world with no competition at all (a save that predates them, a game still being assembled)
/// has no infrastructure to judge by, and every club counts as playable there: refusing would
/// leave nobody able to take a job.
pub fn club_playability(game: &Game, club_id: &str) -> ClubPlayability {
    if game.competitions.is_empty() && game.league.is_none() {
        return ClubPlayability::Playable {
            league_id: String::new(),
        };
    }
    if game.competitions.is_empty() {
        let in_legacy_league = game.league.as_ref().is_some_and(|league| {
            league.participant_ids.iter().any(|id| id == club_id)
                || league
                    .standings
                    .iter()
                    .any(|entry| entry.team_id == club_id)
        });
        return if in_legacy_league {
            ClubPlayability::Playable {
                league_id: game
                    .league
                    .as_ref()
                    .map(|l| l.id.clone())
                    .unwrap_or_default(),
            }
        } else {
            ClubPlayability::NoDomesticLeague
        };
    }
    match club_league_table(game, club_id).filter(|table| is_domestic_league_table(table)) {
        Some(table) => ClubPlayability::Playable {
            league_id: table.id.clone(),
        },
        None => ClubPlayability::NoDomesticLeague,
    }
}

pub fn is_playable_club(game: &Game, club_id: &str) -> bool {
    club_playability(game, club_id).is_playable()
}

/// The translation key that tells a player why a club cannot be managed.
pub const NOT_PLAYABLE_ERROR_KEY: &str = "be.error.clubNotPlayable";
