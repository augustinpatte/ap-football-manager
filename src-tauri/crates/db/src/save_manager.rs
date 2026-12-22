use chrono::Utc;
use domain::stats::StatsState;
use log::info;
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Instant;

use crate::scratch_dir::ScratchDir;

use domain::player::{Player, Position};
use ofm_core::game::Game;
use ofm_core::generator;
use ofm_core::player_identity;
use ofm_core::player_rating::{
    effective_rating_for_assignment, formation_slots, reconcile_wonderkid_trait,
    refresh_player_derived, repair_stale_ratings,
};

use crate::game_database::GameDatabase;
use crate::game_persistence::{GamePersistenceReader, GamePersistenceWriter};
use crate::repositories::{league_repo, meta_repo};
use crate::save_index::{SaveEntry, compute_checksum, save_entry_metadata_from_game};
use crate::save_index_manager::{IndexDurability, SaveIndexManager};
use crate::save_load_error::SaveLoadError;

/// Manages save sessions: creating, loading, saving, deleting, and listing.
pub struct SaveManager {
    saves_dir: PathBuf,
    save_index: SaveIndexManager,
}

/// The key the UI shows when the save-manager mutex is poisoned, or the saves
/// directory cannot be created. One definition: the app crate re-exports it.
pub const SAVE_MANAGER_UNAVAILABLE_ERROR: &str = "be.error.saveManagerUnavailable";
const SAVE_DELETE_ERROR: &str = "be.error.saveDeleteFailed";

fn backend_error_with_param(key: &str, param_name: &str, param_value: &str) -> String {
    let mut message = String::with_capacity(key.len() + param_name.len() + param_value.len() + 2);
    message.push_str(key);
    message.push('?');
    message.push_str(param_name);
    message.push('=');
    message.push_str(param_value);
    message
}

fn save_not_found_error(save_id: &str) -> String {
    backend_error_with_param("be.error.saveNotFound", "saveId", save_id)
}

/// Number of `.db.snap-*` files to keep next to each save when the
/// `save-snapshots` Cargo feature is enabled. Older snapshots are pruned
/// automatically.
#[cfg(feature = "save-snapshots")]
const MAX_SNAPSHOTS_PER_SAVE: usize = 20;

/// Copy `db_path` to a date-stamped sibling before the file is overwritten,
/// then prune older snapshots so at most `MAX_SNAPSHOTS_PER_SAVE` survive.
///
/// Only compiled when the `save-snapshots` Cargo feature is on. Without it
/// this is a zero-cost no-op (the `_db_path` arg is ignored).
#[cfg(feature = "save-snapshots")]
fn snapshot_db_before_write(db_path: &Path) -> Result<(), String> {
    if !db_path.exists() {
        return Ok(());
    }
    let stamp = Utc::now().format("%Y%m%d-%H%M%S%.3f").to_string();
    let file_name = db_path
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or_else(|| "save-snapshot: invalid db filename".to_string())?;
    let snap_name = format!("{}.snap-{}", file_name, stamp);
    let snap_path = db_path.with_file_name(&snap_name);
    fs::copy(db_path, &snap_path).map_err(|err| format!("save-snapshot: copy failed: {err}"))?;
    info!(
        "[save_manager] snapshot {} -> {}",
        db_path.display(),
        snap_path.display()
    );
    prune_old_snapshots(db_path, MAX_SNAPSHOTS_PER_SAVE);
    Ok(())
}

#[cfg(not(feature = "save-snapshots"))]
fn snapshot_db_before_write(_db_path: &Path) -> Result<(), String> {
    Ok(())
}

/// Drop the oldest `.db.snap-*` siblings of `db_path` until at most `keep`
/// remain. Errors are swallowed (best-effort cleanup) — losing the prune is
/// far less bad than failing a save.
#[cfg(feature = "save-snapshots")]
fn prune_old_snapshots(db_path: &Path, keep: usize) {
    let Some(parent) = db_path.parent() else {
        return;
    };
    let Some(file_name) = db_path.file_name().and_then(|name| name.to_str()) else {
        return;
    };
    let prefix = format!("{}.snap-", file_name);

    let Ok(entries) = fs::read_dir(parent) else {
        return;
    };
    let mut snapshots: Vec<PathBuf> = entries
        .filter_map(|entry| entry.ok())
        .map(|entry| entry.path())
        .filter(|path| {
            path.file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.starts_with(&prefix))
        })
        .collect();
    // Names share a fixed prefix and end with a sortable timestamp, so
    // lexicographic order matches chronological order.
    snapshots.sort();
    while snapshots.len() > keep {
        if let Some(oldest) = snapshots.first() {
            let _ = fs::remove_file(oldest);
        }
        snapshots.remove(0);
    }
}

impl SaveManager {
    /// Initialize the SaveManager without blocking startup on a missing save index.
    pub fn init(saves_dir: &Path) -> Result<Self, String> {
        fs::create_dir_all(saves_dir).map_err(|_| SAVE_MANAGER_UNAVAILABLE_ERROR.to_string())?;
        let save_index = SaveIndexManager::init(saves_dir)?;

        Ok(Self {
            saves_dir: saves_dir.to_path_buf(),
            save_index,
        })
    }

    fn ensure_save_index_ready(&mut self) -> Result<(), String> {
        self.save_index.ensure_loaded()
    }

    /// List all save entries.
    pub fn list_saves(&self) -> &[SaveEntry] {
        self.save_index.list_saves()
    }

    /// Where a save's database file lives, or `None` if no such save is indexed.
    ///
    /// Exists so the bug-report bundler can attach the active save without rebuilding
    /// `saves_dir.join(entry.db_filename)` for itself. That join appears eight times in this file
    /// and nowhere outside it, which is the property worth keeping.
    pub fn save_db_path(&self, save_id: &str) -> Option<PathBuf> {
        self.save_index
            .list_saves()
            .iter()
            .find(|entry| entry.id == save_id)
            .map(|entry| self.saves_dir.join(&entry.db_filename))
    }

    pub fn load_saves(&mut self) -> Result<Vec<SaveEntry>, String> {
        self.ensure_save_index_ready()?;
        let mut saves = self.save_index.list_saves().to_vec();
        for save in saves.iter_mut() {
            // Entries an older build indexed carry neither the schema nor, sometimes, the club:
            // both are read from the file, passively, and remembered.
            if !save.team_name.is_empty() && save.schema_version.is_some() {
                continue;
            }

            // Read-only: a career the player has not opened is never upgraded by being listed.
            let db_path = self.saves_dir.join(&save.db_filename);
            let Ok(inspected) = GameDatabase::inspect(&db_path) else {
                continue;
            };
            let mut changed = save.schema_version != Some(inspected.schema_version);
            save.schema_version = Some(inspected.schema_version);

            let (manager_name, team_name) = if inspected.is_current() {
                match GamePersistenceReader::read_game(&inspected.db) {
                    Ok(game) => save_entry_metadata_from_game(&game),
                    Err(_) => Default::default(),
                }
            } else {
                // Older than this build: the two names live in tables every version has.
                crate::save_index::legacy_names(inspected.db.conn()).unwrap_or_default()
            };
            if !team_name.is_empty() && save.team_name.is_empty() {
                save.team_name = team_name;
                changed = true;
            }
            if save.manager_name.is_empty() && !manager_name.is_empty() {
                save.manager_name = manager_name;
                changed = true;
            }
            if !changed {
                continue;
            }

            if let Err(error) = self.save_index.update_save(save.clone()) {
                log::warn!(
                    "[save_manager] failed to persist metadata backfill for save {}: {}",
                    save.id,
                    error
                );
            }
        }

        Ok(saves)
    }

    /// Create a new save from the current in-memory Game state.
    /// Returns the save_id.
    pub fn create_save(&mut self, game: &Game, save_name: &str) -> Result<String, String> {
        self.ensure_save_index_ready()?;

        let save_id = uuid::Uuid::new_v4().to_string();
        let db_filename = format!("{}.db", save_id);
        let db_path = self.saves_dir.join(&db_filename);
        let db = GameDatabase::open(&db_path)?;
        GamePersistenceWriter::write_game(&db, game, &save_id, save_name)?;
        drop(db);

        let checksum = compute_checksum(&db_path)?;
        let now = Utc::now().to_rfc3339();
        let (manager_name, team_name) = save_entry_metadata_from_game(game);

        let entry = SaveEntry {
            schema_version: Some(crate::migrations::MIGRATION_COUNT as i64),
            id: save_id.clone(),
            name: save_name.to_string(),
            manager_name,
            team_name,
            db_filename,
            checksum,
            created_at: now.clone(),
            last_played_at: now,
        };

        if let Err(error) = self.save_index.record_new_save(entry) {
            let _ = fs::remove_file(&db_path);
            return Err(error);
        }

        Ok(save_id)
    }

    pub fn create_save_with_stats(
        &mut self,
        game: &Game,
        stats: &StatsState,
        save_name: &str,
    ) -> Result<String, String> {
        self.ensure_save_index_ready()?;

        let save_id = uuid::Uuid::new_v4().to_string();
        let db_filename = format!("{}.db", save_id);
        let db_path = self.saves_dir.join(&db_filename);
        let total_timer = Instant::now();

        let db_open_timer = Instant::now();
        let db = GameDatabase::open(&db_path)?;
        let db_open_ms = db_open_timer.elapsed().as_millis();

        let write_timer = Instant::now();
        GamePersistenceWriter::write_game_and_stats(&db, game, stats, &save_id, save_name)?;
        let write_ms = write_timer.elapsed().as_millis();
        drop(db);

        let checksum_timer = Instant::now();
        let checksum = compute_checksum(&db_path)?;
        let checksum_ms = checksum_timer.elapsed().as_millis();

        let now = Utc::now().to_rfc3339();
        let (manager_name, team_name) = save_entry_metadata_from_game(game);

        let index_timer = Instant::now();
        let entry = SaveEntry {
            schema_version: Some(crate::migrations::MIGRATION_COUNT as i64),
            id: save_id.clone(),
            name: save_name.to_string(),
            manager_name,
            team_name,
            db_filename,
            checksum,
            created_at: now.clone(),
            last_played_at: now,
        };
        if let Err(error) = self.save_index.record_new_save(entry) {
            let _ = fs::remove_file(&db_path);
            return Err(error);
        }
        let index_ms = index_timer.elapsed().as_millis();

        info!(
            "[save_manager] create_save_with_stats save_id={} db_open_ms={} write_ms={} checksum_ms={} index_ms={} total_ms={}",
            save_id,
            db_open_ms,
            write_ms,
            checksum_ms,
            index_ms,
            total_timer.elapsed().as_millis()
        );

        Ok(save_id)
    }

    /// Save the current Game state to an existing save.
    pub fn save_game(&mut self, game: &Game, save_id: &str) -> Result<(), String> {
        self.ensure_save_index_ready()?;

        let entry = self
            .save_index
            .find(save_id)
            .ok_or_else(|| save_not_found_error(save_id))?;

        let db_path = self.saves_dir.join(&entry.db_filename);
        let save_name = entry.name.clone();
        snapshot_db_before_write(&db_path)?;
        let db = GameDatabase::open(&db_path)?;
        GamePersistenceWriter::write_game(&db, game, save_id, &save_name)?;
        drop(db);

        let checksum = compute_checksum(&db_path)?;
        let now = Utc::now().to_rfc3339();
        let (manager_name, team_name) = save_entry_metadata_from_game(game);

        self.save_index.update_save(SaveEntry {
            schema_version: Some(crate::migrations::MIGRATION_COUNT as i64),
            id: save_id.to_string(),
            name: save_name,
            manager_name,
            team_name,
            db_filename: entry.db_filename.clone(),
            checksum,
            created_at: entry.created_at.clone(),
            last_played_at: now,
        })?;
        Ok(())
    }

    /// Stores a replay alongside its owning career, without touching game state.
    pub fn save_match_replay(
        &mut self,
        save_id: &str,
        competition_id: &str,
        fixture_id: &str,
        replay_json: &str,
    ) -> Result<(), String> {
        self.ensure_save_index_ready()?;
        let entry = self
            .save_index
            .find(save_id)
            .ok_or_else(|| save_not_found_error(save_id))?
            .clone();
        let db_path = self.saves_dir.join(&entry.db_filename);
        let db = GameDatabase::open(&db_path)?;
        crate::replay_repo::save(db.conn(), competition_id, fixture_id, replay_json)?;
        drop(db);
        let checksum = compute_checksum(&db_path)?;
        self.save_index.update_save(SaveEntry {
            schema_version: Some(crate::migrations::MIGRATION_COUNT as i64),
            checksum,
            last_played_at: Utc::now().to_rfc3339(),
            ..entry
        })
    }

    /// Loads the stored replay only; it never invokes the match engine.
    pub fn load_match_replay(
        &mut self,
        save_id: &str,
        competition_id: &str,
        fixture_id: &str,
    ) -> Result<Option<String>, String> {
        self.ensure_save_index_ready()?;
        let entry = self
            .save_index
            .find(save_id)
            .ok_or_else(|| save_not_found_error(save_id))?
            .clone();
        let db = GameDatabase::open(&self.saves_dir.join(entry.db_filename))?;
        crate::replay_repo::load(db.conn(), competition_id, fixture_id)
    }

    /// Which matches of the career have, or had, a stored replay; no document is read.
    pub fn list_match_replays(
        &mut self,
        save_id: &str,
    ) -> Result<Vec<crate::replay_repo::StoredReplay>, String> {
        self.ensure_save_index_ready()?;
        let entry = self
            .save_index
            .find(save_id)
            .ok_or_else(|| save_not_found_error(save_id))?;
        let db = GameDatabase::open(&self.saves_dir.join(&entry.db_filename))?;
        crate::replay_repo::list(db.conn())
    }

    pub fn save_stats_state(&mut self, stats: &StatsState, save_id: &str) -> Result<(), String> {
        self.ensure_save_index_ready()?;

        let entry = self
            .save_index
            .find(save_id)
            .ok_or_else(|| save_not_found_error(save_id))?
            .clone();

        let db_path = self.saves_dir.join(&entry.db_filename);
        snapshot_db_before_write(&db_path)?;
        let db = GameDatabase::open(&db_path)?;
        GamePersistenceWriter::write_stats_state(&db, stats)?;
        drop(db);

        let checksum = compute_checksum(&db_path)?;
        let now = Utc::now().to_rfc3339();
        self.save_index.update_save(SaveEntry {
            schema_version: Some(crate::migrations::MIGRATION_COUNT as i64),
            id: save_id.to_string(),
            name: entry.name,
            manager_name: entry.manager_name,
            team_name: entry.team_name.clone(),
            db_filename: entry.db_filename,
            checksum,
            created_at: entry.created_at,
            last_played_at: now,
        })?;

        Ok(())
    }

    pub fn save_game_with_stats(
        &mut self,
        game: &Game,
        stats: &StatsState,
        save_id: &str,
    ) -> Result<(), String> {
        self.save_game_with_stats_and_match(game, stats, save_id, None)
    }

    /// Saves the career and, in the same transaction, the interactive match in progress. `None`
    /// means no match is in progress and clears any checkpoint a previous save left behind.
    pub fn save_game_with_stats_and_match(
        &mut self,
        game: &Game,
        stats: &StatsState,
        save_id: &str,
        interactive_match: Option<&crate::interactive_match_repo::StoredMatch>,
    ) -> Result<(), String> {
        self.ensure_save_index_ready()?;

        let entry = self
            .save_index
            .find(save_id)
            .ok_or_else(|| save_not_found_error(save_id))?
            .clone();

        let db_path = self.saves_dir.join(&entry.db_filename);
        let total_timer = Instant::now();

        snapshot_db_before_write(&db_path)?;

        let db_open_timer = Instant::now();
        let db = GameDatabase::open(&db_path)?;
        let db_open_ms = db_open_timer.elapsed().as_millis();

        let write_timer = Instant::now();
        GamePersistenceWriter::write_game_stats_and_match(
            &db,
            game,
            stats,
            save_id,
            &entry.name,
            interactive_match,
        )?;
        let write_ms = write_timer.elapsed().as_millis();
        drop(db);

        let checksum_timer = Instant::now();
        let checksum = compute_checksum(&db_path)?;
        let checksum_ms = checksum_timer.elapsed().as_millis();

        let now = Utc::now().to_rfc3339();
        let (manager_name, team_name) = save_entry_metadata_from_game(game);

        let index_timer = Instant::now();
        self.save_index.update_save(SaveEntry {
            schema_version: Some(crate::migrations::MIGRATION_COUNT as i64),
            id: save_id.to_string(),
            name: entry.name,
            manager_name,
            team_name,
            db_filename: entry.db_filename,
            checksum,
            created_at: entry.created_at,
            last_played_at: now,
        })?;
        let index_ms = index_timer.elapsed().as_millis();

        info!(
            "[save_manager] save_game_with_stats save_id={} db_open_ms={} write_ms={} checksum_ms={} index_ms={} total_ms={}",
            save_id,
            db_open_ms,
            write_ms,
            checksum_ms,
            index_ms,
            total_timer.elapsed().as_millis()
        );

        Ok(())
    }

    pub fn load_stats_state(&mut self, save_id: &str) -> Result<StatsState, String> {
        self.ensure_save_index_ready()?;

        let entry = self
            .save_index
            .find(save_id)
            .ok_or_else(|| save_not_found_error(save_id))?
            .clone();

        let db_path = self.saves_dir.join(&entry.db_filename);
        let db = GameDatabase::open(&db_path)?;
        GamePersistenceReader::read_stats_state(&db)
    }

    /// Load a Game from a save database.
    /// The interactive match this career was saved in the middle of, if any. A stored match that
    /// cannot be trusted (written by another schema, or altered on disk) comes back as
    /// `Some(Err(_))`: the career itself still loads and the caller decides what to tell the player.
    pub fn load_interactive_match(
        &mut self,
        save_id: &str,
    ) -> Result<
        Option<
            Result<
                crate::interactive_match_repo::StoredMatch,
                crate::interactive_match_repo::Unreadable,
            >,
        >,
        String,
    > {
        self.ensure_save_index_ready()?;
        let entry = self
            .save_index
            .find(save_id)
            .ok_or_else(|| save_not_found_error(save_id))?
            .clone();
        let db = GameDatabase::open_save(&self.saves_dir.join(&entry.db_filename))
            .map_err(|error| error.i18n_key())?;
        crate::interactive_match_repo::load(db.conn())
    }

    pub fn load_game(&mut self, save_id: &str) -> Result<Game, String> {
        self.ensure_save_index_ready()?;

        let entry = self
            .save_index
            .find(save_id)
            .ok_or_else(|| save_not_found_error(save_id))?
            .clone();

        let db_path = self.saves_dir.join(&entry.db_filename);
        let save_name = entry.name.clone();

        // Classify load failures (corrupted vs incompatible version) so the UI
        // can explain why, rather than showing a single generic error.
        let db = GameDatabase::open_save(&db_path).map_err(|error| error.i18n_key())?;
        let mut game = GamePersistenceReader::read_game(&db)
            .map_err(|_| crate::save_load_error::SaveLoadError::MissingData.i18n_key())?;
        let mut needs_resave =
            crate::repositories::competition_repo::needs_calendar_backfill(db.conn())?;

        // Save-format gate: reject saves from a newer build whose format this
        // build can't understand, and flag older saves so the migrations below
        // are restamped at the current format on resave.
        let save_format_version = meta_repo::load_meta(db.conn())?
            .map(|meta| meta.save_format_version)
            .unwrap_or(meta_repo::CURRENT_SAVE_FORMAT_VERSION);
        if save_format_version > meta_repo::CURRENT_SAVE_FORMAT_VERSION {
            return Err(SaveLoadError::IncompatibleVersion {
                save_version: save_format_version as i64,
                supported: meta_repo::CURRENT_SAVE_FORMAT_VERSION as i64,
            }
            .i18n_key());
        }
        if save_format_version < meta_repo::CURRENT_SAVE_FORMAT_VERSION {
            info!(
                "[save_manager] upgrading save {} from format {} to {}",
                save_id,
                save_format_version,
                meta_repo::CURRENT_SAVE_FORMAT_VERSION
            );
            if save_format_version < 4 {
                let seeded = ofm_core::transfers::seed_opening_ai_loan_market(&mut game);
                info!(
                    "[save_manager] seeded {} opening AI loan listings for save {}",
                    seeded, save_id
                );
            }
            if save_format_version < 5 {
                // Adopt the inbox of a save written before the sent-ledger, or
                // the first advance re-announces everything still in it. Gated on
                // the format version rather than on the ledger being empty: a
                // career started from an existing save legitimately has an empty
                // ledger and a populated `world_history`, and seeding that would
                // suppress every World Cup the *previous* career had seen.
                ofm_core::inbox::seed_ledger_from_save(&mut game);
            }
            if save_format_version < 7 {
                // A save from before games had a seed. Derived from the save's own
                // id rather than drawn, so the same old save is the same game
                // every time it is opened; the resave below keeps it from then on.
                game.seed = ofm_core::seed::seed_for_unseeded_save(save_id);
            }
            if save_format_version < 8 {
                // A career already in progress keeps the World Cup draws it was promised; only
                // a new game is drawn from its seed.
                game.legacy_world_cup_draw = true;
            }
            needs_resave = true;
        }
        // Retirees used to stay on the roster flagged retired (saves below format 9). Whatever the
        // version, one found there is archived, so the roster only ever holds people who play;
        // the resave deletes the old active rows.
        if ofm_core::retirees::archive_legacy_retirees(&mut game) > 0 {
            needs_resave = true;
        }
        // A career from an imported world that did not yet mark its players as real gave them an
        // invented past. Not gated on the save format: it is idempotent, and the retired players
        // it touches are never rewritten on disk, so it applies again at every load.
        let invented = ofm_core::imported_careers::remove_invented_histories(&mut game);
        if invented != Default::default() {
            info!(
                "[save_manager] removed invented history of real players in save {save_id}: {invented:?}"
            );
        }
        needs_resave |= invented.changes_save();
        // Which records of the past were played and which made up: written from facts, idempotent,
        // and read by presentation only. A save that gained origins is rewritten with them.
        let classified = ofm_core::record_origins::classify_loaded_career(&mut game);
        needs_resave |= classified.0 > 0;
        let manager_count_before = game.managers.len();
        let assigned_manager_count_before = game
            .teams
            .iter()
            .filter(|team| team.manager_id.is_some())
            .count();

        ofm_core::ai_hiring::seed_ai_managers(&mut game);
        if game.managers.len() != manager_count_before
            || game
                .teams
                .iter()
                .filter(|team| team.manager_id.is_some())
                .count()
                != assigned_manager_count_before
        {
            needs_resave = true;
        }

        // Only a save from before format 9 can still hold a mirrored pair the old builds would
        // have repaired on write. From format 9 on the eleven is whatever the manager saved, so an
        // inverted full-back or winger is never reordered behind their back.
        if save_format_version < FIRST_FORMAT_WITHOUT_XI_SIDE_REPAIR
            && canonicalize_game_starting_xi_ids(&mut game)
        {
            needs_resave = true;
        }

        if player_identity::upgrade_game_player_identities(&mut game) {
            needs_resave = true;
        }

        if repair_stale_player_ratings(&mut game, save_id) {
            needs_resave = true;
        }

        if ofm_core::football_identity::upgrade_game_football_identities(&mut game) {
            needs_resave = true;
        }

        if ofm_core::finances::backfill_opening_balances(&mut game) {
            needs_resave = true;
        }

        if save_format_version < 6 && ofm_core::finances::apply_weekly_unit_runway_floor(&mut game)
        {
            needs_resave = true;
        }

        // Backfill OVR/potential for players from older saves that don't have them yet.
        // Ages are reckoned on the game clock's date.
        let today = game.clock.current_date.date_naive();
        let backfill_count = game.players.iter().filter(|p| p.ovr == 0).count();
        if backfill_count > 0 {
            for player in game.players.iter_mut() {
                if player.ovr == 0 {
                    refresh_player_derived(player, today);
                }
            }
            info!(
                "[save_manager] backfilled OVR/potential for {} players in save {}",
                backfill_count, save_id
            );
            needs_resave = true;
        }

        // A career saved before values were revalued has no basis for any player. Each is anchored
        // to the value, rating, ceiling and age stored right now (after the rating backfill above,
        // so the anchor reads a real rating): nothing is repriced, and only genuine development
        // after this load moves a value.
        let anchored = ofm_core::revaluation::anchor_missing_bases(&mut game, today);
        if anchored > 0 {
            info!(
                "[save_manager] anchored the value basis of {} players in save {}",
                anchored, save_id
            );
            needs_resave = true;
        }

        // The wonderkid tag is a rule, not a stored fact: apply the current rule to every player,
        // so a save written under an older one is judged by this one.
        let retagged = game
            .players
            .iter_mut()
            .map(|player| reconcile_wonderkid_trait(player, today))
            .filter(|changed| *changed)
            .count();
        if retagged > 0 {
            info!(
                "[save_manager] re-judged the wonderkid tag for {} players in save {}",
                retagged, save_id
            );
            needs_resave = true;
        }

        if generator::repair_opening_youth_academies(&mut game) {
            info!(
                "[save_manager] backfilled opening youth academy players for save {}",
                save_id
            );
            needs_resave = true;
        }

        // A career saved while the assistant had an exchange in hand opens in a build that does not
        // run one: the plan, the assistant's listing for it and its request in the inbox are taken
        // out here, so the file is clean too and not only the first day played from it.
        if ofm_core::staff_system::delegation::retire_switched_off_exchange(&mut game) {
            info!("[save_manager] retired a switched-off exchange left in save {save_id}");
            needs_resave = true;
        }

        // A save written before the squad floor was enforced can open with
        // clubs already short of it. Before the stranded-fixture repair below:
        // that one scores fixtures from the squads, so it reads them repaired.
        if ofm_core::squad_floor::repair_squads_on_load(&mut game) {
            info!("[save_manager] brought short squads up to the floor in save {save_id}");
            needs_resave = true;
        }

        // LAST of the data backfills, and that ordering is load-bearing. The repair resolves a
        // stranded fixture from club strength, which is the average stored `ovr` of the best XI — so
        // running it before the OVR backfill above scores a pre-OVR save's clubs at zero, and the
        // resave makes those results permanent. Every rating the scoreline reads must already be
        // there, the youth academies included.
        //
        // Unconditional, not gated on the save format: "no fixture stays Scheduled in the past" is
        // an invariant, not a one-time migration, so this also heals a future regression of the
        // class #608 was. Idempotent, so a load that finds nothing does not resave.
        let repaired_fixtures = ofm_core::catchup::repair_stranded_fixtures(&mut game);
        if repaired_fixtures > 0 {
            info!(
                "[save_manager] repaired {} fixture(s) left scheduled in the past for save {}",
                repaired_fixtures, save_id
            );
            needs_resave = true;
        }

        // The calendar rules (rest between matches, international windows) are checked against a
        // loaded save on the first day played from it, not here: moving a match is progress
        // through time, and a load must hand back, and leave on disk, the state that was saved.
        // After the stranded fixtures are resolved above, so what remains unplayed is the
        // calendar from here on. See `Game::calendar_repair_pending`.
        game.calendar_repair_pending = true;

        if league_repo::needs_cleanup(
            db.conn(),
            game.league.as_ref().map(|league| league.id.as_str()),
        )? {
            needs_resave = true;
        }

        drop(db);

        if needs_resave {
            snapshot_db_before_write(&db_path)?;
            let db = GameDatabase::open(&db_path)?;
            GamePersistenceWriter::write_game(&db, &game, save_id, &save_name)?;
            game.cash_journal_dirty_ids.clear();
            drop(db);

            let checksum = compute_checksum(&db_path)?;
            let now = Utc::now().to_rfc3339();
            let (manager_name, team_name) = save_entry_metadata_from_game(&game);

            self.save_index.update_save(SaveEntry {
                schema_version: Some(crate::migrations::MIGRATION_COUNT as i64),
                id: save_id.to_string(),
                name: save_name,
                manager_name,
                team_name,
                db_filename: entry.db_filename.clone(),
                checksum,
                created_at: entry.created_at.clone(),
                last_played_at: now,
            })?;
        }

        Ok(game)
    }

