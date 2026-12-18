//! A career whose write was cut short by a crash leaves a hot rollback journal beside its file.
//! SQLite recovers it, but only through a connection that may write; a passive look must neither
//! make the career vanish from the list nor change a byte of what the crash left.

use db::game_database::GameDatabase;
use db::save_manager::SaveManager;
mod support;
use rusqlite::Connection;
use std::fs;
use support::{bytes_of_every_file, crash_image, game};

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

/// Given a healthy career whose file the account may not read for the moment (permissions),
/// When it is inspected,
/// Then it is "could not be read now", not "damaged": a refusal by the system says nothing about
///   the file's contents.
#[cfg(unix)]
#[test]
fn a_career_the_system_refuses_to_open_is_not_called_damaged() {
    use db::save_load_error::SaveLoadError;
    use std::os::unix::fs::PermissionsExt;
    let workspace = tempfile::tempdir().unwrap();
    let saves = workspace.path().join("saves");
    let id = SaveManager::init(&saves)
        .unwrap()
        .create_save(&game(), "Locked out")
        .unwrap();
    let path = saves.join(format!("{id}.db"));
    fs::set_permissions(&path, fs::Permissions::from_mode(0o000)).unwrap();

    let error = GameDatabase::inspect(&path).err().expect("refused");

    fs::set_permissions(&path, fs::Permissions::from_mode(0o644)).unwrap();
    assert_eq!(error, SaveLoadError::Unknown);
}
