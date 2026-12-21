//! Auto-Save: the setting that saves the career after every completed in-game day.
//!
//! The write is the manual one (`saving::persist_active_game`): same gate, same snapshot, same
//! flush of the dirty journal, same marker, so the close guard knows the file is current and a
//! backup or recovery behaves exactly as after a SAVE. This module only decides *whether* to write.
//!
//! A day is complete when the command that advanced it has returned and no match is waiting to be
//! played for it. A live or watched match that has just been set up is not a completed day: it is
//! saved when it is finished (or by hand, as a managed match in progress always could be).

use std::sync::Mutex;

use db::save_manager::SaveManager;
use ofm_core::state::StateManager;

use super::saving::{persist_active_game, SavedStamp};
use crate::SAVE_MANAGER_UNAVAILABLE_ERROR;

/// The translation key `persist_active_game` refuses with while a non-interactive match is live.
const LIVE_MATCH_IN_PROGRESS: &str = "be.error.liveMatch.inProgress";

/// What an automatic save did.
#[derive(Debug, PartialEq, Eq)]
pub enum Outcome {
    /// The setting is off: nothing was written.
    Off,
    /// There is no career in memory to save.
    NoCareer,
    /// A match is still to be played: the day is not complete, nothing was written.
    MatchPending,
    Saved(SavedStamp),
    /// The write failed, with the backend's translation key. The day itself stands; the career
    /// file is still at the previous save.
    Failed(String),
}

