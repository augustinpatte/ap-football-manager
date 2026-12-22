use chrono::Utc;
use domain::stats::StatsState;
use domain::world_history::WorldHistoryArchive;
use rusqlite::Connection;

use ofm_core::clock::GameClock;
use ofm_core::game::{
    BoardObjective, Game, ObjectiveType, ScoutedPlayer, ScoutingAssignment,
    YouthScoutingAssignment, YouthScoutingObjective, YouthScoutingRegion,
};

use crate::game_database::GameDatabase;
use crate::repositories::{
    archived_message_repo, career_memory_repo, competition_repo, custom_tactic_repo,
    delegation_repo, edition_archive_repo, interaction_repo, journal_repo, league_repo,
    manager_repo, message_repo, meta_repo, national_team_repo, news_repo, objective_repo,
    player_repo, retired_manager_repo, retired_player_repo, scouting_repo, staff_repo, stats_repo,
    team_repo, transfer_obligation_repo,
};

pub struct GamePersistenceWriter;

/// The career's value scale from its stored text. Empty is the native scale; text that cannot be
/// read is also native (a damaged scale must not stop a career opening), but it is said aloud
/// because the next save writes the native scale over it.
fn read_value_scale(stored: &str) -> ofm_core::value_scale::ValueScale {
    if stored.is_empty() {
        return Default::default();
    }
    serde_json::from_str(stored).unwrap_or_else(|error| {
        log::warn!("[game_persistence] the stored value scale is unreadable ({error}); reading the native scale");
        Default::default()
    })
}

fn game_persistence_write_error() -> String {
    "be.error.gamePersistence.writeFailed".to_string()
}

impl GamePersistenceWriter {
    pub fn write_game(
        db: &GameDatabase,
        game: &Game,
        save_id: &str,
        save_name: &str,
    ) -> Result<(), String> {
        let transaction = db
            .conn()
            .unchecked_transaction()
            .map_err(|_| game_persistence_write_error())?;
        write_game_to_connection(&transaction, game, save_id, save_name)?;
        transaction
            .commit()
            .map_err(|_| game_persistence_write_error())?;
        Ok(())
    }

    pub fn write_game_and_stats(
        db: &GameDatabase,
        game: &Game,
        stats: &StatsState,
        save_id: &str,
        save_name: &str,
    ) -> Result<(), String> {
        Self::write_game_stats_and_match(db, game, stats, save_id, save_name, None)
    }

    /// The career, its stats and the interactive match in progress (or none), in one transaction:
    /// a save never holds a finished fixture next to the checkpoint of the match that finished it.
    pub fn write_game_stats_and_match(
        db: &GameDatabase,
        game: &Game,
        stats: &StatsState,
        save_id: &str,
        save_name: &str,
        interactive_match: Option<&crate::interactive_match_repo::StoredMatch>,
    ) -> Result<(), String> {
        let transaction = db
            .conn()
            .unchecked_transaction()
            .map_err(|_| game_persistence_write_error())?;
        write_game_to_connection(&transaction, game, save_id, save_name)?;
        stats_repo::persist_stats_state(&transaction, stats)?;
        crate::interactive_match_repo::replace(&transaction, interactive_match)
            .map_err(|_| game_persistence_write_error())?;
        transaction
            .commit()
            .map_err(|_| game_persistence_write_error())?;
        Ok(())
    }

    pub fn write_stats_state(db: &GameDatabase, stats: &StatsState) -> Result<(), String> {
        let transaction = db
            .conn()
            .unchecked_transaction()
            .map_err(|_| game_persistence_write_error())?;
        stats_repo::persist_stats_state(&transaction, stats)?;
        transaction
            .commit()
            .map_err(|_| game_persistence_write_error())?;
        Ok(())
    }
}