    /// Recovery copies of every career, newest first, read without upgrading anything.
    pub fn list_backups(&self) -> Vec<crate::save_backups::BackupInfo> {
        crate::save_backups::list_backups(&self.saves_dir)
    }

    /// Makes a recovery copy of the career as its file holds it (the last save, not unsaved play).
    pub fn create_backup(
        &mut self,
        save_id: &str,
    ) -> Result<crate::save_backups::BackupInfo, String> {
        self.ensure_save_index_ready()?;
        let source = self
            .save_db_path(save_id)
            .ok_or_else(|| save_not_found_error(save_id))?;
        crate::save_backups::create_backup(&self.saves_dir, save_id, &source)
    }

    /// A new, independent career that is exactly `source_save_id` as its file holds it, under
    /// `name`. The original is read, never written.
    pub fn duplicate_save(
        &mut self,
        source_save_id: &str,
        name: &str,
    ) -> Result<SaveEntry, String> {
        self.ensure_save_index_ready()?;
        let source = self
            .save_db_path(source_save_id)
            .ok_or_else(|| save_not_found_error(source_save_id))?;
        self.install_snapshot_as_new_career(&source, name)
    }

    /// Restores a recovery copy as a new career, leaving the current one (and the copy) as they are:
    /// nothing is overwritten, so a mistaken restore costs one extra save the player can delete.
    pub fn restore_backup(&mut self, backup_id: &str, name: &str) -> Result<SaveEntry, String> {
        self.ensure_save_index_ready()?;
        // The id is a path under the saves folder as the listing gave it; anything that leaves the
        // folder, or is not a listed copy, is not a backup.
        let listed = crate::save_backups::find_backup(&self.saves_dir, backup_id)
            .ok_or_else(|| crate::save_backups::BACKUP_NOT_FOUND.to_string())?;
        if !listed.usable {
            return Err(crate::save_backups::BACKUP_UNUSABLE.to_string());
        }
        self.install_snapshot_as_new_career(&self.saves_dir.join(&listed.id), name)
    }

    fn install_snapshot_as_new_career(
        &mut self,
        source: &Path,
        name: &str,
    ) -> Result<SaveEntry, String> {
        let new_id = uuid::Uuid::new_v4().to_string();
        let new_path = self.saves_dir.join(format!("{new_id}.db"));
        // Given its own identity before it takes its name (see `snapshot_as_new_career`).
        crate::save_backups::snapshot_as_new_career(source, &new_path, &new_id, name)?;
        let entry = match crate::save_index::validate_db_file(&new_path) {
            Ok(entry) => entry,
            Err(reason) => {
                log::error!("[save_manager] cannot publish a copy of {source:?}: {reason}");
                let _ = fs::remove_file(&new_path);
                return Err(crate::save_backups::BACKUP_FAILED.to_string());
            }
        };
        if let Err(error) = self.save_index.record_new_save(entry.clone()) {
            let _ = fs::remove_file(&new_path);
            return Err(error);
        }
        Ok(entry)
    }

    /// Delete a save (removes DB file and index entry).
    pub fn delete_save(&mut self, save_id: &str) -> Result<bool, String> {
        self.ensure_save_index_ready()?;

        let entry = match self.save_index.find(save_id) {
            Some(e) => e.clone(),
            None => return Ok(false),
        };

        // The index goes first. Removing the file first meant a failed index write reported a
        // failure while the durable index still listed a career whose only database was gone.
        let (_, durability) = self.save_index.remove_save(save_id)?;

        let db_path = self.saves_dir.join(&entry.db_filename);
        if durability == IndexDurability::Unconfirmed {
            // A power cut could still bring the old index back, listing this file. Keeping it
            // costs some disk; deleting it could cost the only copy of a career.
            log::warn!(
                "[save_manager] kept {db_path:?}: its removal from the index is not confirmed durable"
            );
            return Ok(true);
        }
        if db_path.exists() && fs::remove_file(&db_path).is_err() {
            // The file is still there, so the career must still be listed for a retry to work.
            if let Err(error) = self.save_index.record_new_save(entry) {
                log::warn!(
                    "[save_manager] could not relist {save_id} after a failed delete: {error}"
                );
            }
            return Err(SAVE_DELETE_ERROR.to_string());
        }
        Ok(true)
    }

    /// [`Self::load_game`] on a throwaway copy of the career's file: opening for play upgrades and
    /// repairs what it opens (and rewrites it), and a new game begun *from* a career must not do
    /// that to the career it only borrows its world from. The copy, and the backups its upgrade
    /// makes, live in a scratch folder that is removed afterwards.
    fn load_game_from_a_copy(&mut self, save_id: &str) -> Result<Game, String> {
        self.ensure_save_index_ready()?;
        let entry = self
            .save_index
            .find(save_id)
            .ok_or_else(|| save_not_found_error(save_id))?
            .clone();
        let source = self.saves_dir.join(&entry.db_filename);
        // Read-only look first, so a save that is from a newer build or damaged is refused with
        // its own reason (as opening it for play would), not as "not found" by the scratch index.
        GameDatabase::inspect(&source).map_err(|error| error.i18n_key())?;
        let scratch = ScratchDir::new()?;
        // With its journal: a career interrupted by a crash is the committed state only together
        // with the journal that SQLite rolls back, and that happens in the copy, never the source.
        crate::scratch_dir::copy_with_sidecars(&source, scratch.path()).map_err(|error| {
            log::error!("[save_manager] cannot copy save {save_id} to read it: {error}");
            SaveLoadError::Unknown.i18n_key()
        })?;
        SaveManager::init(scratch.path())?.load_game(save_id)
    }

    /// Create a new game by loading an existing save, stripping session data,
    /// and resetting the clock. Returns the loaded Game with clean session state.
    /// This does NOT create a new save — the caller should use `create_save` afterwards.
    /// The source file is never modified: the game is read from a copy.
    ///
    /// The custom tactics library is kept (maintainer ruling on #883): it is the manager's own
    /// toolkit, not something the old career was told.
    pub fn new_game_from_save(&mut self, source_save_id: &str) -> Result<Game, String> {
        let mut game = self.load_game_from_a_copy(source_save_id)?;

        // Strip session-specific data
        game.messages.clear();
        // The archive is inbox history too: a new career must not show the old career's mail.
        game.archived_messages.clear();
        // The sent-ledger records what *this career* has been told, so it is
        // session state like the inbox it guards. Carried over, the new career
        // would silently never receive anything the old one already saw — its
        // board objectives briefing, its season summaries, a World Cup result in
        // a year the previous save had reached.
        game.emitted_events.clear();
        game.news.clear();
        game.scouting_assignments.clear();
        game.youth_scouting_assignments.clear();
        game.scouted_players.clear();
        game.scouting_dossier = Default::default();
        game.board_objectives.clear();

        // The job-offer clock is the old career's session: a load used to restart it, but it is
        // saved now (v069), so a new career must not receive its first offer on the old schedule.
        game.days_since_last_job_offer = None;
        // A new career is a new game: its World Cups are drawn from its own seed, whatever the
        // save it began from did.
        game.legacy_world_cup_draw = false;
        // It keeps the save's tactics library and owns no browser one, so the old browser library
        // is never copied into it.
        game.legacy_tactics_imported = true;

        // Reset clock to start date
        game.clock.current_date = game.clock.start_date;

        // Reset manager
        game.manager.satisfaction = 100;
        game.manager.fan_approval = 50;
        game.manager.career_stats = domain::manager::ManagerCareerStats {
            origin: domain::record_origin::RecordOrigin::Recorded,
            ..Default::default()
        };
        game.manager.career_history.clear();
        game.sync_user_manager_record();

        // Reset team season data
        for team in &mut game.teams {
            team.form.clear();
            team.season_income = 0;
            team.season_expenses = 0;
        }

        // Reset player stats
        for player in &mut game.players {
            player.stats = Default::default();
            player.transfer_listed = false;
            player.loan_listed = false;
            player.transfer_offers.clear();
            player.loan_offers.clear();
            if let Some(loan) = player.active_loan.take() {
                for team in &mut game.teams {
                    team.remove_player_references(&player.id);
                }
                player.team_id = Some(loan.parent_team_id);
                // A parent that gave up the place held for his return has none for him now: he comes
                // home under contract and off its senior list, never as a 31st senior.
                if !loan.return_place_held && player.squad_role == domain::player::SquadRole::Senior
                {
                    player.squad_role = domain::player::SquadRole::Unregistered;
                }
            }
        }
        ofm_core::transfers::seed_opening_ai_loan_market(&mut game);

        // Clear league (will be regenerated)
        game.league = None;
        Ok(game)
    }
}

/// Saves below this format may carry a mirrored side pair that was never repaired. Fixed at 9 on
/// purpose, not tied to `CURRENT_SAVE_FORMAT_VERSION`: later formats must not gain the repair.
const FIRST_FORMAT_WITHOUT_XI_SIDE_REPAIR: u32 = 9;

/// Puts mirrored side pairs (LB/RB, LWB/RWB, LM/RM, LW/RW) the right way round when that raises
/// fit. A repair for legacy data, never applied to a current save the manager has edited.
pub(crate) fn canonicalize_game_starting_xi_ids(game: &mut Game) -> bool {
    let players_by_id: HashMap<String, Player> = game
        .players
        .iter()
        .cloned()
        .map(|player| (player.id.clone(), player))
        .collect();
    let mut changed = false;

    for team in &mut game.teams {
        changed |= canonicalize_team_starting_xi_ids(team, &players_by_id);
    }

    changed
}

fn canonicalize_team_starting_xi_ids(
    team: &mut domain::team::Team,
    players_by_id: &HashMap<String, Player>,
) -> bool {
    let row_lengths = formation_row_lengths(&team.formation);
    let slots = formation_slots(&team.formation);
    let mut row_start_index = 0;
    let mut changed = false;

    for row_length in row_lengths {
        if row_length < 2 {
            row_start_index += row_length;
            continue;
        }

        let left_index = row_start_index;
        let right_index = row_start_index + row_length - 1;
        let left_slot = slots.get(left_index);
        let right_slot = slots.get(right_index);

        row_start_index += row_length;

        let (Some(left_slot), Some(right_slot)) = (left_slot, right_slot) else {
            continue;
        };

        if !is_mirrored_side_pair(left_slot, right_slot) {
            continue;
        }

        let left_player = team
            .starting_xi_ids
            .get(left_index)
            .and_then(|id| players_by_id.get(id));
        let right_player = team
            .starting_xi_ids
            .get(right_index)
            .and_then(|id| players_by_id.get(id));

        let (Some(left_player), Some(right_player)) = (left_player, right_player) else {
            continue;
        };

        let current_fit = effective_rating_for_assignment(left_player, left_slot)
            + effective_rating_for_assignment(right_player, right_slot);
        let swapped_fit = effective_rating_for_assignment(left_player, right_slot)
            + effective_rating_for_assignment(right_player, left_slot);

        if swapped_fit > current_fit {
            team.starting_xi_ids.swap(left_index, right_index);
            changed = true;
        }
    }

    changed
}

fn formation_row_lengths(formation: &str) -> Vec<usize> {
    let parts: Vec<usize> = formation
        .split('-')
        .filter_map(|part| part.parse::<usize>().ok())
        .collect();

    match parts.as_slice() {
        [defenders, midfielders, forwards] => vec![1, *defenders, *midfielders, *forwards],
        [defenders, deep_midfielders, attacking_midfielders, forwards] => {
            vec![
                1,
                *defenders,
                *deep_midfielders,
                *attacking_midfielders,
                *forwards,
            ]
        }
        _ => formation_row_lengths("4-4-2"),
    }
}

fn is_mirrored_side_pair(left_position: &Position, right_position: &Position) -> bool {
    matches!(
        (left_position, right_position),
        (Position::LeftBack, Position::RightBack)
            | (Position::LeftWingBack, Position::RightWingBack)
            | (Position::LeftMidfielder, Position::RightMidfielder)
            | (Position::LeftWinger, Position::RightWinger)
    )
}

