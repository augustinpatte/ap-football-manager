use std::sync::Arc;
mod analysis;
mod dto;
mod player;
mod shared;
mod team;

#[cfg(test)]
mod tests;

use ofm_core::state::StateManager;
use tauri::State;

pub use self::analysis::{
    compare_players_internal, get_match_analysis_internal, get_opponent_report_internal,
    get_player_statistics_internal, get_team_analysis_internal,
};
use self::dto::{
    PlayerMatchHistoryEntryDto, PlayerStatsOverviewDto, TeamMatchHistoryEntryDto,
    TeamStatsOverviewDto,
};
pub use self::player::{get_player_match_history_internal, get_player_stats_overview_internal};
pub use self::team::{get_team_match_history_internal, get_team_stats_overview_internal};

#[tauri::command]
pub fn get_player_match_history(
    state: State<'_, Arc<StateManager>>,
    player_id: String,
    limit: Option<usize>,
) -> Result<Vec<PlayerMatchHistoryEntryDto>, String> {
    get_player_match_history_internal(&state, &player_id, limit)
}

#[tauri::command]
pub fn get_player_stats_overview(
    state: State<'_, Arc<StateManager>>,
    player_id: String,
) -> Result<PlayerStatsOverviewDto, String> {
    get_player_stats_overview_internal(&state, &player_id)
}

#[tauri::command]
pub fn get_team_stats_overview(
    state: State<'_, Arc<StateManager>>,
    team_id: String,
) -> Result<Option<TeamStatsOverviewDto>, String> {
    get_team_stats_overview_internal(&state, &team_id)
}

#[tauri::command]
pub fn get_team_match_history(
    state: State<'_, Arc<StateManager>>,
    team_id: String,
    limit: Option<usize>,
) -> Result<Vec<TeamMatchHistoryEntryDto>, String> {
    get_team_match_history_internal(&state, &team_id, limit)
}

/// One team's results, scoring, measured detail, trend and standing for a season and a scope. The
/// answer is bounded (the newest matches only) and says what it covers.
#[tauri::command]
pub fn get_team_analysis(
    state: State<'_, Arc<StateManager>>,
    query: ofm_core::analysis::team::AnalysisQuery,
) -> Result<Option<ofm_core::analysis::team::TeamAnalysis>, String> {
    get_team_analysis_internal(&state, &query)
}

/// A club's or a competition's players by what they did in the recorded matches, one page at a
/// time.
#[tauri::command]
pub fn get_player_statistics(
    state: State<'_, Arc<StateManager>>,
    query: ofm_core::analysis::players::PlayerStatsQuery,
) -> Result<Option<ofm_core::analysis::players::PlayerStatistics>, String> {
    get_player_statistics_internal(&state, &query)
}

/// What is known of a club before a match (the next opponent's when none is named).
#[tauri::command]
pub fn get_opponent_report(
    state: State<'_, Arc<StateManager>>,
    team_id: Option<String>,
) -> Result<Option<ofm_core::analysis::preview::OpponentReport>, String> {
    get_opponent_report_internal(&state, team_id.as_deref())
}

/// One finished match explained from what was recorded of it.
#[tauri::command]
pub fn get_match_analysis(
    state: State<'_, Arc<StateManager>>,
    fixture_id: String,
) -> Result<Option<ofm_core::analysis::match_review::MatchReview>, String> {
    get_match_analysis_internal(&state, &fixture_id)
}

/// Up to four players side by side, each as far as the manager may read him.
#[tauri::command]
pub fn compare_players(
    state: State<'_, Arc<StateManager>>,
    player_ids: Vec<String>,
) -> Result<Vec<ofm_core::analysis::comparison::ComparedPlayer>, String> {
    compare_players_internal(&state, &player_ids)
}