fn write_game_to_connection(
    conn: &Connection,
    game: &Game,
    save_id: &str,
    save_name: &str,
) -> Result<(), String> {
    let now = Utc::now().to_rfc3339();
    let vacant_team_days_json = serde_json::to_string(&game.vacant_team_days)
        .map_err(|_| game_persistence_write_error())?;
    let world_history_json =
        serde_json::to_string(&game.world_history).map_err(|_| game_persistence_write_error())?;
    let emitted_events_json =
        serde_json::to_string(&game.emitted_events).map_err(|_| game_persistence_write_error())?;
    let extra_translations_json = serde_json::to_string(&game.extra_translations)
        .map_err(|_| game_persistence_write_error())?;
    let package_lockfile_json = serde_json::to_string(&game.package_lockfile)
        .map_err(|_| game_persistence_write_error())?;
    let manager_id = if game.manager_id.is_empty() {
        game.manager.id.clone()
    } else {
        game.manager_id.clone()
    };
    let mut managers = game.managers.clone();
    if let Some(existing) = managers.iter_mut().find(|manager| manager.id == manager_id) {
        *existing = game.manager.clone();
    } else {
        managers.push(game.manager.clone());
    }

    meta_repo::upsert_meta(
        conn,
        &meta_repo::GameMeta {
            save_id: save_id.to_string(),
            save_name: save_name.to_string(),
            manager_id: manager_id.clone(),
            start_date: game.clock.start_date.to_rfc3339(),
            game_date: game.clock.current_date.to_rfc3339(),
            created_at: now.clone(),
            last_played_at: now,
            vacant_team_days_json,
            world_history_json,
            emitted_events_json,
            // Same bits, read back the same way in `read_game`.
            seed: game.seed as i64,
            legacy_world_cup_draw: game.legacy_world_cup_draw,
            legacy_tactics_imported: game.legacy_tactics_imported,
            days_since_last_job_offer: game.days_since_last_job_offer,
            // A native scale is stored as nothing: a career on the native formula writes what it
            // always wrote.
            value_scale_json: if game.value_scale.is_calibrated() {
                serde_json::to_string(&game.value_scale)
                    .map_err(|_| game_persistence_write_error())?
            } else {
                String::new()
            },
            transfer_calendar_anchor: game.transfer_calendar_anchor.clone(),
            available_staff_market_last_activity_date: game
                .available_staff_market_last_activity_date
                .clone(),
            save_format_version: meta_repo::CURRENT_SAVE_FORMAT_VERSION,
            world_format_version: 2,
            app_version: env!("CARGO_PKG_VERSION").to_string(),
            source_world_id: game
                .primary_competition()
                .map(|competition| competition.id.clone())
                .unwrap_or_default(),
            source_world_kind: game
                .primary_competition()
                .map(|competition| format!("{:?}", competition.kind))
                .unwrap_or_default(),
            active_region_ids_json: serde_json::to_string(&game.active_region_ids)
                .map_err(|_| game_persistence_write_error())?,
            active_competition_ids_json: serde_json::to_string(&game.active_competition_ids)
                .map_err(|_| game_persistence_write_error())?,
            extra_translations_json,
            package_lockfile_json,
        },
    )?;

    for manager in &managers {
        manager_repo::upsert_manager(conn, manager)?;
    }
    team_repo::replace_teams(conn, &game.teams)?;
    journal_repo::persist_cash_journal(conn, game)?;
    // Before the roster: a retiree's row would still hold the shirt a recruit has just been given.
    retired_player_repo::remove_active_rows(conn, &game.retired_players)?;
    player_repo::upsert_players(conn, &game.players)?;
    staff_repo::replace_staff_list(conn, &game.staff)?;
    message_repo::replace_messages(conn, &game.messages)?;
    archived_message_repo::archive_messages(conn, &game.archived_messages)?;
    news_repo::sync_news_list(conn, &game.news)?;

    if let Some(ref league) = game.league {
        league_repo::upsert_league(conn, league)?;
    }
    competition_repo::replace_competitions(conn, &game.competitions)?;
    edition_archive_repo::persist_new_editions(conn, &game.edition_archive)?;
    custom_tactic_repo::replace_custom_tactics(conn, &game.custom_tactics)?;
    delegation_repo::replace_delegation(conn, &game.delegation)?;
    interaction_repo::replace_interactions(conn, &game.interactions)?;
    career_memory_repo::replace_part(conn, career_memory_repo::MILESTONES, &game.career_memory)?;
    career_memory_repo::replace_part(conn, career_memory_repo::DEVELOPMENT, &game.development)?;
    career_memory_repo::replace_part(
        conn,
        career_memory_repo::SEASON_REVIEWS,
        &game.season_reviews,
    )?;
    career_memory_repo::replace_part(conn, career_memory_repo::DYNAMICS, &game.dynamics)?;
    transfer_obligation_repo::replace_transfer_obligations(conn, &game.transfer_obligations)?;
    retired_player_repo::archive_retired_players(conn, &game.retired_players)?;
    retired_manager_repo::archive_retired_managers(conn, &game.retired_managers)?;
    national_team_repo::replace_national_teams(conn, &game.national_teams)?;

    let objective_rows: Vec<objective_repo::BoardObjectiveRow> = game
        .board_objectives
        .iter()
        .map(|objective| objective_repo::BoardObjectiveRow {
            id: objective.id.clone(),
            description: objective.description.clone(),
            target: objective.target,
            objective_type: format!("{:?}", objective.objective_type),
            met: objective.met,
        })
        .collect();
    objective_repo::upsert_objectives(conn, &objective_rows)?;

    let scouting_rows: Vec<scouting_repo::ScoutingAssignmentRow> = game
        .scouting_assignments
        .iter()
        .map(|assignment| scouting_repo::ScoutingAssignmentRow {
            id: assignment.id.clone(),
            scout_id: assignment.scout_id.clone(),
            player_id: assignment.player_id.clone(),
            days_remaining: assignment.days_remaining,
        })
        .collect();
    scouting_repo::upsert_scouting_list(conn, &scouting_rows)?;

    let scouted_rows = game
        .scouted_players
        .iter()
        .map(|scouted| {
            Ok(scouting_repo::ScoutedPlayerRow {
                player_id: scouted.player_id.clone(),
                scouted_on: scouted.scouted_on.clone(),
                attributes_json: serde_json::to_string(&scouted.attributes)
                    .map_err(|_| game_persistence_write_error())?,
            })
        })
        .collect::<Result<Vec<_>, String>>()?;
    scouting_repo::upsert_scouted_players_list(conn, &scouted_rows)?;
    scouting_repo::replace_dossier(conn, &game.scouting_dossier)?;

    let youth_scouting_rows: Vec<scouting_repo::YouthScoutingAssignmentRow> = game
        .youth_scouting_assignments
        .iter()
        .map(|assignment| scouting_repo::YouthScoutingAssignmentRow {
            id: assignment.id.clone(),
            scout_id: assignment.scout_id.clone(),
            region: format!("{:?}", assignment.region),
            objective: format!("{:?}", assignment.objective),
            target_position: assignment
                .target_position
                .as_ref()
                .map(|position| format!("{:?}", position)),
            days_remaining: assignment.days_remaining,
        })
        .collect();
    scouting_repo::upsert_youth_scouting_list(conn, &youth_scouting_rows)?;

    Ok(())
}

pub struct GamePersistenceReader;

fn backend_error_with_param(key: &str, param_name: &str, param_value: &str) -> String {
    let mut message = String::with_capacity(key.len() + param_name.len() + param_value.len() + 2);
    message.push_str(key);
    message.push('?');
    message.push_str(param_name);
    message.push('=');
    message.push_str(param_value);
    message
}

fn game_meta_missing_error() -> String {
    "be.error.gamePersistence.gameMetaMissing".to_string()
}

fn invalid_start_date_error() -> String {
    "be.error.gamePersistence.invalidStartDate".to_string()
}

fn invalid_game_date_error() -> String {
    "be.error.gamePersistence.invalidGameDate".to_string()
}

fn manager_not_found_error(manager_id: &str) -> String {
    backend_error_with_param(
        "be.error.gamePersistence.managerNotFound",
        "managerId",
        manager_id,
    )
}

fn game_persistence_load_error() -> String {
    "be.error.gamePersistence.loadFailed".to_string()
}