/// A save written before D6 can hold a granular position beside the rating of the coarse group the
/// player was generated as. Unconditional and idempotent, like the stranded-fixture repair: it
/// touches only a rating the audit calls corrupt, and a repaired save has none. `true` when
/// anything changed, so the caller writes the repair back.
fn repair_stale_player_ratings(game: &mut Game, save_id: &str) -> bool {
    let on = game.clock.current_date.date_naive();
    let repaired = repair_stale_ratings(&mut game.players, on);
    if repaired > 0 {
        info!("[save_manager] re-derived the stale rating of {repaired} players in save {save_id}");
    }
    repaired > 0
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::repositories::competition_repo;
    use chrono::TimeZone;
    use domain::league::{Fixture, FixtureCompetition, FixtureStatus, League, StandingEntry};
    use domain::player::{Footedness, Player, PlayerAttributes, Position, SquadRole};
    use domain::staff::{StaffAttributes, StaffRole};
    use domain::stats::{PlayerMatchStatsRecord, StatsState, TeamMatchStatsRecord};
    use domain::team::Team;
    use ofm_core::clock::GameClock;
    use ofm_core::game::{
        BoardObjective, ObjectiveType, ScoutingAssignment, YouthScoutingAssignment,
    };
    use rusqlite::params;

    fn db_file_count(dir: &std::path::Path) -> usize {
        fs::read_dir(dir)
            .unwrap()
            .filter_map(Result::ok)
            .filter(|entry| entry.path().extension().and_then(|ext| ext.to_str()) == Some("db"))
            .count()
    }

    #[test]
    fn save_db_path_points_at_the_file_for_that_save() {
        // The bug-report bundler attaches whatever this returns, so resolving to the wrong save
        // would attach a career the player did not choose.
        let dir = tempfile::tempdir().unwrap();
        let mut sm = SaveManager::init(dir.path()).unwrap();
        let save_id = sm.create_save(&sample_game(), "Career").unwrap();

        let path = sm.save_db_path(&save_id).expect("a path for a known save");

        assert_eq!(path.parent(), Some(dir.path()));
        assert!(path.exists(), "{path:?}");
        assert_eq!(path.extension().and_then(|e| e.to_str()), Some("db"));
    }

    #[test]
    fn save_db_path_is_none_for_an_id_that_is_not_indexed() {
        // A stale id must resolve to nothing rather than to some other save's file.
        let dir = tempfile::tempdir().unwrap();
        let mut sm = SaveManager::init(dir.path()).unwrap();
        sm.create_save(&sample_game(), "Career").unwrap();

        assert!(sm.save_db_path("not-a-real-save-id").is_none());
    }

    #[test]
    fn save_db_path_distinguishes_two_saves() {
        let dir = tempfile::tempdir().unwrap();
        let mut sm = SaveManager::init(dir.path()).unwrap();
        let first = sm.create_save(&sample_game(), "First").unwrap();
        let second = sm.create_save(&sample_game(), "Second").unwrap();

        assert_ne!(
            sm.save_db_path(&first).unwrap(),
            sm.save_db_path(&second).unwrap()
        );
    }

    fn sample_game() -> Game {
        let start = Utc.with_ymd_and_hms(2026, 7, 1, 0, 0, 0).unwrap();
        let mut clock = GameClock::new(start);
        clock.current_date = Utc.with_ymd_and_hms(2026, 8, 15, 0, 0, 0).unwrap();

        let mut manager = domain::manager::Manager::new(
            "mgr-user".to_string(),
            "John".to_string(),
            "Smith".to_string(),
            "1990-01-15".to_string(),
            "British".to_string(),
        );
        manager.hire("team-001".to_string());

        let team = Team::new(
            "team-001".to_string(),
            "London FC".to_string(),
            "LFC".to_string(),
            "GB".to_string(),
            "London".to_string(),
            "London Stadium".to_string(),
            50000,
        );

        let player = domain::player::Player::new(
            "p-001".to_string(),
            "J. Doe".to_string(),
            "John Doe".to_string(),
            "2000-01-01".to_string(),
            "GB".to_string(),
            Position::Midfielder,
            PlayerAttributes {
                pace: 70,
                stamina: 75,
                strength: 65,
                agility: 72,
                passing: 80,
                shooting: 60,
                tackling: 55,
                dribbling: 68,
                defending: 50,
                positioning: 65,
                vision: 78,
                decisions: 70,
                composure: 60,
                aggression: 55,
                teamwork: 80,
                leadership: 45,
                handling: 20,
                reflexes: 25,
                aerial: 40,
            },
        );

        let staff = domain::staff::Staff::new(
            "staff-001".to_string(),
            "Alice".to_string(),
            "Coach".to_string(),
            "1980-05-10".to_string(),
            StaffRole::Coach,
            StaffAttributes {
                coaching: 75,
                judging_ability: 60,
                judging_potential: 55,
                physiotherapy: 40,
            },
        );

        Game::new(
            clock,
            manager,
            vec![team],
            vec![player],
            vec![staff],
            vec![],
        )
    }

    /// Given a career whose clubs were saved in one order
    /// When it is saved unchanged, and then with one club gone and the others in another order
    /// Then the first save writes no club, player, staff or competition row, and a fresh reading of
    ///   the second gives exactly the clubs in memory, in their order.
    #[test]
    fn a_save_writes_only_what_changed_and_reads_back_in_order() {
        let mut game = sample_game_with_league();
        game.staff = sample_game().staff;
        let mut third = game.teams[0].clone();
        third.id = "team-003".to_string();
        game.teams.push(third);
        let db = GameDatabase::open_in_memory().unwrap();
        let rows = |table: &str| -> Vec<(i64, String)> {
            db.conn()
                .prepare(&format!("SELECT rowid, id FROM {table} ORDER BY rowid"))
                .unwrap()
                .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))
                .unwrap()
                .collect::<Result<_, _>>()
                .unwrap()
        };
        let write = |game: &Game| GamePersistenceWriter::write_game(&db, game, "s", "S").unwrap();
        write(&game);
        // A row that is updated fires the trigger; one left alone does not.
        for table in ["teams", "players", "staff", "competitions"] {
            db.conn()
                .execute_batch(&format!(
                    "CREATE TEMP TRIGGER touched_{table} BEFORE UPDATE ON {table}
                     BEGIN SELECT RAISE(ABORT, 'rewritten'); END;"
                ))
                .unwrap();
        }
        let all = || ["teams", "players", "staff", "competitions"].map(rows);
        let before = all();
        write(&game);
        assert_eq!(all(), before);
        db.conn()
            .execute_batch("DROP TRIGGER touched_teams;")
            .unwrap();

        game.teams.remove(1);
        game.teams.reverse();
        write(&game);
        let read = crate::game_persistence::GamePersistenceReader::read_game(&db).unwrap();
        let ids = |game: &Game| game.teams.iter().map(|t| t.id.clone()).collect::<Vec<_>>();
        assert_eq!(ids(&read), ids(&game));
    }

    fn sample_game_with_league() -> Game {
        let start = Utc.with_ymd_and_hms(2026, 7, 1, 0, 0, 0).unwrap();
        let clock = GameClock::new(start);
        let mut manager = domain::manager::Manager::new(
            "mgr-user".to_string(),
            "John".to_string(),
            "Smith".to_string(),
            "1990-01-15".to_string(),
            "British".to_string(),
        );
        manager.hire("team-001".to_string());

        let team_one = Team::new(
            "team-001".to_string(),
            "London FC".to_string(),
            "LFC".to_string(),
            "GB".to_string(),
            "London".to_string(),
            "London Stadium".to_string(),
            50000,
        );
        let team_two = Team::new(
            "team-002".to_string(),
            "Rivals FC".to_string(),
            "RFC".to_string(),
            "GB".to_string(),
            "Manchester".to_string(),
            "Rivals Stadium".to_string(),
            42000,
        );

        let league = League {
            id: "league-current".to_string(),
            name: "Premier Division".to_string(),
            season: 2027,
            fixtures: vec![Fixture {
                id: "fix-current".to_string(),
                matchday: 1,
                date: "2027-08-15".to_string(),
                home_team_id: "team-001".to_string(),
                away_team_id: "team-002".to_string(),
                competition: FixtureCompetition::League,
                status: FixtureStatus::Scheduled,
                result: None,
                ..Default::default()
            }],
            standings: vec![
                StandingEntry::new("team-001".to_string()),
                StandingEntry::new("team-002".to_string()),
            ],
            transfer_log: vec![],
            transfer_rumours: vec![],
            ..Default::default()
        };

        let mut game = Game::new(
            clock,
            manager,
            vec![team_one, team_two],
            vec![],
            vec![],
            vec![],
        );
        game.league = Some(league);
        game
    }

    fn sample_game_with_ai_loan_candidates() -> Game {
        let mut game = sample_game();
        game.players[0].team_id = Some("team-001".to_string());
        game.players[0].stage_contract_end(Some("2028-06-30".to_string()));
        game.teams.push(Team::new(
            "team-002".to_string(),
            "Rivals FC".to_string(),
            "RFC".to_string(),
            "GB".to_string(),
            "Manchester".to_string(),
            "Rivals Stadium".to_string(),
            42000,
        ));

        for (id, date_of_birth) in [
            ("ai-loan-1", "2007-01-01"),
            ("ai-loan-2", "2006-01-01"),
            ("ai-loan-3", "2005-01-01"),
        ] {
            let mut player = make_opening_repair_player(id, Position::Midfielder, date_of_birth);
            player.team_id = Some("team-002".to_string());
            player.stage_contract_end(Some("2028-06-30".to_string()));
            game.players.push(player);
        }

        game
    }

    fn sample_stats_state() -> StatsState {
        StatsState {
            player_matches: vec![PlayerMatchStatsRecord {
                fixture_id: "fix-current".to_string(),
                season: 2027,
                matchday: 1,
                date: "2027-08-15".to_string(),
                competition: FixtureCompetition::League,
                competition_id: String::new(),
                player_id: "p-001".to_string(),
                team_id: "team-001".to_string(),
                opponent_team_id: "team-002".to_string(),
                home_team_id: "team-001".to_string(),
                away_team_id: "team-002".to_string(),
                home_goals: 2,
                away_goals: 1,
                minutes_played: 90,
                goals: 1,
                assists: 1,
                shots: 4,
                shots_on_target: 2,
                passes_completed: 38,
                passes_attempted: 44,
                tackles_won: 3,
                interceptions: 2,
                fouls_committed: 1,
                yellow_cards: 0,
                red_cards: 0,
                rating: 7.8,
            }],
            team_matches: vec![TeamMatchStatsRecord {
                coverage: Default::default(),
                fixture_id: "fix-current".to_string(),
                season: 2027,
                matchday: 1,
                date: "2027-08-15".to_string(),
                competition: FixtureCompetition::League,
                competition_id: String::new(),
                team_id: "team-001".to_string(),
                opponent_team_id: "team-002".to_string(),
                home_team_id: "team-001".to_string(),
                away_team_id: "team-002".to_string(),
                goals_for: 2,
                goals_against: 1,
                possession_pct: 54,
                shots: 12,
                shots_on_target: 6,
                passes_completed: 410,
                passes_attempted: 470,
                tackles_won: 15,
                interceptions: 9,
                fouls_committed: 11,
                yellow_cards: 2,
                red_cards: 0,
            }],
            ..StatsState::default()
        }
    }

    fn make_lineup_player(id: &str, position: Position, footedness: Footedness) -> Player {
        let mut player = Player::new(
            id.to_string(),
            id.to_uppercase(),
            format!("Player {}", id),
            "2000-01-01".to_string(),
            "GB".to_string(),
            position.clone(),
            PlayerAttributes {
                pace: 70,
                stamina: 70,
                strength: 70,
                agility: 70,
                passing: 70,
                shooting: 70,
                tackling: 70,
                dribbling: 70,
                defending: 70,
                positioning: 70,
                vision: 70,
                decisions: 70,
                composure: 70,
                aggression: 70,
                teamwork: 70,
                leadership: 70,
                handling: 20,
                reflexes: 20,
                aerial: 70,
            },
        );
        player.natural_position = position;
        player.footedness = footedness;
        player.weak_foot = 1;
        player.team_id = Some("team-001".to_string());
        player
    }

    /// A 4-3-3 whose left and right wingers each play naturally on their own flank; tests put
    /// them on the opposite flank on purpose.
    fn sample_game_with_inverted_wingers() -> Game {
        let mut game = sample_game_with_side_specific_starting_xi(false);
        game.teams[0].formation = "4-3-3".to_string();
        game.players = vec![
            make_lineup_player("gk", Position::Goalkeeper, Footedness::Right),
            make_lineup_player("lb", Position::LeftBack, Footedness::Left),
            make_lineup_player("cb1", Position::CenterBack, Footedness::Right),
            make_lineup_player("cb2", Position::CenterBack, Footedness::Right),
            make_lineup_player("rb", Position::RightBack, Footedness::Right),
            make_lineup_player("cm1", Position::CentralMidfielder, Footedness::Right),
            make_lineup_player("cm2", Position::CentralMidfielder, Footedness::Right),
            make_lineup_player("cm3", Position::CentralMidfielder, Footedness::Right),
            make_lineup_player("lw", Position::LeftWinger, Footedness::Left),
            make_lineup_player("st1", Position::Striker, Footedness::Right),
            make_lineup_player("rw", Position::RightWinger, Footedness::Right),
        ];
        game
    }

    fn sample_game_with_side_specific_starting_xi(mirrored: bool) -> Game {
        let start = Utc.with_ymd_and_hms(2026, 7, 1, 0, 0, 0).unwrap();
        let clock = GameClock::new(start);
        let mut manager = domain::manager::Manager::new(
            "mgr-user".to_string(),
            "John".to_string(),
            "Smith".to_string(),
            "1990-01-15".to_string(),
            "British".to_string(),
        );
        manager.hire("team-001".to_string());

        let mut team = Team::new(
            "team-001".to_string(),
            "London FC".to_string(),
            "LFC".to_string(),
            "GB".to_string(),
            "London".to_string(),
            "London Stadium".to_string(),
            50000,
        );
        team.formation = "4-4-2".to_string();
        team.starting_xi_ids = if mirrored {
            vec![
                "gk", "rb", "cb1", "cb2", "lb", "rm", "cm1", "cm2", "lm", "st1", "st2",
            ]
        } else {
            vec![
                "gk", "lb", "cb1", "cb2", "rb", "lm", "cm1", "cm2", "rm", "st1", "st2",
            ]
        }
        .into_iter()
        .map(str::to_string)
        .collect();

        let players = vec![
            make_lineup_player("gk", Position::Goalkeeper, Footedness::Right),
            make_lineup_player("lb", Position::LeftBack, Footedness::Left),
            make_lineup_player("cb1", Position::CenterBack, Footedness::Right),
            make_lineup_player("cb2", Position::CenterBack, Footedness::Right),
            make_lineup_player("rb", Position::RightBack, Footedness::Right),
            make_lineup_player("lm", Position::LeftMidfielder, Footedness::Left),
            make_lineup_player("cm1", Position::CentralMidfielder, Footedness::Right),
            make_lineup_player("cm2", Position::CentralMidfielder, Footedness::Right),
            make_lineup_player("rm", Position::RightMidfielder, Footedness::Right),
            make_lineup_player("st1", Position::Striker, Footedness::Right),
            make_lineup_player("st2", Position::Striker, Footedness::Right),
        ];

        Game::new(clock, manager, vec![team], players, vec![], vec![])
    }

    fn make_opening_repair_player(id: &str, position: Position, date_of_birth: &str) -> Player {
        let mut player = Player::new(
            id.to_string(),
            id.to_uppercase(),
            format!("Player {}", id),
            date_of_birth.to_string(),
            "GB".to_string(),
            position,
            PlayerAttributes {
                pace: 70,
                stamina: 70,
                strength: 70,
                agility: 70,
                passing: 70,
                shooting: 70,
                tackling: 70,
                dribbling: 70,
                defending: 70,
                positioning: 70,
                vision: 70,
                decisions: 70,
                composure: 70,
                aggression: 70,
                teamwork: 70,
                leadership: 70,
                handling: 20,
                reflexes: 20,
                aerial: 70,
            },
        );
        player.team_id = Some("team-001".to_string());
        player.squad_role = SquadRole::Senior;
        player
    }

    fn sample_opening_save_without_youth_academy() -> Game {
        let start = Utc.with_ymd_and_hms(2026, 7, 1, 0, 0, 0).unwrap();
        let clock = GameClock::new(start);
        let mut manager = domain::manager::Manager::new(
            "mgr-user".to_string(),
            "John".to_string(),
            "Smith".to_string(),
            "1990-01-15".to_string(),
            "British".to_string(),
        );
        manager.hire("team-001".to_string());

        let team = Team::new(
            "team-001".to_string(),
            "London FC".to_string(),
            "LFC".to_string(),
            "GB".to_string(),
            "London".to_string(),
            "London Stadium".to_string(),
            50000,
        );

        let players = vec![
            make_opening_repair_player("gk", Position::Goalkeeper, "2002-01-01"),
            make_opening_repair_player("def", Position::Defender, "2008-01-01"),
            make_opening_repair_player("mid", Position::Midfielder, "2007-01-01"),
            make_opening_repair_player("fwd", Position::Forward, "2006-01-01"),
            make_opening_repair_player("senior", Position::Defender, "2000-01-01"),
        ];

        Game::new(clock, manager, vec![team], players, vec![], vec![])
    }

    /// A game with a winger whose rating is sound and a second whose stored `ovr` is nine points
    /// below what his attributes give (the state a build before D6 wrote), both already holding
    /// their granular position. Returns the game and the rating the stale winger should have.
    fn game_with_a_stale_winger() -> (Game, u8) {
        let mut game = sample_game();
        let mut sound = game.players[0].clone();
        sound.id = "sound".to_string();
        let mut stale = game.players[0].clone();
        stale.id = "stale".to_string();
        for player in [&mut sound, &mut stale] {
            player.natural_position = Position::RightWinger;
            player.alternate_positions = vec![];
            player.attributes.pace = 92;
            player.attributes.defending = 30;
        }
        let derived = ofm_core::player_rating::natural_ovr(&stale).round() as u8;
        sound.ovr = derived;
        sound.potential = 99;
        stale.ovr = derived - 9;
        stale.potential = 99;
        game.players.push(sound);
        game.players.push(stale);
        (game, derived)
    }

    /// Given a career saved by a build before D6: a winger already holding his granular position
    /// but the rating of the coarse group he was generated as, beside a player whose rating is
    /// sound,
    /// When the save is loaded,
    /// Then the winger's rating is what his attributes give (ceiling kept, position untouched) and
    /// the sound player is untouched.
    #[test]
    fn loading_a_save_with_a_stale_granular_rating_repairs_it() {
        let dir = tempfile::tempdir().unwrap();
        let saves = dir.path().join("saves");
        let (game, derived) = game_with_a_stale_winger();
        let save_id = SaveManager::init(&saves)
            .unwrap()
            .create_save(&game, "Career")
            .unwrap();

        let loaded = SaveManager::init(&saves)
            .unwrap()
            .load_game(&save_id)
            .unwrap();

        let find = |id: &str| loaded.players.iter().find(|p| p.id == id).cloned().unwrap();
        let repaired = find("stale");
        assert_eq!(
            repaired.ovr, derived,
            "the stale rating was not re-derived on load"
        );
        assert_eq!(repaired.potential, 99, "the ceiling must be kept");
        assert_eq!(repaired.natural_position, Position::RightWinger);
        assert_eq!(find("sound").ovr, derived);
    }

    /// Given a game whose competitions are listed in the order a world is built in (not the saved order)
    /// When it is saved and loaded, and, separately, when it is told to list them in the saved order
    /// Then the two orders are the same: the in-memory comparator and the store's ORDER BY agree, so
    ///      a career that has not been reloaded behaves like one that has.
    #[test]
    fn the_saved_competition_order_is_the_order_a_game_lists_its_competitions_in() {
        let dir = tempfile::tempdir().unwrap();
        let saves = dir.path().join("saves");
        let mut game = sample_game();
        game.competitions = [
            ("cup", 5, 2026),
            ("europe", 2, 2026),
            ("league-b", 1, 2026),
            ("league-a", 1, 2026),
            ("league-old", 1, 2025),
            ("cup-b", 5, 2027),
        ]
        .into_iter()
        .map(|(id, priority, season)| domain::league::League {
            id: id.to_string(),
            name: id.to_string(),
            priority,
            season,
            participant_ids: vec!["team-001".to_string()],
            ..Default::default()
        })
        .collect();
        let save_id = SaveManager::init(&saves)
            .unwrap()
            .create_save(&game, "Career")
            .unwrap();

        let loaded = SaveManager::init(&saves)
            .unwrap()
            .load_game(&save_id)
            .unwrap();
        game.list_competitions_in_saved_order();

        let ids = |g: &Game| {
            g.competitions
                .iter()
                .map(|c| c.id.clone())
                .collect::<Vec<_>>()
        };
        assert_eq!(ids(&game), ids(&loaded));
    }

    /// Given a career whose file has settled (loaded once, so every other backfill is already
    /// written) and whose stored rating is then made stale in the file itself,
    /// When it is loaded and nothing saves it afterwards,
    /// Then a second connection finds the corrected rating in the file: the repair is what makes
    /// the load write itself back.
    #[test]
    fn loading_a_save_with_a_stale_rating_writes_the_repair_back() {
        let dir = tempfile::tempdir().unwrap();
        let saves = dir.path().join("saves");
        let (game, derived) = game_with_a_stale_winger();
        let mut sm = SaveManager::init(&saves).unwrap();
        let save_id = sm.create_save(&game, "Career").unwrap();
        sm.load_game(&save_id).unwrap();
        let file = fresh_reader(&sm, &save_id);
        file.execute(
            "UPDATE players SET ovr = ?1 WHERE id = 'stale'",
            [i64::from(derived) - 9],
        )
        .unwrap();
        let stored = |file: &rusqlite::Connection| -> i64 {
            file.query_row("SELECT ovr FROM players WHERE id = 'stale'", [], |row| {
                row.get(0)
            })
            .unwrap()
        };
        assert_eq!(
            stored(&file),
            i64::from(derived) - 9,
            "the file must start stale"
        );

        SaveManager::init(&saves)
            .unwrap()
            .load_game(&save_id)
            .unwrap();

        assert_eq!(stored(&fresh_reader(&sm, &save_id)), i64::from(derived));
    }

    /// A veteran and a prospect, each worth 30 M and with a rating consistent with their attributes,
    /// on a roster written by a build that had no value basis.
    fn game_with_unanchored_values() -> Game {
        use chrono::Datelike;
        let mut game = sample_game();
        let today = game.clock.current_date.date_naive();
        for (id, age, potential_gap) in [("vet", 34, 0u8), ("kid", 18, 15)] {
            let mut player = game.players[0].clone();
            player.id = id.to_string();
            player.date_of_birth = format!("{}-01-01", today.year() - age);
            player.team_id = Some("team-001".to_string());
            let derived = ofm_core::player_rating::natural_ovr(&player).round() as u8;
            player.ovr = derived;
            player.potential = derived.saturating_add(potential_gap).min(99);
            player.market_value = 30_000_000;
            player.value_basis = None;
            game.players.push(player);
        }
        game
    }

    /// Given a career saved before values were revalued (no value basis on any player),
    /// When it is loaded,
    /// Then every player is anchored to the value, rating, ceiling and age already stored, no value
    /// is repriced, and the anchor is written back so the next load reads the same basis.
    #[test]
    fn loading_a_legacy_save_anchors_every_value_without_repricing_any() {
        let dir = tempfile::tempdir().unwrap();
        let saves = dir.path().join("saves");
        let game = game_with_unanchored_values();
        let mut sm = SaveManager::init(&saves).unwrap();
        let save_id = sm.create_save(&game, "Career").unwrap();

        let loaded = SaveManager::init(&saves)
            .unwrap()
            .load_game(&save_id)
            .unwrap();

        for id in ["vet", "kid"] {
            let player = loaded.players.iter().find(|p| p.id == id).unwrap();
            let basis = player.value_basis.expect("anchored on load");
            assert_eq!(player.market_value, 30_000_000, "{id} was repriced");
            assert_eq!(
                (basis.value, basis.ovr, basis.potential, basis.revalued_year),
                (30_000_000, player.ovr, player.potential, 0),
                "{id}"
            );
        }
        let stored: i64 = fresh_reader(&sm, &save_id)
            .query_row(
                "SELECT COUNT(*) FROM players WHERE id IN ('vet', 'kid') AND value_basis IS NOT NULL",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(stored, 2, "the anchor is written back with the load");
    }

    /// Given a legacy career loaded, a season rolled over, saved, closed, loaded and saved again,
    /// When the same season's end is run a second time on the reloaded game,
    /// Then the veteran lost value and the prospect gained it at the first rollover, both survive
    /// the save and reload exactly, and the repeated season's end changes nothing.
    #[test]
    fn a_rollover_revalues_once_and_survives_save_and_reload() {
        let dir = tempfile::tempdir().unwrap();
        let saves = dir.path().join("saves");
        let mut sm = SaveManager::init(&saves).unwrap();
        let save_id = sm
            .create_save(&game_with_unanchored_values(), "Career")
            .unwrap();
        let mut game = SaveManager::init(&saves)
            .unwrap()
            .load_game(&save_id)
            .unwrap();
        let season_end = chrono::NaiveDate::from_ymd_opt(2027, 5, 31).unwrap();

        ofm_core::aging::apply_seasonal_aging(&mut game, season_end, 2027);
        let value_of = |game: &Game, id: &str| {
            game.players
                .iter()
                .find(|p| p.id == id)
                .map(|p| p.market_value)
        };
        let (vet, kid) = (value_of(&game, "vet"), value_of(&game, "kid"));
        // The veteran may retire, but then he has no value to lose; the prospect never does.
        if let Some(vet) = vet {
            assert!(vet < 30_000_000, "the veteran kept his value: {vet}");
        }
        assert!(
            kid.unwrap() > 30_000_000,
            "the prospect gained nothing: {kid:?}"
        );
        let mut writer = SaveManager::init(&saves).unwrap();
        writer.save_game(&game, &save_id).unwrap();

        let mut reloaded = SaveManager::init(&saves)
            .unwrap()
            .load_game(&save_id)
            .unwrap();

        assert_eq!(value_of(&reloaded, "vet"), vet);
        assert_eq!(value_of(&reloaded, "kid"), kid);
        let basis = |game: &Game, id: &str| {
            game.players
                .iter()
                .find(|p| p.id == id)
                .and_then(|p| p.value_basis)
        };
        assert_eq!(basis(&reloaded, "kid"), basis(&game, "kid"));
        assert_eq!(basis(&reloaded, "kid").unwrap().revalued_year, 2027);

        // The same season's end again, on the reloaded game, after the ratings have moved further
        // (a retried rollover): only the season's marker, read back from the file, stops the
        // revaluation from paying for that movement a second time.
        let ids = ["vet", "kid"];
        for player in reloaded.players.iter_mut() {
            player.ovr = if player.id == "kid" {
                player.ovr + 5
            } else {
                player.ovr.saturating_sub(5)
            };
        }
        let before: Vec<_> = ids.iter().map(|id| value_of(&reloaded, id)).collect();
        let scale = reloaded.value_scale.clone();
        for player in reloaded.players.iter_mut() {
            ofm_core::revaluation::revalue_after_season(player, &scale, season_end, 2027);
        }
        let after: Vec<_> = ids.iter().map(|id| value_of(&reloaded, id)).collect();
        assert_eq!(before, after, "a repeated season's end repriced a player");
    }

    /// Given a saved career whose young prospect has an S-tier ceiling but no wonderkid tag, and
    /// whose other young player carries the tag with a ceiling below the S tier,
    /// When the save is loaded,
    /// Then the rule is applied on load: the first gets the tag and the second loses it.
    #[test]
    fn loading_a_save_applies_the_wonderkid_rule() {
        use chrono::Datelike;
        use domain::player::PlayerTrait;

        let dir = tempfile::tempdir().unwrap();
        let mut sm = SaveManager::init(&dir.path().join("saves")).unwrap();
        let mut game = sample_game();
        let mut second = game.players[0].clone();
        second.id = "p-002".to_string();
        game.players.push(second);
        let today = game.clock.current_date.date_naive();
        let born = format!("{}-01-01", today.year() - 19);
        let ids: Vec<String> = game.players.iter().take(2).map(|p| p.id.clone()).collect();
        for (n, player) in game.players.iter_mut().take(2).enumerate() {
            player.date_of_birth = born.clone();
            player.traits.retain(|t| *t != PlayerTrait::Wonderkid);
            // A save whose `ovr` disagrees with its attributes is repaired by the identity
            // upgrade on load, so the fixture must be consistent for the wonderkid rule to be
            // tested against the rating it will actually have.
            let derived = ofm_core::player_rating::natural_ovr(player).round() as u8;
            player.ovr = derived;
            if n == 0 {
                // S tier with more than the 14 points of headroom the rule requires.
                player.potential = derived.saturating_add(17).min(99);
            } else {
                // A tier, below the S gate, but still a valid ceiling above his ovr.
                player.potential = derived.saturating_add(2).min(99);
                player.traits.push(PlayerTrait::Wonderkid);
            }
        }
        let save_id = sm.create_save(&game, "Career").unwrap();

        let loaded = SaveManager::init(&dir.path().join("saves"))
            .unwrap()
            .load_game(&save_id)
            .unwrap();

        let has_tag = |id: &str| {
            loaded
                .players
                .iter()
                .find(|p| p.id == id)
                .unwrap()
                .traits
                .contains(&PlayerTrait::Wonderkid)
        };
        assert!(
            has_tag(&ids[0]),
            "the S-tier prospect was not tagged on load"
        );
        assert!(!has_tag(&ids[1]), "the stale tag was kept on load");
    }

    /// Given a career saved after each of three days, each day adding a match and an article
    /// (and reading the previous one)
    /// When a second manager, with no memory of those saves, loads the file
    /// Then it holds exactly the matches and articles in memory, none twice and none missing.
    #[test]
    fn stats_and_news_saved_day_by_day_reload_exactly_as_they_were() {
        use domain::news::{NewsArticle, NewsCategory};

        let dir = tempfile::tempdir().unwrap();
        let saves_dir = dir.path().join("saves");
        let mut sm = SaveManager::init(&saves_dir).unwrap();

        let mut game = sample_game();
        let mut stats = StatsState::default();
        let save_id = sm.create_save_with_stats(&game, &stats, "Career").unwrap();

        let day_one = sample_stats_state();
        for day in 0..3 {
            let mut player = day_one.player_matches[0].clone();
            player.fixture_id = format!("fix-{day}");
            let mut team = day_one.team_matches[0].clone();
            team.fixture_id = format!("fix-{day}");
            stats.player_matches.push(player);
            stats.team_matches.push(team);

            if let Some(previous) = game.news.last_mut() {
                previous.read = true;
            }
            game.news.push(NewsArticle::new(
                format!("news-{day}"),
                format!("Headline {day}"),
                String::new(),
                String::new(),
                "2027-08-15".to_string(),
                NewsCategory::MatchReport,
            ));
            sm.save_game_with_stats(&game, &stats, &save_id).unwrap();
        }

        let mut fresh = SaveManager::init(&saves_dir).unwrap();
        let loaded_stats = fresh.load_stats_state(&save_id).unwrap();
        let loaded = fresh.load_game(&save_id).unwrap();

        let mut fixtures: Vec<_> = loaded_stats
            .player_matches
            .iter()
            .map(|r| r.fixture_id.clone())
            .collect();
        fixtures.sort();
        assert_eq!(fixtures, ["fix-0", "fix-1", "fix-2"]);
        assert_eq!(loaded_stats.team_matches.len(), 3);

        let mut articles: Vec<_> = loaded.news.iter().map(|a| (a.id.clone(), a.read)).collect();
        articles.sort();
        assert_eq!(
            articles,
            [
                ("news-0".to_string(), true),
                ("news-1".to_string(), true),
                ("news-2".to_string(), false),
            ]
        );
    }

    /// Given a career whose stats alone are saved after each of two matches (the live-match path),
    /// When a second manager, with no memory of those saves, loads the stats,
    /// Then both matches are there, once each.
    #[test]
    fn stats_saved_on_their_own_reload_exactly_as_they_were() {
        let dir = tempfile::tempdir().unwrap();
        let saves_dir = dir.path().join("saves");
        let mut sm = SaveManager::init(&saves_dir).unwrap();
        let save_id = sm
            .create_save_with_stats(&sample_game(), &StatsState::default(), "Career")
            .unwrap();

        let mut stats = StatsState::default();
        for fixture in ["fix-0", "fix-1"] {
            let mut player = sample_stats_state().player_matches[0].clone();
            player.fixture_id = fixture.to_string();
            let mut team = sample_stats_state().team_matches[0].clone();
            team.fixture_id = fixture.to_string();
            stats.player_matches.push(player);
            stats.team_matches.push(team);
            sm.save_stats_state(&stats, &save_id).unwrap();
        }

        let loaded = SaveManager::init(&saves_dir)
            .unwrap()
            .load_stats_state(&save_id)
            .unwrap();

        let mut fixtures: Vec<_> = loaded
            .player_matches
            .iter()
            .map(|r| r.fixture_id.clone())
            .collect();
        fixtures.sort();
        assert_eq!(fixtures, ["fix-0", "fix-1"]);
        assert_eq!(loaded.team_matches.len(), 2);
    }

    /// Removing someone from `game.staff` has to survive the save.
    ///
    /// Staff were written with `INSERT OR REPLACE` and read back whole, with no
    /// delete anywhere in `db/`, so anyone removed in memory was resurrected by
    /// the next load. The free-agent market is where that showed: it is cleared
    /// and redrawn every 30 days, but the clear never reached disk, so a loaded
    /// save listed every candidate ever generated and the list only ever grew.
    #[test]
    fn a_staff_member_removed_from_the_game_stays_removed_after_a_reload() {
        use domain::staff::{Staff, StaffAttributes, StaffRole};

        let dir = tempfile::tempdir().unwrap();
        let saves_dir = dir.path().join("saves");
        let mut sm = SaveManager::init(&saves_dir).unwrap();

        let attributes = StaffAttributes {
            coaching: 60,
            judging_ability: 60,
            judging_potential: 60,
            physiotherapy: 20,
        };
        let mut promoted = Staff::new(
            "staff-departed".to_string(),
            "Marco".to_string(),
            "Rossi".to_string(),
            "1980-01-01".to_string(),
            StaffRole::AssistantManager,
            attributes.clone(),
        );
        promoted.team_id = Some("team-001".to_string());
        let mut kept = Staff::new(
            "staff-kept".to_string(),
            "Amy".to_string(),
            "Coach".to_string(),
            "1985-01-01".to_string(),
            StaffRole::Coach,
            attributes,
        );
        kept.team_id = Some("team-001".to_string());

        let mut game = sample_game();
        game.staff = vec![promoted, kept];
        let save_id = sm.create_save(&game, "Career").unwrap();

        game.staff.retain(|member| member.id != "staff-departed");
        sm.save_game(&game, &save_id).unwrap();

        let loaded = sm.load_game(&save_id).unwrap();
        assert!(
            !loaded
                .staff
                .iter()
                .any(|member| member.id == "staff-departed"),
            "the removed staff member came back on load"
        );
        assert_eq!(loaded.staff.len(), 1, "staff list grew across the save");
    }

    #[test]
    fn test_load_saves_backfills_legacy_index_missing_team_name() {
        let dir = tempfile::tempdir().unwrap();
        let saves_dir = dir.path().join("saves");
        let index_path = saves_dir.join("save_index.json");

        let save_id = {
            let mut sm = SaveManager::init(&saves_dir).unwrap();
            let game = sample_game();
            sm.create_save(&game, "Legacy Career").unwrap()
        };

        let legacy_index = format!(
            r#"{{
            "version": 1,
            "saves": [{{
                "id": "{save_id}",
                "name": "Legacy Career",
                "manager_name": "John Smith",
                "db_filename": "{save_id}.db",
                "checksum": "stale",
                "created_at": "2026-01-01",
                "last_played_at": "2026-01-02"
            }}]
        }}"#
        );
        fs::write(&index_path, legacy_index).unwrap();

        let mut sm = SaveManager::init(&saves_dir).unwrap();
        let saves = sm.load_saves().unwrap();

        assert_eq!(saves.len(), 1);
        assert_eq!(saves[0].team_name, "London FC");
    }

    #[test]
    fn test_load_saves_backfills_manager_name_when_unemployed() {
        let dir = tempfile::tempdir().unwrap();
        let saves_dir = dir.path().join("saves");
        let index_path = saves_dir.join("save_index.json");

        let save_id = {
            let mut sm = SaveManager::init(&saves_dir).unwrap();
            let start = Utc.with_ymd_and_hms(2026, 7, 1, 0, 0, 0).unwrap();
            let clock = GameClock::new(start);
            let manager = domain::manager::Manager::new(
                "mgr-user".to_string(),
                "Jane".to_string(),
                "Doe".to_string(),
                "1990-01-15".to_string(),
                "British".to_string(),
            );
            let game = Game::new(clock, manager, vec![], vec![], vec![], vec![]);
            sm.create_save(&game, "Unemployed Career").unwrap()
        };

        let legacy_index = format!(
            r#"{{
            "version": 1,
            "saves": [{{
                "id": "{save_id}",
                "name": "Unemployed Career",
                "manager_name": "",
                "db_filename": "{save_id}.db",
                "checksum": "stale",
                "created_at": "2026-01-01",
                "last_played_at": "2026-01-02"
            }}]
        }}"#
        );
        fs::write(&index_path, legacy_index).unwrap();

        let mut sm = SaveManager::init(&saves_dir).unwrap();
        let saves = sm.load_saves().unwrap();

        assert_eq!(saves.len(), 1);
        assert_eq!(saves[0].manager_name, "Jane Doe");
        assert_eq!(saves[0].team_name, "");
    }

    #[test]
    fn loading_a_save_repairs_fixtures_stranded_in_the_past_and_persists_them() {
        // The aftermath of #608: on any day the player watched their own match, every other
        // competition's fixtures due that day were skipped. Nothing picks them up again, because
        // every "due today" check matches on `date == today`. Existing saves therefore carry
        // fixtures that can never be played, so the repair runs on load.
        //
        // Asserted at the persistence boundary and then re-read from the file, because a repair
        // that fixes the in-memory `Game` and never reaches the database would pass a test that
        // only inspects what `load_game` returned, and would re-run on every load for ever.
        let dir = tempfile::tempdir().unwrap();
        let saves_dir = dir.path().join("saves");
        let mut sm = SaveManager::init(&saves_dir).unwrap();

        let mut game = sample_game_with_league();
        let stranded_date = {
            let day_before = game.clock.current_date - chrono::Duration::days(7);
            day_before.format("%Y-%m-%d").to_string()
        };
        // `sample_game_with_league` builds the legacy shape (mirror only), so promote it to the
        // modern one first — this test is about a save written *after* competitions existed.
        if game.competitions.is_empty() {
            game.competitions = game.league.clone().into_iter().collect();
        }
        let competition = game
            .competitions
            .first_mut()
            .expect("the league is now a competition");
        competition.fixtures.push(Fixture {
            postponement: None,
            id: "stranded-1".to_string(),
            competition_id: competition.id.clone(),
            matchday: 1,
            date: stranded_date,
            home_team_id: "team-001".to_string(),
            away_team_id: "team-002".to_string(),
            competition: FixtureCompetition::League,
            status: FixtureStatus::Scheduled,
            result: None,
        });
        let save_id = sm.create_save(&game, "Stranded Career").unwrap();

        let loaded = sm.load_game(&save_id).unwrap();

        let fixture = loaded
            .competitions
            .iter()
            .flat_map(|competition| competition.fixtures.iter())
            .find(|fixture| fixture.id == "stranded-1")
            .expect("the stranded fixture survives the load");
        assert_eq!(
            fixture.status,
            FixtureStatus::Completed,
            "a fixture whose date has passed cannot become due again, so the load resolves it"
        );
        assert!(fixture.result.is_some(), "and it gets a scoreline");

        // Read the database directly rather than calling `load_game` again. A second load would
        // run the repair a second time and report the same answer whether or not the first one was
        // ever written back — proving idempotence, not persistence.
        //
        // This test does not pin `needs_resave` on its own — other backfills in `load_game` set the
        // flag for a freshly created save, so the resave happens with or without the repair's
        // branch. That is isolated in
        // `only_the_repairs_own_resave_flag_writes_a_late_stranded_fixture_back` below.
        let db_path = saves_dir.join(format!("{save_id}.db"));
        let db = GameDatabase::open_save(&db_path).unwrap();
        let from_disk = GamePersistenceReader::read_game(&db).unwrap();
        let persisted = from_disk
            .competitions
            .iter()
            .flat_map(|competition| competition.fixtures.iter())
            .find(|fixture| fixture.id == "stranded-1")
            .expect("the fixture is in the saved file");
        assert_eq!(
            persisted.status,
            FixtureStatus::Completed,
            "the repair was written back to the save, not recomputed on every load"
        );
        assert!(
            persisted.result.is_some(),
            "and the scoreline it chose is the one on disk"
        );
    }

    /// Given a save whose unplayed matches clash (one club, two matches on consecutive days),
    /// When it is loaded, Then nothing moves (loading restores the saved state);
    /// When the first day is then started, Then the clash is repaired and the move is recorded as a
    /// postponement; and
    /// When the career is saved, Then the repair is on disk: it is not recomputed, or lost, on
    /// the next load.
    #[test]
    fn a_saves_clashing_matches_are_repaired_on_the_first_day_and_persisted_by_the_next_save() {
        let dir = tempfile::tempdir().unwrap();
        let saves_dir = dir.path().join("saves");
        let mut sm = SaveManager::init(&saves_dir).unwrap();
        let mut game = sample_game_with_league();
        if game.competitions.is_empty() {
            game.competitions = game.league.clone().into_iter().collect();
        }
        let day = |offset: i64| {
            (game.clock.current_date + chrono::Duration::days(offset))
                .format("%Y-%m-%d")
                .to_string()
        };
        let (first_day, second_day) = (day(30), day(31));
        let competition = game.competitions.first_mut().expect("a league");
        for (id, date) in [
            ("clash-1", first_day.clone()),
            ("clash-2", second_day.clone()),
        ] {
            competition.fixtures.push(Fixture {
                postponement: None,
                id: id.to_string(),
                competition_id: competition.id.clone(),
                matchday: 99,
                date,
                home_team_id: "team-001".to_string(),
                away_team_id: "team-002".to_string(),
                competition: FixtureCompetition::League,
                status: FixtureStatus::Scheduled,
                result: None,
            });
        }
        let save_id = sm.create_save(&game, "Clashing Career").unwrap();

        let mut loaded = sm.load_game(&save_id).unwrap();

        let dates = |game: &Game| -> Vec<(String, String, bool)> {
            game.competitions
                .iter()
                .flat_map(|competition| competition.fixtures.iter())
                .filter(|fixture| fixture.id.starts_with("clash-"))
                .map(|fixture| {
                    (
                        fixture.id.clone(),
                        fixture.date.clone(),
                        fixture.postponement.is_some(),
                    )
                })
                .collect()
        };
        assert_eq!(
            dates(&loaded),
            [
                ("clash-1".to_string(), first_day, false),
                ("clash-2".to_string(), second_day, false)
            ],
            "the load itself moves nothing"
        );

        ofm_core::turn::begin_day(&mut loaded);

        let in_memory = dates(&loaded);
        let gap = |rows: &[(String, String, bool)]| {
            let parse = |date: &str| chrono::NaiveDate::parse_from_str(date, "%Y-%m-%d").unwrap();
            (parse(&rows[1].1) - parse(&rows[0].1)).num_days().abs()
        };
        assert!(gap(&in_memory) >= 3, "{in_memory:?}");
        assert_eq!(
            in_memory.iter().filter(|row| row.2).count(),
            1,
            "exactly one of the two moved, and is marked: {in_memory:?}"
        );

        sm.save_game(&loaded, &save_id).unwrap();
        // From the file itself, not a second load.
        let db = GameDatabase::open_save(&saves_dir.join(format!("{save_id}.db"))).unwrap();
        let from_disk = GamePersistenceReader::read_game(&db).unwrap();
        assert_eq!(dates(&from_disk), in_memory);
    }

    /// Every attribute at `value`. `ofm_core` has the same helper for its own unit tests, but a
    /// `#[cfg(test)]` module is not visible across a crate boundary, so it cannot be shared from
    /// there. Reported under #589 with the thirteen in-crate copies (refactor slice 23.1); the fix
    /// is a real constructor on `PlayerAttributes`, not a fourteenth private copy.
    fn uniform_player_attributes(value: u8) -> PlayerAttributes {
        PlayerAttributes {
            pace: value,
            stamina: value,
            strength: value,
            agility: value,
            passing: value,
            shooting: value,
            tackling: value,
            dribbling: value,
            defending: value,
            positioning: value,
            vision: value,
            decisions: value,
            composure: value,
            aggression: value,
            teamwork: value,
            leadership: value,
            handling: value,
            reflexes: value,
            aerial: value,
        }
    }

    /// **Given** a save written before OVR was stored — every player's `ovr` is 0, and the two clubs
    /// are far apart on attributes — with fixtures stranded in the past,
    /// **when** the save is loaded,
    /// **then** those fixtures are resolved from the *backfilled* ratings, so the strong club
    /// outscores the weak one decisively.
    ///
    /// The repair scores a fixture from club strength, which is the average stored `ovr` of the best
    /// XI. Run it before the OVR backfill and every club in such a save is worth 0.0, the results are
    /// rolled from that, and the resave makes them permanent.
    ///
    /// Why the assertion is a goal ratio over many fixtures rather than one scoreline:
    /// `simulate_scoreline` reads only the *difference* between the two strengths, so all-zero is
    /// indistinguishable from all-equal — the bug is invisible unless the clubs are genuinely
    /// mismatched. With the ratings in place the gap clamps the weak side's expected goals to the 0.2
    /// floor against roughly 2.5 for the strong side; at zero ratings both sit near 1.3 and 1.1. Over
    /// twenty fixtures those two worlds are dozens of goals apart, so a 3x ratio separates them by
    /// far more than the sampling noise.
    #[test]
    fn stranded_fixtures_are_scored_from_backfilled_ratings_not_from_zero() {
        const FIXTURES: usize = 20;

        let dir = tempfile::tempdir().unwrap();
        let saves_dir = dir.path().join("saves");
        let mut sm = SaveManager::init(&saves_dir).unwrap();

        let mut game = sample_game_with_league();
        if game.competitions.is_empty() {
            game.competitions = game.league.clone().into_iter().collect();
        }

        // Squads whose *attributes* differ sharply, with `ovr` left at 0 exactly as a pre-OVR save
        // stored it. `Player::new` leaves it at 0, so this is the real shape, not an imitation.
        game.players.clear();
        for (team_id, prefix, attribute) in [("team-001", "str", 95u8), ("team-002", "wk", 25u8)] {
            for index in 0..11 {
                let position = if index == 0 {
                    Position::Goalkeeper
                } else if index < 5 {
                    Position::Defender
                } else if index < 9 {
                    Position::Midfielder
                } else {
                    Position::Forward
                };
                let mut player = Player::new(
                    format!("{prefix}-{index}"),
                    format!("{prefix}{index}"),
                    format!("Player {prefix}{index}"),
                    "1998-01-01".to_string(),
                    "GB".to_string(),
                    position,
                    uniform_player_attributes(attribute),
                );
                player.team_id = Some(team_id.to_string());
                assert_eq!(
                    player.ovr, 0,
                    "the premise: a pre-OVR save stores no rating"
                );
                game.players.push(player);
            }
        }

        let competition = game.competitions.first_mut().unwrap();
        competition.participant_ids = vec!["team-001".to_string(), "team-002".to_string()];
        competition.fixtures.clear();
        competition.standings = vec![
            StandingEntry::new("team-001".to_string()),
            StandingEntry::new("team-002".to_string()),
        ];
        for index in 0..FIXTURES {
            let date = game.clock.current_date - chrono::Duration::days(60 - index as i64);
            competition.fixtures.push(Fixture {
                postponement: None,
                id: format!("stranded-{index}"),
                competition_id: competition.id.clone(),
                matchday: index as u32 + 1,
                date: date.format("%Y-%m-%d").to_string(),
                home_team_id: "team-001".to_string(),
                away_team_id: "team-002".to_string(),
                competition: FixtureCompetition::League,
                status: FixtureStatus::Scheduled,
                result: None,
            });
        }

        let save_id = sm.create_save(&game, "Pre-OVR Career").unwrap();
        let loaded = sm.load_game(&save_id).unwrap();

        // The premise as an assertion: the backfill really did open a gap between the two clubs. If
        // it did not, the goal comparison below would prove nothing either way.
        let rating_of = |team: &str| -> f64 {
            let ratings: Vec<u32> = loaded
                .players
                .iter()
                .filter(|player| player.team_id.as_deref() == Some(team))
                .map(|player| u32::from(player.ovr))
                .collect();
            f64::from(ratings.iter().sum::<u32>()) / ratings.len() as f64
        };
        let strong = rating_of("team-001");
        let weak = rating_of("team-002");
        assert!(
            strong > weak + 20.0,
            "the backfill should leave the clubs far apart, else this test proves nothing: \
             strong={strong}, weak={weak}"
        );

        let played: Vec<&Fixture> = loaded
            .competitions
            .iter()
            .flat_map(|competition| competition.fixtures.iter())
            .filter(|fixture| fixture.id.starts_with("stranded-"))
            .collect();
        assert_eq!(
            played.len(),
            FIXTURES,
            "every stranded fixture is still there"
        );
        assert!(
            played
                .iter()
                .all(|fixture| fixture.status == FixtureStatus::Completed),
            "and every one was repaired"
        );

        let (home_goals, away_goals) = played.iter().fold((0u32, 0u32), |(home, away), fixture| {
            let result = fixture
                .result
                .as_ref()
                .expect("a repaired fixture has a result");
            (
                home + u32::from(result.home_goals),
                away + u32::from(result.away_goals),
            )
        });
        assert!(
            home_goals >= 3 * away_goals,
            "the strong club should dominate; level scoring means both were rated 0 when the \
             repair ran, i.e. it ran before the OVR backfill. home={home_goals}, away={away_goals}"
        );
    }

    #[test]
    fn only_the_repairs_own_resave_flag_writes_a_late_stranded_fixture_back() {
        // The test above proves the repair reaches disk, but not that the repair is what put it
        // there: a freshly created save trips several other backfills, any one of which sets
        // `needs_resave`, so the write happens regardless.
        //
        // So let the save settle first. One load runs every backfill and resaves; a second load has
        // nothing left to do. Only *then* write a stranded fixture straight into the database,
        // behind `load_game`'s back. Now the repair's own flag is the only thing that can persist
        // it, which is what dropping that flag has to break.
        let dir = tempfile::tempdir().unwrap();
        let saves_dir = dir.path().join("saves");
        let mut sm = SaveManager::init(&saves_dir).unwrap();

        let mut game = sample_game_with_league();
        if game.competitions.is_empty() {
            game.competitions = game.league.clone().into_iter().collect();
        }
        let save_id = sm.create_save(&game, "Settled Career").unwrap();
        let db_path = saves_dir.join(format!("{save_id}.db"));

        // Settle it: whatever the other backfills want to do, they do now.
        sm.load_game(&save_id).unwrap();

        // Injected after settling, so no other backfill has a reason to fire on the next load.
        let stranded_date = (game.clock.current_date - chrono::Duration::days(7))
            .format("%Y-%m-%d")
            .to_string();
        {
            let db = GameDatabase::open_save(&db_path).unwrap();
            let mut competitions = competition_repo::load_competitions(db.conn()).unwrap();
            let competition = competitions
                .first_mut()
                .expect("the settled save has a competition");
            competition.fixtures.push(Fixture {
                postponement: None,
                id: "late-stranded".to_string(),
                competition_id: competition.id.clone(),
                matchday: 2,
                date: stranded_date,
                home_team_id: "team-001".to_string(),
                away_team_id: "team-002".to_string(),
                competition: FixtureCompetition::League,
                status: FixtureStatus::Scheduled,
                result: None,
            });
            competition_repo::replace_competitions(db.conn(), &competitions).unwrap();
        }

        // Confirm the premise: the fixture really is stranded on disk before the load.
        {
            let db = GameDatabase::open_save(&db_path).unwrap();
            let before = competition_repo::load_competitions(db.conn()).unwrap();
            let injected = before
                .iter()
                .flat_map(|competition| competition.fixtures.iter())
                .find(|fixture| fixture.id == "late-stranded")
                .expect("the injected fixture is in the file");
            assert_eq!(
                injected.status,
                FixtureStatus::Scheduled,
                "the premise: nothing has played it yet"
            );
        }

        sm.load_game(&save_id).unwrap();

        let db = GameDatabase::open_save(&db_path).unwrap();
        let from_disk = competition_repo::load_competitions(db.conn()).unwrap();
        let persisted = from_disk
            .iter()
            .flat_map(|competition| competition.fixtures.iter())
            .find(|fixture| fixture.id == "late-stranded")
            .expect("the fixture is still in the saved file");
        assert_eq!(
            persisted.status,
            FixtureStatus::Completed,
            "the repair's own resave flag is what writes it back — nothing else had a reason to"
        );
        assert!(
            persisted.result.is_some(),
            "and the scoreline reached the file with it"
        );
    }

    /// Given a saved calendar holding two matches that sit inside each other's rest window,
    /// When the save is loaded,
    /// Then the load changes nothing: the loaded calendar is the saved one and the file is not
    ///      rewritten. Loading restores a state; moving a match is progress through time.
    ///
    /// When the first day is then started,
    /// Then the clash is settled — a match is moved later and recorded as postponed — which is the
    ///      legitimate repair of a save that carries a clash, run when time moves and not before.
    #[test]
    fn loading_a_save_does_not_move_a_clashing_match_but_the_first_day_does() {
        let dir = tempfile::tempdir().unwrap();
        let saves_dir = dir.path().join("saves");
        let mut sm = SaveManager::init(&saves_dir).unwrap();
        let mut game = sample_game_with_league();
        if game.competitions.is_empty() {
            game.competitions = game.league.clone().into_iter().collect();
        }
        let save_id = sm.create_save(&game, "Settled Clash Career").unwrap();
        let db_path = saves_dir.join(format!("{save_id}.db"));
        sm.load_game(&save_id).unwrap();

        let day = |offset: i64| {
            (game.clock.current_date + chrono::Duration::days(offset))
                .format("%Y-%m-%d")
                .to_string()
        };
        let (first_clash, second_clash) = (day(40), day(41));
        {
            let db = GameDatabase::open_save(&db_path).unwrap();
            let mut competitions = competition_repo::load_competitions(db.conn()).unwrap();
            let competition = competitions.first_mut().expect("a settled competition");
            for (id, date) in [
                ("late-clash-1", first_clash.clone()),
                ("late-clash-2", second_clash.clone()),
            ] {
                competition.fixtures.push(Fixture {
                    postponement: None,
                    id: id.to_string(),
                    competition_id: competition.id.clone(),
                    matchday: 98,
                    date,
                    home_team_id: "team-001".to_string(),
                    away_team_id: "team-002".to_string(),
                    competition: FixtureCompetition::League,
                    status: FixtureStatus::Scheduled,
                    result: None,
                });
            }
            competition_repo::replace_competitions(db.conn(), &competitions).unwrap();
        }
        let dates_of = |game: &Game| -> Vec<(String, String, bool)> {
            game.competitions
                .iter()
                .flat_map(|competition| competition.fixtures.iter())
                .filter(|fixture| fixture.id.starts_with("late-clash-"))
                .map(|fixture| {
                    (
                        fixture.id.clone(),
                        fixture.date.clone(),
                        fixture.postponement.is_some(),
                    )
                })
                .collect()
        };

        let mut loaded = sm.load_game(&save_id).unwrap();

        assert_eq!(
            dates_of(&loaded),
            [
                ("late-clash-1".to_string(), first_clash.clone(), false),
                ("late-clash-2".to_string(), second_clash.clone(), false),
            ],
            "the load must hand back the saved calendar, clash and all"
        );
        let on_disk = GameDatabase::open_save(&db_path).unwrap();
        let from_disk = competition_repo::load_competitions(on_disk.conn()).unwrap();
        assert!(
            from_disk
                .iter()
                .flat_map(|competition| competition.fixtures.iter())
                .filter(|fixture| fixture.id.starts_with("late-clash-"))
                .all(|fixture| fixture.postponement.is_none()),
            "and the file is not rewritten by a load"
        );
        drop(on_disk);

        ofm_core::turn::begin_day(&mut loaded);

        let settled = dates_of(&loaded);
        assert!(
            settled.iter().any(|(_, _, postponed)| *postponed),
            "the first day settles the clash and records the postponement: {settled:?}"
        );
        assert!(
            settled.iter().all(|(_, date, _)| date >= &first_clash),
            "a match is only ever moved later"
        );
    }

    #[test]
    fn loading_a_pre_v3_save_promotes_competitions_and_restamps_format() {
        let dir = tempfile::tempdir().unwrap();
        let saves_dir = dir.path().join("saves");
        let mut sm = SaveManager::init(&saves_dir).unwrap();

        // Vintage shape: a legacy league with no competitions.
        let save_id = sm
            .create_save(&sample_game_with_league(), "Vintage Career")
            .unwrap();

        // Stamp it as a pre-v3 save, as an old build would have written.
        let db_path = saves_dir.join(format!("{save_id}.db"));
        {
            let db = GameDatabase::open(&db_path).unwrap();
            db.conn()
                .execute(
                    "UPDATE game_meta SET save_format_version = 2 WHERE id = 'singleton'",
                    [],
                )
                .unwrap();
        }

        let game = sm.load_game(&save_id).unwrap();

        // The legacy league is now the source-of-truth competition.
        assert_eq!(game.competitions.len(), 1);
        assert_eq!(game.competitions[0].id, "league-current");

        // The upgrade was persisted and restamped at the current format.
        let db = GameDatabase::open(&db_path).unwrap();
        let meta = meta_repo::load_meta(db.conn()).unwrap().unwrap();
        assert_eq!(
            meta.save_format_version,
            meta_repo::CURRENT_SAVE_FORMAT_VERSION
        );
    }

    #[test]
    fn loading_a_future_format_save_is_rejected() {
        let dir = tempfile::tempdir().unwrap();
        let saves_dir = dir.path().join("saves");
        let mut sm = SaveManager::init(&saves_dir).unwrap();
        let save_id = sm
            .create_save(&sample_game_with_league(), "Future Career")
            .unwrap();

        let db_path = saves_dir.join(format!("{save_id}.db"));
        {
            let db = GameDatabase::open(&db_path).unwrap();
            db.conn()
                .execute(
                    "UPDATE game_meta SET save_format_version = ?1 WHERE id = 'singleton'",
                    params![(meta_repo::CURRENT_SAVE_FORMAT_VERSION + 1) as i64],
                )
                .unwrap();
        }

        let error = sm
            .load_game(&save_id)
            .expect_err("a newer-format save must be rejected");
        assert!(
            error.starts_with("be.error.saveLoad.incompatibleVersion"),
            "got: {error}"
        );
    }

    #[test]
    fn test_init_creates_directory() {
        let dir = tempfile::tempdir().unwrap();
        let saves_dir = dir.path().join("saves");

        let sm = SaveManager::init(&saves_dir).unwrap();
        assert!(saves_dir.exists());
        assert!(sm.list_saves().is_empty());
    }

    #[test]
    fn test_init_returns_backend_key_when_saves_path_is_file() {
        let dir = tempfile::tempdir().unwrap();
        let saves_path = dir.path().join("saves");
        fs::write(&saves_path, "not a directory").unwrap();

        let result = SaveManager::init(&saves_path);

        match result {
            Err(error) => assert_eq!(error, SAVE_MANAGER_UNAVAILABLE_ERROR),
            Ok(_) => panic!("expected save manager init to fail for a file path"),
        }
    }

    #[test]
    fn test_missing_index_rebuilds_lazily_on_first_save_query() {
        let dir = tempfile::tempdir().unwrap();
        let saves_dir = dir.path().join("saves");
        let index_path = saves_dir.join("save_index.json");

        {
            let mut sm = SaveManager::init(&saves_dir).unwrap();
            let game = sample_game();
            sm.create_save(&game, "Deferred Index Career").unwrap();
        }

        assert!(index_path.exists());
        fs::remove_file(&index_path).unwrap();
        assert!(!index_path.exists());

        let mut sm = SaveManager::init(&saves_dir).unwrap();
        assert!(sm.list_saves().is_empty());
        assert!(!index_path.exists());

        let saves = sm.load_saves().unwrap();
        assert_eq!(saves.len(), 1);
        assert_eq!(saves[0].name, "Deferred Index Career");
        assert!(index_path.exists());
    }

    #[test]
    fn test_create_and_list_save() {
        let dir = tempfile::tempdir().unwrap();
        let saves_dir = dir.path().join("saves");

        let mut sm = SaveManager::init(&saves_dir).unwrap();
        let game = sample_game();

        let save_id = sm.create_save(&game, "John's Career").unwrap();
        assert!(!save_id.is_empty());

        let saves = sm.list_saves();
        assert_eq!(saves.len(), 1);
        assert_eq!(saves[0].name, "John's Career");
        assert_eq!(saves[0].manager_name, "John Smith");
        assert_eq!(saves[0].team_name, "London FC");
        assert!(!saves[0].checksum.is_empty());
    }

    #[test]
    fn test_create_save_removes_db_when_index_write_fails() {
        let dir = tempfile::tempdir().unwrap();
        let saves_dir = dir.path().join("saves");
        let index_path = saves_dir.join("save_index.json");
        let mut sm = SaveManager::init(&saves_dir).unwrap();
        let game = sample_game();

        assert!(sm.load_saves().unwrap().is_empty());
        fs::remove_file(&index_path).unwrap();
        fs::create_dir(&index_path).unwrap();

        let result = sm.create_save(&game, "Broken Index Career");

        assert_eq!(result.unwrap_err(), "be.error.saveIndex.writeFailed");
        assert_eq!(db_file_count(&saves_dir), 0);
    }

    #[test]
    fn test_create_save_with_stats_removes_db_when_index_write_fails() {
        let dir = tempfile::tempdir().unwrap();
        let saves_dir = dir.path().join("saves");
        let index_path = saves_dir.join("save_index.json");
        let mut sm = SaveManager::init(&saves_dir).unwrap();
        let game = sample_game();
        let stats = sample_stats_state();

        assert!(sm.load_saves().unwrap().is_empty());
        fs::remove_file(&index_path).unwrap();
        fs::create_dir(&index_path).unwrap();

        let result = sm.create_save_with_stats(&game, &stats, "Broken Stats Career");

        assert_eq!(result.unwrap_err(), "be.error.saveIndex.writeFailed");
        assert_eq!(db_file_count(&saves_dir), 0);
    }

    #[test]
    fn test_create_and_load_game() {
        let dir = tempfile::tempdir().unwrap();
        let saves_dir = dir.path().join("saves");

        let mut sm = SaveManager::init(&saves_dir).unwrap();
        let game = sample_game();

        let save_id = sm.create_save(&game, "Test Career").unwrap();
        let loaded = sm.load_game(&save_id).unwrap();

        assert_eq!(loaded.manager.id, "mgr-user");
        assert_eq!(loaded.manager.first_name, "John");
        assert_eq!(loaded.manager.last_name, "Smith");
        assert_eq!(loaded.teams.len(), 1);
        assert_eq!(loaded.teams[0].name, "London FC");
        assert_eq!(loaded.players.len(), 1);
        assert_eq!(loaded.staff.len(), 1);
        assert_eq!(loaded.clock.start_date, game.clock.start_date);
        assert_eq!(loaded.clock.current_date, game.clock.current_date);
    }

    #[test]
    fn test_create_and_load_game_archives_a_retired_player() {
        let dir = tempfile::tempdir().unwrap();
        let saves_dir = dir.path().join("saves");

        let mut sm = SaveManager::init(&saves_dir).unwrap();
        let mut game = sample_game();
        game.players[0].retired = true;
        game.players[0].team_id = None;

        let save_id = sm.create_save(&game, "Retired Career").unwrap();
        let loaded = sm.load_game(&save_id).unwrap();

        assert!(loaded.players.is_empty(), "a retiree is not on the roster");
        assert_eq!(loaded.retired_players.len(), 1);
        let retired = loaded.retired_players[0].to_player();
        assert!(retired.retired);
        assert_eq!(retired.team_id, None);
    }

    #[test]
    fn test_load_game_upgrades_football_identity_fields() {
        let dir = tempfile::tempdir().unwrap();
        let saves_dir = dir.path().join("saves");

        let mut sm = SaveManager::init(&saves_dir).unwrap();
        let mut game = sample_game();
        game.manager.nationality = "British".to_string();
        game.manager.football_nation.clear();
        game.manager.birth_country = None;
        game.teams[0].football_nation.clear();
        game.players[0].football_nation.clear();
        game.players[0].birth_country = None;

        let save_id = sm.create_save(&game, "Legacy Identity Career").unwrap();
        let loaded = sm.load_game(&save_id).unwrap();

        assert_eq!(loaded.manager.nationality, "ENG");
        assert_eq!(loaded.manager.football_nation, "ENG");
        assert_eq!(loaded.manager.birth_country, None);
        assert_eq!(loaded.teams[0].football_nation, "ENG");
        assert_eq!(loaded.players[0].football_nation, "GB");
        assert_eq!(loaded.players[0].birth_country, None);
    }

    #[test]
    fn test_load_game_seeds_ai_loan_market_when_upgrading_format_v3_save() {
        let dir = tempfile::tempdir().unwrap();
        let saves_dir = dir.path().join("saves");
        let mut sm = SaveManager::init(&saves_dir).unwrap();
        let game = sample_game_with_ai_loan_candidates();
        let save_id = sm.create_save(&game, "Legacy Loan Market").unwrap();
        let db_path = saves_dir.join(format!("{save_id}.db"));

        {
            let db = GameDatabase::open(&db_path).unwrap();
            let mut meta = meta_repo::load_meta(db.conn()).unwrap().unwrap();
            meta.save_format_version = 3;
            meta_repo::upsert_meta(db.conn(), &meta).unwrap();
        }

        let loaded = sm.load_game(&save_id).unwrap();

        assert_eq!(
            loaded
                .players
                .iter()
                .filter(|player| {
                    player.team_id.as_deref() == Some("team-002") && player.loan_listed
                })
                .count(),
            2
        );
        assert!(
            loaded
                .players
                .iter()
                .filter(|player| player.team_id.as_deref() == Some("team-001"))
                .all(|player| !player.loan_listed)
        );

        let db = GameDatabase::open(&db_path).unwrap();
        let meta = meta_repo::load_meta(db.conn()).unwrap().unwrap();
        assert_eq!(
            meta.save_format_version,
            meta_repo::CURRENT_SAVE_FORMAT_VERSION
        );
        assert!(meta.save_format_version > 3);
    }

    #[test]
    fn test_load_game_seeds_the_sent_ledger_when_upgrading_a_pre_v5_save() {
        let dir = tempfile::tempdir().unwrap();
        let saves_dir = dir.path().join("saves");
        let mut sm = SaveManager::init(&saves_dir).unwrap();
        let mut game = sample_game();
        game.messages.push(domain::message::InboxMessage::new(
            "world_cup_champion_2030".to_string(),
            String::new(),
            String::new(),
            String::new(),
            "2030-07-15".to_string(),
        ));
        game.emitted_events.clear();
        let save_id = sm.create_save(&game, "Legacy Ledger").unwrap();
        let db_path = saves_dir.join(format!("{save_id}.db"));

        {
            let db = GameDatabase::open(&db_path).unwrap();
            let mut meta = meta_repo::load_meta(db.conn()).unwrap().unwrap();
            meta.save_format_version = 4;
            meta_repo::upsert_meta(db.conn(), &meta).unwrap();
        }

        let loaded = sm.load_game(&save_id).unwrap();

        assert!(loaded.emitted_events.contains("world_cup_champion_2030"));
    }

    /// Given a save written before games had a seed,
    /// When it is loaded, twice,
    /// Then it has a seed — the same one both times, derived from the save, so
    ///      an old career replays the same days however often it is opened.
    #[test]
    fn loading_a_pre_v7_save_gives_it_one_stable_seed() {
        let dir = tempfile::tempdir().unwrap();
        let saves_dir = dir.path().join("saves");
        let mut sm = SaveManager::init(&saves_dir).unwrap();
        let mut game = sample_game();
        game.seed = 0;
        let save_id = sm.create_save(&game, "Pre Seed").unwrap();
        let db_path = saves_dir.join(format!("{save_id}.db"));

        {
            let db = GameDatabase::open(&db_path).unwrap();
            let mut meta = meta_repo::load_meta(db.conn()).unwrap().unwrap();
            meta.save_format_version = 6;
            meta_repo::upsert_meta(db.conn(), &meta).unwrap();
        }

        let first = sm.load_game(&save_id).unwrap();
        let second = sm.load_game(&save_id).unwrap();

        assert_eq!(first.seed, ofm_core::seed::seed_for_unseeded_save(&save_id));
        assert_ne!(first.seed, 0);
        assert_eq!(second.seed, first.seed);

        // And it was written back: the derivation is deterministic, so the two loads
        // above agree whether or not anything was stored. Only the file can say the
        // seed is now a stored one rather than a recomputed one.
        let db = GameDatabase::open(&db_path).unwrap();
        let meta = meta_repo::load_meta(db.conn()).unwrap().unwrap();
        assert_eq!(meta.seed as u64, first.seed);
        assert_eq!(
            meta.save_format_version,
            meta_repo::CURRENT_SAVE_FORMAT_VERSION
        );
    }

    /// Twelve national teams with a friendly each today, named so that the order a save reloads
    /// them in (by name) is not the order they were made in.
    fn game_with_a_window_today() -> Game {
        let mut game = sample_game();
        game.clock.current_date = Utc.with_ymd_and_hms(2026, 9, 9, 0, 0, 0).unwrap();
        let today = "2026-09-09".to_string();
        let names = [
            "Zulu", "Alpha", "Yankee", "Bravo", "Xray", "Charlie", "Whiskey", "Delta", "Victor",
            "Echo", "Uniform", "Foxtrot",
        ];
        let mut teams: Vec<domain::national_team::NationalTeam> = names
            .iter()
            .enumerate()
            .map(|(n, name)| {
                domain::national_team::NationalTeam::new(
                    format!("nt-{n}"),
                    (*name).to_string(),
                    format!("C{n}"),
                    None,
                )
            })
            .collect();
        for pair in 0..6 {
            let (home, away) = (format!("nt-{}", pair * 2), format!("nt-{}", pair * 2 + 1));
            teams[pair * 2].fixtures.push(domain::league::Fixture {
                postponement: None,
                id: format!("ntf-{pair}"),
                competition_id: "international-friendlies".to_string(),
                matchday: 1,
                date: today.clone(),
                home_team_id: home,
                away_team_id: away,
                competition: domain::league::FixtureCompetition::InternationalNation,
                status: domain::league::FixtureStatus::Scheduled,
                result: None,
            });
        }
        game.national_teams = teams;
        game
    }

    fn friendly_scores(game: &Game) -> std::collections::BTreeMap<String, (u8, u8)> {
        game.national_teams
            .iter()
            .flat_map(|team| team.fixtures.iter())
            .filter_map(|fixture| {
                let result = fixture.result.as_ref()?;
                Some((
                    format!("{}-{}", fixture.home_team_id, fixture.away_team_id),
                    (result.home_goals, result.away_goals),
                ))
            })
            .collect()
    }

    /// Given national-team friendlies due today,
    /// When the game is saved and reloaded before the day is played — the .db hands the national
    ///      teams back in name order, not the order they were made in —
    /// Then the day plays out as it would have without the reload: each fixture has a stream of
    ///      its own, so no fixture depends on how many were played before it.
    #[test]
    fn a_reload_before_a_national_window_does_not_change_its_results() {
        let dir = tempfile::tempdir().unwrap();
        let mut sm = SaveManager::init(&dir.path().join("saves")).unwrap();
        let mut game = game_with_a_window_today();
        game.seed = 11;
        let save_id = sm.create_save(&game, "Window").unwrap();
        let mut reloaded = sm.load_game(&save_id).unwrap();
        assert_ne!(
            game.national_teams
                .iter()
                .map(|t| t.id.clone())
                .collect::<Vec<_>>(),
            reloaded
                .national_teams
                .iter()
                .map(|t| t.id.clone())
                .collect::<Vec<_>>(),
            "the fixture must reorder the teams or this proves nothing"
        );

        ofm_core::turn::process_day(&mut game);
        ofm_core::turn::process_day(&mut reloaded);

        let scores = friendly_scores(&game);
        assert_eq!(scores.len(), 6, "the window was played");
        assert!(
            scores
                .values()
                .collect::<std::collections::BTreeSet<_>>()
                .len()
                > 1,
            "the six fixtures were not all settled by one stream"
        );
        assert_eq!(scores, friendly_scores(&reloaded));
    }

    /// Given a save written before World Cups were drawn from the game's seed,
    /// When it is loaded, twice,
    /// Then it is marked to keep drawing them the old way, and the mark is in the file:
    ///      the career in progress keeps the field and groups it was promised.
    #[test]
    fn loading_a_pre_v8_save_keeps_its_old_world_cup_draw() {
        let dir = tempfile::tempdir().unwrap();
        let saves_dir = dir.path().join("saves");
        let mut sm = SaveManager::init(&saves_dir).unwrap();
        let save_id = sm
            .create_save(&sample_game(), "Pre World Cup Seed")
            .unwrap();
        let db_path = saves_dir.join(format!("{save_id}.db"));
        {
            let db = GameDatabase::open(&db_path).unwrap();
            let mut meta = meta_repo::load_meta(db.conn()).unwrap().unwrap();
            meta.save_format_version = 7;
            meta_repo::upsert_meta(db.conn(), &meta).unwrap();
        }

        let first = sm.load_game(&save_id).unwrap();
        let second = sm.load_game(&save_id).unwrap();

        assert!(first.legacy_world_cup_draw);
        assert!(second.legacy_world_cup_draw);
        let db = GameDatabase::open(&db_path).unwrap();
        let meta = meta_repo::load_meta(db.conn()).unwrap().unwrap();
        assert!(meta.legacy_world_cup_draw, "the mark was written back");
        assert_eq!(
            meta.save_format_version,
            meta_repo::CURRENT_SAVE_FORMAT_VERSION
        );
    }

    /// Twelve dormant leagues, each with one fixture today, held in an order that is not the
    /// order the .db hands them back in (priority, season descending, then name).
    fn game_with_dormant_leagues_today() -> Game {
        let mut game = sample_game();
        // Not an international-window date (9 September is one): a loaded save moves a match off
        // a window, and this test is about the reload not changing what is played.
        game.clock.current_date = Utc.with_ymd_and_hms(2026, 9, 16, 0, 0, 0).unwrap();
        // No players: a free agent in the save would be signed by a short squad on load, and the
        // reloaded game's clubs would no longer be the ones it is compared with.
        game.players.clear();
        let names = [
            "Zulu", "Alpha", "Yankee", "Bravo", "Xray", "Charlie", "Whiskey", "Delta", "Victor",
            "Echo", "Uniform", "Foxtrot",
        ];
        game.competitions.clear();
        for (n, name) in names.iter().enumerate() {
            let (home, away) = (format!("dh-{n}"), format!("da-{n}"));
            for id in [&home, &away] {
                game.teams.push(Team::new(
                    id.clone(),
                    format!("{id} FC"),
                    id.to_uppercase(),
                    "GB".to_string(),
                    "Town".to_string(),
                    "Ground".to_string(),
                    20_000,
                ));
            }
            let mut league = domain::league::League::new(
                format!("dormant-{n}"),
                (*name).to_string(),
                2026,
                &[home.clone(), away.clone()],
            );
            league.fixtures.push(domain::league::Fixture {
                postponement: None,
                id: format!("df-{n}"),
                competition_id: format!("dormant-{n}"),
                matchday: 1,
                date: "2026-09-16".to_string(),
                home_team_id: home,
                away_team_id: away,
                competition: domain::league::FixtureCompetition::League,
                status: domain::league::FixtureStatus::Scheduled,
                result: None,
            });
            game.competitions.push(league);
        }
        // With no scope set every competition is simulated in full. One active competition with
        // nothing to play today puts the twelve above outside it, which is what makes them dormant.
        game.competitions.insert(
            0,
            domain::league::League::new(
                "the-active-one".to_string(),
                "Mike".to_string(),
                2026,
                &["team-001".to_string()],
            ),
        );
        game.active_competition_ids = vec!["the-active-one".to_string()];
        // The legacy mirror a save keeps of the user's league: a reload rebuilds it from the
        // competitions, so the game it is compared with must start with the same one.
        game.sync_legacy_league();
        game
    }

    fn dormant_scores(game: &Game) -> std::collections::BTreeMap<String, (u8, u8)> {
        game.competitions
            .iter()
            .filter(|competition| competition.id.starts_with("dormant-"))
            .flat_map(|competition| competition.fixtures.iter())
            .filter_map(|fixture| {
                let result = fixture.result.as_ref()?;
                Some((
                    format!("{}-{}", fixture.home_team_id, fixture.away_team_id),
                    (result.home_goals, result.away_goals),
                ))
            })
            .collect()
    }

    /// Given dormant leagues with a fixture each today,
    /// When the game is saved and reloaded before the day is played — the .db hands competitions
    ///      back ordered by priority, season and name, not as they were made —
    /// Then the day plays out as it would have without the reload: each fixture has a stream of
    ///      its own, so none depends on how many were settled before it.
    #[test]
    fn a_reload_before_a_dormant_matchday_does_not_change_its_results() {
        let dir = tempfile::tempdir().unwrap();
        let mut sm = SaveManager::init(&dir.path().join("saves")).unwrap();
        let mut game = game_with_dormant_leagues_today();
        game.seed = 11;
        let save_id = sm.create_save(&game, "Dormant").unwrap();
        let mut reloaded = sm.load_game(&save_id).unwrap();
        let order = |g: &Game| {
            g.competitions
                .iter()
                .map(|c| c.id.clone())
                .collect::<Vec<_>>()
        };
        assert_ne!(
            order(&game),
            order(&reloaded),
            "the reload must reorder the competitions or this proves nothing"
        );

        game.league = None;
        reloaded.league = None;
        ofm_core::turn::process_day(&mut game);
        ofm_core::turn::process_day(&mut reloaded);

        let scores = dormant_scores(&game);
        assert_eq!(scores.len(), 12, "every dormant fixture was settled");
        // The positive control: the twelve fixtures were not all settled by one stream, so
        // equal results after a reload mean something.
        assert!(
            scores
                .values()
                .collect::<std::collections::BTreeSet<_>>()
                .len()
                > 1,
            "all twelve fixtures ended alike"
        );
        assert_eq!(scores, dormant_scores(&reloaded));
    }

    /// Given a career begun from an old save (a new game from a save),
    /// When it is loaded for that purpose,
    /// Then it is a new game, drawn from its own seed: the mark that keeps an old career's World
    ///      Cup draws is not carried into the new one.
    #[test]
    fn a_new_game_from_an_old_save_is_not_marked_legacy() {
        let dir = tempfile::tempdir().unwrap();
        let saves_dir = dir.path().join("saves");
        let mut sm = SaveManager::init(&saves_dir).unwrap();
        let save_id = sm.create_save(&sample_game(), "Old").unwrap();
        {
            let db = GameDatabase::open(&saves_dir.join(format!("{save_id}.db"))).unwrap();
            let mut meta = meta_repo::load_meta(db.conn()).unwrap().unwrap();
            meta.save_format_version = 7;
            meta_repo::upsert_meta(db.conn(), &meta).unwrap();
        }

        let fresh = sm.new_game_from_save(&save_id).unwrap();

        assert!(!fresh.legacy_world_cup_draw);
    }

    /// Given an old career that never had its browser tactics copied in (its save is unmarked)
    /// When a new game is begun from that save
    /// Then the new career is marked as already imported: it keeps the save's own tactics library
    ///      (#883) and must not pull in a browser library that belongs to some other career.
    #[test]
    fn a_new_game_from_a_save_never_imports_the_browser_tactics() {
        let dir = tempfile::tempdir().unwrap();
        let saves_dir = dir.path().join("saves");
        let mut sm = SaveManager::init(&saves_dir).unwrap();
        let mut old = sample_game();
        old.legacy_tactics_imported = false;
        let save_id = sm.create_save(&old, "Old").unwrap();

        let fresh = sm.new_game_from_save(&save_id).unwrap();

        assert!(fresh.legacy_tactics_imported);
    }

    /// Given a save written after World Cups were seeded from the game,
    /// When it is loaded,
    /// Then it is not marked: a new game re-rolls its World Cups from its own seed.
    #[test]
    fn loading_a_current_format_save_is_not_marked_legacy() {
        let dir = tempfile::tempdir().unwrap();
        let saves_dir = dir.path().join("saves");
        let mut sm = SaveManager::init(&saves_dir).unwrap();
        let save_id = sm.create_save(&sample_game(), "New").unwrap();

        let loaded = sm.load_game(&save_id).unwrap();

        assert!(!loaded.legacy_world_cup_draw);
    }

    /// The fallback is for saves that have no seed, not a reseed: a current-format
    /// save keeps the one it was given, or every load would change the game.
    #[test]
    fn loading_a_current_format_save_keeps_its_seed() {
        let dir = tempfile::tempdir().unwrap();
        let saves_dir = dir.path().join("saves");
        let mut sm = SaveManager::init(&saves_dir).unwrap();
        let mut game = sample_game();
        game.seed = 0xC0FF_EE00_1234_5678;
        let save_id = sm.create_save(&game, "Seeded").unwrap();

        let loaded = sm.load_game(&save_id).unwrap();

        assert_eq!(loaded.seed, 0xC0FF_EE00_1234_5678);
    }

    #[test]
    fn loading_a_pre_v6_save_floors_cash_to_sixteen_weeks_of_wages() {
        let dir = tempfile::tempdir().unwrap();
        let saves_dir = dir.path().join("saves");
        let mut sm = SaveManager::init(&saves_dir).unwrap();
        let mut game = sample_game();
        game.players[0].team_id = Some("team-001".to_string());
        game.players[0].stage_wage(5_000);
        game.teams[0].finance = 1_000;
        let save_id = sm.create_save(&game, "Pre Weekly Lock").unwrap();
        let db_path = saves_dir.join(format!("{save_id}.db"));

        {
            let db = GameDatabase::open(&db_path).unwrap();
            let mut meta = meta_repo::load_meta(db.conn()).unwrap().unwrap();
            meta.save_format_version = 5;
            meta_repo::upsert_meta(db.conn(), &meta).unwrap();
        }

        let loaded = sm.load_game(&save_id).unwrap();
        assert_eq!(
            loaded.teams[0].finance,
            5_000 * ofm_core::finances::MIN_OPENING_RUNWAY_WEEKS
        );

        let db = GameDatabase::open(&db_path).unwrap();
        let meta = meta_repo::load_meta(db.conn()).unwrap().unwrap();
        assert_eq!(
            meta.save_format_version,
            meta_repo::CURRENT_SAVE_FORMAT_VERSION
        );

        let loaded_again = sm.load_game(&save_id).unwrap();
        assert_eq!(
            loaded_again.teams[0].finance,
            5_000 * ofm_core::finances::MIN_OPENING_RUNWAY_WEEKS
        );
    }

    #[test]
    fn loading_a_current_format_save_does_not_apply_the_weekly_unit_runway_floor() {
        // Guard only: develop never topped up, so this also passed there.
        // Proof of the format-6 migration is the pre-v6 load tests above.
        let dir = tempfile::tempdir().unwrap();
        let saves_dir = dir.path().join("saves");
        let mut sm = SaveManager::init(&saves_dir).unwrap();
        let mut game = sample_game();
        game.players[0].team_id = Some("team-001".to_string());
        game.players[0].stage_wage(5_000);
        game.teams[0].finance = 1_000;
        let save_id = sm.create_save(&game, "Current Format").unwrap();

        let loaded = sm.load_game(&save_id).unwrap();
        assert_eq!(loaded.teams[0].finance, 1_000);
    }

    #[test]
    fn test_load_game_does_not_seed_a_current_save_whose_ledger_is_merely_empty() {
        // A career started from an existing save has an empty ledger and inherits
        // the world's `world_history`. Seeding on emptiness rather than on the
        // save format would take the previous career's World Cup winners as
        // already announced, and this one would never hear about them.
        let dir = tempfile::tempdir().unwrap();
        let saves_dir = dir.path().join("saves");
        let mut sm = SaveManager::init(&saves_dir).unwrap();
        let mut game = sample_game();
        game.world_history.record_world_cup_champion(
            domain::world_history::WorldCupChampionRecord {
                year: 2030,
                nation_code: "BRA".to_string(),
                nation_name: "Brazil".to_string(),
            },
        );
        game.emitted_events.clear();
        let save_id = sm.create_save(&game, "Fresh Career").unwrap();

        let loaded = sm.load_game(&save_id).unwrap();

        // Only the seed is under test: the sample club is below the squad floor,
        // so loading it rightly warns about that, and that warning is ledgered.
        assert!(
            !loaded.emitted_events.contains("world_cup_champion_2030"),
            "a current-format save must not be seeded from its world history, got {:?}",
            loaded.emitted_events
        );
    }

    #[test]
    fn test_save_game_updates_existing() {
        let dir = tempfile::tempdir().unwrap();
        let saves_dir = dir.path().join("saves");

        let mut sm = SaveManager::init(&saves_dir).unwrap();
        let mut game = sample_game();

        let save_id = sm.create_save(&game, "Career").unwrap();
        let old_checksum = sm.list_saves()[0].checksum.clone();

        // Advance the game
        game.clock.advance_days(7);
        game.manager.reputation = 999;

        sm.save_game(&game, &save_id).unwrap();

        let saves = sm.list_saves();
        assert_eq!(saves.len(), 1);
        // Checksum should change since data changed
        assert_ne!(saves[0].checksum, old_checksum);

        // Reload and verify
        let loaded = sm.load_game(&save_id).unwrap();
        assert_eq!(loaded.manager.reputation, 999);
    }

    #[test]
    fn test_save_and_load_roundtrips_all_managers() {
        let dir = tempfile::tempdir().unwrap();
        let saves_dir = dir.path().join("saves");

        let mut sm = SaveManager::init(&saves_dir).unwrap();
        let mut game = sample_game_with_league();

        let mut rival_team = Team::new(
            "team-003".to_string(),
            "Rivals City".to_string(),
            "RIV".to_string(),
            "GB".to_string(),
            "Manchester".to_string(),
            "Rivals Park".to_string(),
            42000,
        );
        rival_team.manager_id = Some("mgr-ai".to_string());
        game.teams.push(rival_team);

        let mut ai_manager = domain::manager::Manager::new(
            "mgr-ai".to_string(),
            "Marco".to_string(),
            "Rossi".to_string(),
            "1978-03-12".to_string(),
            "Italy".to_string(),
        );
        ai_manager.hire("team-003".to_string());
        game.managers.push(ai_manager);

        let save_id = sm.create_save(&game, "Manager World").unwrap();
        let loaded = sm.load_game(&save_id).unwrap();

        // Not an exact count: clubs without a manager are now given a
        // generated one, so the total depends on how many teams the fixture
        // has. What matters here is that the authored manager round-trips.
        assert!(loaded.managers.len() >= 2);
        assert!(
            loaded
                .managers
                .iter()
                .any(|manager| manager.id == "mgr-user")
        );
        assert!(loaded.managers.iter().any(|manager| {
            manager.id == "mgr-ai" && manager.team_id.as_deref() == Some("team-003")
        }));
    }

    #[test]
    fn test_load_game_backfills_missing_ai_managers() {
        let dir = tempfile::tempdir().unwrap();
        let saves_dir = dir.path().join("saves");

        let mut sm = SaveManager::init(&saves_dir).unwrap();
        let mut game = sample_game_with_league();

        let rival_team = Team::new(
            "team-003".to_string(),
            "Rivals City".to_string(),
            "RIV".to_string(),
            "GB".to_string(),
            "Manchester".to_string(),
            "Rivals Park".to_string(),
            42000,
        );
        game.teams.push(rival_team);

        let mut assistant = domain::staff::Staff::new(
            "staff-ai".to_string(),
            "Marco".to_string(),
            "Rossi".to_string(),
            "1978-03-12".to_string(),
            StaffRole::AssistantManager,
            StaffAttributes {
                coaching: 70,
                judging_ability: 60,
                judging_potential: 60,
                physiotherapy: 30,
            },
        );
        assistant.nationality = "Italy".to_string();
        assistant.team_id = Some("team-003".to_string());
        game.staff.push(assistant);

        let save_id = sm.create_save(&game, "Legacy Single Manager").unwrap();
        let loaded = sm.load_game(&save_id).unwrap();

        assert!(loaded.managers.len() >= 2);
        // The club gets a manager, but not by promoting its assistant: an
        // assistant manager stays an assistant, and a hand-authored one must
        // never be handed a job the author did not write.
        let manager = loaded
            .managers
            .iter()
            .find(|manager| manager.team_id.as_deref() == Some("team-003"))
            .expect("the club was left without a manager");
        let assistant = loaded
            .staff
            .iter()
            .find(|member| member.id == "staff-ai")
            .expect("the assistant was taken off the staff list");
        // Compared field by field against the assistant rather than to a name
        // literal: the promotion copied name *and* date of birth, so checking
        // only one of them would pass a half-regression.
        assert_ne!(
            (&manager.first_name, &manager.last_name),
            (&assistant.first_name, &assistant.last_name),
            "the manager took the assistant's name"
        );
        assert_ne!(
            manager.date_of_birth, assistant.date_of_birth,
            "the manager took the assistant's date of birth"
        );
        assert!(
            loaded
                .teams
                .iter()
                .find(|team| team.id == "team-003")
                .and_then(|team| team.manager_id.clone())
                .is_some()
        );

        // `load_game` seeds on every load and only resaves when something
        // changed, so everything above holds whether the backfill reached disk
        // or is quietly re-invented on each load. Loading a second time does not
        // separate those either: generation is deterministic, so a regenerated
        // manager comes back identical down to the id. Reading the file settles
        // it — the save itself has to carry the manager.
        let manager_id = manager.id.clone();
        let db = crate::game_database::GameDatabase::open(&saves_dir.join(format!("{save_id}.db")))
            .unwrap();
        let stored = crate::repositories::manager_repo::load_all_managers(db.conn()).unwrap();
        assert!(
            stored.iter().any(|candidate| candidate.id == manager_id),
            "the backfilled manager was never written to the save"
        );
        let stored_staff = crate::repositories::staff_repo::load_all_staff(db.conn()).unwrap();
        let stored_assistant = stored_staff
            .iter()
            .find(|member| member.id == "staff-ai")
            .expect("the assistant is missing from the save");
        assert_eq!(
            stored_assistant.role,
            StaffRole::AssistantManager,
            "the stored assistant's role changed"
        );
        assert_eq!(
            stored_assistant.team_id.as_deref(),
            Some("team-003"),
            "the stored assistant left the club"
        );
    }

    #[test]
    fn test_save_and_load_roundtrips_vacant_team_days() {
        let dir = tempfile::tempdir().unwrap();
        let saves_dir = dir.path().join("saves");

        let mut sm = SaveManager::init(&saves_dir).unwrap();
        let mut game = sample_game_with_league();
        game.vacant_team_days.insert("team-002".to_string(), 4);
        game.vacant_team_days.insert("team-003".to_string(), 2);

        let save_id = sm.create_save(&game, "Vacancy Tracker").unwrap();
        let loaded = sm.load_game(&save_id).unwrap();

        assert_eq!(loaded.vacant_team_days.get("team-002"), Some(&4));
        assert_eq!(loaded.vacant_team_days.get("team-003"), Some(&2));
    }

    /// Given a career whose job-offer clock stands at six days
    /// When it is saved and loaded through a fresh reader
    /// Then the clock still reads six, so the next offer arrives on the day it would have.
    ///
    /// Found by P4.5, which played a ten-season career and its reload side by side: before
    /// `game_meta.days_since_last_job_offer` a load restarted the clock and the offers moved.
    #[test]
    fn test_save_and_load_roundtrips_days_since_last_job_offer() {
        let dir = tempfile::tempdir().unwrap();
        let saves_dir = dir.path().join("saves");

        let mut sm = SaveManager::init(&saves_dir).unwrap();
        let mut game = sample_game_with_league();
        game.days_since_last_job_offer = Some(6);

        let save_id = sm.create_save(&game, "Offer Clock").unwrap();
        let loaded = SaveManager::init(&saves_dir)
            .unwrap()
            .load_game(&save_id)
            .unwrap();

        assert_eq!(loaded.days_since_last_job_offer, Some(6));
    }

    /// Given a job-offer clock that has not started, that is at its first day, and at values past
    /// any a game reaches (the u32 limits)
    /// When each is saved and loaded
    /// Then each reads back exactly, and "not started" stays distinct from "zero days".
    #[test]
    fn the_job_offer_clock_round_trips_absent_zero_and_extreme_values() {
        for clock in [None, Some(0), Some(1), Some(10), Some(11), Some(u32::MAX)] {
            let dir = tempfile::tempdir().unwrap();
            let saves_dir = dir.path().join("saves");
            let mut sm = SaveManager::init(&saves_dir).unwrap();
            let mut game = sample_game_with_league();
            game.days_since_last_job_offer = clock;
            let save_id = sm.create_save(&game, "Offer Clock").unwrap();

            let loaded = SaveManager::init(&saves_dir)
                .unwrap()
                .load_game(&save_id)
                .unwrap();

            assert_eq!(loaded.days_since_last_job_offer, clock, "clock {clock:?}");
        }
    }

    /// Given a career with the clock at four days
    /// When it is saved, loaded, advanced a day and saved again, five times over
    /// Then each load returns the clock the previous save held: nothing resets or drifts across
    /// repeated cycles.
    #[test]
    fn the_job_offer_clock_survives_repeated_save_and_load_cycles() {
        let dir = tempfile::tempdir().unwrap();
        let saves_dir = dir.path().join("saves");
        let mut sm = SaveManager::init(&saves_dir).unwrap();
        let mut game = sample_game_with_league();
        game.days_since_last_job_offer = Some(4);
        let save_id = sm.create_save(&game, "Offer Clock").unwrap();

        for expected in 4..9 {
            let mut loaded = SaveManager::init(&saves_dir)
                .unwrap()
                .load_game(&save_id)
                .unwrap();
            assert_eq!(loaded.days_since_last_job_offer, Some(expected));
            loaded.days_since_last_job_offer = Some(expected + 1);
            sm.save_game(&loaded, &save_id).unwrap();
        }
    }

    #[test]
    fn test_save_and_load_stats_state_roundtrip() {
        let dir = tempfile::tempdir().unwrap();
        let saves_dir = dir.path().join("saves");

        let mut sm = SaveManager::init(&saves_dir).unwrap();
        let game = sample_game_with_league();
        let stats = sample_stats_state();

        let save_id = sm
            .create_save_with_stats(&game, &stats, "Stats Career")
            .unwrap();

        let loaded_stats = sm.load_stats_state(&save_id).unwrap();

        assert_eq!(loaded_stats.player_matches.len(), 1);
        assert_eq!(loaded_stats.team_matches.len(), 1);
        assert_eq!(loaded_stats.player_matches[0].player_id, "p-001");
        assert_eq!(loaded_stats.player_matches[0].shots, 4);
        assert_eq!(loaded_stats.team_matches[0].team_id, "team-001");
        assert_eq!(loaded_stats.team_matches[0].shots_on_target, 6);
    }

    #[test]
    fn test_save_game_with_stats_updates_existing_and_roundtrips_stats() {
        let dir = tempfile::tempdir().unwrap();
        let saves_dir = dir.path().join("saves");

        let mut sm = SaveManager::init(&saves_dir).unwrap();
        let mut game = sample_game_with_league();
        let save_id = sm.create_save(&game, "Combined Save Career").unwrap();
        let old_checksum = sm.list_saves()[0].checksum.clone();

        game.clock.advance_days(3);
        game.manager.reputation = 777;

        let stats = sample_stats_state();
        sm.save_game_with_stats(&game, &stats, &save_id).unwrap();

        let saves = sm.list_saves();
        assert_eq!(saves.len(), 1);
        assert_ne!(saves[0].checksum, old_checksum);

        let loaded = sm.load_game(&save_id).unwrap();
        assert_eq!(loaded.manager.reputation, 777);

        let loaded_stats = sm.load_stats_state(&save_id).unwrap();
        assert_eq!(loaded_stats.player_matches.len(), 1);
        assert_eq!(loaded_stats.team_matches.len(), 1);
        assert_eq!(loaded_stats.player_matches[0].player_id, "p-001");
        assert_eq!(loaded_stats.team_matches[0].team_id, "team-001");
    }

    #[test]
    fn test_load_stats_state_without_saved_history_returns_empty_state() {
        let dir = tempfile::tempdir().unwrap();
        let saves_dir = dir.path().join("saves");

        let mut sm = SaveManager::init(&saves_dir).unwrap();
        let game = sample_game();
        let save_id = sm.create_save(&game, "Legacy Style Career").unwrap();

        let loaded_stats = sm.load_stats_state(&save_id).unwrap();

        assert!(loaded_stats.player_matches.is_empty());
        assert!(loaded_stats.team_matches.is_empty());
    }

    /// Reads the eleven straight out of the `.db`, so a test sees what was written, not what a
    /// load repaired.
    fn stored_starting_xi(saves_dir: &std::path::Path, save_id: &str) -> Vec<String> {
        let db = GameDatabase::open(&saves_dir.join(format!("{save_id}.db"))).unwrap();
        let json: String = db
            .conn()
            .query_row(
                "SELECT starting_xi_ids FROM teams WHERE id = ?1",
                params!["team-001"],
                |row| row.get(0),
            )
            .unwrap();
        serde_json::from_str(&json).unwrap()
    }

    fn ids(list: &[&str]) -> Vec<String> {
        list.iter().map(|id| id.to_string()).collect()
    }

    const INVERTED_FULL_BACKS_442: [&str; 11] = [
        "gk", "rb", "cb1", "cb2", "lb", "rm", "cm1", "cm2", "lm", "st1", "st2",
    ];
    const NATURAL_SIDES_442: [&str; 11] = [
        "gk", "lb", "cb1", "cb2", "rb", "lm", "cm1", "cm2", "rm", "st1", "st2",
    ];

    /// Given a manager who deliberately plays a left-back on the right and a right-back on the
    /// left (and the same on the wide midfield), when the career is saved, then the file holds
    /// that order exactly. The swap is a repair for old saves, not a rule about who may play where.
    #[test]
    fn test_create_save_keeps_a_deliberately_inverted_full_back_pair() {
        let dir = tempfile::tempdir().unwrap();
        let saves_dir = dir.path().join("saves");
        let mut sm = SaveManager::init(&saves_dir).unwrap();
        let game = sample_game_with_side_specific_starting_xi(true);

        let save_id = sm.create_save(&game, "Inverted Backs").unwrap();

        assert_eq!(
            stored_starting_xi(&saves_dir, &save_id),
            ids(&INVERTED_FULL_BACKS_442)
        );
    }

    /// Given an inverted pair already in a save, when the career is saved again over the same
    /// save, then the order is still the manager's.
    #[test]
    fn test_save_game_keeps_a_deliberately_inverted_pair_when_overwriting() {
        let dir = tempfile::tempdir().unwrap();
        let saves_dir = dir.path().join("saves");
        let mut sm = SaveManager::init(&saves_dir).unwrap();
        let natural = sample_game_with_side_specific_starting_xi(false);
        let save_id = sm.create_save(&natural, "Overwrite").unwrap();
        let inverted = sample_game_with_side_specific_starting_xi(true);

        sm.save_game(&inverted, &save_id).unwrap();

        assert_eq!(
            stored_starting_xi(&saves_dir, &save_id),
            ids(&INVERTED_FULL_BACKS_442)
        );
    }

    /// Given the new-game save path (the one that also stores statistics), when a career with an
    /// inverted full-back pair is saved, then the file holds the manager's order.
    #[test]
    fn test_create_save_with_stats_keeps_a_deliberately_inverted_pair() {
        let dir = tempfile::tempdir().unwrap();
        let saves_dir = dir.path().join("saves");
        let mut sm = SaveManager::init(&saves_dir).unwrap();
        let game = sample_game_with_side_specific_starting_xi(true);

        let save_id = sm
            .create_save_with_stats(&game, &StatsState::default(), "Inverted With Stats")
            .unwrap();

        assert_eq!(
            stored_starting_xi(&saves_dir, &save_id),
            ids(&INVERTED_FULL_BACKS_442)
        );
    }

    /// Given the in-game save button's path (`save_game_with_stats`, which `persist_active_game`
    /// calls), when it overwrites a save with an inverted pair, then the file holds the manager's
    /// order.
    #[test]
    fn test_save_game_with_stats_keeps_a_deliberately_inverted_pair() {
        let dir = tempfile::tempdir().unwrap();
        let saves_dir = dir.path().join("saves");
        let mut sm = SaveManager::init(&saves_dir).unwrap();
        let save_id = sm
            .create_save(&sample_game_with_side_specific_starting_xi(false), "Button")
            .unwrap();
        let inverted = sample_game_with_side_specific_starting_xi(true);

        sm.save_game_with_stats(&inverted, &StatsState::default(), &save_id)
            .unwrap();

        assert_eq!(
            stored_starting_xi(&saves_dir, &save_id),
            ids(&INVERTED_FULL_BACKS_442)
        );
    }

    /// Given a save written mid-match (`save_game_with_stats_and_match`), when the career has an
    /// inverted pair, then the file holds the manager's order.
    #[test]
    fn test_save_game_with_stats_and_match_keeps_a_deliberately_inverted_pair() {
        let dir = tempfile::tempdir().unwrap();
        let saves_dir = dir.path().join("saves");
        let mut sm = SaveManager::init(&saves_dir).unwrap();
        let save_id = sm
            .create_save(
                &sample_game_with_side_specific_starting_xi(false),
                "Mid match",
            )
            .unwrap();
        let inverted = sample_game_with_side_specific_starting_xi(true);

        sm.save_game_with_stats_and_match(&inverted, &StatsState::default(), &save_id, None)
            .unwrap();

        assert_eq!(
            stored_starting_xi(&saves_dir, &save_id),
            ids(&INVERTED_FULL_BACKS_442)
        );
    }

    fn put_stored_starting_xi(saves_dir: &std::path::Path, save_id: &str, xi: &[&str]) {
        let db = GameDatabase::open(&saves_dir.join(format!("{save_id}.db"))).unwrap();
        db.conn()
            .execute(
                "UPDATE teams SET starting_xi_ids = ?1 WHERE id = ?2",
                params![serde_json::to_string(&xi).unwrap(), "team-001"],
            )
            .unwrap();
    }

    fn loaded_starting_xi(sm: &mut SaveManager, save_id: &str) -> Vec<String> {
        sm.load_game(save_id)
            .unwrap()
            .teams
            .into_iter()
            .find(|team| team.id == "team-001")
            .unwrap()
            .starting_xi_ids
    }

    /// Given a save from before format 9 whose eleven has its mirrored side pairs the wrong way
    /// round (the state the repair was written for), when it is loaded, then the pairs are put
    /// right and the repaired order is written back.
    #[test]
    fn test_load_game_repairs_mirrored_starting_xi_order_in_a_pre_format_9_save() {
        let dir = tempfile::tempdir().unwrap();
        let saves_dir = dir.path().join("saves");
        let mut sm = SaveManager::init(&saves_dir).unwrap();
        let save_id = sm
            .create_save(
                &sample_game_with_side_specific_starting_xi(false),
                "Old Repair XI Career",
            )
            .unwrap();
        put_stored_starting_xi(&saves_dir, &save_id, &INVERTED_FULL_BACKS_442);
        stamp_format(&sm, &save_id, 8);

        let loaded = loaded_starting_xi(&mut sm, &save_id);

        assert_eq!(loaded, ids(&NATURAL_SIDES_442));
        assert_eq!(stored_starting_xi(&saves_dir, &save_id), loaded);
    }

    /// Given a current-format save in which the manager chose an inverted full-back pair, when it
    /// is loaded, then the order is untouched in memory and on disk.
    #[test]
    fn test_load_game_keeps_an_inverted_starting_xi_in_a_current_format_save() {
        let dir = tempfile::tempdir().unwrap();
        let saves_dir = dir.path().join("saves");
        let mut sm = SaveManager::init(&saves_dir).unwrap();
        let save_id = sm
            .create_save(
                &sample_game_with_side_specific_starting_xi(true),
                "Inverted On Load",
            )
            .unwrap();

        let loaded = loaded_starting_xi(&mut sm, &save_id);

        assert_eq!(loaded, ids(&INVERTED_FULL_BACKS_442));
        assert_eq!(stored_starting_xi(&saves_dir, &save_id), loaded);
    }

    /// Given a lineup the manager built the ordinary way, when it is saved and loaded, then it
    /// comes back identical.
    #[test]
    fn test_a_naturally_sided_starting_xi_round_trips_unchanged() {
        let dir = tempfile::tempdir().unwrap();
        let saves_dir = dir.path().join("saves");
        let mut sm = SaveManager::init(&saves_dir).unwrap();
        let save_id = sm
            .create_save(
                &sample_game_with_side_specific_starting_xi(false),
                "Natural Sides",
            )
            .unwrap();

        assert_eq!(
            loaded_starting_xi(&mut sm, &save_id),
            ids(&NATURAL_SIDES_442)
        );
    }

    /// Given inverted wingers in a 4-3-3 (a left winger on the right flank and the reverse), when
    /// the career is saved, quit, and loaded by a fresh save manager, then the wingers are where
    /// the manager put them.
    #[test]
    fn test_inverted_wingers_survive_save_quit_and_reload() {
        let dir = tempfile::tempdir().unwrap();
        let saves_dir = dir.path().join("saves");
        let inverted_433 = [
            "gk", "lb", "cb1", "cb2", "rb", "cm1", "cm2", "cm3", "rw", "st1", "lw",
        ];
        let save_id = {
            let mut sm = SaveManager::init(&saves_dir).unwrap();
            let mut game = sample_game_with_inverted_wingers();
            game.teams[0].starting_xi_ids = ids(&inverted_433);
            let save_id = sm.create_save(&game, "Inverted Wingers").unwrap();
            // A second write over the same save, as the in-game save button does.
            sm.save_game(&game, &save_id).unwrap();
            save_id
        };

        let mut reopened = SaveManager::init(&saves_dir).unwrap();

        assert_eq!(
            loaded_starting_xi(&mut reopened, &save_id),
            ids(&inverted_433)
        );
        assert_eq!(stored_starting_xi(&saves_dir, &save_id), ids(&inverted_433));
    }

    /// Given a save whose every other repair has already been written back,
    /// and an AI club that has since lost both its keepers to free agency,
    /// when the save is loaded, then the club signs two keepers back and the
    /// signings are in the `.db` — read from the file, because a reload would
    /// simply repair the world again. The first load settles every other
    /// load-time repair, so nothing but the squad floor can be what rewrote the
    /// file the second time.
    #[test]
    fn test_load_game_brings_a_short_ai_club_up_to_the_squad_floor_and_saves_it() {
        let dir = tempfile::tempdir().unwrap();
        let saves_dir = dir.path().join("saves");
        let mut sm = SaveManager::init(&saves_dir).unwrap();

        let mut game = sample_opening_save_without_youth_academy();
        game.teams.push(Team::new(
            "team-002".to_string(),
            "Keeperless Town".to_string(),
            "KPT".to_string(),
            "GB".to_string(),
            "Leeds".to_string(),
            "Town Ground".to_string(),
            10_000,
        ));
        // Both clubs sound: 2/5/5/3, fifteen seniors.
        for team_id in ["team-001", "team-002"] {
            for ((group, _), count) in ofm_core::squad_floor::MIN_PLAYERS_PER_GROUP
                .into_iter()
                .zip([2, 5, 5, 3])
            {
                for index in 0..count {
                    let mut player = make_opening_repair_player(
                        &format!("{team_id}-{group:?}-{index}"),
                        group.clone(),
                        "1998-01-01",
                    );
                    player.team_id = Some(team_id.to_string());
                    player.stage_contract_end(Some("2030-06-30".to_string()));
                    game.players.push(player);
                }
            }
        }
        // Seeded and normalised up front: AI managers seeded during a load are
        // re-normalised by the identity upgrade on every later load, which
        // would rewrite the file for a reason of its own and hide whether the
        // floor repair asked for the write.
        ofm_core::ai_hiring::seed_ai_managers(&mut game);
        ofm_core::football_identity::upgrade_game_football_identities(&mut game);
        let save_id = sm.create_save(&game, "Floor Career").unwrap();
        let mut settled = sm.load_game(&save_id).unwrap();

        for player in settled.players.iter_mut() {
            if player.id.starts_with("team-002-Goalkeeper") {
                // Released: his contract ends, which is a movement, not an edit.
                player
                    .record_movement(domain::player::PlayerMovementEntry::new(
                        "2026-07-01",
                        domain::player::PlayerMovementKind::Released,
                    ))
                    .unwrap();
                player.team_id = None;
            }
        }
        sm.save_game(&settled, &save_id).unwrap();
        let db_path = saves_dir.join(format!("{}.db", save_id));
        let db = GameDatabase::open(&db_path).unwrap();
        let before = GamePersistenceReader::read_game(&db).unwrap();
        assert!(
            !ofm_core::squad_floor::squad_shortfall(&before, "team-002").is_empty(),
            "the fixture must reach the file short of keepers"
        );
        drop(db);

        sm.load_game(&save_id).unwrap();

        let db = GameDatabase::open(&db_path).unwrap();
        let persisted = GamePersistenceReader::read_game(&db).unwrap();
        assert!(
            ofm_core::squad_floor::squad_shortfall(&persisted, "team-002").is_empty(),
            "the repaired squad was not written back"
        );
    }

    #[test]
    fn test_load_game_backfills_opening_youth_academy_for_legacy_save() {
        let dir = tempfile::tempdir().unwrap();
        let saves_dir = dir.path().join("saves");

        let mut sm = SaveManager::init(&saves_dir).unwrap();
        let game = sample_opening_save_without_youth_academy();
        let save_id = sm
            .create_save(&game, "Legacy Youth Academy Career")
            .unwrap();
        let db_path = saves_dir.join(format!("{}.db", save_id));

        let loaded = sm.load_game(&save_id).unwrap();
        let youth_players: Vec<_> = loaded
            .players
            .iter()
            .filter(|player| player.squad_role == SquadRole::Youth)
            .collect();

        assert_eq!(youth_players.len(), 3);
        assert!(
            youth_players
                .iter()
                .all(|player| player.position != Position::Goalkeeper)
        );

        let db = GameDatabase::open(&db_path).unwrap();
        let persisted = GamePersistenceReader::read_game(&db).unwrap();
        assert_eq!(
            persisted
                .players
                .iter()
                .filter(|player| player.squad_role == SquadRole::Youth)
                .count(),
            3
        );
    }

    #[test]
    fn test_load_game_does_not_backfill_opening_youth_academy_after_opening_window() {
        let dir = tempfile::tempdir().unwrap();
        let saves_dir = dir.path().join("saves");

        let mut sm = SaveManager::init(&saves_dir).unwrap();
        let mut game = sample_opening_save_without_youth_academy();
        game.clock.advance_days(31);

        let save_id = sm
            .create_save(&game, "Late Legacy Youth Academy Career")
            .unwrap();
        let loaded = sm.load_game(&save_id).unwrap();

        assert_eq!(
            loaded
                .players
                .iter()
                .filter(|player| player.squad_role == SquadRole::Youth)
                .count(),
            0
        );
    }

    #[test]
    fn test_delete_save() {
        let dir = tempfile::tempdir().unwrap();
        let saves_dir = dir.path().join("saves");

        let mut sm = SaveManager::init(&saves_dir).unwrap();
        let game = sample_game();

        let save_id = sm.create_save(&game, "To Delete").unwrap();
        assert_eq!(sm.list_saves().len(), 1);

        let deleted = sm.delete_save(&save_id).unwrap();
        assert!(deleted);
        assert!(sm.list_saves().is_empty());

        // File should be gone
        let db_path = saves_dir.join(format!("{}.db", save_id));
        assert!(!db_path.exists());
    }

    /// Given an index write that is replaced but not confirmed durable, when a career is
    /// deleted, then the database is kept: a power cut could restore an index that lists it.
    #[test]
    fn an_unconfirmed_index_removal_keeps_the_career_database() {
        let dir = tempfile::tempdir().unwrap();
        let saves_dir = dir.path().join("saves");
        let mut sm = SaveManager::init(&saves_dir).unwrap();
        let save_id = sm.create_save(&sample_game(), "Career").unwrap();
        crate::atomic_write::fail_directory_sync_on_this_thread(true);

        let deleted = sm.delete_save(&save_id);
        crate::atomic_write::fail_directory_sync_on_this_thread(false);

        assert_eq!(deleted, Ok(true));
        assert!(sm.list_saves().is_empty());
        assert!(saves_dir.join(format!("{save_id}.db")).exists());
        // A fresh reader of the index file sees the removal that was written before the sync failed.
        let on_disk = crate::save_index::load_index(&saves_dir.join("save_index.json"))
            .unwrap()
            .unwrap();
        assert!(on_disk.saves.is_empty());
    }

    /// Given the same ambiguous write on create, then the new career stays listed and its database
    /// is not deleted: removing it would leave the index pointing at nothing.
    #[test]
    fn an_unconfirmed_index_write_on_create_keeps_the_database_and_lists_it() {
        let dir = tempfile::tempdir().unwrap();
        let saves_dir = dir.path().join("saves");
        let mut sm = SaveManager::init(&saves_dir).unwrap();
        assert!(sm.load_saves().unwrap().is_empty());
        crate::atomic_write::fail_directory_sync_on_this_thread(true);

        let created = sm.create_save(&sample_game(), "Career");
        crate::atomic_write::fail_directory_sync_on_this_thread(false);

        let save_id = created.unwrap();
        assert_eq!(sm.list_saves().len(), 1);
        assert!(saves_dir.join(format!("{save_id}.db")).exists());
        let restarted = SaveManager::init(&saves_dir).unwrap();
        assert_eq!(restarted.list_saves().len(), 1);
        assert_eq!(restarted.list_saves()[0].id, save_id);
    }

    #[test]
    fn test_delete_nonexistent_save() {
        let dir = tempfile::tempdir().unwrap();
        let saves_dir = dir.path().join("saves");

        let mut sm = SaveManager::init(&saves_dir).unwrap();
        let deleted = sm.delete_save("nonexistent").unwrap();
        assert!(!deleted);
    }

    #[test]
    fn test_load_nonexistent_save_uses_backend_key() {
        let dir = tempfile::tempdir().unwrap();
        let saves_dir = dir.path().join("saves");

        let mut sm = SaveManager::init(&saves_dir).unwrap();
        let result = sm.load_game("nonexistent");
        assert_eq!(
            result.unwrap_err(),
            "be.error.saveNotFound?saveId=nonexistent"
        );
    }

    #[test]
    fn test_save_to_nonexistent_save_uses_backend_key() {
        let dir = tempfile::tempdir().unwrap();
        let saves_dir = dir.path().join("saves");

        let mut sm = SaveManager::init(&saves_dir).unwrap();
        let game = sample_game();
        let result = sm.save_game(&game, "nonexistent");
        assert_eq!(
            result.unwrap_err(),
            "be.error.saveNotFound?saveId=nonexistent"
        );
    }

    #[test]
    fn test_load_stats_for_nonexistent_save_uses_backend_key() {
        let dir = tempfile::tempdir().unwrap();
        let saves_dir = dir.path().join("saves");

        let mut sm = SaveManager::init(&saves_dir).unwrap();
        let result = sm.load_stats_state("nonexistent");

        assert_eq!(
            result.unwrap_err(),
            "be.error.saveNotFound?saveId=nonexistent"
        );
    }

    #[test]
    fn test_multiple_saves() {
        let dir = tempfile::tempdir().unwrap();
        let saves_dir = dir.path().join("saves");

        let mut sm = SaveManager::init(&saves_dir).unwrap();
        let game = sample_game();

        let id1 = sm.create_save(&game, "Career 1").unwrap();
        let id2 = sm.create_save(&game, "Career 2").unwrap();
        let id3 = sm.create_save(&game, "Career 3").unwrap();

        assert_eq!(sm.list_saves().len(), 3);
        assert_ne!(id1, id2);
        assert_ne!(id2, id3);

        // Delete one
        sm.delete_save(&id2).unwrap();
        assert_eq!(sm.list_saves().len(), 2);

        // Others still loadable
        sm.load_game(&id1).unwrap();
        sm.load_game(&id3).unwrap();
    }

    #[test]
    fn test_index_persists_across_reinit() {
        let dir = tempfile::tempdir().unwrap();
        let saves_dir = dir.path().join("saves");

        // Create a save
        {
            let mut sm = SaveManager::init(&saves_dir).unwrap();
            let game = sample_game();
            sm.create_save(&game, "Persistent Career").unwrap();
        }

        // Re-init — should find the save in the index
        let sm = SaveManager::init(&saves_dir).unwrap();
        assert_eq!(sm.list_saves().len(), 1);
        assert_eq!(sm.list_saves()[0].name, "Persistent Career");
    }

    #[test]
    fn test_game_with_objectives_roundtrip() {
        let dir = tempfile::tempdir().unwrap();
        let saves_dir = dir.path().join("saves");

        let mut sm = SaveManager::init(&saves_dir).unwrap();
        let mut game = sample_game();
        game.board_objectives.push(BoardObjective {
            id: "obj-001".to_string(),
            description: "Finish top 4".to_string(),
            target: 4,
            objective_type: ObjectiveType::LeaguePosition,
            met: false,
        });

        let save_id = sm.create_save(&game, "With Objectives").unwrap();
        let loaded = sm.load_game(&save_id).unwrap();

        assert_eq!(loaded.board_objectives.len(), 1);
        assert_eq!(loaded.board_objectives[0].description, "Finish top 4");
    }

    #[test]
    fn test_game_with_scouting_roundtrip() {
        let dir = tempfile::tempdir().unwrap();
        let saves_dir = dir.path().join("saves");

        let mut sm = SaveManager::init(&saves_dir).unwrap();
        let mut game = sample_game();
        game.scouting_assignments.push(ScoutingAssignment {
            id: "sa-001".to_string(),
            scout_id: "staff-001".to_string(),
            player_id: "p-001".to_string(),
            days_remaining: 7,
        });
        game.youth_scouting_assignments
            .push(YouthScoutingAssignment {
                id: "ysa-001".to_string(),
                scout_id: "staff-001".to_string(),
                region: ofm_core::game::YouthScoutingRegion::Domestic,
                objective: ofm_core::game::YouthScoutingObjective::Balanced,
                target_position: Some(domain::player::Position::Defender),
                days_remaining: 5,
            });

        let save_id = sm.create_save(&game, "With Scouting").unwrap();
        let loaded = sm.load_game(&save_id).unwrap();

        assert_eq!(loaded.scouting_assignments.len(), 1);
        assert_eq!(loaded.scouting_assignments[0].days_remaining, 7);
        assert_eq!(loaded.youth_scouting_assignments.len(), 1);
        assert_eq!(
            loaded.youth_scouting_assignments[0].target_position,
            Some(domain::player::Position::Defender)
        );
        assert_eq!(loaded.youth_scouting_assignments[0].days_remaining, 5);
    }

    /// Given a game with a scouted player
    /// When it is saved and loaded from the .db
    /// Then the date and the full attribute snapshot come back
    #[test]
    fn scouted_players_survive_save_and_load() {
        let dir = tempfile::tempdir().unwrap();
        let mut sm = SaveManager::init(&dir.path().join("saves")).unwrap();
        let mut game = sample_game();
        let mut attributes = game.players[0].attributes.clone();
        attributes.pace = 91;
        attributes.composure = 33;
        game.scouted_players.push(ofm_core::game::ScoutedPlayer {
            player_id: game.players[0].id.clone(),
            scouted_on: "2026-08-10".to_string(),
            attributes,
        });

        let save_id = sm.create_save(&game, "Scouted").unwrap();
        let loaded = sm.load_game(&save_id).unwrap();

        assert_eq!(loaded.scouted_players.len(), 1);
        assert_eq!(loaded.scouted_players[0].scouted_on, "2026-08-10");
        assert_eq!(loaded.scouted_players[0].attributes.pace, 91);
        assert_eq!(loaded.scouted_players[0].attributes.composure, 33);
    }

    /// Given a dossier holding a report with ranges and a shortlisted player
    /// When the game is saved and loaded from the .db
    /// Then the report (ranges, confidence inputs, strengths) and the shortlist come back exactly,
    ///      and a new career from the save starts with an empty dossier.
    #[test]
    fn the_scouting_dossier_survives_save_and_load() {
        use ofm_core::scouting_dossier::{Range, ScoutReport, ShortlistEntry};
        let dir = tempfile::tempdir().unwrap();
        let mut sm = SaveManager::init(&dir.path().join("saves")).unwrap();
        let mut game = sample_game();
        let player_id = game.players[0].id.clone();
        let report = ScoutReport {
            player_id: player_id.clone(),
            scout_id: "scout-1".into(),
            scout_name: "Alex Scout".into(),
            scouted_on: "2026-08-10".into(),
            judging_ability: 71,
            judging_potential: 64,
            reports: 2,
            ability: Range { low: 61, high: 69 },
            potential: Some(Range { low: 70, high: 84 }),
            age: 19,
            strengths: vec!["pace".into(), "vision".into()],
            weaknesses: vec!["aerial".into()],
        };
        game.scouting_dossier.reports.push(report.clone());
        game.scouting_dossier.shortlist.push(ShortlistEntry {
            player_id,
            added_on: "2026-08-11".into(),
        });

        let save_id = sm.create_save(&game, "Dossier").unwrap();
        let loaded = sm.load_game(&save_id).unwrap();

        assert_eq!(loaded.scouting_dossier, game.scouting_dossier);
        assert_eq!(loaded.scouting_dossier.reports[0], report);

        let fresh = sm.new_game_from_save(&save_id).unwrap();
        assert!(fresh.scouting_dossier.reports.is_empty());
        assert!(fresh.scouting_dossier.shortlist.is_empty());
    }

    /// Given a save with scouted players
    /// When a new career starts from it
    /// Then the new career has scouted nobody
    #[test]
    fn a_new_career_from_a_save_starts_with_nobody_scouted() {
        let dir = tempfile::tempdir().unwrap();
        let mut sm = SaveManager::init(&dir.path().join("saves")).unwrap();
        let mut game = sample_game();
        game.scouted_players.push(ofm_core::game::ScoutedPlayer {
            player_id: game.players[0].id.clone(),
            scouted_on: "2026-08-10".to_string(),
            attributes: game.players[0].attributes.clone(),
        });
        let save_id = sm.create_save(&game, "Scouted").unwrap();

        let fresh = sm.new_game_from_save(&save_id).unwrap();

        assert!(fresh.scouted_players.is_empty());
    }

    /// Given a source career whose job-offer clock stands at seven days
    /// When a new career is started from that save
    /// Then its clock is not running: the new game's first offer follows a fresh game's schedule,
    /// not the old career's.
    #[test]
    fn a_new_career_from_a_save_does_not_inherit_the_job_offer_clock() {
        let dir = tempfile::tempdir().unwrap();
        let mut sm = SaveManager::init(&dir.path().join("saves")).unwrap();
        let mut game = sample_game();
        game.days_since_last_job_offer = Some(7);
        let save_id = sm.create_save(&game, "Source Save").unwrap();
        assert_eq!(
            sm.load_game(&save_id).unwrap().days_since_last_job_offer,
            Some(7),
            "the fixture must reach the new-career path with a clock running"
        );

        let new_game = sm.new_game_from_save(&save_id).unwrap();

        assert_eq!(new_game.days_since_last_job_offer, None);
    }

    #[test]
    fn test_new_game_from_save_strips_session_data() {
        let dir = tempfile::tempdir().unwrap();
        let saves_dir = dir.path().join("saves");

        let mut sm = SaveManager::init(&saves_dir).unwrap();
        let mut game = sample_game();

        // Add session-specific data
        game.clock.advance_days(30);
        game.board_objectives.push(BoardObjective {
            id: "obj-1".to_string(),
            description: "Win".to_string(),
            target: 10,
            objective_type: ObjectiveType::Wins,
            met: false,
        });
        game.scouting_assignments.push(ScoutingAssignment {
            id: "sa-1".to_string(),
            scout_id: "staff-001".to_string(),
            player_id: "p-001".to_string(),
            days_remaining: 5,
        });
        game.youth_scouting_assignments
            .push(YouthScoutingAssignment {
                id: "ysa-1".to_string(),
                scout_id: "staff-001".to_string(),
                region: ofm_core::game::YouthScoutingRegion::Domestic,
                objective: ofm_core::game::YouthScoutingObjective::Balanced,
                target_position: Some(domain::player::Position::Forward),
                days_remaining: 6,
            });
        game.manager.reputation = 999;
        game.emitted_events.insert("board_objectives_1".to_string());

        let save_id = sm.create_save(&game, "Source Save").unwrap();

        // Create new game from this save
        let new_game = sm.new_game_from_save(&save_id).unwrap();

        // Session data should be stripped
        assert!(new_game.messages.is_empty());
        assert!(new_game.news.is_empty());
        assert!(new_game.scouting_assignments.is_empty());
        assert!(new_game.youth_scouting_assignments.is_empty());
        assert!(new_game.board_objectives.is_empty());
        // The sent-ledger is session state too: carried over, the new career would
        // never receive its own board objectives briefing.
        assert!(new_game.emitted_events.is_empty());
        assert!(new_game.league.is_none());

        // Clock should be reset
        assert_eq!(new_game.clock.current_date, new_game.clock.start_date);

        // World data should be preserved
        assert_eq!(new_game.teams.len(), 1);
        assert_eq!(new_game.teams[0].name, "London FC");
        assert_eq!(new_game.players.len(), 1);
        assert_eq!(new_game.staff.len(), 1);

        // Manager should be reset
        assert_eq!(new_game.manager.satisfaction, 100);
        assert_eq!(new_game.manager.fan_approval, 50);

        // Player stats should be reset
        assert!(!new_game.players[0].transfer_listed);
        assert!(!new_game.players[0].loan_listed);
    }

    /// Given a save in which a senior is on loan and his parent gave up the place held for his return
    /// When a new career is started from the save
    /// Then he comes home unregistered; and a senior whose place was held comes home registered.
    #[test]
    fn a_new_game_from_a_save_does_not_return_a_loanee_to_a_place_that_was_given_up() {
        let dir = tempfile::tempdir().unwrap();
        let mut sm = SaveManager::init(&dir.path().join("saves")).unwrap();
        let mut game = sample_game();
        let mut second = game.players[0].clone();
        second.id = "p-held".to_string();
        game.players.push(second);
        for (index, held) in [(0, false), (1, true)] {
            let player = &mut game.players[index];
            player.team_id = Some("elsewhere".to_string());
            player.active_loan = Some(domain::player::ActiveLoan {
                parent_team_id: "team-001".to_string(),
                loan_team_id: "elsewhere".to_string(),
                loan_team_name: None,
                start_date: "2026-08-01".to_string(),
                end_date: "2027-06-30".to_string(),
                wage_contribution_pct: 50,
                buy_option_fee: None,
                loan_start_minutes: 0,
                loan_start_appearances: 0,
                development_reported_minutes: 0,
                development_reported_appearances: 0,
                terms_source: domain::player::LoanTermsSource::Agreed,
                return_place_held: held,
            });
        }
        let save_id = sm.create_save(&game, "Loans").unwrap();

        let fresh = sm.new_game_from_save(&save_id).unwrap();

        let role = |id: &str| {
            fresh
                .players
                .iter()
                .find(|p| p.id == id)
                .unwrap()
                .squad_role
        };
        assert_eq!(
            role(&game.players[0].id),
            domain::player::SquadRole::Unregistered
        );
        assert_eq!(role("p-held"), domain::player::SquadRole::Senior);
    }

    #[test]
    fn test_new_game_from_save_reseeds_ai_loan_market() {
        let dir = tempfile::tempdir().unwrap();
        let saves_dir = dir.path().join("saves");
        let mut sm = SaveManager::init(&saves_dir).unwrap();
        let mut game = sample_game_with_ai_loan_candidates();
        for player in &mut game.players {
            player.loan_listed = false;
        }
        let save_id = sm.create_save(&game, "Reusable World").unwrap();

        let new_game = sm.new_game_from_save(&save_id).unwrap();

        assert_eq!(
            new_game
                .players
                .iter()
                .filter(|player| {
                    player.team_id.as_deref() == Some("team-002") && player.loan_listed
                })
                .count(),
            2
        );
    }

    #[test]
    fn test_new_game_from_nonexistent_save() {
        let dir = tempfile::tempdir().unwrap();
        let saves_dir = dir.path().join("saves");

        let mut sm = SaveManager::init(&saves_dir).unwrap();
        let result = sm.new_game_from_save("nonexistent");
        assert!(result.is_err());
    }

    #[test]
    fn test_load_game_cleans_stale_league_rows() {
        let dir = tempfile::tempdir().unwrap();
        let saves_dir = dir.path().join("saves");

        let mut sm = SaveManager::init(&saves_dir).unwrap();
        let game = sample_game_with_league();
        let save_id = sm.create_save(&game, "League Cleanup Career").unwrap();
        let db_path = saves_dir.join(format!("{}.db", save_id));

        {
            let db = GameDatabase::open(&db_path).unwrap();
            db.conn()
                .execute(
                    "INSERT INTO league (id, name, season) VALUES (?1, ?2, ?3)",
                    rusqlite::params!["league-stale", "Premier Division", 2026],
                )
                .unwrap();
            db.conn()
                .execute(
                    "INSERT INTO fixtures (id, league_id, matchday, date, home_team_id, away_team_id, status, result)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                    rusqlite::params![
                        "fix-stale",
                        "league-stale",
                        1,
                        "2026-08-15",
                        "team-001",
                        "team-002",
                        "Completed",
                        None::<String>,
                    ],
                )
                .unwrap();
        }

        let loaded = sm.load_game(&save_id).unwrap();
        let loaded_league = loaded.league.expect("league should load");

        assert_eq!(loaded_league.id, "league-current");
        assert_eq!(loaded_league.season, 2027);
        assert_eq!(loaded_league.fixtures.len(), 1);
        assert_eq!(loaded_league.fixtures[0].id, "fix-current");

        let db = GameDatabase::open(&db_path).unwrap();
        let league_count: i64 = db
            .conn()
            .query_row("SELECT COUNT(*) FROM league", [], |row| row.get(0))
            .unwrap();
        let fixture_count: i64 = db
            .conn()
            .query_row("SELECT COUNT(*) FROM fixtures", [], |row| row.get(0))
            .unwrap();

        assert_eq!(league_count, 1);
        assert_eq!(fixture_count, 1);
    }

    #[test]
    fn load_game_backfills_opening_balances_from_the_legacy_ledger() {
        use domain::finance::CashKind;
        use domain::team::{FinancialTransaction, FinancialTransactionKind};

        let dir = tempfile::tempdir().unwrap();
        let saves_dir = dir.path().join("saves");
        let mut sm = SaveManager::init(&saves_dir).unwrap();

        let mut game = sample_game();
        game.teams[0].finance = 1_000_000;
        game.teams[0].financial_ledger.push(FinancialTransaction {
            date: "2026-01-01".to_string(),
            description: "prize".to_string(),
            amount: 5_000_000,
            kind: FinancialTransactionKind::PrizeMoney,
        });
        let save_id = sm.create_save(&game, "Opening Balance Career").unwrap();

        let loaded = sm.load_game(&save_id).unwrap();
        assert_eq!(loaded.cash_journal.cash_for(&loaded.teams[0].id), 1_000_000);
        assert!(loaded.cash_journal_dirty_ids.is_empty());
        let opening = loaded
            .cash_journal
            .iter()
            .find(|post| post.kind == CashKind::OpeningBalance)
            .expect("opening balance");
        assert_eq!(opening.amount, -4_000_000);

        let loaded_again = sm.load_game(&save_id).unwrap();
        assert_eq!(loaded_again.cash_journal.len(), loaded.cash_journal.len());
    }
    /// Given a finished edition in a saved career, when saved again after its competition
    /// restarts and reloaded, then the frozen record is still there, byte for byte.
    #[test]
    fn edition_archive_survives_save_load_and_competition_restart() {
        let dir = tempfile::tempdir().unwrap();
        let mut manager = SaveManager::init(&dir.path().join("saves")).unwrap();
        let mut game = sample_game_with_league();
        game.competitions = vec![game.league.clone().unwrap()];
        let competition = &game.competitions[0];
        game.edition_archive
            .push(domain::edition_archive::CompletedEdition {
                competition_id: competition.id.clone(),
                season: competition.season,
                completed_on: "2033-06-30".into(),
                champion_id: "champion-club".into(),
                participant_ids: competition.participant_ids.clone(),
                standings: competition.sorted_standings(),
                groups: Vec::new(),
                knockout_rounds: Vec::new(),
                fixtures: Vec::new(),
                movements: None,
                league_phase: None,
            });
        let id = manager.create_save(&game, "Archive").unwrap();

        game.competitions[0].season += 1;
        game.competitions[0].fixtures.clear();
        manager.save_game(&game, &id).unwrap();
        let loaded = manager.load_game(&id).unwrap();

        assert_eq!(
            serde_json::to_value(&loaded.edition_archive).unwrap(),
            serde_json::to_value(&game.edition_archive).unwrap()
        );
        assert_eq!(loaded.edition_archive.len(), 1);
    }

    /// Given a division with authored rules, a withdrawn reserve side and a cup with its draw and
    /// dates, and an archived edition that remembers what the boundary moved, when the career is
    /// saved and reloaded, then every rule and every record is there unchanged.
    #[test]
    fn competition_rules_and_season_movements_survive_save_and_load() {
        use domain::competition_rules::*;
        let dir = tempfile::tempdir().unwrap();
        let mut manager = SaveManager::init(&dir.path().join("saves")).unwrap();
        let mut game = sample_game_with_league();
        let mut division = game.league.clone().unwrap();
        division.rules.tiebreakers = vec![
            Tiebreaker::Points,
            Tiebreaker::HeadToHeadPoints,
            Tiebreaker::GoalDifference,
            Tiebreaker::Lots,
        ];
        division.rules.ladder = LadderRules {
            boundaries: vec![SeasonBoundary {
                from_season: 2026,
                rule: BoundaryRule {
                    promoted_direct: 2,
                    promotion_playoff: Some(PromotionPlayoff {
                        from_rank: 3,
                        to_rank: 6,
                        round_legs: 2,
                        final_legs: 1,
                    }),
                    relegated_direct: 3,
                    barrage: None,
                    status: RuleStatus::Unverified,
                    note: "assumed".into(),
                },
            }],
        };
        division.rules.reserve_sides = vec![ReserveSide {
            team_id: "b-team".into(),
            parent_id: "parent".into(),
        }];
        division.rules.withdrawn_sides = vec![WithdrawnSide {
            team_id: "b-team".into(),
            since_season: 2029,
        }];
        let mut cup = division.clone();
        cup.id = "cup".into();
        cup.kind = domain::league::CompetitionType::Cup;
        cup.rules.format = domain::league::CompetitionFormat::Knockout;
        cup.rules.cup = CupRules {
            draw: DrawMode::Random,
            feeder_ids: vec![division.id.clone()],
            exclude_reserve_sides: true,
            round_dates: vec![
                MonthDay { month: 5, day: 22 },
                MonthDay { month: 4, day: 21 },
            ],
            draw_salt: 424242,
            note: "reduced".into(),
        };
        game.competitions = vec![division.clone(), cup];
        game.edition_archive
            .push(domain::edition_archive::CompletedEdition {
                competition_id: division.id.clone(),
                season: division.season,
                completed_on: "2033-06-30".into(),
                champion_id: "champion-club".into(),
                participant_ids: division.participant_ids.clone(),
                standings: Vec::new(),
                groups: Vec::new(),
                knockout_rounds: Vec::new(),
                fixtures: Vec::new(),
                movements: Some(BoundaryMovements {
                    upper_competition_id: "top".into(),
                    lower_competition_id: division.id.clone(),
                    season: division.season,
                    promoted_direct: vec!["a".into(), "b".into()],
                    promoted_playoff: vec!["c".into()],
                    relegated_direct: vec!["x".into()],
                    relegated_barrage: vec!["y".into()],
                    ties: vec![PlayoffTie {
                        stage: "Final".into(),
                        home_team_id: "c".into(),
                        away_team_id: "d".into(),
                        legs: vec![(1, 1)],
                        penalties: Some((4, 3)),
                        winner_id: "c".into(),
                    }],
                    reserves_blocked: vec!["b-team".into()],
                    reserves_forced_down: vec![],
                    reserves_readmitted: vec![],
                }),
                league_phase: None,
            });
        let id = manager.create_save(&game, "Rules").unwrap();
        let loaded = manager.load_game(&id).unwrap();

        for (before, after) in game.competitions.iter().zip(&loaded.competitions) {
            assert_eq!(
                serde_json::to_value(&before.rules).unwrap(),
                serde_json::to_value(&after.rules).unwrap(),
                "{}",
                before.id
            );
        }
        assert_eq!(
            serde_json::to_value(&loaded.edition_archive).unwrap(),
            serde_json::to_value(&game.edition_archive).unwrap()
        );
        let loaded_cup = loaded.competitions.iter().find(|c| c.id == "cup").unwrap();
        assert_eq!(loaded_cup.rules.cup.draw_salt, 424242);
        assert_eq!(loaded_cup.rules.cup.draw, DrawMode::Random);
    }

    fn archived_veteran(id: &str, full_name: &str) -> domain::retired_player::RetiredPlayer {
        let mut player = sample_game().players[0].clone();
        player.id = id.to_string();
        player.full_name = full_name.to_string();
        player.retired = true;
        player.team_id = None;
        domain::retired_player::RetiredPlayer::from_player(&player, "2035-06-30", 2035)
    }

    fn rows(connection: &rusqlite::Connection, sql: &str, id: &str) -> i64 {
        connection
            .query_row(sql, [id], |row| row.get(0))
            .expect("the query runs")
    }

    /// Given an archived retiree who is still a row in `players`, when the career is saved,
    /// then a second connection finds one `retired_players` row and no active `players` row.
    #[test]
    fn saving_moves_an_archived_player_out_of_the_active_table() {
        let dir = tempfile::tempdir().unwrap();
        let mut manager = SaveManager::init(&dir.path().join("saves")).unwrap();
        let mut game = sample_game();
        let mut retiree = game.players[0].clone();
        retiree.id = "p-retired".into();
        retiree.retired = true;
        retiree.team_id = None;
        game.retired_players
            .push(domain::retired_player::RetiredPlayer::from_player(
                &retiree,
                "2035-06-30",
                2035,
            ));
        game.players.push(retiree);
        let id = manager.create_save(&game, "Archive").unwrap();

        let reader = rusqlite::Connection::open(manager.save_db_path(&id).unwrap()).unwrap();
        assert_eq!(
            rows(
                &reader,
                "SELECT COUNT(*) FROM retired_players WHERE player_id = ?1",
                "p-retired"
            ),
            1
        );
        assert_eq!(
            rows(
                &reader,
                "SELECT COUNT(*) FROM players WHERE id = ?1",
                "p-retired"
            ),
            0
        );
        assert_eq!(
            rows(
                &reader,
                "SELECT COUNT(*) FROM players WHERE id = ?1",
                &game.players[0].id
            ),
            1,
            "an active player is not touched"
        );
    }

    /// Given a career owing an unpaid instalment, a paid one and a live sell-on clause, and an
    /// offer carrying non-default terms,
    /// When it is saved, loaded, and saved and loaded again,
    /// Then every obligation and the offer's terms survive both trips unchanged.
    #[test]
    fn transfer_obligations_and_offer_terms_survive_save_and_load() {
        use domain::transfer_terms::{TransferObligation, TransferTerms};
        let dir = tempfile::tempdir().unwrap();
        let mut manager = SaveManager::init(&dir.path().join("saves")).unwrap();
        let mut game = sample_game();
        game.transfer_obligations = vec![
            TransferObligation::Instalment {
                id: "i-1".to_string(),
                player_id: "p1".to_string(),
                payer_team_id: "team-a".to_string(),
                payee_team_id: "team-b".to_string(),
                amount: 1_000_000,
                due: "2027-08-01".to_string(),
                number: 2,
                of: 3,
                paid_on: None,
            },
            TransferObligation::Instalment {
                id: "i-0".to_string(),
                player_id: "p1".to_string(),
                payer_team_id: "team-a".to_string(),
                payee_team_id: "team-b".to_string(),
                amount: 1_000_000,
                due: "2026-08-01".to_string(),
                number: 1,
                of: 3,
                paid_on: Some("2026-08-01".to_string()),
            },
            TransferObligation::SellOn {
                id: "s-1".to_string(),
                player_id: "p1".to_string(),
                holder_team_id: "team-a".to_string(),
                beneficiary_team_id: "team-b".to_string(),
                pct: 20,
                settled_on: None,
            },
        ];
        let mut offer = domain::player::TransferOffer {
            id: "o-1".to_string(),
            from_team_id: "team-a".to_string(),
            fee: 3_000_000,
            wage_offered: 0,
            last_manager_fee: None,
            negotiation_round: 1,
            suggested_counter_fee: None,
            status: domain::player::TransferOfferStatus::PendingRegistration,
            date: "2026-08-01".to_string(),
            registration_date: Some("2027-07-01".to_string()),
            registration_failure_reason: None,
            closed_on: None,
            terms: TransferTerms::default(),
        };
        offer.terms = TransferTerms {
            instalments: 3,
            sell_on_pct: 20,
            signing_bonus: 250_000,
            promise_stepping_stone: true,
            player_weekly_wage: 45_000,
            player_contract_years: 4,
        };
        game.players[0].transfer_offers.push(offer.clone());
        let id = manager.create_save(&game, "Terms").unwrap();

        let loaded = manager.load_game(&id).unwrap();
        assert_eq!(loaded.transfer_obligations, game.transfer_obligations);
        assert_eq!(loaded.players[0].transfer_offers[0].terms, offer.terms);

        manager.save_game(&loaded, &id).unwrap();
        let reloaded = manager.load_game(&id).unwrap();
        assert_eq!(reloaded.transfer_obligations, game.transfer_obligations);
    }

    /// Given a saved archive, when the career is loaded, then every field of every record survives.
    #[test]
    fn the_retired_archive_survives_save_and_load() {
        let dir = tempfile::tempdir().unwrap();
        let mut manager = SaveManager::init(&dir.path().join("saves")).unwrap();
        let mut game = sample_game();
        game.retired_players = vec![
            archived_veteran("p-old-1", "Ada Old"),
            archived_veteran("p-old-2", "Bo Older"),
        ];
        let id = manager.create_save(&game, "Archive").unwrap();

        let loaded = manager.load_game(&id).unwrap();

        assert_eq!(loaded.retired_players, game.retired_players);
    }

    /// Given an archived record, when a later save carries a different payload for the same id,
    /// then the save succeeds and the first record stays (immutability is by id, not payload).
    #[test]
    fn an_archived_record_is_never_rewritten() {
        let dir = tempfile::tempdir().unwrap();
        let mut manager = SaveManager::init(&dir.path().join("saves")).unwrap();
        let mut game = sample_game();
        game.retired_players = vec![archived_veteran("p-old", "Ada Old")];
        let id = manager.create_save(&game, "Archive").unwrap();

        game.retired_players = vec![archived_veteran("p-old", "Ada Renamed")];
        manager.save_game(&game, &id).unwrap();
        let loaded = manager.load_game(&id).unwrap();

        assert_eq!(loaded.retired_players.len(), 1);
        assert_eq!(loaded.retired_players[0].full_name, "Ada Old");
    }

    fn retired_veteran_manager(id: &str, first_name: &str) -> domain::manager::Manager {
        let mut manager = domain::manager::Manager::new(
            id.to_string(),
            first_name.to_string(),
            "Veteran".to_string(),
            "1950-01-01".to_string(),
            "England".to_string(),
        );
        manager.reputation = 640;
        manager.career_stats.trophies = 4;
        manager
            .career_history
            .push(domain::manager::ManagerCareerEntry::open(
                "club-1".to_string(),
                "Club One".to_string(),
                "2010-07-01".to_string(),
            ));
        manager
    }

    /// Opens the save's file through a connection of its own, as a later session would.
    fn fresh_reader(manager: &SaveManager, id: &str) -> rusqlite::Connection {
        rusqlite::Connection::open(manager.save_db_path(id).unwrap()).unwrap()
    }

    /// Given a club's stand-in, marked interim, and a permanent manager
    /// When the career is saved to its file and loaded by a new save manager
    /// Then the file holds the stand-in as interim and the other as not, and so does the load
    #[test]
    fn an_interim_manager_is_still_interim_after_save_and_load() {
        let dir = tempfile::tempdir().unwrap();
        let saves = dir.path().join("saves");
        let mut game = sample_game();
        let mut stand_in = domain::manager::Manager::new(
            "mgr-stand-in".to_string(),
            "Stand".to_string(),
            "In".to_string(),
            "1975-01-01".to_string(),
            "England".to_string(),
        );
        stand_in.interim = true;
        let mut permanent = stand_in.clone();
        permanent.id = "mgr-permanent".to_string();
        permanent.interim = false;
        game.managers.push(stand_in);
        game.managers.push(permanent);
        let id = SaveManager::init(&saves)
            .unwrap()
            .create_save(&game, "Interim")
            .unwrap();

        let mut later = SaveManager::init(&saves).unwrap();
        let reader = fresh_reader(&later, &id);
        let stored = |manager_id: &str| -> bool {
            reader
                .query_row(
                    "SELECT interim FROM managers WHERE id = ?1",
                    params![manager_id],
                    |row| row.get(0),
                )
                .unwrap()
        };
        assert!(stored("mgr-stand-in"));
        assert!(!stored("mgr-permanent"));
        let loaded = later.load_game(&id).unwrap();
        let interim = |manager_id: &str| {
            loaded
                .managers
                .iter()
                .find(|manager| manager.id == manager_id)
                .unwrap()
                .interim
        };
        assert!(interim("mgr-stand-in"));
        assert!(!interim("mgr-permanent"));
    }

    /// Given a staff member known by a short name
    /// When the career is saved to its file and loaded by a new save manager
    /// Then the file holds the short name, and the loaded staff member is displayed by it
    #[test]
    fn a_staff_members_short_name_survives_save_and_load() {
        let dir = tempfile::tempdir().unwrap();
        let saves = dir.path().join("saves");
        let mut game = sample_game();
        let mut coach = domain::staff::Staff::new(
            "staff-pep".to_string(),
            "Josep".to_string(),
            "Guardiola i Sala".to_string(),
            "1971-01-18".to_string(),
            StaffRole::Coach,
            StaffAttributes {
                coaching: 80,
                judging_ability: 70,
                judging_potential: 70,
                physiotherapy: 20,
            },
        );
        coach.set_known_as(Some("Pep Guardiola".to_string()));
        game.staff.push(coach);
        let id = SaveManager::init(&saves)
            .unwrap()
            .create_save(&game, "Known as")
            .unwrap();

        let mut later = SaveManager::init(&saves).unwrap();
        let stored: Option<String> = fresh_reader(&later, &id)
            .query_row(
                "SELECT known_as FROM staff WHERE id = ?1",
                params!["staff-pep"],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(stored.as_deref(), Some("Pep Guardiola"));
        let loaded = later.load_game(&id).unwrap();
        let coach = loaded.staff.iter().find(|s| s.id == "staff-pep").unwrap();
        assert_eq!(coach.display_name, "Pep Guardiola");
    }

    /// Given a player with 12 appearances of which 9 were rated
    /// When the career is saved to its file and loaded by a new save manager
    /// Then the file's stats hold 9 rated appearances, and so does the loaded player
    #[test]
    fn a_players_rated_appearances_survive_save_and_load() {
        let dir = tempfile::tempdir().unwrap();
        let saves = dir.path().join("saves");
        let mut game = sample_game();
        let player = game.players.first_mut().expect("the sample has a player");
        player.stats.appearances = 12;
        player.stats.rated_appearances = 9;
        let player_id = player.id.clone();
        let id = SaveManager::init(&saves)
            .unwrap()
            .create_save(&game, "Rated")
            .unwrap();

        let mut later = SaveManager::init(&saves).unwrap();
        let stats_json: String = fresh_reader(&later, &id)
            .query_row(
                "SELECT stats FROM players WHERE id = ?1",
                params![player_id],
                |row| row.get(0),
            )
            .unwrap();
        let stored: serde_json::Value = serde_json::from_str(&stats_json).unwrap();
        assert_eq!(stored["rated_appearances"], 9);
        let loaded = later.load_game(&id).unwrap();
        let player = loaded.players.iter().find(|p| p.id == player_id).unwrap();
        assert_eq!(player.stats.rated_appearances, 9);
        assert_eq!(player.stats.appearances, 12);
    }

    /// Given an archived manager who is still a row in `managers`, when the career is saved,
    /// then a second connection finds one `retired_managers` row and no active `managers` row.
    #[test]
    fn saving_moves_an_archived_manager_out_of_the_active_table() {
        let dir = tempfile::tempdir().unwrap();
        let mut manager = SaveManager::init(&dir.path().join("saves")).unwrap();
        let mut game = sample_game();
        let veteran = retired_veteran_manager("mgr-veteran", "Ada");
        let id = manager.create_save(&game, "Archive").unwrap();
        game.managers.push(veteran.clone());
        manager.save_game(&game, &id).unwrap();
        game.managers.retain(|m| m.id != veteran.id);
        game.retired_managers.push(veteran);
        manager.save_game(&game, &id).unwrap();

        let reader = rusqlite::Connection::open(manager.save_db_path(&id).unwrap()).unwrap();
        assert_eq!(
            rows(
                &reader,
                "SELECT COUNT(*) FROM retired_managers WHERE manager_id = ?1",
                "mgr-veteran"
            ),
            1
        );
        assert_eq!(
            rows(
                &reader,
                "SELECT COUNT(*) FROM managers WHERE id = ?1",
                "mgr-veteran"
            ),
            0
        );
        assert_eq!(
            rows(
                &reader,
                "SELECT COUNT(*) FROM managers WHERE id = ?1",
                &game.manager.id
            ),
            1,
            "the user's manager is not touched"
        );
    }

    /// Given an archive of managers, when the career is loaded, then every record survives whole
    /// and none of them is back in the active pool.
    #[test]
    fn the_retired_manager_archive_survives_save_and_load() {
        let dir = tempfile::tempdir().unwrap();
        let mut manager = SaveManager::init(&dir.path().join("saves")).unwrap();
        let mut game = sample_game();
        game.retired_managers = vec![
            retired_veteran_manager("veteran-a", "Ada"),
            retired_veteran_manager("veteran-b", "Bo"),
        ];
        let id = manager.create_save(&game, "Archive").unwrap();

        let loaded = manager.load_game(&id).unwrap();

        assert_eq!(
            serde_json::to_value(&loaded.retired_managers).unwrap(),
            serde_json::to_value(&game.retired_managers).unwrap()
        );
        assert!(
            loaded
                .managers
                .iter()
                .all(|m| !m.id.starts_with("veteran-"))
        );
    }

    /// Given an archived manager, when a later save carries a different payload for the same id,
    /// then the save succeeds and the first record stays.
    #[test]
    fn an_archived_manager_is_never_rewritten() {
        let dir = tempfile::tempdir().unwrap();
        let mut manager = SaveManager::init(&dir.path().join("saves")).unwrap();
        let mut game = sample_game();
        game.retired_managers = vec![retired_veteran_manager("mgr-old", "Ada")];
        let id = manager.create_save(&game, "Archive").unwrap();

        game.retired_managers = vec![retired_veteran_manager("mgr-old", "Renamed")];
        manager.save_game(&game, &id).unwrap();
        let loaded = manager.load_game(&id).unwrap();

        assert_eq!(loaded.retired_managers.len(), 1);
        assert_eq!(loaded.retired_managers[0].first_name, "Ada");
    }

    /// Given a career with saved tactics in a chosen order, one of them since deleted (#390)
    /// When it is saved and loaded
    /// Then the tactics come back in order, with the deleted one gone.
    #[test]
    fn custom_tactics_survive_save_and_load_in_order() {
        let dir = tempfile::tempdir().unwrap();
        let mut manager = SaveManager::init(&dir.path().join("saves")).unwrap();
        let mut game = sample_game();
        let tactic = |id: &str, name: &str| domain::custom_tactic::CustomTactic {
            id: id.to_string(),
            name: name.to_string(),
            description: "d".to_string(),
            formation: "4-4-2".to_string(),
            play_style: "Counter".to_string(),
            out_of_possession_formation: "5-4-1".to_string(),
            tactics_phase: Some(domain::team::TacticsPhaseSettings {
                width: domain::team::PitchWidth::Wide,
                ..domain::team::TacticsPhaseSettings::default()
            }),
            source_preset_name: Some("Counter".to_string()),
        };
        game.custom_tactics = vec![
            tactic("a", "First"),
            tactic("b", "Second"),
            tactic("c", "Third"),
        ];
        let id = manager.create_save(&game, "Tactics").unwrap();

        game.custom_tactics.remove(1);
        manager.save_game(&game, &id).unwrap();
        let loaded = manager.load_game(&id).unwrap();

        assert_eq!(loaded.custom_tactics, game.custom_tactics);
        let names: Vec<&str> = loaded
            .custom_tactics
            .iter()
            .map(|t| t.name.as_str())
            .collect();
        assert_eq!(names, ["First", "Third"]);
    }

    /// Given a save whose career has saved tactics
    /// When a new career is started from it
    /// Then it has the same tactics library: the tactics are the manager's, not the session's.
    #[test]
    fn a_career_started_from_a_save_keeps_the_custom_tactics_library() {
        let dir = tempfile::tempdir().unwrap();
        let mut manager = SaveManager::init(&dir.path().join("saves")).unwrap();
        let mut game = sample_game();
        game.custom_tactics = vec![domain::custom_tactic::CustomTactic {
            id: "a".to_string(),
            name: "Mine".to_string(),
            description: String::new(),
            formation: "3-5-2".to_string(),
            play_style: "Counter".to_string(),
            out_of_possession_formation: "5-3-2".to_string(),
            tactics_phase: Some(domain::team::TacticsPhaseSettings::default()),
            source_preset_name: None,
        }];
        let id = manager.create_save(&game, "Source").unwrap();

        let fresh = manager.new_game_from_save(&id).unwrap();

        assert_eq!(fresh.custom_tactics, game.custom_tactics);
    }

    /// Given a career with mail old enough to archive, read and unread
    /// When it is archived, saved and loaded
    /// Then the archive survives in its own table, nothing is left behind in `messages`, and the
    ///      live inbox keeps what stayed.
    #[test]
    fn archived_mail_survives_save_and_load() {
        let dir = tempfile::tempdir().unwrap();
        let mut manager = SaveManager::init(&dir.path().join("saves")).unwrap();
        let mut game = sample_game();
        let mail = |id: &str, date: &str, read: bool| {
            let mut m = domain::message::InboxMessage::new(
                id.to_string(),
                "S".to_string(),
                "B".to_string(),
                "Board".to_string(),
                date.to_string(),
            );
            m.read = read;
            m
        };
        let today = game.clock.current_date.format("%Y-%m-%d").to_string();
        game.messages = vec![
            mail("old-read", "1990-01-01", true),
            mail("old-unread", "1990-01-02", false),
            mail("fresh", &today, true),
        ];
        ofm_core::inbox_archive::archive_old_mail(&mut game);
        let id = manager.create_save(&game, "Archive").unwrap();

        let loaded = manager.load_game(&id).unwrap();

        let ids = |messages: &[domain::message::InboxMessage]| {
            let mut ids: Vec<String> = messages.iter().map(|m| m.id.clone()).collect();
            ids.sort();
            ids
        };
        assert_eq!(ids(&loaded.archived_messages), ["old-read"]);
        // Loading may add its own mail (the squad-floor warnings), so look for ours by id.
        let live = ids(&loaded.messages);
        assert!(live.contains(&"fresh".to_string()) && live.contains(&"old-unread".to_string()));
        assert!(!live.contains(&"old-read".to_string()));

        let conn =
            rusqlite::Connection::open(dir.path().join("saves").join(format!("{id}.db"))).unwrap();
        let archived_rows: i64 = conn
            .query_row("SELECT COUNT(*) FROM archived_messages", [], |r| r.get(0))
            .unwrap();
        let live_copy: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM messages WHERE id = 'old-read'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!((archived_rows, live_copy), (1, 0));
    }

    /// Given a save whose career has archived mail
    /// When a new career is started from it, and saved
    /// Then the new career has no archived mail, in memory and in its own database, and the source
    ///      save still has its own.
    #[test]
    fn a_career_started_from_a_save_starts_with_an_empty_archive() {
        let dir = tempfile::tempdir().unwrap();
        let mut manager = SaveManager::init(&dir.path().join("saves")).unwrap();
        let mut game = sample_game();
        game.archived_messages
            .push(domain::message::InboxMessage::new(
                "old-1".to_string(),
                "S".to_string(),
                "B".to_string(),
                "Board".to_string(),
                "1990-01-01".to_string(),
            ));
        let source = manager.create_save(&game, "Source").unwrap();

        let fresh = manager.new_game_from_save(&source).unwrap();
        let new_save = manager.create_save(&fresh, "New").unwrap();

        assert!(fresh.archived_messages.is_empty());
        let archived_in = |id: &str| -> i64 {
            rusqlite::Connection::open(dir.path().join("saves").join(format!("{id}.db")))
                .unwrap()
                .query_row("SELECT COUNT(*) FROM archived_messages", [], |r| r.get(0))
                .unwrap()
        };
        assert_eq!(archived_in(&new_save), 0);
        assert_eq!(archived_in(&source), 1);
    }

    /// Given a retiree archived in a transaction that is then abandoned, when the database is
    /// read, then the person is still active and no archive row exists: neither half committed.
    #[test]
    fn an_archive_write_that_is_abandoned_commits_neither_half() {
        let dir = tempfile::tempdir().unwrap();
        let mut manager = SaveManager::init(&dir.path().join("saves")).unwrap();
        let mut game = sample_game();
        let id = manager.create_save(&game, "Archive").unwrap();
        let active_id = game.players[0].id.clone();
        game.retired_players = vec![archived_veteran(&active_id, "Ada Old")];

        let database =
            crate::game_database::GameDatabase::open(&manager.save_db_path(&id).unwrap()).unwrap();
        {
            let transaction = database.conn().unchecked_transaction().unwrap();
            crate::repositories::retired_player_repo::archive_retired_players(
                &transaction,
                &game.retired_players,
            )
            .unwrap();
            // Dropped without commit: the transaction rolls back.
        }

        let reader = rusqlite::Connection::open(manager.save_db_path(&id).unwrap()).unwrap();
        assert_eq!(
            rows(
                &reader,
                "SELECT COUNT(*) FROM retired_players WHERE player_id = ?1",
                &active_id
            ),
            0
        );
        assert_eq!(
            rows(
                &reader,
                "SELECT COUNT(*) FROM players WHERE id = ?1",
                &active_id
            ),
            1
        );
    }

    fn game_with_a_retiree_on_the_roster() -> (Game, String) {
        let mut game = sample_game();
        let mut retiree = game.players[0].clone();
        retiree.id = "p-legacy-retiree".into();
        retiree.full_name = "Ada Old".into();
        retiree.retired = true;
        retiree.team_id = None;
        let id = retiree.id.clone();
        game.players.push(retiree);
        (game, id)
    }

    fn stamp_format(manager: &SaveManager, save_id: &str, version: u32) {
        let connection =
            rusqlite::Connection::open(manager.save_db_path(save_id).unwrap()).unwrap();
        connection
            .execute("UPDATE game_meta SET save_format_version = ?1", [version])
            .unwrap();
    }

    /// Given a save written before the archive (format 8) whose roster still holds a retiree,
    /// when it is loaded, then he is in the archive and off the roster, once.
    #[test]
    fn a_save_from_before_the_archive_partitions_its_retirees_on_load() {
        let dir = tempfile::tempdir().unwrap();
        let mut manager = SaveManager::init(&dir.path().join("saves")).unwrap();
        let (game, retiree_id) = game_with_a_retiree_on_the_roster();
        let id = manager.create_save(&game, "Old career").unwrap();
        stamp_format(&manager, &id, 8);

        let loaded = manager.load_game(&id).unwrap();

        assert!(loaded.players.iter().all(|player| player.id != retiree_id));
        assert_eq!(loaded.retired_players.len(), 1);
        assert_eq!(loaded.retired_players[0].id, retiree_id);
    }

    /// Given a career that has been loaded once (so every other backfill has already been written
    ///       back) and then saved with a retiree on its roster,
    /// When it is only loaded again (nothing saves it afterwards),
    /// Then a second connection already finds him archived and off the active roster: the archive
    ///      move is what makes the load write itself back.
    #[test]
    fn loading_a_save_with_a_retiree_on_its_roster_writes_the_move_back() {
        let dir = tempfile::tempdir().unwrap();
        let mut manager = SaveManager::init(&dir.path().join("saves")).unwrap();
        let id = manager.create_save(&sample_game(), "Career").unwrap();
        let mut settled = manager.load_game(&id).unwrap();
        let mut retiree = settled.players[0].clone();
        retiree.id = "p-late-retiree".into();
        retiree.retired = true;
        retiree.team_id = None;
        settled.players.push(retiree);
        manager.save_game(&settled, &id).unwrap();

        manager.load_game(&id).unwrap();

        let reader = rusqlite::Connection::open(manager.save_db_path(&id).unwrap()).unwrap();
        assert_eq!(
            rows(
                &reader,
                "SELECT COUNT(*) FROM retired_players WHERE player_id = ?1",
                "p-late-retiree"
            ),
            1
        );
        assert_eq!(
            rows(
                &reader,
                "SELECT COUNT(*) FROM players WHERE id = ?1",
                "p-late-retiree"
            ),
            0
        );
    }

    /// Given that old save loaded and saved again, when the `.db` is read through a second
    /// connection, then the retiree has an archive row and no active row, and a further load
    /// finds him in the archive once.
    #[test]
    fn the_next_save_moves_the_legacy_retiree_in_the_database() {
        let dir = tempfile::tempdir().unwrap();
        let mut manager = SaveManager::init(&dir.path().join("saves")).unwrap();
        let (game, retiree_id) = game_with_a_retiree_on_the_roster();
        let id = manager.create_save(&game, "Old career").unwrap();
        stamp_format(&manager, &id, 8);
        let loaded = manager.load_game(&id).unwrap();

        manager.save_game(&loaded, &id).unwrap();

        let reader = rusqlite::Connection::open(manager.save_db_path(&id).unwrap()).unwrap();
        assert_eq!(
            rows(
                &reader,
                "SELECT COUNT(*) FROM retired_players WHERE player_id = ?1",
                &retiree_id
            ),
            1
        );
        assert_eq!(
            rows(
                &reader,
                "SELECT COUNT(*) FROM players WHERE id = ?1",
                &retiree_id
            ),
            0
        );
        let reloaded = manager.load_game(&id).unwrap();
        assert_eq!(reloaded.retired_players.len(), 1);
    }

    /// Given a career saved while the assistant had an exchange in hand,
    /// When the save is loaded by a build that does not run exchanges,
    /// Then the plan, the assistant's request and its listing are gone, and an ordinary proposal
    ///      about the same player is kept; loading again changes nothing more.
    #[test]
    fn a_save_with_an_exchange_in_hand_is_cleaned_when_it_loads() {
        use domain::delegation::{Proposal, ProposalAction, ReplacementPlan};
        let dir = tempfile::tempdir().unwrap();
        let mut manager = SaveManager::init(&dir.path().join("saves")).unwrap();
        let mut game = sample_game();
        let outgoing = game.players[0].id.clone();
        game.players[0].transfer_listed = true;
        game.delegation.sales.listed.push(outgoing.clone());
        game.delegation.recruitment.replacement = Some(ReplacementPlan {
            target_id: "a-better-player".to_string(),
            outgoing_id: outgoing.clone(),
            listed_by_assistant: true,
            ..ReplacementPlan::default()
        });
        let request = |id: &str, reason: &str| Proposal {
            id: id.to_string(),
            duty: domain::delegation::Duty::PlayerRecruitment,
            created: "2026-06-20".to_string(),
            action: ProposalAction::ListForSale {
                player_id: outgoing.clone(),
            },
            title_key: "delegation.proposal.listForExchange".to_string(),
            params: Vec::new(),
            reason_key: reason.to_string(),
        };
        game.delegation.proposals = vec![
            request("exchange", "delegation.reason.listForExchange"),
            request("ordinary", "delegation.reason.surplus"),
        ];
        let id = manager.create_save(&game, "Mid-exchange").unwrap();

        let loaded = manager.load_game(&id).unwrap();

        assert!(loaded.delegation.recruitment.replacement.is_none());
        assert!(loaded.delegation.sales.listed.is_empty());
        assert!(
            !loaded
                .players
                .iter()
                .find(|p| p.id == outgoing)
                .unwrap()
                .transfer_listed
        );
        let kept: Vec<_> = loaded
            .delegation
            .proposals
            .iter()
            .map(|p| p.id.as_str())
            .collect();
        assert_eq!(kept, vec!["ordinary"]);
        // The file itself, read through a fresh connection: a second `load_game` would retire the
        // plan again in memory and say nothing about what was written back.
        let db =
            GameDatabase::open_save(&dir.path().join("saves").join(format!("{id}.db"))).unwrap();
        let on_disk = GamePersistenceReader::read_game(&db).unwrap();
        assert!(on_disk.delegation.recruitment.replacement.is_none());
        assert!(on_disk.delegation.sales.listed.is_empty());
        assert_eq!(
            on_disk
                .delegation
                .proposals
                .iter()
                .map(|p| p.id.as_str())
                .collect::<Vec<_>>(),
            vec!["ordinary"]
        );
    }

    /// Given a save at the current format whose roster somehow still holds a retiree, when it is
    /// loaded, then he is archived too: the roster never plays a retiree, whatever the version.
    #[test]
    fn a_retiree_on_the_roster_of_a_current_save_is_archived_on_load() {
        let dir = tempfile::tempdir().unwrap();
        let mut manager = SaveManager::init(&dir.path().join("saves")).unwrap();
        let (game, retiree_id) = game_with_a_retiree_on_the_roster();
        let id = manager.create_save(&game, "New career").unwrap();

        let loaded = manager.load_game(&id).unwrap();

        assert!(loaded.players.iter().all(|player| player.id != retiree_id));
        assert_eq!(loaded.retired_players.len(), 1);
    }

    fn world_cup_game() -> Game {
        let mut game = sample_game_with_league();
        let kickoff = Utc.with_ymd_and_hms(2030, 6, 10, 0, 0, 0).unwrap();
        ofm_core::world_cup::schedule_world_cup(
            &mut game,
            kickoff,
            &ofm_core::world_cup::FORMAT_48,
        );
        game
    }

    fn world_cup_calendars(game: &Game) -> Vec<(String, serde_json::Value)> {
        let mut calendars: Vec<_> = game
            .competitions
            .iter()
            .filter(|c| ofm_core::world_cup::is_world_cup_competition(c))
            .map(|c| (c.id.clone(), serde_json::to_value(&c.calendar).unwrap()))
            .collect();
        calendars.sort_by(|a, b| a.0.cmp(&b.0));
        calendars
    }

    /// Given a career with a freshly created World Cup, when it is saved and loaded, then
    /// each World Cup competition's calendar after the load equals its calendar before the save.
    #[test]
    fn live_and_reloaded_world_cup_calendars_agree() {
        let dir = tempfile::tempdir().unwrap();
        let mut manager = SaveManager::init(&dir.path().join("saves")).unwrap();
        let game = world_cup_game();
        let before = world_cup_calendars(&game);
        assert!(!before.is_empty() && before.iter().all(|(_, calendar)| !calendar.is_null()));
        let id = manager.create_save(&game, "World Cup").unwrap();
        assert_eq!(
            world_cup_calendars(&manager.load_game(&id).unwrap()),
            before
        );
    }

    /// Given a save written before World Cup calendars were set live, when it is loaded,
    /// then the backfill gives its World Cup competitions the calendar a new one gets.
    #[test]
    fn older_world_cup_save_is_backfilled_to_the_live_calendar() {
        let dir = tempfile::tempdir().unwrap();
        let mut manager = SaveManager::init(&dir.path().join("saves")).unwrap();
        let game = world_cup_game();
        let live = world_cup_calendars(&game);
        let mut older = game.clone();
        older
            .competitions
            .iter_mut()
            .filter(|c| ofm_core::world_cup::is_world_cup_competition(c))
            .for_each(|c| c.calendar = None);
        let id = manager.create_save(&older, "Older").unwrap();
        assert_eq!(world_cup_calendars(&manager.load_game(&id).unwrap()), live);
    }

    /// Given a saved career whose stored fixtures were corrupted on disk, when it is loaded, then the
    /// load is refused and the career never comes back with an empty fixture list.
    #[test]
    fn a_save_with_corrupt_fixtures_refuses_to_load() {
        let dir = tempfile::tempdir().unwrap();
        let mut manager = SaveManager::init(&dir.path().join("saves")).unwrap();
        let mut game = sample_game_with_league();
        game.competitions = vec![game.league.clone().unwrap()];
        let id = manager.create_save(&game, "Corrupt").unwrap();
        assert!(
            !manager.load_game(&id).unwrap().competitions[0]
                .fixtures
                .is_empty()
        );

        let db =
            GameDatabase::open_save(&dir.path().join("saves").join(format!("{id}.db"))).unwrap();
        db.conn()
            .execute("UPDATE competitions SET fixtures_json = '[{\"postponement\":{\"reason\":\"CupTie\"}}]'", [])
            .unwrap();
        drop(db);
        assert!(manager.load_game(&id).is_err());
    }

    /// Given a postponed fixture with non-default fields, when the career is saved and loaded, then
    /// the original date and reason come back on the path the UI reads (the legacy mirror), on the
    /// competitions, and in the `.db`'s stored fixtures.
    #[test]
    fn a_rescheduled_fixture_survives_save_and_load_on_every_path() {
        use domain::league::{Postponement, RescheduleReason};
        let dir = tempfile::tempdir().unwrap();
        let mut manager = SaveManager::init(&dir.path().join("saves")).unwrap();
        let mut game = sample_game_with_league();
        game.competitions = vec![game.league.clone().unwrap()];
        let moved = Postponement {
            original_date: "2026-08-01".into(),
            reason: RescheduleReason::CupTie,
        };
        game.competitions[0].fixtures[0].postponement = Some(moved.clone());
        let fixture_id = game.competitions[0].fixtures[0].id.clone();
        let id = manager.create_save(&game, "Postponed").unwrap();

        let loaded = manager.load_game(&id).unwrap();
        let find = |fixtures: &[domain::league::Fixture]| {
            fixtures
                .iter()
                .find(|f| f.id == fixture_id)
                .and_then(|f| f.postponement.clone())
        };
        assert_eq!(
            find(&loaded.league.as_ref().unwrap().fixtures),
            Some(moved.clone())
        );
        assert_eq!(find(&loaded.competitions[0].fixtures), Some(moved.clone()));

        let db =
            GameDatabase::open_save(&dir.path().join("saves").join(format!("{id}.db"))).unwrap();
        let stored: String = db
            .conn()
            .query_row(
                "SELECT fixtures_json FROM competitions LIMIT 1",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert!(
            stored.contains("\"original_date\":\"2026-08-01\"") && stored.contains("CupTie"),
            "{stored}"
        );
    }

    #[test]
    fn migrated_calendar_is_resaved_by_its_own_flag() {
        let dir = tempfile::tempdir().unwrap();
        let saves = dir.path().join("saves");
        let mut manager = SaveManager::init(&saves).unwrap();
        let game = sample_game_with_league();
        let id = manager.create_save(&game, "Calendar").unwrap();
        manager.load_game(&id).unwrap();
        let path = saves.join(format!("{id}.db"));
        {
            let db = GameDatabase::open_save(&path).unwrap();
            db.conn()
                .execute("UPDATE competitions SET calendar_json = NULL", [])
                .unwrap();
        }
        let loaded = manager.load_game(&id).unwrap();
        assert!(!loaded.competitions.is_empty());
        let db = GameDatabase::open_save(&path).unwrap();
        let stored: String = db
            .conn()
            .query_row("SELECT calendar_json FROM competitions LIMIT 1", [], |r| {
                r.get(0)
            })
            .unwrap();
        assert!(!stored.is_empty());
        // Observe real writes: comparing identical JSON would miss an unnecessary resave.
        db.conn().execute_batch("CREATE TABLE calendar_write_probe (writes INTEGER NOT NULL); INSERT INTO calendar_write_probe VALUES (0); CREATE TRIGGER calendar_insert_probe AFTER INSERT ON competitions BEGIN UPDATE calendar_write_probe SET writes = writes + 1; END;").unwrap();
        drop(db);
        manager.load_game(&id).unwrap();
        let db = GameDatabase::open_save(&path).unwrap();
        let writes: i64 = db
            .conn()
            .query_row("SELECT writes FROM calendar_write_probe", [], |row| {
                row.get(0)
            })
            .unwrap();
        assert_eq!(
            writes, 0,
            "settled second load must not resave calendar metadata"
        );
        let next: String = db
            .conn()
            .query_row("SELECT calendar_json FROM competitions LIMIT 1", [], |r| {
                r.get(0)
            })
            .unwrap();
        assert_eq!(stored, next);
    }

    /// Everything startup needs from a damaged index: the careers listed, the damaged file kept.
    fn quarantined_index_files(saves_dir: &Path) -> Vec<PathBuf> {
        fs::read_dir(saves_dir)
            .unwrap()
            .filter_map(Result::ok)
            .map(|entry| entry.path())
            .filter(|path| {
                path.file_name()
                    .and_then(|name| name.to_str())
                    .is_some_and(|name| name.starts_with("save_index.json.corrupt-"))
            })
            .collect()
    }

    /// Given two careers whose SQLite files are intact and a save index cut off mid-write,
    /// When the application starts and lists its saves,
    /// Then startup succeeds, both careers are listed with their names, the cut-off index is kept
    /// byte for byte for diagnosis, the live index is valid again and both careers still load.
    #[test]
    fn a_truncated_index_is_rebuilt_from_the_career_files_and_kept_for_diagnosis() {
        let dir = tempfile::tempdir().unwrap();
        let saves_dir = dir.path().join("saves");
        let index_path = saves_dir.join("save_index.json");
        let (first, second) = {
            let mut sm = SaveManager::init(&saves_dir).unwrap();
            (
                sm.create_save(&sample_game(), "First Career").unwrap(),
                sm.create_save(&sample_game(), "Second Career").unwrap(),
            )
        };
        let whole = fs::read(&index_path).unwrap();
        let truncated = &whole[..whole.len() / 2];
        fs::write(&index_path, truncated).unwrap();

        let mut sm = SaveManager::init(&saves_dir).expect("a damaged index must not stop startup");
        let mut names: Vec<_> = sm
            .load_saves()
            .unwrap()
            .into_iter()
            .map(|entry| (entry.id, entry.name))
            .collect();
        names.sort();
        let mut expected = vec![
            (first.clone(), "First Career".to_string()),
            (second.clone(), "Second Career".to_string()),
        ];
        expected.sort();
        assert_eq!(names, expected);

        let kept = quarantined_index_files(&saves_dir);
        assert_eq!(kept.len(), 1, "the damaged index is kept: {kept:?}");
        assert_eq!(fs::read(&kept[0]).unwrap(), truncated);
        let rebuilt: crate::save_index::SaveIndex =
            serde_json::from_slice(&fs::read(&index_path).unwrap()).unwrap();
        assert_eq!(rebuilt.saves.len(), 2);
        assert!(sm.load_game(&first).is_ok());
        assert!(sm.load_game(&second).is_ok());
    }

    /// Given an index cut off inside a multi-byte character, so it is not even valid UTF-8,
    /// When the application starts,
    /// Then it is treated as damaged like any other cut-off index.
    #[test]
    fn an_index_that_is_not_valid_utf8_is_recovered_not_fatal() {
        let dir = tempfile::tempdir().unwrap();
        let saves_dir = dir.path().join("saves");
        let id = {
            let mut sm = SaveManager::init(&saves_dir).unwrap();
            sm.create_save(&sample_game(), "Zoë's Career").unwrap()
        };
        let damaged = b"{\"version\": 1, \"saves\": [{\"name\": \"Zo\xC3".to_vec();
        fs::write(saves_dir.join("save_index.json"), &damaged).unwrap();

        let mut sm = SaveManager::init(&saves_dir).expect("startup");
        let saves = sm.load_saves().unwrap();

        assert_eq!(saves.len(), 1);
        assert_eq!(saves[0].id, id);
        let kept = quarantined_index_files(&saves_dir);
        assert_eq!(fs::read(&kept[0]).unwrap(), damaged);
    }

    /// Given a damaged index and, beside the real careers, a database file that is not a career,
    /// When the index is rebuilt,
    /// Then the unusable file is neither deleted nor altered, and it is not listed as a career.
    #[test]
    fn rebuilding_never_deletes_or_alters_a_file_it_cannot_use() {
        let dir = tempfile::tempdir().unwrap();
        let saves_dir = dir.path().join("saves");
        let id = {
            let mut sm = SaveManager::init(&saves_dir).unwrap();
            sm.create_save(&sample_game(), "Career").unwrap()
        };
        let unusable = saves_dir.join("not-a-career.db");
        fs::write(&unusable, b"this is not a sqlite database").unwrap();
        fs::write(saves_dir.join("save_index.json"), b"{\"version\": 1, \"sav").unwrap();

        let mut sm = SaveManager::init(&saves_dir).expect("startup");
        let saves = sm.load_saves().unwrap();

        assert_eq!(
            saves.iter().map(|s| s.id.as_str()).collect::<Vec<_>>(),
            [id]
        );
        assert_eq!(
            fs::read(&unusable).unwrap(),
            b"this is not a sqlite database"
        );
    }

    /// Given a save written before records kept an origin, holding a real club's made-up season, a
    /// fictional club's generated one and a season played in the career,
    /// When it is opened, written back and opened again,
    /// Then each record has the origin its facts decide (Invented, Generated, Recorded), the
    /// origins are on disk, and the second opening classifies nothing more.
    #[test]
    fn opening_an_old_career_classifies_its_records_of_the_past_and_keeps_them() {
        use domain::record_origin::RecordOrigin;
        let dir = tempfile::tempdir().unwrap();
        let saves = dir.path().join("saves");
        let mut game = sample_game();
        let start_year = chrono::Datelike::year(&game.clock.start_date) as u32;
        let record = |season: u32| domain::team::TeamSeasonRecord {
            origin: RecordOrigin::Unverified,
            season,
            league_position: 3,
            tier: None,
            played: 38,
            won: 20,
            drawn: 8,
            lost: 10,
            goals_for: 60,
            goals_against: 40,
        };
        let mut fictional = game.teams[0].clone();
        fictional.id = "team-002".into();
        fictional.manager_id = None;
        fictional.history = vec![record(start_year - 2)];
        game.teams.push(fictional);
        game.teams[0].id = "fm-c-77".into();
        game.teams[0].history = vec![record(start_year - 2), record(start_year)];
        for player in &mut game.players {
            if player.team_id.as_deref() == Some("team-001") {
                player.team_id = Some("fm-c-77".into());
            }
        }
        let id = SaveManager::init(&saves)
            .unwrap()
            .create_save(&game, "Career")
            .unwrap();

        let mut sm = SaveManager::init(&saves).unwrap();
        let opened = sm.load_game(&id).unwrap();
        let origins = |game: &Game, index: usize| -> Vec<RecordOrigin> {
            game.teams[index].history.iter().map(|r| r.origin).collect()
        };
        assert_eq!(
            origins(&opened, 0),
            [RecordOrigin::Invented, RecordOrigin::Recorded]
        );
        assert_eq!(origins(&opened, 1), [RecordOrigin::Generated]);

        let mut again = SaveManager::init(&saves).unwrap();
        let reopened = again.load_game(&id).unwrap();
        assert_eq!(origins(&reopened, 0), origins(&opened, 0));
        let stored: String = fresh_reader(&again, &id)
            .query_row(
                "SELECT history FROM teams WHERE id = 'fm-c-77'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert!(
            stored.contains("\"Invented\""),
            "the origin is on disk: {stored}"
        );
    }

    /// Given a career begun from an imported world before it marked its players as real, so a real
    /// player carries an invented season at his current club beside a season the game played, and a
    /// generated player carries a generated season,
    /// When the save is opened,
    /// Then the real player's invented season is gone, on disk too, the played one and the
    /// generated player's are kept, and opening it again changes nothing more.
    #[test]
    fn opening_a_career_removes_the_invented_history_of_its_real_players_on_disk() {
        let dir = tempfile::tempdir().unwrap();
        let saves = dir.path().join("saves");
        let mut game = sample_game();
        let season = |season: u32, synthetic: bool| domain::player::CareerEntry {
            season,
            team_id: "team-001".into(),
            team_name: "London FC".into(),
            appearances: 33,
            goals: 18,
            assists: 6,
            synthetic,
        };
        let mut real = game.players[0].clone();
        real.id = "fm-p-40368".into();
        real.career = vec![season(2025, true), season(2026, false)];
        game.players[0].career = vec![season(2025, true)];
        game.players.push(real.clone());
        let id = SaveManager::init(&saves)
            .unwrap()
            .create_save(&game, "Career")
            .unwrap();
        // Every other repair of an old save runs first and is written back, so only this one can
        // cause the rewrite below. Then the invented history is put back, as an older build wrote it.
        let mut settling = SaveManager::init(&saves).unwrap();
        let mut settled = settling.load_game(&id).unwrap();
        let player = settled
            .players
            .iter_mut()
            .find(|p| p.id == "fm-p-40368")
            .unwrap();
        player.career = real.career.clone();
        player.provenance = Default::default();
        settling.save_game(&settled, &id).unwrap();

        let mut sm = SaveManager::init(&saves).unwrap();
        let opened = sm.load_game(&id).unwrap();

        let career = |game: &Game, id: &str| {
            game.players
                .iter()
                .find(|p| p.id == id)
                .unwrap()
                .career
                .clone()
        };
        assert_eq!(career(&opened, "fm-p-40368"), vec![season(2026, false)]);
        assert_eq!(career(&opened, "p-001"), vec![season(2025, true)]);
        let stored: String = fresh_reader(&sm, &id)
            .query_row(
                "SELECT career FROM players WHERE id = 'fm-p-40368'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(
            serde_json::from_str::<Vec<domain::player::CareerEntry>>(&stored).unwrap(),
            vec![season(2026, false)],
            "the repair is written back, not only held in memory"
        );
        let again = SaveManager::init(&saves).unwrap().load_game(&id).unwrap();
        assert_eq!(career(&again, "fm-p-40368"), vec![season(2026, false)]);
        assert_eq!(
            again
                .players
                .iter()
                .find(|p| p.id == "fm-p-40368")
                .unwrap()
                .provenance
                .earlier_career,
            domain::player::EarlierCareer::Unavailable
        );
    }

    /// Given a recovered index, when a new career is created and the manager restarts,
    /// Then the new career and the recovered ones are all listed, with no second recovery.
    #[test]
    fn a_recovered_index_keeps_working_for_new_saves() {
        let dir = tempfile::tempdir().unwrap();
        let saves_dir = dir.path().join("saves");
        {
            let mut sm = SaveManager::init(&saves_dir).unwrap();
            sm.create_save(&sample_game(), "Old Career").unwrap();
        }
        fs::write(saves_dir.join("save_index.json"), b"{").unwrap();
        {
            let mut sm = SaveManager::init(&saves_dir).unwrap();
            sm.load_saves().unwrap();
            sm.create_save(&sample_game(), "New Career").unwrap();
        }

        let mut sm = SaveManager::init(&saves_dir).unwrap();

        assert_eq!(sm.load_saves().unwrap().len(), 2);
        assert_eq!(quarantined_index_files(&saves_dir).len(), 1);
    }
}
