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
/// validates against the player and the club; it carries no number. `expected` is what the screen
/// showed (the career, the club and the kind of grievance): an answer whose picture is no longer the
/// game's is refused, so a delayed request cannot reach another career or another grievance.
#[tauri::command]
pub fn respond_to_concern(
    state: State<'_, Arc<StateManager>>,
    player_id: String,
    response: domain::dynamics::ConcernResponse,
    expected: domain::dynamics::ConcernExpectation,
) -> Result<Game, String> {
    info!("[cmd] respond_to_concern");
    respond_to_concern_internal(&state, &player_id, response, &expected)
}

pub fn respond_to_concern_internal(
    state: &StateManager,
    player_id: &str,
    response: domain::dynamics::ConcernResponse,
    expected: &domain::dynamics::ConcernExpectation,
) -> Result<Game, String> {
    mutate_active_game(state, |game| {
        ofm_core::dynamics::actions::respond_to_expected_concern(
            game, player_id, response, expected,
        )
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
        let expected = domain::dynamics::ConcernExpectation {
            career_token: 1,
            club_id: "club".to_string(),
            category: domain::player::PlayerIssueCategory::PlayingTime,
        };
        assert!(respond_to_concern_internal(
            &StateManager::new(),
            "p1",
            domain::dynamics::ConcernResponse::Listen,
            &expected
        )
        .is_err());
    }

    /// Given a career with a captain's serious grievance and an answer chosen on a screen of
    ///       another career (the same ids, another career token),
    /// When the command runs,
    /// Then it is refused with its key and the career is exactly as it was, the revision included:
    ///      a stale request never mutates the career now loaded.
    #[test]
    fn an_answer_from_a_screen_of_another_career_changes_nothing() {
        use domain::player::PlayerIssueCategory;
        let clock = ofm_core::clock::GameClock::new(
            chrono::TimeZone::with_ymd_and_hms(&chrono::Utc, 2027, 2, 22, 0, 0, 0).unwrap(),
        );
        let mut manager = domain::manager::Manager::new(
            "m".to_string(),
            "A".to_string(),
            "B".to_string(),
            "1980-01-01".to_string(),
            "England".to_string(),
        );
        manager.hire("club".to_string());
        let team = domain::team::Team::new(
            "club".to_string(),
            "Club".to_string(),
            "CLB".to_string(),
            "England".to_string(),
            "City".to_string(),
            "Ground".to_string(),
            10_000,
        );
        let mut game = Game::new(clock, manager, vec![team], vec![], vec![], vec![]);
        game.career_token = 7;
        let state = StateManager::new();
        state.set_game(game);
        let before = state
            .get_game(|g| (g.career_token, g.state_revision))
            .unwrap();
        let stale = domain::dynamics::ConcernExpectation {
            career_token: 6,
            club_id: "club".to_string(),
            category: PlayerIssueCategory::Morale,
        };

        let refused = respond_to_concern_internal(
            &state,
            "p1",
            domain::dynamics::ConcernResponse::Listen,
            &stale,
        );

        assert_eq!(
            refused.err().as_deref(),
            Some("be.error.dynamics.concernChanged")
        );
        assert_eq!(
            state
                .get_game(|g| (g.career_token, g.state_revision))
                .unwrap(),
            before
        );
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