impl GamePersistenceReader {
    pub fn read_game(db: &GameDatabase) -> Result<Game, String> {
        let conn = db.conn();

        let meta = meta_repo::load_meta(conn)?.ok_or_else(game_meta_missing_error)?;

        let start_date = chrono::DateTime::parse_from_rfc3339(&meta.start_date)
            .map_err(|_| invalid_start_date_error())?
            .with_timezone(&Utc);
        let game_date = chrono::DateTime::parse_from_rfc3339(&meta.game_date)
            .map_err(|_| invalid_game_date_error())?
            .with_timezone(&Utc);

        let mut clock = GameClock::new(start_date);
        clock.current_date = game_date;

        let manager = manager_repo::load_manager(conn, &meta.manager_id)?
            .ok_or_else(|| manager_not_found_error(&meta.manager_id))?;
        let mut managers = manager_repo::load_all_managers(conn)?;
        if managers.is_empty() {
            managers.push(manager.clone());
        }
        let teams = team_repo::load_all_teams(conn)?;
        let players = player_repo::load_all_players(conn)?;
        let staff = staff_repo::load_all_staff(conn)?;
        let messages = message_repo::load_all_messages(conn)?;
        let archived_messages = archived_message_repo::load_archived_messages(conn)?;
        let news = news_repo::load_all_news(conn)?;
        let league = league_repo::load_league(conn)?;
        let mut competitions = competition_repo::load_competitions(conn)?;
        let edition_archive = edition_archive_repo::load_editions(conn)?;
        let custom_tactics = custom_tactic_repo::load_custom_tactics(conn)?;
        let delegation = delegation_repo::load_delegation(conn)?;
        let interactions = interaction_repo::load_interactions(conn)?;
        let career_memory = career_memory_repo::load_part(conn, career_memory_repo::MILESTONES)?;
        let development = career_memory_repo::load_part(conn, career_memory_repo::DEVELOPMENT)?;
        let season_reviews =
            career_memory_repo::load_part(conn, career_memory_repo::SEASON_REVIEWS)?;
        let mut dynamics: domain::dynamics::DynamicsState =
            career_memory_repo::load_part(conn, career_memory_repo::DYNAMICS)?;
        // A save from before appearances were counted starts counting on the day it is read: an
        // arrival before then is not taken for a new one.
        if dynamics.tracking_since.is_empty() {
            dynamics.tracking_since = game_date.format("%Y-%m-%d").to_string();
        }
        let transfer_obligations = transfer_obligation_repo::load_transfer_obligations(conn)?;
        let retired_players = retired_player_repo::load_retired_players(conn)?;
        let retired_managers = retired_manager_repo::load_retired_managers(conn)?;
        let national_teams = national_team_repo::load_national_teams(conn)?;
        if competitions.is_empty()
            && let Some(existing_league) = league.clone()
        {
            competitions.push(existing_league);
        }

        let objective_rows = objective_repo::load_all_objectives(conn)?;
        let board_objectives: Vec<BoardObjective> = objective_rows
            .into_iter()
            .map(|objective| {
                Ok(BoardObjective {
                    id: objective.id,
                    description: objective.description,
                    target: objective.target,
                    objective_type: parse_objective_type(&objective.objective_type)?,
                    met: objective.met,
                })
            })
            .collect::<Result<_, String>>()?;

        let scouting_rows = scouting_repo::load_all_scouting(conn)?;
        let scouting_assignments: Vec<ScoutingAssignment> = scouting_rows
            .into_iter()
            .map(|assignment| ScoutingAssignment {
                id: assignment.id,
                scout_id: assignment.scout_id,
                player_id: assignment.player_id,
                days_remaining: assignment.days_remaining,
            })
            .collect();
        let scouted_players = scouting_repo::load_all_scouted_players(conn)?
            .into_iter()
            .map(|row| {
                Ok(ScoutedPlayer {
                    player_id: row.player_id,
                    scouted_on: row.scouted_on,
                    attributes: serde_json::from_str(&row.attributes_json)
                        .map_err(|_| game_persistence_load_error())?,
                })
            })
            .collect::<Result<Vec<_>, String>>()?;
        let scouting_dossier = scouting_repo::load_dossier(conn)?;
        let youth_scouting_rows = scouting_repo::load_all_youth_scouting(conn)?;
        let youth_scouting_assignments: Vec<YouthScoutingAssignment> = youth_scouting_rows
            .into_iter()
            .map(|assignment| {
                Ok(YouthScoutingAssignment {
                    id: assignment.id,
                    scout_id: assignment.scout_id,
                    region: parse_youth_region(&assignment.region)?,
                    objective: parse_youth_objective(&assignment.objective)?,
                    target_position: assignment
                        .target_position
                        .as_deref()
                        .map(player_repo::parse_position),
                    days_remaining: assignment.days_remaining,
                })
            })
            .collect::<Result<_, String>>()?;

        let mut game = Game {
            seed: meta.seed as u64,
            legacy_world_cup_draw: meta.legacy_world_cup_draw,
            legacy_tactics_imported: meta.legacy_tactics_imported,
            career_token: 0,
            state_revision: 0,
            clock,
            manager_id: meta.manager_id.clone(),
            managers,
            manager,
            teams,
            players,
            staff,
            messages,
            news,
            competitions,
            national_teams,
            active_region_ids: serde_json::from_str(&meta.active_region_ids_json)
                .unwrap_or_default(),
            active_competition_ids: serde_json::from_str(&meta.active_competition_ids_json)
                .unwrap_or_default(),
            league,
            scouting_assignments,
            youth_scouting_assignments,
            scouted_players,
            scouting_dossier,
            board_objectives,
            season_context: domain::season::SeasonContext::default(),
            transfer_calendar_anchor: meta.transfer_calendar_anchor.clone(),
            days_since_last_job_offer: meta.days_since_last_job_offer,
            // Unreadable or absent reads as native: a damaged scale never stops a career loading,
            // and an old one is never given a newer world's.
            value_scale: read_value_scale(&meta.value_scale_json),
            available_staff_market_last_activity_date: meta
                .available_staff_market_last_activity_date,
            vacant_team_days: serde_json::from_str(&meta.vacant_team_days_json).unwrap_or_default(),
            edition_archive,
            custom_tactics,
            delegation,
            interactions,
            dynamics,
            career_memory,
            development,
            season_reviews,
            retired_players,
            calendar_fingerprint: None,
            calendar_repair_pending: false,
            day_start: None,
            retired_managers,
            archived_messages,
            world_history: serde_json::from_str(&meta.world_history_json)
                .unwrap_or_else(|_| WorldHistoryArchive::default()),
            // A malformed ledger degrades to the legacy-save path rather than
            // failing the load: `seed_ledger_from_save` below re-seeds it from
            // the inbox, which is exactly what a pre-v043 save does. Refusing to
            // open an entire career over one bookkeeping column would be the
            // worse trade — but it is not silent, because a repeat announcement
            // months later is impossible to trace back to this line otherwise.
            emitted_events: serde_json::from_str(&meta.emitted_events_json).unwrap_or_else(|_| {
                log::warn!(
                    "[load] sent-ledger JSON is malformed; reseeding it from the inbox. \
                     Events whose messages were already deleted may be announced once more."
                );
                Default::default()
            }),
            extra_translations: serde_json::from_str(&meta.extra_translations_json)
                .unwrap_or_default(),
            package_lockfile: if meta.package_lockfile_json.trim().is_empty() {
                Vec::new()
            } else {
                serde_json::from_str(&meta.package_lockfile_json)
                    .map_err(|_| "be.error.gamePersistence.loadFailed".to_string())?
            },
            transfer_obligations,
            cash_journal: domain::finance::CashJournal::from_vec(journal_repo::load_cash_journal(
                conn,
            )?),
            cash_journal_dirty_ids: Vec::new(),
            cash_journal_fold_pending: None,
            squad_floor_top_ups: Vec::new(),
        };
        game.promote_legacy_league();
        for competition in &mut game.competitions {
            ofm_core::calendar_identity::ensure_competition_calendar(competition);
        }
        game.sync_legacy_league();
        // Seeding the sent-ledger for a pre-v5 save is deliberately NOT done
        // here: this reads whatever is on disk, and "is the ledger empty?" is not
        // the same question as "was this save written before the ledger existed?".
        // `SaveManager::load_game` owns that, gated on the save-format version.
        ofm_core::season_context::refresh_game_context(&mut game);

        Ok(game)
    }
}

impl GamePersistenceReader {
    pub fn read_stats_state(db: &GameDatabase) -> Result<StatsState, String> {
        stats_repo::load_stats_state(db.conn())
    }
}

#[cfg(test)]
#[allow(clippy::items_after_test_module)]
mod tests {
    use super::*;
    use chrono::{TimeZone, Utc};
    use domain::player::Position;
    use domain::world_history::{
        HistoricalManagerAwardWinner, HistoricalPlayerAwardWinner, HistoricalSeasonAwardsRecord,
        WorldHistoryArchive,
    };
    use domain::{manager::Manager, team::Team};

