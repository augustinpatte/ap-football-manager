//! Installing the FM24 world from inside the game, so nobody has to run a command to play.
//!
//! The adapter reads the player's own `world.db` read-only, runs its integrity checks and writes the
//! world into the game's `databases/` directory, where the native world listing finds it. Nothing
//! of the source ever lands in the repository or the build: the file is produced on the player's
//! machine from the player's data.

use crate::{Config, Result, checks, pipeline, report};
use domain::career_background::RecordedCareer;
use std::path::{Path, PathBuf};

/// Which generation of the world an installation builds. Raise it whenever a correction changes the
/// world itself (economy, rosters, rules): a world installed under an older revision, or by a
/// version that wrote no marker at all, is reported `outdated` and offered for regeneration.
/// Revision 2: recurring income and wage budget of the FM24 economy (mission 4).
/// Revision 3: gate income for every club and the pool of FM24 free agents (mission 6).
/// Revision 4: squads follow the team the save registers each player with: reserve and youth sides are
/// the academy, loans carry their owner, affiliated B sides are the owner's reserve (roster audit).
/// Revision 6: a player's level follows his FM Current Ability (Run F2) instead of the mean of his
/// converted attributes, which had squeezed the whole hierarchy into the 55-70 band.
/// Revision 7 (DATA2): market values come from a model of the save's own values instead of the save's
/// stored value alone (`valuation`); loans are marked with where their terms come from; every
/// imported player is marked as having no earlier career, and a club outside the world that owns a
/// player's contract is kept by name. These change the players of a new career, not those of a career
/// already saved, which keeps what it was given.
/// Revision 8 (REALISM3): no budget bounds a player's value any more (a value is the player's, and a
/// club's capacity is judged per buyer); the world carries no scale of its own in the file, but the
/// registry carries the value scale fitted from the world's players, so the external market is
/// projected, and its newgens priced, on the same scale; generated fillers are valued on it too.
/// Revision 9 (REALISM3): each league carries a generated weekday pattern and season window
/// (`[[calendar.league]]` in the adapter config), so its rounds fall on Friday, Saturday and Sunday in
/// the proportions of its country and never all on the weekday of the opener. The dates are generated,
/// not the official fixture lists. A career already saved keeps the calendar it was given.
/// Revision 10 (INTEGRATION5): the world carries the 2026/27 European competitions: 69 continental-only
/// clubs, the UEFA league phases and their berth rules. A world installed under revision 9 has no
/// Europe at all, so it must not be reported current: it is offered for regeneration and never
/// replaced without an explicit install.
/// Revision 11 (DATA17): a history file beside world.db gives real players their recorded careers,
/// and the world records what it was built from. A career already saved receives the recorded
/// careers from an installed world of this revision when it is opened.
pub const WORLD_REVISION: u32 = 11;

/// What an installation produced, in the terms the world screen shows.
#[derive(Debug, Clone)]
pub struct Installed {
    pub world_path: PathBuf,
    pub world_id: String,
    pub sha256: String,
    pub bytes: u64,
    pub checks_total: usize,
}

/// Is the FM24 world in `databases_dir` there, and is it the current generation?
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstallStatus {
    pub installed: bool,
    /// The revision the marker records; `None` for a world installed before markers existed.
    pub revision: Option<u32>,
    pub current_revision: u32,
    pub outdated: bool,
    /// Players the installed world gives a recorded career; `None` when it was built without a
    /// history file, or by a version that did not record it.
    pub history_players: Option<u32>,
}

/// The marker lives beside `databases/`, never inside it: the world listing reads every file there.
fn marker_path(databases_dir: &Path) -> PathBuf {
    databases_dir
        .parent()
        .unwrap_or_else(|| Path::new("."))
        .join("fm24-install.json")
}

pub fn install_status(databases_dir: &Path) -> InstallStatus {
    let world = databases_dir.join(format!("{}.json", Config::default_config().world.id));
    let installed = world.is_file();
    let marker = std::fs::read_to_string(marker_path(databases_dir))
        .ok()
        .and_then(|text| serde_json::from_str::<serde_json::Value>(&text).ok());
    let number = |key: &str| {
        marker
            .as_ref()
            .and_then(|marker| marker[key].as_u64())
            .and_then(|value| u32::try_from(value).ok())
    };
    let revision = number("revision");
    InstallStatus {
        installed,
        revision,
        current_revision: WORLD_REVISION,
        outdated: installed && revision.is_none_or(|found| found < WORLD_REVISION),
        history_players: number("historyPlayers"),
    }
}

