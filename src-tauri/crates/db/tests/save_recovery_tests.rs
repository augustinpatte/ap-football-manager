//! Backup, duplicate and restore: a player can always make an independent copy of a career, see what
//! each copy is, and bring one back as a new career, and no failure along the way costs the career.

mod support;

use db::migrations::MIGRATION_COUNT;
use db::save_backups::{BackupKind, MAX_MANUAL_BACKUPS_PER_SAVE};
use db::save_manager::SaveManager;
use std::fs;
use support::{bytes_of_every_file, crash_image, game};

fn career(saves: &std::path::Path, name: &str) -> (SaveManager, String) {
    let mut manager = SaveManager::init(saves).unwrap();
    let id = manager.create_save(&game(), name).unwrap();
    (manager, id)
}

/// Given a career,
/// When the player backs it up,
/// Then the copy is listed with what it is (a manual copy of this career, at this build's schema,
///   with the manager's and club's names) and the career's own file is byte-identical afterwards.
#[test]
fn a_backup_is_listed_for_what_it_is_and_leaves_the_career_untouched() {
    let dir = tempfile::tempdir().unwrap();
    let saves = dir.path().join("saves");
    let (mut manager, id) = career(&saves, "My career");
    let before = fs::read(saves.join(format!("{id}.db"))).unwrap();

    let made = manager.create_backup(&id).expect("a backup");

    assert_eq!(fs::read(saves.join(format!("{id}.db"))).unwrap(), before);
    let listed = manager.list_backups();
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].id, made.id);
    assert_eq!(listed[0].kind, BackupKind::Manual);
    assert_eq!(listed[0].save_id, id);
    assert_eq!(listed[0].schema_version, Some(MIGRATION_COUNT as i64));
    assert_eq!(listed[0].manager_name, "John Smith");
    assert_eq!(listed[0].team_name, "London FC");
    assert!(listed[0].usable && listed[0].problem.is_none());
}

/// Given a career and a backup of it, and then a later save of the career,
/// When the backup is restored,
/// Then it returns as a NEW career holding the older state, the current career keeps its later state,
///   and the backup stays available: nothing is overwritten.
#[test]
fn restoring_a_backup_makes_a_new_career_and_overwrites_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let saves = dir.path().join("saves");
    let (mut manager, id) = career(&saves, "Season one");
    let backup = manager.create_backup(&id).unwrap();
    let mut later = game();
    later.manager.first_name = "Later".into();
    manager.save_game(&later, &id).unwrap();
    let current_before = fs::read(saves.join(format!("{id}.db"))).unwrap();

    let restored = manager
        .restore_backup(&backup.id, "Season one (restored)")
        .expect("restored");

    assert_ne!(restored.id, id, "a new career, not the old one");
    assert_eq!(restored.name, "Season one (restored)");
    let current_after = fs::read(saves.join(format!("{id}.db"))).unwrap();
    assert_eq!(
        manager.load_game(&restored.id).unwrap().manager.first_name,
        "John"
    );
    assert_eq!(manager.load_game(&id).unwrap().manager.first_name, "Later");
    assert_eq!(
        current_after, current_before,
        "restoring wrote to the current career"
    );
    assert_eq!(manager.list_backups().len(), 1, "the backup is still there");
}

/// Given a career,
/// When it is duplicated and the duplicate is then played on and saved,
/// Then the original is unchanged by either step: the two are independent careers with their own ids.
#[test]
fn a_duplicate_is_an_independent_career() {
    let dir = tempfile::tempdir().unwrap();
    let saves = dir.path().join("saves");
    let (mut manager, id) = career(&saves, "Original");
    let original = fs::read(saves.join(format!("{id}.db"))).unwrap();

    let copy = manager
        .duplicate_save(&id, "Original (copy)")
        .expect("duplicate");
    assert_eq!(fs::read(saves.join(format!("{id}.db"))).unwrap(), original);

    let mut played = manager.load_game(&copy.id).unwrap();
    played.manager.first_name = "Copy".into();
    manager.save_game(&played, &copy.id).unwrap();

    assert_ne!(copy.id, id);
    assert_eq!(manager.load_game(&id).unwrap().manager.first_name, "John");
    assert_eq!(
        manager.load_game(&copy.id).unwrap().manager.first_name,
        "Copy"
    );
    assert_eq!(manager.load_saves().unwrap().len(), 2);
}

