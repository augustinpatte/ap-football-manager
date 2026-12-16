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