/// Saves the career if `enabled` and the day just played is complete.
pub fn after_completed_day(
    state: &StateManager,
    saves: &Mutex<SaveManager>,
    enabled: bool,
) -> Outcome {
    if !enabled {
        return Outcome::Off;
    }
    if state.get_game(|_| ()).is_none() {
        return Outcome::NoCareer;
    }
    if state.with_live_match(|_| ()).is_some() {
        return Outcome::MatchPending;
    }
    let mut manager = match saves.lock() {
        Ok(manager) => manager,
        Err(_) => return Outcome::Failed(SAVE_MANAGER_UNAVAILABLE_ERROR.to_string()),
    };
    match persist_active_game(state, &mut manager) {
        Ok(stamp) => Outcome::Saved(stamp),
        Err(key) if key == LIVE_MATCH_IN_PROGRESS => Outcome::MatchPending,
        Err(key) => Outcome::Failed(key),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::application::live_match::{finish_live_match, start_live_match_with_identity};
    use crate::application::time_advancement::{advance_time_with_blocker_policy, BlockerPolicy};
    use crate::commands::spatial_match::tests::game_with_spatial_fixture;
    use domain::league::FixtureStatus;
    use tempfile::TempDir;

    const COMPETITION: &str = "competition-m12-1";
    const FIXTURE: &str = "fixture-m12-1";

    /// A career saved once (as a new game is) and open in a state, with the manager's club at home.
    fn career(directory: &TempDir) -> (StateManager, Mutex<SaveManager>, String) {
        let state = StateManager::new();
        let game = game_with_spatial_fixture();
        let mut saves = SaveManager::init(directory.path()).expect("save manager");
        let save_id = saves.create_save(&game, "autosave").expect("save");
        state.set_save_id(save_id.clone());
        state.set_game(game);
        (state, Mutex::new(saves), save_id)
    }

    fn reload(saves: &Mutex<SaveManager>, save_id: &str) -> StateManager {
        let state = StateManager::new();
        let mut manager = saves.lock().unwrap();
        crate::application::career::load_saved_career(&state, &mut manager, save_id, None)
            .expect("load");
        state
    }

    fn date(state: &StateManager) -> String {
        state
            .get_game(|g| g.clock.current_date.format("%Y-%m-%d").to_string())
            .unwrap()
    }

    fn fixture_status(state: &StateManager) -> FixtureStatus {
        state
            .get_game(|g| g.competitions[0].fixtures[0].status.clone())
            .unwrap()
    }

    /// Games each club has played, from the competition's own table.
    fn played(state: &StateManager) -> Vec<u32> {
        state
            .get_game(|g| {
                g.competitions[0]
                    .standings
                    .iter()
                    .map(|row| row.played)
                    .collect()
            })
            .unwrap()
    }

    /// Given Auto-Save is on and a delegated match day is played
    /// When the day completes and the career is reloaded
    /// Then the file holds the completed day: the date moved on, the match is played, and each club
    ///   has played exactly one game (no effect applied twice).
    #[test]
    fn a_delegated_match_day_is_saved_once_when_auto_save_is_on() {
        let directory = TempDir::new().expect("dir");
        let (state, saves, save_id) = career(&directory);
        let before = date(&state);

        advance_time_with_blocker_policy(&state, "delegate", BlockerPolicy::Skip).expect("a day");
        let outcome = after_completed_day(&state, &saves, true);

        assert!(matches!(outcome, Outcome::Saved(_)), "{outcome:?}");
        let resumed = reload(&saves, &save_id);
        assert_ne!(date(&resumed), before);
        assert_eq!(date(&resumed), date(&state));
        assert_eq!(fixture_status(&resumed), FixtureStatus::Completed);
        assert_eq!(played(&resumed), vec![1, 1]);
    }

    /// Given Auto-Save is off and the same day is played
    /// When the day completes
    /// Then nothing is written: reloading gives the career as it was saved before the day.
    #[test]
    fn nothing_is_written_when_auto_save_is_off() {
        let directory = TempDir::new().expect("dir");
        let (state, saves, save_id) = career(&directory);
        let before = date(&state);

        advance_time_with_blocker_policy(&state, "delegate", BlockerPolicy::Skip).expect("a day");

        assert_eq!(after_completed_day(&state, &saves, false), Outcome::Off);
        let resumed = reload(&saves, &save_id);
        assert_eq!(date(&resumed), before);
        assert_eq!(fixture_status(&resumed), FixtureStatus::Scheduled);
    }

    /// Given Auto-Save is on and the career cannot be written (no save to write to)
    /// When the day completes
    /// Then the failure is returned with its key, the day stands in memory, and a later manual save
    ///   once the problem is fixed writes it.
    #[test]
    fn a_failed_automatic_save_is_reported_and_leaves_the_day_standing() {
        let directory = TempDir::new().expect("dir");
        let (state, saves, save_id) = career(&directory);
        state.set_save_id("a-save-that-does-not-exist".into());
        advance_time_with_blocker_policy(&state, "delegate", BlockerPolicy::Skip).expect("a day");

        let outcome = after_completed_day(&state, &saves, true);

        let Outcome::Failed(key) = outcome else {
            panic!("expected a failure, got {outcome:?}");
        };
        assert!(key.starts_with("be.error."), "{key}");
        assert_eq!(fixture_status(&state), FixtureStatus::Completed);
        assert_eq!(
            fixture_status(&reload(&saves, &save_id)),
            FixtureStatus::Scheduled,
            "the file is still at the last save"
        );
        state.set_save_id(save_id.clone());
        assert!(matches!(
            after_completed_day(&state, &saves, true),
            Outcome::Saved(_)
        ));
        assert_eq!(
            fixture_status(&reload(&saves, &save_id)),
            FixtureStatus::Completed
        );
    }

    /// Given a live match has been set up for the day
    /// When Auto-Save is asked after the advance
    /// Then nothing is written (the day is not complete); once the match is finished it is.
    #[test]
    fn a_day_waiting_for_its_match_is_saved_only_once_the_match_is_finished() {
        let directory = TempDir::new().expect("dir");
        let (state, saves, save_id) = career(&directory);
        let before = date(&state);
        start_live_match_with_identity(&state, 0, "live", false, Some(COMPETITION), Some(FIXTURE))
            .expect("a live session");

        assert_eq!(
            after_completed_day(&state, &saves, true),
            Outcome::MatchPending
        );
        assert_eq!(date(&reload(&saves, &save_id)), before);

        finish_live_match(&state).expect("the match finishes");
        assert!(matches!(
            after_completed_day(&state, &saves, true),
            Outcome::Saved(_)
        ));
        let resumed = reload(&saves, &save_id);
        assert_eq!(fixture_status(&resumed), FixtureStatus::Completed);
        assert_eq!(played(&resumed), vec![1, 1]);
    }

    /// Given several quiet days are skipped in one command
    /// When Auto-Save runs once after it
    /// Then the file holds the latest completed day, not the first.
    #[test]
    fn a_multi_day_skip_is_saved_at_its_latest_completed_day() {
        use crate::commands::time::skip_to_match_day_internal;
        let directory = TempDir::new().expect("dir");
        let (state, saves, save_id) = career(&directory);
        state
            .update_game(|game| {
                for league in game.league.iter_mut().chain(game.competitions.iter_mut()) {
                    league.fixtures[0].date = "2025-06-20".into();
                }
            })
            .unwrap();
        let before = date(&state);

        skip_to_match_day_internal(&state, true).expect("skips");
        let outcome = after_completed_day(&state, &saves, true);

        assert!(matches!(outcome, Outcome::Saved(_)), "{outcome:?}");
        let resumed = reload(&saves, &save_id);
        assert_ne!(date(&resumed), before);
        assert_eq!(date(&resumed), date(&state));
        assert_eq!(fixture_status(&resumed), FixtureStatus::Scheduled);
    }

    /// Given Auto-Save wrote a day
    /// When the career is reloaded, played one more day and saved by hand
    /// Then each club has played exactly two games: reloading an automatic save applies nothing twice.
    #[test]
    fn a_reloaded_automatic_save_plays_on_without_repeating_a_day() {
        let directory = TempDir::new().expect("dir");
        let (state, saves, save_id) = career(&directory);
        advance_time_with_blocker_policy(&state, "delegate", BlockerPolicy::Skip).expect("a day");
        after_completed_day(&state, &saves, true);

        let resumed = reload(&saves, &save_id);
        let after_first = date(&resumed);
        advance_time_with_blocker_policy(&resumed, "delegate", BlockerPolicy::Skip)
            .expect("the next day");

        assert_ne!(date(&resumed), after_first);
        assert_eq!(played(&resumed), vec![1, 1], "the next day had no match");
        assert_eq!(fixture_status(&resumed), FixtureStatus::Completed);
    }
}
