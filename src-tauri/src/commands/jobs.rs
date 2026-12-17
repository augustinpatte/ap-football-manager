use log::info;
use ofm_core::club_playability::{club_playability, ClubPlayability};
use ofm_core::job_offers::{self, JobOpportunity};
use ofm_core::state::StateManager;
use std::sync::Arc;
use tauri::State;

#[tauri::command]
pub fn get_available_jobs(
    state: State<'_, Arc<StateManager>>,
) -> Result<Vec<JobOpportunity>, String> {
    info!("[cmd] get_available_jobs");
    state
        .get_game(job_offers::get_available_jobs)
        .ok_or_else(|| "be.error.noActiveGameSession".to_string())
}

#[tauri::command]
pub fn apply_for_job(
    state: State<'_, Arc<StateManager>>,
    team_id: String,
) -> Result<serde_json::Value, String> {
    info!("[cmd] apply_for_job: team_id={}", team_id);
    // apply_for_job has no error path; mutate in place and serialize the result.
    state
        .update_game(|game| {
            let result = job_offers::apply_for_job(game, &team_id);
            serde_json::json!({
                "result": result,
                "game": game,
            })
        })
        .ok_or_else(|| "be.error.noActiveGameSession".to_string())
}

/// Whether a club can be managed, for the screens that must say why it cannot: the club-selection
/// confirm button and the notice shown to a manager who holds a club the game cannot play.
#[derive(Debug, serde::Serialize)]
pub struct ClubPlayabilityView {
    pub playable: bool,
    /// The domestic league the club contests, when it has one.
    pub league_id: Option<String>,
}

pub fn club_playability_internal(
    state: &StateManager,
    team_id: &str,
) -> Result<ClubPlayabilityView, String> {
    state
        .get_game(|game| {
            if !game.teams.iter().any(|team| team.id == team_id) {
                return Err("be.error.teamNotFound".to_string());
            }
            Ok(match club_playability(game, team_id) {
                ClubPlayability::Playable { league_id } => ClubPlayabilityView {
                    playable: true,
                    league_id: Some(league_id).filter(|id| !id.is_empty()),
                },
                ClubPlayability::NoDomesticLeague => ClubPlayabilityView {
                    playable: false,
                    league_id: None,
                },
            })
        })
        .ok_or_else(|| "be.error.noActiveGameSession".to_string())?
}

#[tauri::command]
pub fn get_club_playability(
    state: State<'_, Arc<StateManager>>,
    team_id: String,
) -> Result<ClubPlayabilityView, String> {
    info!("[cmd] get_club_playability: team_id={}", team_id);
    club_playability_internal(&state, &team_id)
}