/// The refusal the install screen shows for a failed run: a history file problem is named, since
/// the player can fix it (extract it again, or remove it).
fn refusal_key(error: &str) -> &'static str {
    if error.starts_with(crate::history::HISTORY_ERROR_PREFIX) {
        "be.error.fm24.historyInvalid"
    } else {
        "be.error.fm24.importFailed"
    }
}

/// The recorded careers of the installed world, with what identifies each player. Empty without
/// reading the world file when its marker records none.
pub fn recorded_careers(databases_dir: &Path) -> Result<Vec<RecordedCareer>> {
    if install_status(databases_dir).history_players.unwrap_or(0) == 0 {
        return Ok(Vec::new());
    }
    #[derive(serde::Deserialize)]
    struct World {
        players: Vec<RecordedCareer>,
    }
    let path = databases_dir.join(format!("{}.json", Config::default_config().world.id));
    let file = std::fs::File::open(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    let world: World = serde_json::from_reader(std::io::BufReader::new(file))
        .map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(world
        .players
        .into_iter()
        .filter(|player| player.background.is_some())
        .collect())
}

/// Builds the world from `world_db` and installs it as `<databases_dir>/<world id>.json`.
///
/// `work_dir` receives the sidecars (id mapping, FM originals, report). The world is written beside
/// its destination and renamed into place, so a failed run never leaves a half-written world that
/// the listing would pick up; any blocking check that fails refuses the install and keeps the
/// world already there.
pub fn install_world(world_db: &Path, work_dir: &Path, databases_dir: &Path) -> Result<Installed> {
    install_world_with(&Config::default_config(), world_db, work_dir, databases_dir)
}

/// [`install_world`] under a configuration of the caller's, so a synthetic source can be installed.
pub fn install_world_with(
    cfg: &Config,
    world_db: &Path,
    work_dir: &Path,
    databases_dir: &Path,
) -> Result<Installed> {
    if !world_db.is_file() {
        return Err("be.error.fm24.worldDbMissing".to_string());
    }
    // The package directory is rebuilt by the pipeline; start clean so a previous run cannot leak in.
    let _ = std::fs::remove_dir_all(work_dir);
    let run = pipeline::run(world_db, &work_dir.join("package"), cfg)
        .map_err(|error| refusal_key(&error).to_string())?;
    let results = checks::run_checks(&run);
    if results.iter().any(|c| c.blocking && !c.ok) {
        return Err("be.error.fm24.checksFailed".to_string());
    }
    publish(&run, &results, work_dir, databases_dir)
}

/// Writes a built world and its sidecars, puts the world among `databases_dir` and records in the
/// marker beside it what was installed. `results` are the checks the run passed.
pub fn publish(
    run: &pipeline::Run,
    results: &[checks::Check],
    work_dir: &Path,
    databases_dir: &Path,
) -> Result<Installed> {
    let written = report::write_all(run, results, work_dir)
        .map_err(|_| "be.error.fm24.writeFailed".to_string())?;
    std::fs::create_dir_all(databases_dir).map_err(|_| "be.error.fm24.writeFailed".to_string())?;
    let destination = databases_dir.join(format!("{}.json", run.cfg.world.id));
    let staging = destination.with_extension("json.part");
    std::fs::copy(&written.world_path, &staging)
        .and_then(|_| std::fs::rename(&staging, &destination))
        .map_err(|_| "be.error.fm24.writeFailed".to_string())?;
    let marker = serde_json::json!({
        "revision": WORLD_REVISION,
        "sha256": written.world_sha256,
        "historyPlayers": run.history.as_ref().map(|report| report.players_applied),
    });
    std::fs::write(marker_path(databases_dir), marker.to_string())
        .map_err(|_| "be.error.fm24.writeFailed".to_string())?;
    Ok(Installed {
        world_path: destination,
        world_id: run.cfg.world.id.clone(),
        sha256: written.world_sha256,
        bytes: written.world_bytes,
        checks_total: results.len(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Given no world.db at the path, when installing, then the refusal is a translation key and
    /// the databases directory is not created.
    #[test]
    fn a_missing_source_is_refused_with_a_translation_key() {
        let dir = tempfile::tempdir().expect("temp dir");
        let databases = dir.path().join("databases");

        let result = install_world(
            &dir.path().join("nope.db"),
            &dir.path().join("work"),
            &databases,
        );

        assert_eq!(result.unwrap_err(), "be.error.fm24.worldDbMissing");
        assert!(!databases.exists());
    }

    /// Given a world installed by a version that wrote no marker (before the economy fixes)
    /// When the status is read
    /// Then it is installed but outdated, and a current marker clears that
    #[test]
    fn a_world_without_a_marker_is_outdated() {
        let dir = tempfile::tempdir().expect("temp dir");
        let databases = dir.path().join("databases");
        assert!(!install_status(&databases).installed);
        assert!(!install_status(&databases).outdated);

        std::fs::create_dir_all(&databases).unwrap();
        let id = Config::default_config().world.id;
        std::fs::write(databases.join(format!("{id}.json")), "{}").unwrap();
        let old = install_status(&databases);
        assert!(old.installed && old.outdated && old.revision.is_none());

        std::fs::write(
            marker_path(&databases),
            format!("{{\"revision\":{WORLD_REVISION}}}"),
        )
        .unwrap();
        assert!(!install_status(&databases).outdated);
        std::fs::write(marker_path(&databases), "{\"revision\":1}").unwrap();
        assert!(install_status(&databases).outdated);
    }

    /// Given a world installed under revision 6, the one before DATA2 (values, loan terms and earlier
    /// careers changed in 7),
    /// When the status is read,
    /// Then it is reported outdated and the installed file is left exactly as it was: nothing
    /// replaces a world except an explicit install.
    #[test]
    fn a_world_installed_under_revision_6_is_outdated_and_is_left_alone() {
        let dir = tempfile::tempdir().expect("temp dir");
        let databases = dir.path().join("databases");
        std::fs::create_dir_all(&databases).unwrap();
        let id = Config::default_config().world.id;
        let installed = databases.join(format!("{id}.json"));
        std::fs::write(&installed, "world of revision 6").unwrap();
        std::fs::write(marker_path(&databases), "{\"revision\":6}").unwrap();

        let status = install_status(&databases);

        assert!(status.installed && status.outdated);
        assert_eq!(
            (status.revision, status.current_revision),
            (Some(6), WORLD_REVISION)
        );
        assert_eq!(
            std::fs::read_to_string(&installed).unwrap(),
            "world of revision 6"
        );
    }

    /// Given a world installed under revision 9, which predates the European competitions
    /// When the status is read
    /// Then it is outdated although it carries a marker, and the installed file is left alone;
    ///      a marker at the current revision clears it
    #[test]
    fn a_world_installed_under_revision_9_has_no_europe_and_is_outdated() {
        let dir = tempfile::tempdir().expect("temp dir");
        let databases = dir.path().join("databases");
        std::fs::create_dir_all(&databases).unwrap();
        let id = Config::default_config().world.id;
        let installed = databases.join(format!("{id}.json"));
        std::fs::write(&installed, "world of revision 9").unwrap();
        std::fs::write(marker_path(&databases), "{\"revision\":9}").unwrap();

        let status = install_status(&databases);

        assert!(status.installed && status.outdated);
        assert_eq!(status.revision, Some(9));
        assert!(status.current_revision > 9);
        assert_eq!(
            std::fs::read_to_string(&installed).unwrap(),
            "world of revision 9"
        );
        std::fs::write(
            marker_path(&databases),
            format!("{{\"revision\":{WORLD_REVISION}}}"),
        )
        .unwrap();
        assert!(!install_status(&databases).outdated);
    }

    /// Given a world installed under revision 10, which carries no recorded careers
    /// When the status is read
    /// Then it is outdated and reports no history coverage; a current marker reports the coverage
    ///      it records
    #[test]
    fn a_world_installed_under_revision_10_is_outdated_and_the_marker_reports_history_coverage() {
        let dir = tempfile::tempdir().expect("temp dir");
        let databases = dir.path().join("databases");
        std::fs::create_dir_all(&databases).unwrap();
        let id = Config::default_config().world.id;
        std::fs::write(databases.join(format!("{id}.json")), "world of revision 10").unwrap();
        std::fs::write(marker_path(&databases), "{\"revision\":10}").unwrap();

        let old = install_status(&databases);

        assert!(old.outdated);
        assert_eq!((old.revision, old.history_players), (Some(10), None));

        std::fs::write(
            marker_path(&databases),
            format!("{{\"revision\":{WORLD_REVISION},\"historyPlayers\":0}}"),
        )
        .unwrap();
        let current = install_status(&databases);
        assert!(!current.outdated);
        assert_eq!(current.history_players, Some(0));
    }

    /// Given a run that failed on the history file, and one that failed on anything else
    /// When the install refusal is chosen
    /// Then the first names the history file and the second the import
    #[test]
    fn a_history_file_failure_has_its_own_refusal() {
        let history = format!(
            "{}built for another world.db",
            crate::history::HISTORY_ERROR_PREFIX
        );

        assert_eq!(refusal_key(&history), "be.error.fm24.historyInvalid");
        assert_eq!(refusal_key("no such table"), "be.error.fm24.importFailed");
    }

    /// Given an installed world whose marker records imported careers
    /// When its recorded careers are read
    /// Then each player who has one is returned with what identifies him, and nobody else; a
    ///      marker without careers reads nothing, and a damaged world is an error
    #[test]
    fn the_recorded_careers_of_the_installed_world_are_read_only_when_it_has_them() {
        let dir = tempfile::tempdir().expect("temp dir");
        let databases = dir.path().join("databases");
        std::fs::create_dir_all(&databases).unwrap();
        let id = Config::default_config().world.id;
        let world = databases.join(format!("{id}.json"));
        std::fs::write(
            &world,
            r#"{"name":"w","players":[
              {"id":"fm-p-1","full_name":"A","date_of_birth":"2000-01-01","ovr":80,
               "background":{"scope":"league","spells":[{"season":2024,"club_name":"C"}]}},
              {"id":"fm-p-2","full_name":"B","date_of_birth":"2001-01-01"}]}"#,
        )
        .unwrap();
        std::fs::write(
            marker_path(&databases),
            "{\"revision\":11,\"historyPlayers\":1}",
        )
        .unwrap();

        let read = recorded_careers(&databases).expect("read");

        assert_eq!(read.len(), 1);
        assert_eq!(
            (read[0].id.as_str(), read[0].full_name.as_str()),
            ("fm-p-1", "A")
        );
        assert_eq!(read[0].background.as_ref().map(|b| b.spells.len()), Some(1));

        std::fs::write(&world, "not json").unwrap();
        assert!(recorded_careers(&databases).is_err());
        std::fs::write(
            marker_path(&databases),
            "{\"revision\":11,\"historyPlayers\":null}",
        )
        .unwrap();
        assert_eq!(
            recorded_careers(&databases).expect("nothing to read"),
            vec![]
        );
    }

    /// Given a source that is not a database
    /// When installing over an existing world
    /// Then the install is refused with a translation key and the world already there is kept
    #[test]
    fn a_corrupt_source_is_refused_and_keeps_the_installed_world() {
        let dir = tempfile::tempdir().expect("temp dir");
        let databases = dir.path().join("databases");
        std::fs::create_dir_all(&databases).unwrap();
        let id = Config::default_config().world.id;
        let installed = databases.join(format!("{id}.json"));
        std::fs::write(&installed, "previous world").unwrap();
        let source = dir.path().join("world.db");
        std::fs::write(&source, "this is not sqlite").unwrap();

        let result = install_world(&source, &dir.path().join("work"), &databases);

        assert_eq!(result.unwrap_err(), "be.error.fm24.importFailed");
        assert_eq!(
            std::fs::read_to_string(&installed).unwrap(),
            "previous world"
        );
    }

    /// Given a databases folder that cannot be written
    /// When installing the real world
    /// Then the refusal is `writeFailed`, not a crash. Skipped without `APFM_WORLD_DB`.
    #[test]
    #[cfg(unix)]
    fn an_unwritable_databases_folder_is_reported() {
        use std::os::unix::fs::PermissionsExt;
        let Some(source) = std::env::var_os("APFM_WORLD_DB").map(PathBuf::from) else {
            return;
        };
        let dir = tempfile::tempdir().expect("temp dir");
        let locked = dir.path().join("locked");
        std::fs::create_dir_all(&locked).unwrap();
        std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o500)).unwrap();
        if std::fs::write(locked.join("probe"), "x").is_ok() {
            return; // running as a user the mode does not bind
        }

        let result = install_world(&source, &dir.path().join("work"), &locked.join("databases"));

        std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o700)).unwrap();
        assert_eq!(result.unwrap_err(), "be.error.fm24.writeFailed");
    }

    /// Given the player's real world.db (`APFM_WORLD_DB`), when installing twice, then the world
    /// lands in the databases folder, is the same bytes both times, and the source is untouched.
    /// Skipped (passes) when the variable is not set: the data never lives in the repository.
    #[test]
    fn installing_the_real_world_is_reproducible_and_read_only() {
        let Some(source) = std::env::var_os("APFM_WORLD_DB").map(PathBuf::from) else {
            return;
        };
        let before = std::fs::metadata(&source)
            .expect("source metadata")
            .modified()
            .expect("mtime");
        let dir = tempfile::tempdir().expect("temp dir");
        let databases = dir.path().join("databases");

        let first =
            install_world(&source, &dir.path().join("work"), &databases).expect("first install");
        let first_bytes = std::fs::read(&first.world_path).expect("world file");
        let second =
            install_world(&source, &dir.path().join("work"), &databases).expect("second install");

        assert_eq!(first.sha256, second.sha256);
        assert_eq!(
            first_bytes,
            std::fs::read(&second.world_path).expect("world file again")
        );
        assert!(!databases.join("apfm-fm24-2026.json.part").exists());
        assert_eq!(
            before,
            std::fs::metadata(&source)
                .expect("source metadata")
                .modified()
                .expect("mtime")
        );
    }
}
