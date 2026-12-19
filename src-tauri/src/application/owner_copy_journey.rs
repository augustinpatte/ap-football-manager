//! The owner's real careers, from COPIES: browse, duplicate, back up, upgrade, play a season through
//! the calendar, save-and-close, reopen in a fresh manager, and check what the file holds. Run it by
//! hand; it prints no names or paths from the saves.
//!
//! `APFM_OWNER_COPY=<folder holding copies of the .db files and save_index.json>`
//! `cargo test --lib --locked owner_copies -- --ignored --nocapture`
//!
//! Never point it at the originals: opening a career for play upgrades its file in place.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use db::save_backups::BackupKind;
use db::save_manager::SaveManager;
use ofm_core::end_of_season::is_season_complete;
use ofm_core::state::StateManager;
use season_harness::fingerprint::{fingerprint, first_difference};
use season_harness::invariants::Invariants;
use season_harness::lifecycle::{
    fixture_ids_unique, league_pairings_not_duplicated, standings_match_results,
};

use crate::application::career::{install_career, load_saved_career};
use crate::application::saving::{close_session, CloseOutcome, CloseRequest};
use crate::application::time_advancement::advance_time_with_mode;
use crate::commands::util::mutate_active_game;

const DAY_GUARD: usize = 420;

fn bytes_of(folder: &Path) -> BTreeMap<String, Vec<u8>> {
    std::fs::read_dir(folder)
        .expect("the copy's folder")
        .map(|entry| entry.expect("an entry").path())
        .filter(|path| path.is_file())
        .map(|path| {
            (
                path.file_name()
                    .expect("a name")
                    .to_string_lossy()
                    .into_owned(),
                std::fs::read(&path).expect("readable"),
            )
        })
        .collect()
}

fn unchanged_except_index(before: &BTreeMap<String, Vec<u8>>, folder: &Path, what: &str) {
    let after = bytes_of(folder);
    for (name, bytes) in before {
        if name == "save_index.json" {
            continue;
        }
        assert_eq!(after.get(name), Some(bytes), "{what} changed {name}");
    }
}

fn persisted(game: &ofm_core::game::Game) -> String {
    fingerprint(game)
        .lines()
        .filter(|line| !line.starts_with("top_up "))
        .collect::<Vec<_>>()
        .join("\n")
}

fn all_clean(game: &ofm_core::game::Game, stage: &str, label: &str) {
    let mut problems = Vec::new();
    problems.extend(fixture_ids_unique(game));
    problems.extend(league_pairings_not_duplicated(game));
    problems.extend(standings_match_results(game));
    let world = Invariants::new(game);
    assert!(
        problems.is_empty() && world.is_clean(),
        "{label} {stage}: {problems:?} {}",
        world.report()
    );
}