    /// Pins the stored name of every board objective type.
    /// The case list also generates an exhaustive match for new variants.
    #[test]
    fn objective_types_are_stored_by_name() {
        use ObjectiveType as O;
        crate::stored_text::assert_stored_as(
            &crate::stored_text::stored_text_cases!(
                O::LeaguePosition; [
                    ("LeaguePosition", O::LeaguePosition),
                    ("Wins", O::Wins),
                    ("GoalsScored", O::GoalsScored),
                    ("FinancialStability", O::FinancialStability),
                ]
            ),
            |value| format!("{value:?}"),
            |stored: &str| {
                parse_objective_type(stored)
                    .unwrap_or_else(|error| panic!("{stored:?} does not load back: {error}"))
            },
        );
    }

    /// Pins the stored name of every youth scouting region.
    /// The case list also generates an exhaustive match for new variants.
    #[test]
    fn youth_scouting_regions_are_stored_by_name() {
        use YouthScoutingRegion as R;
        crate::stored_text::assert_stored_as(
            &crate::stored_text::stored_text_cases!(
                R::Domestic; [
                    ("Domestic", R::Domestic),
                    ("International", R::International),
                ]
            ),
            |value| format!("{value:?}"),
            |stored: &str| {
                parse_youth_region(stored)
                    .unwrap_or_else(|error| panic!("{stored:?} does not load back: {error}"))
            },
        );
    }

    /// Pins the stored name of every youth scouting objective.
    /// The case list also generates an exhaustive match for new variants.
    #[test]
    fn youth_scouting_objectives_are_stored_by_name() {
        use YouthScoutingObjective as O;
        crate::stored_text::assert_stored_as(
            &crate::stored_text::stored_text_cases!(
                O::Balanced; [
                    ("Balanced", O::Balanced),
                    ("HighPotential", O::HighPotential),
                    ("ReadySoon", O::ReadySoon),
                ]
            ),
            |value| format!("{value:?}"),
            |stored: &str| {
                parse_youth_objective(stored)
                    .unwrap_or_else(|error| panic!("{stored:?} does not load back: {error}"))
            },
        );
    }

    fn sample_meta(start_date: &str, game_date: &str, manager_id: &str) -> meta_repo::GameMeta {
        meta_repo::GameMeta {
            save_id: "save-1".to_string(),
            save_name: "Career".to_string(),
            manager_id: manager_id.to_string(),
            start_date: start_date.to_string(),
            game_date: game_date.to_string(),
            created_at: "2026-07-01T00:00:00+00:00".to_string(),
            last_played_at: "2026-07-01T00:00:00+00:00".to_string(),
            vacant_team_days_json: "{}".to_string(),
            world_history_json: "{}".to_string(),
            available_staff_market_last_activity_date: Some("2026-07-01".to_string()),
            save_format_version: 2,
            world_format_version: 2,
            app_version: String::new(),
            source_world_id: String::new(),
            source_world_kind: String::new(),
            active_region_ids_json: "[]".to_string(),
            active_competition_ids_json: "[]".to_string(),
            extra_translations_json: "{}".to_string(),
            package_lockfile_json: "[]".to_string(),
            emitted_events_json: "[]".to_string(),
            seed: 0,
            legacy_world_cup_draw: false,
            legacy_tactics_imported: false,
            days_since_last_job_offer: None,
            value_scale_json: String::new(),
            transfer_calendar_anchor: None,
        }
    }

    fn sample_world_history() -> WorldHistoryArchive {
        let mut archive = WorldHistoryArchive::default();
        archive.upsert_rivalry("team-1", "team-2", 84, Some(2027));
        archive.record_season_awards(HistoricalSeasonAwardsRecord {
            origin: domain::record_origin::RecordOrigin::Recorded,
            season: 2031,
            golden_boot: Some(HistoricalPlayerAwardWinner {
                player_id: "player-9".to_string(),
                player_name: "Goals McGee".to_string(),
                team_id: "team-1".to_string(),
                team_name: "Alpha FC".to_string(),
                value: 27.0,
            }),
            assist_king: None,
            player_of_year: None,
            clean_sheet_king: None,
            most_appearances: None,
            young_player: None,
            manager_of_season: Some(HistoricalManagerAwardWinner {
                manager_id: "mgr-1".to_string(),
                manager_name: "Alex Manager".to_string(),
                team_id: "team-1".to_string(),
                team_name: "Alpha FC".to_string(),
                value: 91.0,
                win_rate: 72.2,
            }),
        });
        archive
    }

    fn sample_game_with_clock(start_year: i32, current_day: u32) -> Game {
        let manager = Manager::new(
            "mgr-1".to_string(),
            "Alex".to_string(),
            "Manager".to_string(),
            "1980-01-01".to_string(),
            "England".to_string(),
        );
        let team = Team::new(
            "team-1".to_string(),
            "Alpha FC".to_string(),
            "AFC".to_string(),
            "England".to_string(),
            "London".to_string(),
            "Alpha Park".to_string(),
            20_000,
        );
        let mut game = Game::new(
            GameClock::new(Utc.with_ymd_and_hms(start_year, 7, 1, 0, 0, 0).unwrap()),
            manager,
            vec![team],
            vec![],
            vec![],
            vec![],
        );
        game.clock.current_date = Utc
            .with_ymd_and_hms(start_year, 7, current_day, 0, 0, 0)
            .unwrap();
        game
    }

    /// Given a game with a seed — one past `i64::MAX`, so a column that cannot hold
    ///       a `u64` is not hidden by a small one,
    /// When it is saved and loaded,
    /// Then it has the same seed, and so the same days to come.
    #[test]
    fn a_games_seed_survives_a_save_and_load() {
        let db = GameDatabase::open_in_memory().unwrap();
        let mut game = sample_game_with_clock(2026, 1);
        game.seed = 0xDEAD_BEEF_DEAD_BEEF;
        GamePersistenceWriter::write_game(&db, &game, "save-1", "Career").unwrap();

        let loaded = GamePersistenceReader::read_game(&db).unwrap();

        assert_eq!(loaded.seed, 0xDEAD_BEEF_DEAD_BEEF);
    }

    /// Given a career on a calibrated world scale,
    /// When it is saved and loaded,
    /// Then it keeps that scale (the career never depends on the installed world to read its
    /// values), and a career on the native formula still loads as native.
    #[test]
    fn a_careers_value_scale_survives_a_save_and_load() {
        let db = GameDatabase::open_in_memory().unwrap();
        let mut game = sample_game_with_clock(2026, 1);
        game.value_scale = ofm_core::value_scale::ValueScale {
            version: ofm_core::value_scale::VALUE_SCALE_VERSION,
            anchors: vec![(40, 25_000), (90, 120_000_000)],
            age_factors: vec![500, 800, 1000],
        };
        GamePersistenceWriter::write_game(&db, &game, "save-1", "Career").unwrap();

        let loaded = GamePersistenceReader::read_game(&db).unwrap();

        assert_eq!(loaded.value_scale, game.value_scale);
        assert!(loaded.value_scale.is_calibrated());

        let native = GameDatabase::open_in_memory().unwrap();
        let plain = sample_game_with_clock(2026, 1);
        GamePersistenceWriter::write_game(&native, &plain, "save-2", "Career").unwrap();
        assert!(
            !GamePersistenceReader::read_game(&native)
                .unwrap()
                .value_scale
                .is_calibrated()
        );
    }

