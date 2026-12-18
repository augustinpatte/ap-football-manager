//! Looking at a save is not opening it for play: listing, rebuilding the index and beginning a new
//! game from a save must leave every career file exactly as the player last wrote it.

use chrono::{TimeZone, Utc};
use db::migrations::{MIGRATION_COUNT, all_migrations};
use db::save_manager::SaveManager;
use domain::team::Team;
use ofm_core::clock::GameClock;
use ofm_core::game::Game;
use rusqlite::Connection;
use std::collections::BTreeMap;
use std::collections::hash_map::DefaultHasher;
use std::fs;
use std::hash::{Hash, Hasher};
use std::path::Path;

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

/// Every file of the saves folder except the index (which listing may legitimately rewrite), by
/// name, with a length and hash of its bytes: the career files and anything a browse would leave beside them.
fn career_files(dir: &Path) -> BTreeMap<String, (usize, u64)> {
    fs::read_dir(dir)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.is_file())
        .filter(|path| path.file_name().unwrap() != "save_index.json")
        .map(|path| {
            let bytes = fs::read(&path).unwrap();
            let mut hasher = DefaultHasher::new();
            bytes.hash(&mut hasher);
            (
                path.file_name().unwrap().to_string_lossy().into_owned(),
                (bytes.len(), hasher.finish()),
            )
        })
        .collect()
}

/// An honest save left at an older schema version, as a build before this one wrote it: its tables
/// are what that version says and it carries the one metadata row.
fn older_save(saves_dir: &Path, id: &str, schema_version: usize) {
    fs::create_dir_all(saves_dir).unwrap();
    let mut conn = Connection::open(saves_dir.join(format!("{id}.db"))).unwrap();
    all_migrations()
        .to_version(&mut conn, schema_version)
        .unwrap();
    conn.execute(
        "INSERT INTO game_meta (id, save_id, save_name, manager_id, start_date, game_date) \
         VALUES ('singleton', ?1, 'Old career', 'mgr-user', '2026-07-01', '2026-08-15')",
        [id],
    )
    .unwrap();
}

/// Given an older-schema save beside the index that lists it,
/// When the saves are listed and when the index is rebuilt from the folder,
/// Then the career is listed and its file is byte-identical, with no backup or migration residue:
///   an upgrade is something the player opens a career to get, not something a browse does.
#[test]
fn listing_and_rebuilding_never_upgrade_an_older_career() {
    let dir = tempfile::tempdir().unwrap();
    let saves = dir.path().join("saves");
    older_save(&saves, "old-career", MIGRATION_COUNT - 3);
    let before = career_files(&saves);

    // No index: startup rebuilds it from the folder.
    let mut manager = SaveManager::init(&saves).expect("startup rebuilds the index");
    let listed = manager.load_saves().expect("listing");

    assert_eq!(
        listed.iter().map(|s| s.id.as_str()).collect::<Vec<_>>(),
        ["old-career"],
        "the older career is still listed"
    );
    assert_eq!(
        career_files(&saves),
        before,
        "browsing changed a career file"
    );
}

/// Given an index entry with no team name (metadata older builds never wrote) for an older-schema save,
/// When the saves are listed,
/// Then the entry is left as it is (the names come with the upgrade the player chooses) and the file
///   is untouched.
#[test]
fn the_metadata_backfill_never_opens_an_older_career_for_writing() {
    let dir = tempfile::tempdir().unwrap();
    let saves = dir.path().join("saves");
    older_save(&saves, "old-career", MIGRATION_COUNT - 1);
    fs::write(
        saves.join("save_index.json"),
        r#"{"version":1,"saves":[{"id":"old-career","name":"Old career","manager_name":"",
        "db_filename":"old-career.db","checksum":"stale","created_at":"2026-01-01",
        "last_played_at":"2026-01-02"}]}"#,
    )
    .unwrap();
    let before = career_files(&saves);

    let mut manager = SaveManager::init(&saves).unwrap();
    let listed = manager.load_saves().unwrap();

    assert_eq!(listed.len(), 1);
    assert_eq!(
        career_files(&saves),
        before,
        "listing changed a career file"
    );
}

/// Given a career from a newer build (a schema this build cannot read) beside a current one,
/// When the saves are listed,
/// Then the current career is listed, the newer file is not touched, and listing does not fail.
#[test]
fn a_career_from_a_newer_build_neither_breaks_the_list_nor_is_touched() {
    let dir = tempfile::tempdir().unwrap();
    let saves = dir.path().join("saves");
    let current_id = {
        let mut manager = SaveManager::init(&saves).unwrap();
        manager.create_save(&game(), "Current").unwrap()
    };
    let newer = saves.join("from-the-future.db");
    {
        let conn = Connection::open(&newer).unwrap();
        conn.execute_batch(&format!(
            "CREATE TABLE game_meta (id TEXT); PRAGMA user_version = {};",
            MIGRATION_COUNT + 2
        ))
        .unwrap();
    }
    fs::remove_file(saves.join("save_index.json")).unwrap();
    let before = career_files(&saves);

    let mut manager = SaveManager::init(&saves).unwrap();
    let listed = manager.load_saves().unwrap();

    assert_eq!(
        listed.iter().map(|s| s.id.as_str()).collect::<Vec<_>>(),
        [current_id.as_str()]
    );
    assert_eq!(career_files(&saves), before);
}