/// Given the image of a crash that left a hot journal beside a career,
/// When it is backed up (passively),
/// Then the backup is the last COMMITTED state (readable, intact), and the career's file and
///   journal are byte-identical afterwards.
#[test]
fn a_backup_of_an_interrupted_career_is_its_committed_state_and_touches_nothing() {
    let workspace = tempfile::tempdir().unwrap();
    let (crashed, id) = crash_image(workspace.path());
    let before = bytes_of_every_file(&crashed);
    let mut manager = SaveManager::init(&crashed).unwrap();

    let made = manager
        .create_backup(&id)
        .expect("a backup of the committed state");

    assert!(made.usable);
    let restored = manager.restore_backup(&made.id, "Recovered").unwrap();
    assert_eq!(
        manager.load_game(&restored.id).unwrap().manager.last_name,
        "Smith"
    );
    let after = bytes_of_every_file(&crashed);
    for (name, bytes) in &before {
        assert_eq!(after.get(name), Some(bytes), "{name} changed");
    }
}

/// Given a backup folder that cannot be written,
/// When a backup is attempted,
/// Then it fails with a translation key, no partial file is left, the career is untouched and the
///   failure is not reported as a backup.
#[cfg(unix)]
#[test]
fn a_failed_backup_leaves_no_partial_file_and_no_backup() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().unwrap();
    let saves = dir.path().join("saves");
    let (mut manager, id) = career(&saves, "Careful");
    let backups = saves.join("backups");
    fs::create_dir_all(&backups).unwrap();
    fs::set_permissions(&backups, fs::Permissions::from_mode(0o555)).unwrap();
    let before = bytes_of_every_file(&saves);

    let outcome = manager.create_backup(&id);

    fs::set_permissions(&backups, fs::Permissions::from_mode(0o755)).unwrap();
    assert_eq!(outcome.err().as_deref(), Some("be.error.saveBackup.failed"));
    assert!(manager.list_backups().is_empty());
    assert_eq!(
        fs::read_dir(&backups).unwrap().count(),
        0,
        "no partial file"
    );
    assert_eq!(bytes_of_every_file(&saves), before);
}

/// Given more manual backups than the bound, plus a copy that cannot be read and an upgrade copy,
/// When another is made,
/// Then only the oldest usable manual copies of that career go; the unreadable copy and the upgrade
///   copy stay, and the newest usable copy is never the one removed.
#[test]
fn retention_is_bounded_and_never_removes_the_only_recovery_copy() {
    let dir = tempfile::tempdir().unwrap();
    let saves = dir.path().join("saves");
    let (mut manager, id) = career(&saves, "Bounded");
    let upgrade_copy = saves.join(format!("{id}.db.pre-v063.bak"));
    fs::copy(saves.join(format!("{id}.db")), &upgrade_copy).unwrap();
    fs::create_dir_all(saves.join("backups")).unwrap();
    let unreadable = saves
        .join("backups")
        .join(format!("{id}.manual.00000000T000000.000Z.db"));
    fs::write(&unreadable, b"not a database").unwrap();

    let mut newest = String::new();
    for _ in 0..(MAX_MANUAL_BACKUPS_PER_SAVE + 3) {
        newest = manager.create_backup(&id).unwrap().id;
        std::thread::sleep(std::time::Duration::from_millis(3));
    }

    let listed = manager.list_backups();
    let usable_manual = listed
        .iter()
        .filter(|b| b.kind == BackupKind::Manual && b.usable)
        .count();
    assert_eq!(usable_manual, MAX_MANUAL_BACKUPS_PER_SAVE);
    assert!(
        listed.iter().any(|b| b.id == newest),
        "the newest copy is kept"
    );
    assert!(
        unreadable.exists(),
        "an unreadable copy is evidence, not clutter"
    );
    assert!(upgrade_copy.exists());
    assert!(
        listed
            .iter()
            .any(|b| b.kind == BackupKind::PreUpgrade && b.usable && b.save_id == id)
    );
}

/// Given a backup that cannot be read,
/// When it is restored,
/// Then the restore is refused with its own reason and no career is added.
#[test]
fn an_unreadable_backup_cannot_be_restored_and_adds_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let saves = dir.path().join("saves");
    let (mut manager, _id) = career(&saves, "Careful");
    fs::create_dir_all(saves.join("backups")).unwrap();
    let bad = "backups/x.manual.20260101T000000.000Z.db";
    fs::write(saves.join(bad), b"garbage").unwrap();

    let outcome = manager.restore_backup(bad, "Nope");

    assert_eq!(
        outcome.err().as_deref(),
        Some("be.error.saveBackup.unusable")
    );
    assert_eq!(manager.load_saves().unwrap().len(), 1);
    let escape = manager.restore_backup("../../etc/hosts", "Nope");
    assert_eq!(
        escape.err().as_deref(),
        Some("be.error.saveBackup.notFound")
    );
}