#[test]
#[ignore = "needs APFM_OWNER_COPY=<a copy of real saves>; never point it at the originals"]
fn owner_copies_survive_browse_duplicate_backup_upgrade_a_season_and_a_fresh_reopen() {
    let folder = std::env::var("APFM_OWNER_COPY")
        .expect("set APFM_OWNER_COPY to a folder holding COPIES of the saves and save_index.json");
    let folder = PathBuf::from(folder);
    let ids: Vec<String> = SaveManager::init(&folder)
        .expect("the copy opens")
        .list_saves()
        .iter()
        .map(|entry| entry.id.clone())
        .collect();
    assert!(!ids.is_empty(), "the copy lists no career");

    for (number, id) in ids.iter().enumerate() {
        let label = format!("career {}", number + 1);
        let original = std::fs::read(folder.join(format!("{id}.db"))).expect("the file");

        // 1. Passive browse, from a lost index as well as a present one.
        let before = bytes_of(&folder);
        let mut saves = SaveManager::init(&folder).expect("browse");
        let listed = saves.load_saves().expect("listing");
        let entry = listed.iter().find(|e| &e.id == id).expect("listed");
        let old_schema = entry.schema_version.expect("the schema is read");
        println!(
            "{label}: schema v{old_schema}, names shown: manager={} club={}",
            !entry.manager_name.is_empty(),
            !entry.team_name.is_empty()
        );
        assert!(
            old_schema < db::migrations::MIGRATION_COUNT as i64,
            "an older save"
        );
        unchanged_except_index(&before, &folder, "browsing");
        std::fs::remove_file(folder.join("save_index.json")).ok();
        let mut rebuilt = SaveManager::init(&folder).expect("rebuilt index");
        assert!(rebuilt
            .load_saves()
            .expect("list")
            .iter()
            .any(|e| &e.id == id));
        unchanged_except_index(&before, &folder, "rebuilding the index");

        // 2. Duplicate and back up: the original stays byte-identical.
        let copy = rebuilt
            .duplicate_save(id, "Owner copy duplicate")
            .expect("duplicate");
        let backup = rebuilt.create_backup(id).expect("backup");
        assert_eq!(
            std::fs::read(folder.join(format!("{id}.db"))).unwrap(),
            original
        );
        assert!(backup.usable && backup.schema_version == Some(old_schema));
        println!("{label}: duplicated and backed up at v{old_schema}, original untouched");

        // 3. Open for play: the upgrade makes its own verified copy first.
        let state = StateManager::new();
        load_saved_career(&state, &mut rebuilt, id, None).expect("the career opens");
        let upgrade_copies: Vec<_> = rebuilt
            .list_backups()
            .into_iter()
            .filter(|b| b.kind == BackupKind::PreUpgrade && b.save_id == *id)
            .collect();
        assert_eq!(
            upgrade_copies.len(),
            1,
            "one automatic copy before the upgrade"
        );
        assert_eq!(upgrade_copies[0].schema_version, Some(old_schema));
        let upgraded = rebuilt
            .list_saves()
            .iter()
            .find(|e| &e.id == id)
            .and_then(|e| e.schema_version);
        println!("{label}: upgraded; automatic copy kept at v{old_schema}; entry schema now {upgraded:?}");
        let opened = state.get_game(|g| g.clone()).expect("a game");
        all_clean(&opened, "after opening", &label);
        // A tie finished on the pitch, level on aggregate with no shootout, is what a second leg
        // played before aggregate rules left behind. The count is the evidence for the report.
        let stalled: usize = opened
            .competitions
            .iter()
            .map(|competition| ofm_core::league_phase::stalled_ties(competition).len())
            .sum();
        println!("{label}: {stalled} stalled continental ties");
        assert_eq!(stalled, 0, "{label}: a tie is stuck level with no winner");

        // 4. Play a full season in the owner's own delegation setting.
        let mode = if opened.manager.team_id.is_some() {
            "delegate"
        } else {
            "live"
        };
        let mut days = 0;
        while !state.get_game(is_season_complete).expect("a game") {
            mutate_active_game(&state, |game| {
                game.manager.satisfaction = 90;
                game.manager.fan_approval = 90;
                Ok(())
            })
            .expect("a content board");
            advance_time_with_mode(&state, mode)
                .unwrap_or_else(|error| panic!("{label}: day {days} failed: {error}"));
            days += 1;
            assert!(
                days < DAY_GUARD,
                "{label}: the season did not complete in {DAY_GUARD} days"
            );
        }
        let finished = state.get_game(|g| g.clone()).expect("a game");
        all_clean(&finished, "after a full season", &label);
        println!("{label}: season completed in {days} days");

        // 5. Save and close through the one boundary; reopen in a fresh process-like manager.
        let live = state.get_game(persisted).expect("a game");
        let outcome =
            close_session(&state, &mut rebuilt, CloseRequest::Save).expect("save and close");
        assert_eq!(outcome, CloseOutcome::Closed);
        assert!(
            state.get_game(|_| ()).is_none(),
            "the career was surrendered"
        );
        let mut fresh = SaveManager::init(&folder).expect("a fresh manager");
        let reopened = fresh.load_game(id).expect("reopens");
        let stats = fresh.load_stats_state(id).expect("its statistics");
        assert!(
            live == persisted(&reopened),
            "{label}: reload differs: {}",
            first_difference(&live, &persisted(&reopened))
        );
        all_clean(&reopened, "after a fresh reopen", &label);
        let again = StateManager::new();
        install_career(&again, reopened, stats, Some(id.clone()));
        assert!(
            !again.has_unsaved_changes(),
            "{label}: a freshly opened career is saved"
        );
        println!("{label}: saved, closed, reopened in a fresh manager; equal to what was live");

        // 6. The duplicate is still the career as it was, and the upgrade copy restores.
        let dup = fresh.load_game(&copy.id).expect("the duplicate opens");
        assert_ne!(
            persisted(&dup),
            live,
            "the duplicate did not follow the played career"
        );
        let restored = fresh
            .restore_backup(&upgrade_copies[0].id, "Restored from the upgrade copy")
            .expect("restore");
        assert!(fresh.load_game(&restored.id).is_ok());
        println!("{label}: duplicate independent; upgrade copy restores as a new career");
    }
}
