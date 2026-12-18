//! Fixtures shared by the save-recovery tests: a small career, a byte-level view of a folder and a
//! real crash image (a hot rollback journal made by a killed writer).

use chrono::{TimeZone, Utc};
use db::save_manager::SaveManager;
use domain::team::Team;
use ofm_core::clock::GameClock;
use ofm_core::game::Game;
use rusqlite::Connection;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

pub fn game() -> Game {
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
pub fn bytes_of_every_file(dir: &Path) -> BTreeMap<String, Vec<u8>> {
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
pub fn crash_image(workspace: &Path) -> (PathBuf, String) {
    let live = workspace.join("live");
    let id = SaveManager::init(&live)
        .unwrap()
        .create_save(&game(), "Interrupted career")
        .unwrap();
    let db_path = live.join(format!("{id}.db"));
    let conn = Connection::open(&db_path).unwrap();
    conn.execute_batch("PRAGMA cache_size = 2; PRAGMA journal_mode = DELETE;")
        .unwrap();
    // The transaction changes real rows as well as adding filler, so the torn file and the
    // committed state read differently: a reader that ignores the journal sees "Torn".
    conn.execute_batch(
        "BEGIN; UPDATE managers SET first_name = 'Torn', last_name = 'Torn'; \
         CREATE TABLE crash_filler (x BLOB);",
    )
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