    /// Given a career whose transfer calendar was pinned from its first season,
    /// When it is saved and loaded through the real database path,
    /// Then the anchor and every window derived from it come back identical, so a reload can
    ///      neither move a window nor hand a club its seasonal allowance back.
    #[test]
    fn a_careers_transfer_calendar_survives_a_save_and_load() {
        let db = GameDatabase::open_in_memory().unwrap();
        let mut game = sample_game_with_clock(2026, 20);
        game.transfer_calendar_anchor = Some("2026-08-12".to_string());
        ofm_core::season_context::refresh_game_context(&mut game);
        GamePersistenceWriter::write_game(&db, &game, "save-1", "Career").unwrap();

        let loaded = GamePersistenceReader::read_game(&db).unwrap();

        assert_eq!(
            loaded.transfer_calendar_anchor.as_deref(),
            Some("2026-08-12")
        );
        assert_eq!(
            loaded.season_context.transfer_window,
            game.season_context.transfer_window
        );
        assert!(loaded.season_context.transfer_window.kind.is_some());
    }

    /// Given a save from before the anchor was stored (NULL),
    /// When it is loaded,
    /// Then the career has no pinned calendar yet and pins it on its first day played, instead of
    ///      failing to open.
    #[test]
    fn a_save_without_a_stored_calendar_loads_unpinned() {
        let db = GameDatabase::open_in_memory().unwrap();
        let game = sample_game_with_clock(2026, 1);
        GamePersistenceWriter::write_game(&db, &game, "save-1", "Career").unwrap();
        db.conn()
            .execute("UPDATE game_meta SET transfer_calendar_anchor = NULL", [])
            .unwrap();

        let loaded = GamePersistenceReader::read_game(&db).unwrap();

        assert_eq!(loaded.transfer_calendar_anchor, None);
    }

    /// Given a save from before scales were stored (NULL) or one whose scale is damaged,
    /// When it is loaded,
    /// Then the career is on the native formula: it never adopts a newer world's scale.
    #[test]
    fn a_save_without_a_stored_scale_loads_as_native() {
        let db = GameDatabase::open_in_memory().unwrap();
        let game = sample_game_with_clock(2026, 1);
        GamePersistenceWriter::write_game(&db, &game, "save-1", "Career").unwrap();

        for stored in [None, Some("garbage")] {
            db.conn()
                .execute("UPDATE game_meta SET value_scale = ?1", [stored])
                .unwrap();

            let loaded = GamePersistenceReader::read_game(&db).unwrap();

            assert_eq!(
                loaded.value_scale,
                ofm_core::value_scale::ValueScale::native()
            );
        }
    }

    /// Given a game that draws its World Cups the old way, and one that does not,
    /// When each is saved and loaded,
    /// Then each loads as it was saved.
    #[test]
    fn a_games_world_cup_draw_mode_survives_a_save_and_load() {
        for legacy in [true, false] {
            let db = GameDatabase::open_in_memory().unwrap();
            let mut game = sample_game_with_clock(2026, 1);
            game.legacy_world_cup_draw = legacy;
            GamePersistenceWriter::write_game(&db, &game, "save-1", "Career").unwrap();

            let loaded = GamePersistenceReader::read_game(&db).unwrap();

            assert_eq!(loaded.legacy_world_cup_draw, legacy);
        }
    }

    /// Given a career whose old browser tactics have been copied in, and one whose have not
    /// When each is saved
    /// Then the .db itself holds the mark (read back with plain SQL, not through the loader), and
    ///      each loads as it was saved.
    #[test]
    fn the_legacy_tactics_import_mark_is_written_to_the_save() {
        for imported in [true, false] {
            let db = GameDatabase::open_in_memory().unwrap();
            let mut game = sample_game_with_clock(2026, 1);
            game.legacy_tactics_imported = imported;
            GamePersistenceWriter::write_game(&db, &game, "save-1", "Career").unwrap();

            let stored: bool = db
                .conn()
                .query_row("SELECT legacy_tactics_imported FROM game_meta", [], |row| {
                    row.get(0)
                })
                .unwrap();
            let loaded = GamePersistenceReader::read_game(&db).unwrap();

            assert_eq!(stored, imported);
            assert_eq!(loaded.legacy_tactics_imported, imported);
        }
    }

    #[test]
    fn read_game_does_not_invent_opening_balances() {
        let db = GameDatabase::open_in_memory().unwrap();
        let mut game = sample_game_with_clock(2026, 1);
        game.teams[0].finance = 1_000_000;
        GamePersistenceWriter::write_game(&db, &game, "save-1", "Career").unwrap();

        let loaded = GamePersistenceReader::read_game(&db).unwrap();
        assert!(loaded.cash_journal.is_empty());
        assert!(loaded.cash_journal_dirty_ids.is_empty());
        assert_eq!(loaded.teams[0].finance, 1_000_000);
    }

    #[test]
    fn read_game_returns_backend_key_when_game_meta_is_missing() {
        let db = GameDatabase::open_in_memory().unwrap();

        let result = GamePersistenceReader::read_game(&db);

        assert_eq!(
            result.unwrap_err(),
            "be.error.gamePersistence.gameMetaMissing"
        );
    }

    #[test]
    fn read_game_returns_backend_key_when_start_date_is_invalid() {
        let db = GameDatabase::open_in_memory().unwrap();
        meta_repo::upsert_meta(
            db.conn(),
            &sample_meta("not-a-date", "2026-07-01T00:00:00+00:00", "mgr-1"),
        )
        .unwrap();

        let result = GamePersistenceReader::read_game(&db);

        assert_eq!(
            result.unwrap_err(),
            "be.error.gamePersistence.invalidStartDate"
        );
    }

    #[test]
    fn read_game_returns_backend_key_when_game_date_is_invalid() {
        let db = GameDatabase::open_in_memory().unwrap();
        meta_repo::upsert_meta(
            db.conn(),
            &sample_meta("2026-07-01T00:00:00+00:00", "not-a-date", "mgr-1"),
        )
        .unwrap();

        let result = GamePersistenceReader::read_game(&db);

        assert_eq!(
            result.unwrap_err(),
            "be.error.gamePersistence.invalidGameDate"
        );
    }

    #[test]
    fn read_game_returns_backend_key_when_manager_is_missing() {
        let db = GameDatabase::open_in_memory().unwrap();
        meta_repo::upsert_meta(
            db.conn(),
            &sample_meta(
                "2026-07-01T00:00:00+00:00",
                "2026-07-01T00:00:00+00:00",
                "mgr-missing",
            ),
        )
        .unwrap();

        let result = GamePersistenceReader::read_game(&db);

        assert_eq!(
            result.unwrap_err(),
            "be.error.gamePersistence.managerNotFound?managerId=mgr-missing"
        );
    }

