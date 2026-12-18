//! A career whose write was cut short by a crash leaves a hot rollback journal beside its file.
//! SQLite recovers it, but only through a connection that may write; a passive look must neither
//! make the career vanish from the list nor change a byte of what the crash left.

use chrono::{TimeZone, Utc};
use db::game_database::GameDatabase;
use db::save_manager::SaveManager;
use domain::team::Team;
use ofm_core::clock::GameClock;
use ofm_core::game::Game;
use rusqlite::Connection;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

fn game() -> Game {
    let clock = GameClock::new(Utc.with_ymd_and_hms(2026, 7, 1, 0, 0, 0).unwrap());
    let mut manager = domain::manager::Manager::new(
        "mgr-user".into(),
        "John".into(),
        "Smith".into(),
        "1990-01-15".into(),
        "British".into(),
    );
    manager.hire("team-001".into());
    let team = Team::new(
        "team-001".into(),
        "London FC".into(),
        "LFC".into(),
        "GB".into(),
        "London".into(),
        "London Stadium".into(),
        50_000,
    );
    Game::new(clock, manager, vec![team], vec![], vec![], vec![])
}

/// Every file in the folder (the career, its journal, the index) by name with its bytes.
fn bytes_of_every_file(dir: &Path) -> BTreeMap<String, Vec<u8>> {
    fs::read_dir(dir)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.is_file())
        .map(|path| {
            (
                path.file_name().unwrap().to_string_lossy().into_owned(),
                fs::read(&path).unwrap(),
            )
        })
        .collect()
}

/// A crash image of a real career: a write transaction large enough to spill the page cache is
/// started on a disposable copy, so SQLite has written the original pages to `<id>.db-journal` and
/// begun changing the file; the two files are then copied as they stand, with the writer still
/// holding its transaction (a process killed at that instant leaves exactly this). Returns the
/// saves folder holding the image and the career's id.
fn crash_image(workspace: &Path) -> (PathBuf, String) {
    let live = workspace.join("live");
    let id = SaveManager::init(&live)
        .unwrap()
        .create_save(&game(), "Interrupted career")
        .unwrap();
    let db_path = live.join(format!("{id}.db"));
    let conn = Connection::open(&db_path).unwrap();
    conn.execute_batch("PRAGMA cache_size = 2; PRAGMA journal_mode = DELETE;")
        .unwrap();
    conn.execute_batch("BEGIN; CREATE TABLE crash_filler (x BLOB);")
        .unwrap();
    for _ in 0..400 {
        conn.execute("INSERT INTO crash_filler VALUES (zeroblob(4000))", [])
            .unwrap();
    }
    let journal = live.join(format!("{id}.db-journal"));
    assert!(
        fs::metadata(&journal).map(|m| m.len() > 0).unwrap_or(false),
        "the writer has a journal on disk"
    );
    let crashed = workspace.join("crashed");
    fs::create_dir_all(&crashed).unwrap();
    fs::copy(&db_path, crashed.join(format!("{id}.db"))).unwrap();
    fs::copy(&journal, crashed.join(format!("{id}.db-journal"))).unwrap();
    drop(conn);
    (crashed, id)
}

/// Given the image of a crash that left a hot journal beside a career,
/// When the saves are listed (the index is rebuilt from the folder, as it is after a lost index),
/// Then the career is listed with its names read from the last committed state, and not one byte
///   of the file or its journal has changed: browsing never repairs and never hides.
#[test]
fn a_career_with_a_hot_journal_is_listed_and_left_untouched() {
    let workspace = tempfile::tempdir().unwrap();
    let (crashed, id) = crash_image(workspace.path());
    let before = bytes_of_every_file(&crashed);

    let mut manager = SaveManager::init(&crashed).expect("startup rebuilds the index");
    let listed = manager.load_saves().expect("listing");

    assert_eq!(
        listed.iter().map(|s| s.id.as_str()).collect::<Vec<_>>(),
        [id.as_str()],
        "an interrupted career must stay discoverable"
    );
    assert_eq!(listed[0].manager_name, "John Smith");
    assert_eq!(listed[0].team_name, "London FC");
    let after = bytes_of_every_file(&crashed);
    let changed: Vec<_> = after
        .iter()
        .filter(|(name, bytes)| {
            name.as_str() != "save_index.json" && before.get(*name) != Some(bytes)
        })
        .map(|(name, _)| name.clone())
        .collect();
    assert!(changed.is_empty(), "a browse changed {changed:?}");
    assert!(
        crashed.join(format!("{id}.db-journal")).exists(),
        "the journal is the recovery data: a browse must not consume it"
    );
}

