//! The manager speaks: squad meetings, talks and press conferences. Thin commands over
//! [`crate::application::interactions`], which holds every rule; a command here only names the
//! occasion and the authored options chosen, never an effect.

use std::sync::Arc;

use domain::interactions::{Choice, InteractionKind};
use log::info;
use ofm_core::state::StateManager;
use tauri::State;

use crate::application::interactions::{self, Offer, Outcome, Request};
use ofm_core::game::Game;
use serde::Serialize;

/// What a committed occasion returns: what was recorded, whether this call changed anything, and
/// the game as it now stands, so the screens behind the dialog show the result.
#[derive(Serialize)]
pub struct Committed {
    outcome: Outcome,
    changed: bool,
    game: Game,
}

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
) -> Result<Committed, String> {
    info!(
        "[cmd] commit_interaction: kind={kind:?} skip={skip} choices={}",
        choices.len()
    );
    let request = Request {
        kind,
        competition_id,
        fixture_id,
    };
    let (outcome, changed) = interactions::commit(&state, &request, &choices, skip)?;
    let game = state
        .get_game(Game::clone)
        .ok_or("be.error.noActiveGameSession")?;
    Ok(Committed {
        outcome,
        changed,
        game,
    })
}
