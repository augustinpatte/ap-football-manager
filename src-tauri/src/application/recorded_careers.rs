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
    use db::save_manager::SaveManager;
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

    /// Given a save whose real player has no recorded past and an installed world that records
    /// it,
    /// When the save is opened as the running career, as the game and its agents open it,
    /// Then the running career has the past, and the manager is named.
    #[test]
    fn opening_a_save_gives_the_running_career_the_recorded_pasts() {
        let dir = tempfile::tempdir().expect("dir");
        install(dir.path());
        let mut saves = SaveManager::init(&dir.path().join("saves")).expect("saves");
        let id = saves
            .create_save(&game(&["fm-p-1"]), "career")
            .expect("save");
        let state = ofm_core::state::StateManager::new();

        let name = crate::application::career::load_saved_career(
            &state,
            &mut saves,
            &id,
            Some(&dir.path().join("databases")),
        )
        .expect("opens");

        assert_eq!(name, "A B");
        let past = state
            .get_game(|g| g.players[0].background.clone())
            .expect("a running career");
        assert!(past.is_some());
    }

    /// Given a damaged installed world,
    /// When a career with a real player is loaded against it, or against none,
    /// Then nothing is adopted and nothing fails.
    #[test]
    fn a_damaged_world_changes_nothing() {
        let dir = tempfile::tempdir().expect("dir");
        install(dir.path());
        let databases = dir.path().join("databases");
        std::fs::write(databases.join("apfm-fm24-2026.json"), "damaged").expect("write");
        let mut real = game(&["fm-p-1"]);

        assert_eq!(adopt_from_installed_world(&mut real, Some(&databases)), 0);
        assert_eq!(real.players[0].background, None);
        assert_eq!(adopt_from_installed_world(&mut real, None), 0);
    }

    /// Given a valid installed world and a career of generated players only,
    /// When loaded,
    /// Then nothing is adopted: there is no real player to give a past to.
    #[test]
    fn a_generated_career_adopts_nothing_from_a_valid_world() {
        let dir = tempfile::tempdir().expect("dir");
        install(dir.path());
        let mut generated = game(&["gen-1"]);

        let adopted =
            adopt_from_installed_world(&mut generated, Some(&dir.path().join("databases")));

        assert_eq!(adopted, 0);
        assert_eq!(generated.players[0].background, None);
    }

    /// Given the two places a save is opened from, the game's command and the agents' tool,
    /// When their source is read,
    /// Then each opens it through the one load function, with the installed worlds' directory:
    /// neither can be driven in a test without a running app, so their wiring is checked here.
    #[test]
    fn the_app_and_the_agents_open_saves_through_the_one_load_function() {
        for (source, function) in [
            (
                include_str!("../commands/game/mod.rs"),
                "pub async fn load_game(",
            ),
            (
                include_str!("../mcp_server/tools_impl/game.rs"),
                "pub fn game_load_save(",
            ),
        ] {
            let start = source.find(function).expect(function);
            let body = &source[start..start + source[start..].find("\n}\n").expect("end")];
            assert!(
                body.contains("recorded_careers::databases_dir(&"),
                "{function}"
            );
            assert!(body.contains("load_saved_career("), "{function}");
            assert!(body.contains("databases.as_deref()"), "{function}");
            assert!(
                !body.contains(".load_game(&"),
                "{function} loads on its own"
            );
        }
    }
}

/// A source-backed check on a copy of a real FM24 career, never run without it:
/// `APFM_CAREER_COPY=<saves dir> APFM_INSTALLED_COPY=<databases dir> cargo test --lib
/// -- --ignored a_real_career_copy`. Both directories are copied again before anything is read.
#[cfg(test)]
mod real_career {
    use super::*;
    use db::save_manager::SaveManager;

    fn copy_dir(from: &Path, to: &Path) {
        std::fs::create_dir_all(to).expect("dir");
        for entry in std::fs::read_dir(from).expect("read") {
            let entry = entry.expect("entry");
            if entry.file_type().expect("type").is_file() {
                std::fs::copy(entry.path(), to.join(entry.file_name())).expect("copy");
            }
        }
    }

    fn synthetic_entries_of_real_players(game: &Game) -> usize {
        game.players
            .iter()
            .filter(|p| imported_careers::is_imported_person(&p.id))
            .map(|p| p.career.iter().filter(|e| e.synthetic).count())
            .sum()
    }