/// Given the same crash image and a persisted index that was written while the career was healthy,
/// When a new game is begun from it (the file is read from a copy),
/// Then the copy carries the journal, so the game is the last committed state and not a torn file.
#[test]
fn a_new_game_from_a_career_with_a_hot_journal_reads_the_committed_state() {
    let workspace = tempfile::tempdir().unwrap();
    let (crashed, id) = crash_image(workspace.path());
    let before = bytes_of_every_file(&crashed);
    let mut manager = SaveManager::init(&crashed).unwrap();

    let fresh = manager.new_game_from_save(&id).expect("a new game");

    assert_eq!(fresh.manager.first_name, "John");
    assert_eq!(fresh.teams.len(), 1);
    let after = bytes_of_every_file(&crashed);
    let changed: Vec<_> = after
        .iter()
        .filter(|(name, bytes)| {
            name.as_str() != "save_index.json" && before.get(*name) != Some(bytes)
        })
        .map(|(name, _)| name.clone())
        .collect();
    assert!(
        changed.is_empty(),
        "beginning a new game changed {changed:?}"
    );
}

/// Given the crash image,
/// When the career is opened for play (the write-capable path),
/// Then SQLite recovers it from the journal and the committed career loads: the data was never lost.
#[test]
fn opening_a_career_with_a_hot_journal_for_play_recovers_it() {
    let workspace = tempfile::tempdir().unwrap();
    let (crashed, id) = crash_image(workspace.path());
    let mut manager = SaveManager::init(&crashed).unwrap();

    let loaded = manager.load_game(&id).expect("the committed career loads");

    assert_eq!(loaded.manager.last_name, "Smith");
    drop(GameDatabase::open(&crashed.join(format!("{id}.db"))).expect("opens read-write"));
}

/// Given a healthy career that another connection holds exclusively for a moment,
/// When it is inspected and the index is rebuilt while it is held,
/// Then it is reported as "could not be read now" and not as damaged, the rebuilt index is not saved
///   (it would hide the career), and once the hold ends the career is listed.
#[test]
fn a_career_held_for_a_moment_is_not_called_damaged_and_not_dropped_from_the_index() {
    use db::save_load_error::SaveLoadError;
    let workspace = tempfile::tempdir().unwrap();
    let saves = workspace.path().join("saves");
    let id = SaveManager::init(&saves)
        .unwrap()
        .create_save(&game(), "Held")
        .unwrap();
    fs::remove_file(saves.join("save_index.json")).unwrap();
    let db_path = saves.join(format!("{id}.db"));
    let holder = Connection::open(&db_path).unwrap();
    holder.execute_batch("BEGIN EXCLUSIVE;").unwrap();

    let error = GameDatabase::inspect(&db_path)
        .err()
        .expect("held, so refused");
    let manager = SaveManager::init(&saves).expect("startup");

    assert_eq!(
        error,
        SaveLoadError::Unknown,
        "a held file is not a damaged one"
    );
    assert!(
        manager.list_saves().is_empty(),
        "it cannot be read just now"
    );
    assert!(
        !saves.join("save_index.json").exists(),
        "an index without the held career must not be saved"
    );

    holder.execute_batch("ROLLBACK;").unwrap();
    drop(holder);
    let mut later = SaveManager::init(&saves).expect("the next start looks again");
    assert_eq!(later.load_saves().unwrap().len(), 1);
}
