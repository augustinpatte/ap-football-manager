//! The manager speaks: squad meetings, talks and press conferences. Thin commands over
//! [`crate::application::interactions`], which holds every rule; a command here only names the
//! occasion and the authored options chosen, never an effect.

use std::sync::Arc;

use domain::interactions::{Choice, InteractionKind};
use log::info;
use ofm_core::state::StateManager;
use tauri::State;

use crate::application::interactions::{self, Offer, Request};

/// What the manager can say on an occasion, or why nothing: topics justified by the career's
/// state, each with its authored options.
#[tauri::command]
pub fn get_interaction_offer(
    state: State<'_, Arc<StateManager>>,
    kind: InteractionKind,
    competition_id: Option<String>,
    fixture_id: Option<String>,
) -> Result<Offer, String> {
    interactions::offer(
        &state,
        &Request {
            kind,
            competition_id,
            fixture_id,
        },
    )
}

/// Holds the occasion with the options chosen, or declines it. Returns what was recorded and the
/// game as it now stands. Repeating the call returns the first outcome and changes nothing.
#[tauri::command]
pub fn commit_interaction(
    state: State<'_, Arc<StateManager>>,
    kind: InteractionKind,
    competition_id: Option<String>,
    fixture_id: Option<String>,
    choices: Vec<Choice>,
    skip: bool,
) -> Result<serde_json::Value, String> {
    info!("[cmd] commit_interaction: kind={kind:?} skip={skip} choices={}", choices.len());
    let request = Request {
        kind,
        competition_id,
        fixture_id,
    };
    let (outcome, changed) = interactions::commit(&state, &request, &choices, skip)?;
    let game = state
        .get_game(|game| serde_json::to_value(game))
        .ok_or("be.error.noActiveGameSession")?
        .map_err(|_| "be.error.serialization".to_string())?;
    Ok(serde_json::json!({ "outcome": outcome, "changed": changed, "game": game }))
}