/// Given a save from an older save format (its metadata says format 7),
/// When a new game is begun from it,
/// Then the source file is byte-identical afterwards and nothing is left beside it: the new career
///   is built from a copy, and the old one stays as the player left it.
#[test]
fn a_new_game_from_a_save_leaves_the_source_exactly_as_it_was() {
    let dir = tempfile::tempdir().unwrap();
    let saves = dir.path().join("saves");
    let mut manager = SaveManager::init(&saves).unwrap();
    let id = manager.create_save(&game(), "Source").unwrap();
    {
        let db = db::game_database::GameDatabase::open(&saves.join(format!("{id}.db"))).unwrap();
        let mut meta = db::repositories::meta_repo::load_meta(db.conn())
            .unwrap()
            .unwrap();
        meta.save_format_version = 7;
        db::repositories::meta_repo::upsert_meta(db.conn(), &meta).unwrap();
    }
    let before = career_files(&saves);

    let fresh = manager.new_game_from_save(&id).expect("a new game");

    assert_eq!(fresh.manager.first_name, "John");
    assert_eq!(
        career_files(&saves),
        before,
        "beginning a new game changed or added a file beside the source"
    );
}

/// Given an indexed save that a newer build has since rewritten (a schema this build cannot read)
///       and another that has been damaged,
/// When a new game is begun from each,
/// Then each is refused with its own reason (not as "not found"), and neither file is touched.
#[test]
fn a_new_game_from_an_unusable_save_is_refused_with_the_reason() {
    use db::save_load_error::SaveLoadError;
    let dir = tempfile::tempdir().unwrap();
    let saves = dir.path().join("saves");
    let mut manager = SaveManager::init(&saves).unwrap();
    let newer = manager.create_save(&game(), "Newer").unwrap();
    let damaged = manager.create_save(&game(), "Damaged").unwrap();
    {
        let conn = Connection::open(saves.join(format!("{newer}.db"))).unwrap();
        conn.execute_batch(&format!("PRAGMA user_version = {};", MIGRATION_COUNT + 3))
            .unwrap();
    }
    fs::write(
        saves.join(format!("{damaged}.db")),
        b"not a database at all",
    )
    .unwrap();
    let before = career_files(&saves);

    let too_new = manager.new_game_from_save(&newer).expect_err("refused");
    let broken = manager.new_game_from_save(&damaged).expect_err("refused");

    assert_eq!(
        too_new,
        SaveLoadError::IncompatibleVersion {
            save_version: (MIGRATION_COUNT + 3) as i64,
            supported: MIGRATION_COUNT as i64
        }
        .i18n_key()
    );
    assert_eq!(broken, SaveLoadError::Corrupted.i18n_key());
    assert_eq!(career_files(&saves), before);
}

/// Given an older-schema career whose index entry was written by a build that recorded neither the
///   schema nor the club (as the owner's real index was), and whose file holds its manager and club,
/// When the saves are listed,
/// Then the entry now names the manager, the club and the schema the file is at, they are
///   remembered in the index, and the career file is byte-identical: the listing read it, never
///   opened it for play.
#[test]
fn listing_names_an_older_career_from_its_own_tables_without_upgrading_it() {
    let dir = tempfile::tempdir().unwrap();
    let saves = dir.path().join("saves");
    let older = MIGRATION_COUNT - 5;
    older_save(&saves, "old-career", older);
    {
        let conn = Connection::open(saves.join("old-career.db")).unwrap();
        conn.execute_batch(
            "INSERT INTO teams (id, name, short_name, country, city, stadium_name, stadium_capacity, wage_budget, transfer_budget) \
             VALUES ('t1', 'Old Town FC', 'OTF', 'GB', 'Town', 'Ground', 1000, 1, 1); \
             INSERT INTO managers (id, first_name, last_name, date_of_birth, nationality, team_id) \
             VALUES ('mgr-user', 'Ada', 'Lovelace', '1980-01-01', 'GB', 't1');",
        )
        .unwrap();
    }
    fs::write(
        saves.join("save_index.json"),
        r#"{"version":1,"saves":[{"id":"old-career","name":"Old career","manager_name":"",
        "db_filename":"old-career.db","checksum":"stale","created_at":"2026-01-01",
        "last_played_at":"2026-01-02"}]}"#,
    )
    .unwrap();
    let before = career_files(&saves);

    let mut manager = SaveManager::init(&saves).unwrap();
    let listed = manager.load_saves().unwrap();

    assert_eq!(listed[0].manager_name, "Ada Lovelace");
    assert_eq!(listed[0].team_name, "Old Town FC");
    assert_eq!(listed[0].schema_version, Some(older as i64));
    assert_eq!(
        career_files(&saves),
        before,
        "listing changed a career file"
    );
    let remembered = SaveManager::init(&saves).unwrap();
    assert_eq!(
        remembered.list_saves()[0].schema_version,
        Some(older as i64),
        "the index remembers what was read"
    );
}