    #[test]
    fn write_game_persists_arbitrary_year_clock_metadata() {
        let db = GameDatabase::open_in_memory().unwrap();
        let game = sample_game_with_clock(2032, 18);

        GamePersistenceWriter::write_game(&db, &game, "save-1", "Career").unwrap();

        let meta = meta_repo::load_meta(db.conn()).unwrap().unwrap();
        assert_eq!(meta.start_date, "2032-07-01T00:00:00+00:00");
        assert_eq!(meta.game_date, "2032-07-18T00:00:00+00:00");
    }

    #[test]
    fn write_and_read_game_preserves_world_history_archive() {
        let db = GameDatabase::open_in_memory().unwrap();
        let mut game = sample_game_with_clock(2032, 18);
        game.world_history = sample_world_history();

        GamePersistenceWriter::write_game(&db, &game, "save-1", "Career").unwrap();

        let loaded = GamePersistenceReader::read_game(&db).unwrap();
        assert_eq!(loaded.world_history, game.world_history);
    }

    #[test]
    fn retiring_last_seasons_news_removes_it_from_the_file() {
        // Asserted against the database, not a reload: the rollover clears
        // `game.news`, and with upsert-only writes the rows stayed in the file
        // and the whole previous season came back on the next load. A test that
        // only compared the loaded `Game` to the written one would agree with
        // itself and never notice.
        let db = GameDatabase::open_in_memory().unwrap();
        let mut game = sample_game_with_clock(2032, 18);
        game.news.push(domain::news::NewsArticle::new(
            "roundup_md1".to_string(),
            String::new(),
            String::new(),
            String::new(),
            "2032-05-18".to_string(),
            domain::news::NewsCategory::LeagueRoundup,
        ));
        GamePersistenceWriter::write_game(&db, &game, "save-1", "Career").unwrap();

        game.news.clear();
        GamePersistenceWriter::write_game(&db, &game, "save-1", "Career").unwrap();

        let remaining: i64 = db
            .conn()
            .query_row("SELECT COUNT(*) FROM news", [], |row| row.get(0))
            .unwrap();
        assert_eq!(remaining, 0);
    }

    #[test]
    fn write_and_read_game_preserves_the_sent_ledger() {
        let db = GameDatabase::open_in_memory().unwrap();
        let mut game = sample_game_with_clock(2032, 18);
        // The message is gone from the inbox, the ledger entry is not — which is
        // the whole reason the ledger exists. A round trip must keep it that way,
        // or the generator re-announces on the next advance.
        game.emitted_events
            .insert("world_cup_champion_2030".to_string());
        game.emitted_events.insert("promotion_2032".to_string());

        GamePersistenceWriter::write_game(&db, &game, "save-1", "Career").unwrap();

        let loaded = GamePersistenceReader::read_game(&db).unwrap();
        assert_eq!(loaded.emitted_events, game.emitted_events);
        assert!(loaded.messages.is_empty());
    }

    #[test]
    fn reading_a_game_does_not_seed_the_sent_ledger() {
        // Seeding is a save-format migration and belongs to `load_game`, which
        // knows the version on disk. This reader only reports what is stored —
        // an empty ledger here means the save has one and nothing has been
        // announced yet, not that the save predates the ledger.
        let db = GameDatabase::open_in_memory().unwrap();
        let mut game = sample_game_with_clock(2032, 18);
        game.messages.push(domain::message::InboxMessage::new(
            "world_cup_champion_2030".to_string(),
            String::new(),
            String::new(),
            String::new(),
            "2030-07-15".to_string(),
        ));
        game.emitted_events.clear();

        GamePersistenceWriter::write_game(&db, &game, "save-1", "Career").unwrap();

        let loaded = GamePersistenceReader::read_game(&db).unwrap();
        assert!(loaded.emitted_events.is_empty());
    }

    #[test]
    fn write_and_read_game_preserves_available_staff_market_activity_date() {
        let db = GameDatabase::open_in_memory().unwrap();
        let mut game = sample_game_with_clock(2032, 18);
        game.available_staff_market_last_activity_date = Some("2032-07-18".to_string());

        GamePersistenceWriter::write_game(&db, &game, "save-1", "Career").unwrap();

        let loaded = GamePersistenceReader::read_game(&db).unwrap();
        assert_eq!(
            loaded.available_staff_market_last_activity_date.as_deref(),
            Some("2032-07-18")
        );
    }

    /// The staff system is career state: a member's seat and FM24 detail, the contract the
    /// manager signed, what is delegated and the proposals waiting must all come back.
    #[test]
    fn write_and_read_game_preserves_the_staff_system() {
        use domain::delegation::{Duty, ProposalAction};
        use domain::staff::{Staff, StaffAttributes, StaffDetail, StaffPost};

        let db = GameDatabase::open_in_memory().unwrap();
        let mut game = sample_game_with_clock(2032, 18);
        let mut member = Staff::new(
            "st-1".into(),
            "Ana".into(),
            "Head".into(),
            "1975-05-05".into(),
            StaffPost::HeadOfYouth.role(),
            StaffAttributes {
                coaching: 71,
                judging_ability: 60,
                judging_potential: 66,
                physiotherapy: 10,
            },
        );
        member.post = Some(StaffPost::HeadOfYouth);
        member.detail = Some(StaffDetail {
            technical: 77,
            motivating: 64,
            ..StaffDetail::default()
        });
        member.contract_end = Some("2034-07-01".into());
        member.wage = 4321;
        game.staff.push(member);
        game.delegation.set(Duty::Scouting, true, false);
        game.delegation.mark_run(Duty::Scouting, "2032-07-18");
        game.delegation.propose(
            Duty::StaffRecruitment,
            "2032-07-18",
            ProposalAction::HireStaff {
                staff_id: "free".into(),
                wage: 800,
                years: 2,
            },
            "delegation.proposal.hire",
            vec![("name".into(), "Z".into())],
            "delegation.reason.vacancy",
        );

        GamePersistenceWriter::write_game(&db, &game, "save-1", "Career").unwrap();
        let loaded = GamePersistenceReader::read_game(&db).unwrap();

        let back = loaded.staff.iter().find(|s| s.id == "st-1").unwrap();
        assert_eq!(back.post, Some(StaffPost::HeadOfYouth));
        assert_eq!(back.detail, game.staff.last().unwrap().detail);
        assert_eq!(
            (back.wage, back.contract_end.as_deref()),
            (4321, Some("2034-07-01"))
        );
        assert_eq!(loaded.delegation, game.delegation);
    }