    fn pre_career_awards_of_real_people(game: &Game) -> usize {
        let first = game.clock.start_date.format("%Y").to_string();
        let first: u32 = first.parse().expect("year");
        game.world_history
            .season_awards
            .iter()
            .filter(|r| r.season < first)
            .flat_map(|r| {
                [
                    &r.golden_boot,
                    &r.assist_king,
                    &r.player_of_year,
                    &r.clean_sheet_king,
                    &r.most_appearances,
                    &r.young_player,
                ]
            })
            .filter(|w| {
                w.as_ref()
                    .is_some_and(|w| imported_careers::is_imported_person(&w.player_id))
            })
            .count()
    }

    /// Everything about each player except the history the repair and adoption may change.
    fn sporting_state(game: &Game) -> Vec<serde_json::Value> {
        game.players
            .iter()
            .map(|p| {
                let mut value = serde_json::to_value(p).expect("player");
                let object = value.as_object_mut().expect("object");
                for key in ["career", "background", "provenance"] {
                    object.remove(key);
                }
                value
            })
            .collect()
    }

    #[test]
    #[ignore = "needs a copy of a real FM24 career: APFM_CAREER_COPY and APFM_INSTALLED_COPY"]
    fn a_real_career_copy_is_repaired_once_and_stays_repaired() {
        let var = |name: &str| std::env::var_os(name).map(PathBuf::from).expect(name);
        let (saves_copy, databases_copy) = (var("APFM_CAREER_COPY"), var("APFM_INSTALLED_COPY"));
        let scratch = tempfile::tempdir().expect("dir");
        let saves = scratch.path().join("saves");
        copy_dir(&saves_copy, &saves);
        let databases = scratch.path().join("databases");
        copy_dir(&databases_copy, &databases);
        std::fs::copy(
            databases_copy.with_file_name("fm24-install.json"),
            scratch.path().join("fm24-install.json"),
        )
        .expect("marker");
        let id = SaveManager::init(&saves)
            .expect("saves")
            .load_saves()
            .expect("index")[0]
            .id
            .clone();

        let mut manager = SaveManager::init(&saves).expect("saves");
        let before_adoption = manager.load_game(&id).expect("load");
        let mut game = before_adoption.clone();
        assert_eq!(synthetic_entries_of_real_players(&game), 0);
        assert_eq!(pre_career_awards_of_real_people(&game), 0);
        let adopted = adopt_from_installed_world(&mut game, Some(&databases));
        assert_eq!(
            sporting_state(&game),
            sporting_state(&before_adoption),
            "adopting a past changes nothing else about anyone"
        );
        let imported = game
            .players
            .iter()
            .filter(|p| imported_careers::is_imported_person(&p.id))
            .count();
        println!(
            "players {} imported {imported} adopted {adopted} retired {} awards-seasons {}",
            game.players.len(),
            game.retired_players.len(),
            game.world_history.season_awards.len()
        );
        for wanted in std::env::var("APFM_SHOW_PLAYERS")
            .unwrap_or_default()
            .split(',')
            .filter(|s| !s.is_empty())
        {
            if let Some(p) = game.players.iter().find(|p| p.id == wanted) {
                println!("== {} {} career={:?}", p.full_name, p.id, p.career);
                match &p.background {
                    Some(b) => b.spells.iter().for_each(|s| {
                        println!(
                            "   {} {}{}{} apps={:?} goals={:?}",
                            s.season,
                            s.club_name,
                            if s.loan { " (loan)" } else { "" },
                            if s.youth { " (youth)" } else { "" },
                            s.appearances,
                            s.goals
                        )
                    }),
                    None => println!("   no recorded past"),
                }
            }
        }
        manager.save_game(&game, &id).expect("save");

        let mut reader = SaveManager::init(&saves).expect("saves");
        let mut reopened = reader.load_game(&id).expect("reload");
        assert_eq!(synthetic_entries_of_real_players(&reopened), 0);
        assert_eq!(
            adopt_from_installed_world(&mut reopened, Some(&databases)),
            0,
            "adopted once"
        );
        let past = |g: &Game| -> Vec<_> {
            g.players
                .iter()
                .map(|p| (p.id.clone(), p.background.clone(), p.career.clone()))
                .collect()
        };
        assert_eq!(
            past(&reopened),
            past(&game),
            "the pasts survive a fresh reader"
        );
    }
}
