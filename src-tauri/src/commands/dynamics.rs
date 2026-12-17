//! The manager's dressing room: read it, and welcome an arrival. Thin commands over
//! `ofm_core::dynamics`; no other club's room is ever read.

use std::sync::Arc;

use log::info;
use ofm_core::dynamics::room::DressingRoom;
use ofm_core::game::Game;
use ofm_core::state::StateManager;
use tauri::State;

use crate::commands::util::mutate_active_game;

/// The dressing room as the facts show it, or `None` without a club. Reading changes nothing.
#[tauri::command]
pub fn get_dressing_room(
    state: State<'_, Arc<StateManager>>,
) -> Result<Option<DressingRoom>, String> {
    get_dressing_room_internal(&state)
}

pub fn get_dressing_room_internal(state: &StateManager) -> Result<Option<DressingRoom>, String> {
    state
        .get_game(ofm_core::dynamics::room::dressing_room)
        .ok_or_else(|| "be.error.noActiveGameSession".to_string())
}

/// Welcomes a recent arrival of the manager's club, once.
#[tauri::command]
pub fn welcome_newcomer(
    state: State<'_, Arc<StateManager>>,
    player_id: String,
) -> Result<Game, String> {
    info!("[cmd] welcome_newcomer");
    welcome_newcomer_internal(&state, &player_id)
}

pub fn welcome_newcomer_internal(state: &StateManager, player_id: &str) -> Result<Game, String> {
    mutate_active_game(state, |game| {
        ofm_core::dynamics::actions::welcome(game, player_id).map_err(str::to_string)
    })
}

/// Answers an influential player's serious concern. The answer is one of a closed set the backend
/// validates against the player and the club; it carries no number.
#[tauri::command]
pub fn respond_to_concern(
    state: State<'_, Arc<StateManager>>,
    player_id: String,
    response: domain::dynamics::ConcernResponse,
) -> Result<Game, String> {
    info!("[cmd] respond_to_concern");
    respond_to_concern_internal(&state, &player_id, response)
}

pub fn respond_to_concern_internal(
    state: &StateManager,
    player_id: &str,
    response: domain::dynamics::ConcernResponse,
) -> Result<Game, String> {
    mutate_active_game(state, |game| {
        ofm_core::dynamics::actions::respond_to_concern(game, player_id, response)
            .map(|_| ())
            .map_err(str::to_string)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Given no active career
    /// When a concern is answered
    /// Then it is refused rather than answered as if it were done.
    #[test]
    fn an_answer_without_a_career_is_refused() {
        assert!(respond_to_concern_internal(
            &StateManager::new(),
            "p1",
            domain::dynamics::ConcernResponse::Listen
        )
        .is_err());
    }

    /// Given no active career
    /// When a welcome is asked for
    /// Then it is refused rather than answered as if it were done.
    #[test]
    fn a_welcome_without_a_career_is_refused() {
        assert!(welcome_newcomer_internal(&StateManager::new(), "p1").is_err());
    }

    /// Given a player who is not a newcomer
    /// When a welcome is asked for
    /// Then it is refused with the reason's key.
    #[test]
    fn a_welcome_for_somebody_settled_is_refused_with_its_reason() {
        let state = StateManager::new();
        state.set_game(crate::commands::spatial_match::tests::game_with_spatial_fixture());
        assert_eq!(
            welcome_newcomer_internal(&state, "home-p1")
                .err()
                .as_deref(),
            Some(ofm_core::dynamics::actions::NOT_A_NEWCOMER)
        );
    }
}