    /// Given a career in which the manager has spoken (a meeting held, a half-time talk declined)
    /// When it is written and read back through the whole game path
    /// Then the ledger is exactly as it was: a reload cannot make an occasion available again.
    #[test]
    fn write_and_read_game_preserves_what_the_manager_has_said() {
        use domain::interactions::{
            Choice, InteractionKind, InteractionRecord, Reaction, ReactionBand,
        };

        let db = GameDatabase::open_in_memory().unwrap();
        let mut game = sample_game_with_clock(2032, 18);
        game.interactions.record(InteractionRecord {
            key: "meeting:club-9:2032-07-18".into(),
            club_id: "club-9".into(),
            kind: InteractionKind::TeamMeeting,
            date: "2032-07-18".into(),
            trigger: "fx-3".into(),
            choices: vec![Choice {
                topic: "poorRun".into(),
                option: "believe".into(),
            }],
            skipped: false,
            reactions: vec![Reaction {
                player_id: "p1".into(),
                player_name: "A. Player".into(),
                band: ReactionBand::Positive,
            }],
            mood: 2,
            match_effect: None,
        });
        game.interactions.record(InteractionRecord {
            key: "halfTalk:league1:fix9".into(),
            club_id: String::new(),
            kind: InteractionKind::HalfTimeTalk,
            date: "2032-07-18".into(),
            trigger: String::new(),
            choices: vec![],
            skipped: true,
            reactions: vec![],
            mood: 0,
            match_effect: Some(domain::interactions::MatchEffect::SecondHalf),
        });

        GamePersistenceWriter::write_game(&db, &game, "save-1", "Career").unwrap();
        let loaded = GamePersistenceReader::read_game(&db).unwrap();

        assert_eq!(loaded.interactions, game.interactions);
    }

    /// Given a dressing room with partnerships, events, bands and announced arrivals
    /// When the game is written and read back through the whole game path
    /// Then it is exactly as it was, and the screens' copy carries none of it.
    #[test]
    fn the_dressing_room_survives_the_production_save_and_load() {
        use domain::dynamics::{Band, DynamicsEvent, DynamicsEventKind};

        let db = GameDatabase::open_in_memory().unwrap();
        let mut game = sample_game_with_clock(2032, 18);
        game.dynamics.follow("club-9");
        game.dynamics.record_eleven(&["p1".into(), "p2".into()]);
        game.dynamics.record(DynamicsEvent {
            date: "2032-07-18".into(),
            kind: DynamicsEventKind::MoodChanged,
            player_id: None,
            player_name: None,
            band: Some(Band::Low),
        });
        game.dynamics.mood = Some(Band::Low);
        game.dynamics.cohesion = Some(Band::High);
        game.dynamics.captain_id = Some("p1".into());
        game.dynamics.concerned = vec!["p2".into()];
        game.dynamics.announced_arrivals = vec!["p3|2032-07-01".into()];

        GamePersistenceWriter::write_game(&db, &game, "save-1", "Career").unwrap();
        let loaded = GamePersistenceReader::read_game(&db).unwrap();

        assert_eq!(loaded.dynamics, game.dynamics);
        assert_eq!(
            loaded.into_ui().dynamics,
            domain::dynamics::DynamicsState::default()
        );
    }

    /// Given a save written before appearances were counted (no counting day)
    /// When it is read
    /// Then counting starts on the day it is read, and reading it again gives the same day.
    #[test]
    fn a_save_from_before_counting_starts_counting_when_read() {
        let db = GameDatabase::open_in_memory().unwrap();
        let mut game = sample_game_with_clock(2032, 18);
        game.dynamics = domain::dynamics::DynamicsState::default();

        GamePersistenceWriter::write_game(&db, &game, "save-1", "Career").unwrap();
        let loaded = GamePersistenceReader::read_game(&db).unwrap();

        assert_eq!(loaded.dynamics.tracking_since, "2032-07-18");
    }

    /// Given a game whose career memory follows a player, with a tally, an open injury and a
    /// milestone at non-default values
    /// When the game is written and read back through the production persistence path
    /// Then the memory is the same, and the copy that goes to the screens still carries none.
    #[test]
    fn the_career_memory_survives_the_production_save_and_load() {
        use domain::career_memory::{
            ClubTally, DatePrecision, Milestone, MilestoneKind, SubjectKind,
        };

        let db = GameDatabase::open_in_memory().unwrap();
        let mut game = sample_game_with_clock(2032, 18);
        let memory = &mut game.career_memory;
        memory.tracking_since = "2032-07-01".into();
        memory.manager_club = "club-9".into();
        memory.tracked_players.insert("p1".into());
        memory.tallies.insert(
            "p1|club-9".into(),
            ClubTally {
                appearances: 49,
                goals: 7,
            },
        );
        memory
            .open_injuries
            .insert("p1".into(), "player:p1:injury:2032-07-10".into());
        memory.editions_read.insert("league1".into(), 2031);
        memory.record(Milestone {
            key: "player:p1:firstGoal:club-9".into(),
            subject: SubjectKind::Player,
            subject_id: "p1".into(),
            kind: MilestoneKind::FirstGoal,
            season: 2032,
            date: "2032-07-18".into(),
            precision: DatePrecision::Day,
            club_id: "club-9".into(),
            competition_id: "league1".into(),
            fixture_id: "fx-3".into(),
            value: 1,
            detail: String::new(),
            announced: true,
        });
        game.career_memory.announced_on = vec!["2032-07-18".into()];
        game.career_memory
            .observe_match_once(2032, "league-1", "fx-17");

        game.development.tracking_since = "2032-07-01".into();
        game.development.record(
            "p1",
            domain::development_history::DevelopmentSample {
                date: "2032-07-18".into(),
                kind: domain::development_history::SampleKind::Arrival,
                club_id: "club-9".into(),
                on_loan: true,
                youth: true,
                ovr: 58,
                technical: 61,
                mental: 52,
                physical: 64,
                attributes: (40..59).collect(),
                season_minutes: 1_234,
                season_appearances: 17,
                season_injured_days: 9,
                market_value: 2_500_000,
                assessed_ceiling: Some((70, 82)),
            },
        );

        game.season_reviews
            .record(domain::season_review::SeasonReview {
                season: 2031,
                club_id: "club-9".into(),
                club_name: "Club Nine".into(),
                partial_tenure: true,
                manager_from: Some("2031-12-01".into()),
                league: Some(domain::season_review::LeagueResult {
                    position: 3,
                    teams: 18,
                    points: 61,
                    ..Default::default()
                }),
                division_move: domain::season_review::DivisionMove::Promoted,
                top_scorer: Some(domain::season_review::PlayerLine {
                    player_id: "p1".into(),
                    name: "A. Player".into(),
                    value: 17.0,
                    appearances: 31,
                }),
                unavailable: vec!["transfers".into()],
                sealed: true,
                leader_scope: domain::season_review::LeaderScope::ClubCompetitive,
                leader_matches: 38,
                leader_from: Some("2031-12-03".into()),
                started_on: "2031-08-01".into(),
                ended_on: "2032-05-24".into(),
                finances: Some(domain::season_review::SeasonFinances {
                    income: 91_000_000,
                    expenses: 83_500_000,
                    net_cash_movement: -2_250_000,
                    closing_cash: 12_340_000,
                    opening_cash: Some(14_590_000),
                    player_wages: 61_000_000,
                    staff_wages: 4_100_000,
                    transfer_fees_paid: 9_750_000,
                    transfer_fees_received: 3_200_000,
                    lines: vec![domain::season_review::CashLine {
                        kind: "transfer_fee_out".into(),
                        amount: -9_750_000,
                    }],
                }),
                compacted: vec!["milestones".into()],
                ..Default::default()
            });
        // A season in progress: its ledger is saved with the game, so a quit and reload mid-season
        // does not lose the matches already counted.
        {
            let ledger = game.season_reviews.ledger_mut("club-9", 2032, "2032-08-14");
            ledger.matches = 4;
            ledger.counted = vec!["league:2032:fx1".into()];
            ledger.line_mut("p1", "A. Player").goals = 3;
        }

        GamePersistenceWriter::write_game(&db, &game, "save-1", "Career").unwrap();
        let loaded = GamePersistenceReader::read_game(&db).unwrap();

        assert_eq!(loaded.season_reviews, game.season_reviews);
        assert!(loaded.ui_clone().season_reviews.reviews.is_empty());
        assert_eq!(loaded.development, game.development);
        assert_eq!(loaded.career_memory, game.career_memory);
        assert!(loaded.ui_clone().career_memory.milestones.is_empty());
    }

