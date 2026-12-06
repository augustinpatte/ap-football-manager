//! Giving a career already under way the recorded pasts a newer import of its world holds.

use log::{info, warn};
use ofm_core::game::Game;
use ofm_core::imported_careers;
use std::path::{Path, PathBuf};
use tauri::Manager as _;

/// Gives the loaded career's real players the recorded careers of the world installed in
/// `databases_dir`, when none of them has one yet. Returns how many received one. A world that
/// cannot be read is reported in the log and leaves the career as it is: loading a save never
/// fails because of the world on disk.
pub(crate) fn adopt_from_installed_world(game: &mut Game, databases_dir: Option<&Path>) -> usize {
    let Some(databases_dir) = databases_dir else {
        return 0;
    };
    // Reading the world file is only worth it for a career that holds real players with no past.
    if !imported_careers::lacks_recorded_careers(game) {
        return 0;
    }
    match fm24_adapter::install::recorded_careers(databases_dir) {
        Ok(records) if records.is_empty() => 0,
        Ok(records) => {
            let adopted = imported_careers::adopt_recorded_careers(game, records);
            info!(
                "[careers] {adopted} players received a recorded career from the installed world"
            );
            adopted
        }
        Err(error) => {
            warn!("[careers] the installed world's recorded careers were not read: {error}");
            0
        }
    }
}

/// The directory the installed worlds are in, when the app's data directory is known.
pub(crate) fn databases_dir(app_handle: &tauri::AppHandle) -> Option<PathBuf> {
    app_handle
        .path()
        .app_data_dir()
        .ok()
        .map(|dir| dir.join("databases"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use domain::manager::Manager;
    use domain::player::{Player, PlayerAttributes, Position};
    use ofm_core::clock::GameClock;

    fn game(player_ids: &[&str]) -> Game {
        let attributes: PlayerAttributes = serde_json::from_str(
            r#"{"pace":50,"stamina":50,"strength":50,"agility":50,"passing":50,"shooting":50,
            "tackling":50,"dribbling":50,"defending":50,"positioning":50,"vision":50,
            "decisions":50,"composure":50,"aggression":50,"teamwork":50,"leadership":50,
            "handling":50,"reflexes":50,"aerial":50}"#,
        )
        .expect("attributes");
        let players = player_ids
            .iter()
            .map(|id| {
                Player::new(
                    (*id).into(),
                    "K".into(),
                    "Kylian".into(),
                    "1998-12-20".into(),
                    "FR".into(),
                    Position::Forward,
                    attributes.clone(),
                )
            })
            .collect();
        let clock = GameClock::new(chrono::Utc::now());
        let manager = Manager::new(
            "m".into(),
            "A".into(),
            "B".into(),
            "1980-01-01".into(),
            "GB".into(),
        );
        Game::new(clock, manager, vec![], players, vec![], vec![])
    }

    fn install(dir: &Path) {
        let databases = dir.join("databases");
        std::fs::create_dir_all(&databases).expect("databases");
        std::fs::write(
            databases.join("apfm-fm24-2026.json"),
            r#"{"players":[{"id":"fm-p-1","full_name":"Kylian","date_of_birth":"1998-12-20",
              "background":{"scope":"league","spells":[{"season":2024,"club_name":"Real"}]}}]}"#,
        )
        .expect("world");
        std::fs::write(
            dir.join("fm24-install.json"),
            r#"{"revision":11,"historyPlayers":1}"#,
        )
        .expect("marker");
    }

    /// Given a career whose real player has no recorded past and an installed world that records
    /// it,
    /// When the career is loaded against that world,
    /// Then he receives it, and loading again gives nothing more.
    #[test]
    fn a_loaded_career_receives_the_installed_worlds_recorded_pasts_once() {
        let dir = tempfile::tempdir().expect("dir");
        install(dir.path());
        let mut game = game(&["fm-p-1"]);
        let databases = dir.path().join("databases");

        let first = adopt_from_installed_world(&mut game, Some(&databases));
        let second = adopt_from_installed_world(&mut game, Some(&databases));

        assert_eq!((first, second), (1, 0));
        assert_eq!(
            game.players[0]
                .background
                .as_ref()
                .map(|b| b.spells[0].club_name.as_str()),
            Some("Real")
        );
    }

    /// Given a damaged installed world, and a career of generated players only,
    /// When loaded,
    /// Then nothing is adopted and nothing fails.
    #[test]
    fn a_damaged_world_or_a_generated_career_changes_nothing() {
        let dir = tempfile::tempdir().expect("dir");
        install(dir.path());
        let databases = dir.path().join("databases");
        std::fs::write(databases.join("apfm-fm24-2026.json"), "damaged").expect("write");

        let mut real = game(&["fm-p-1"]);
        let mut generated = game(&["gen-1"]);

        assert_eq!(adopt_from_installed_world(&mut real, Some(&databases)), 0);
        assert_eq!(real.players[0].background, None);
        assert_eq!(
            adopt_from_installed_world(&mut generated, Some(&databases)),
            0
        );
        assert_eq!(adopt_from_installed_world(&mut real, None), 0);
    }
}