    fn sample_message(id: &str) -> domain::message::InboxMessage {
        domain::message::InboxMessage::new(
            id.to_string(),
            "Subject".to_string(),
            "Body".to_string(),
            "Board".to_string(),
            "2032-07-18".to_string(),
        )
    }

    /// Saving re-writes an existing database rather than a fresh one, so a message the player
    /// deleted has to be *removed* from the table, not merely left un-upserted. Writing into a
    /// fresh database would pass even while the bug was live — the second write must land on the
    /// same connection for this to bite.
    #[test]
    fn deleted_messages_stay_deleted_when_the_same_database_is_written_again() {
        let db = GameDatabase::open_in_memory().unwrap();
        let mut game = sample_game_with_clock(2032, 18);
        game.messages = vec![sample_message("msg-1"), sample_message("msg-2")];

        GamePersistenceWriter::write_game(&db, &game, "save-1", "Career").unwrap();

        game.messages.retain(|message| message.id == "msg-1");
        GamePersistenceWriter::write_game(&db, &game, "save-1", "Career").unwrap();

        let loaded = GamePersistenceReader::read_game(&db).unwrap();
        let ids: Vec<&str> = loaded
            .messages
            .iter()
            .map(|message| message.id.as_str())
            .collect();
        assert_eq!(ids, vec!["msg-1"]);
    }

    #[test]
    fn parse_objective_type_returns_backend_key_when_value_is_unknown() {
        let result = parse_objective_type("UnknownObjective");

        assert_eq!(result.unwrap_err(), "be.error.gamePersistence.loadFailed");
    }

    #[test]
    fn parse_youth_region_returns_backend_key_when_value_is_unknown() {
        let result = parse_youth_region("MoonBase");

        assert_eq!(result.unwrap_err(), "be.error.gamePersistence.loadFailed");
    }

    #[test]
    fn parse_youth_objective_returns_backend_key_when_value_is_unknown() {
        let result = parse_youth_objective("SuperProspect");

        assert_eq!(result.unwrap_err(), "be.error.gamePersistence.loadFailed");
    }

    /// Given an external free agent promoted into the career,
    /// When the game is saved and read back,
    /// Then he is still exactly one player under his source identity, with his club, contract and
    /// movement entry, and promoting the same source record again is refused.
    #[test]
    fn a_promoted_external_player_survives_a_save_and_load() {
        use domain::player::{Footedness, PlayerAttributes};
        use ofm_core::external_registry::{ExternalPlayer, recruit_external_player};

        let db = GameDatabase::open_in_memory().unwrap();
        let mut game = sample_game_with_clock(2026, 1);
        game.manager.hire("team-1".to_string());
        game.teams[0].finance = 5_000_000;
        game.teams[0].wage_budget = 500_000;
        game.season_context.transfer_window.status = domain::season::TransferWindowStatus::Open;
        let external = ExternalPlayer {
            id: "fm-p-77".to_string(),
            match_name: "E. Free".to_string(),
            full_name: "External Free".to_string(),
            date_of_birth: "2000-01-01".to_string(),
            nationality: "GB".to_string(),
            position: Position::Striker,
            natural_position: Position::Striker,
            alternate_positions: vec![Position::RightWinger],
            footedness: Footedness::Right,
            weak_foot: 3,
            attributes: PlayerAttributes {
                pace: 70,
                stamina: 70,
                strength: 70,
                agility: 70,
                passing: 70,
                shooting: 70,
                tackling: 60,
                dribbling: 70,
                defending: 55,
                positioning: 68,
                vision: 70,
                decisions: 70,
                composure: 68,
                aggression: 55,
                teamwork: 70,
                leadership: 60,
                handling: 20,
                reflexes: 20,
                aerial: 55,
            },
            ovr: 70,
            potential: 80,
            market_value: 2_000_000,
            club: None,
        };

        let outcome = recruit_external_player(&mut game, &external).expect("promoted");
        assert_eq!(outcome.fee, 0);
        GamePersistenceWriter::write_game(&db, &game, "save-1", "Career").unwrap();
        let mut loaded = GamePersistenceReader::read_game(&db).unwrap();

        let stored: Vec<_> = loaded
            .players
            .iter()
            .filter(|player| player.id == "fm-p-77")
            .collect();
        assert_eq!(stored.len(), 1, "one source identity, one player");
        let player = stored[0];
        assert_eq!(player.full_name, "External Free");
        assert_eq!(player.team_id.as_deref(), Some("team-1"));
        assert_eq!(player.natural_position, Position::Striker);
        assert_eq!(player.alternate_positions, vec![Position::RightWinger]);
        assert_eq!(
            player.contract_club_id(),
            Some("team-1"),
            "contract survives the round trip"
        );
        assert!(player.movement_history.iter().any(|entry| {
            entry.kind == domain::player::PlayerMovementKind::FreeAgentSigning
                && entry.to_team_id.as_deref() == Some("team-1")
        }));

        assert_eq!(
            recruit_external_player(&mut loaded, &external).unwrap_err(),
            "be.error.registry.playerAlreadyInWorld"
        );
    }
}

fn parse_objective_type(value: &str) -> Result<ObjectiveType, String> {
    match value {
        "LeaguePosition" => Ok(ObjectiveType::LeaguePosition),
        "Wins" => Ok(ObjectiveType::Wins),
        "GoalsScored" => Ok(ObjectiveType::GoalsScored),
        "FinancialStability" => Ok(ObjectiveType::FinancialStability),
        _ => Err(game_persistence_load_error()),
    }
}

fn parse_youth_region(value: &str) -> Result<YouthScoutingRegion, String> {
    match value {
        "Domestic" => Ok(YouthScoutingRegion::Domestic),
        "International" => Ok(YouthScoutingRegion::International),
        _ => Err(game_persistence_load_error()),
    }
}

fn parse_youth_objective(value: &str) -> Result<YouthScoutingObjective, String> {
    match value {
        "Balanced" => Ok(YouthScoutingObjective::Balanced),
        "HighPotential" => Ok(YouthScoutingObjective::HighPotential),
        "ReadySoon" => Ok(YouthScoutingObjective::ReadySoon),
        _ => Err(game_persistence_load_error()),
    }
}
