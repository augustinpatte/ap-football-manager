mod application;
mod atomic_file;
mod build_info;
mod close_guard;
mod commands;
mod crash;
mod main_window;
mod platform;
mod report;
mod save_location;
mod test_isolation;
#[cfg(test)]
mod test_temp;
use commands::*;

#[cfg(feature = "mcp")]
mod mcp_server;

use db::save_manager::SaveManager;
use ofm_core::state::StateManager;
use std::sync::{Arc, Mutex};

pub(crate) use db::save_manager::SAVE_MANAGER_UNAVAILABLE_ERROR;

/// Tauri-managed wrapper around SaveManager.
pub struct SaveManagerState(pub Mutex<SaveManager>);

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    // Before anything that needs a display or a file: a harness asks a binary what it was built
    // from without starting it, so a stale build is refused whatever the display is doing.
    if build_info::requested(std::env::args_os().skip(1)) {
        println!("{}", build_info::build_version());
        return;
    }

    // Before anything reads the home directory: an opt-in GUI-test mode that moves every persistent
    // location (saves, databases, preferences, logs, webview storage) into a throw-away folder.
    // A no-op unless `APFM_TEST_DATA_ROOT` is set, and a refusal to start if it names real data.
    // See `test_isolation` and `scripts/gui-validation/`.
    let isolated_root = match test_isolation::activate() {
        Ok(root) => root,
        Err(error) => {
            eprintln!("[isolation] {error}");
            std::process::exit(2);
        }
    };

    // First of all, so that everything below is covered — including plugin registration and the
    // graphics configuration, where a panic would otherwise leave nothing at all behind. The hook
    // has no file to write to yet; `setup` gives it one as soon as the app data directory
    // resolves. See `crash`.
    crash::install_panic_hook();

    // Must run before the webview is built: on Linux, WebKitGTK and the graphics driver read the
    // variables this sets when the web process starts. A no-op on Windows and macOS.
    // See `platform` and `docs/LINUX_GRAPHICS.md`.
    platform::configure_graphics(main_window::headless_requested());

    let state_manager = Arc::new(StateManager::new());

    let mut context = tauri::generate_context!();
    if isolated_root.is_some() {
        // A test session keeps no cookies, local storage or cache between launches.
        for window in context.config_mut().app.windows.iter_mut() {
            window.incognito = true;
        }
    }

    let result = tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(
            tauri_plugin_log::Builder::new()
                .level(log::LevelFilter::Info)
                .level_for("openfootmanager_lib", log::LevelFilter::Debug)
                .level_for("ofm_core", log::LevelFilter::Debug)
                .level_for("engine", log::LevelFilter::Debug)
                .level_for("db", log::LevelFilter::Debug)
                // `KeepAll` meant the log folder grew for the life of the install and was never
                // pruned — on a machine that had played a few hundred hours, the folder a bug
                // reporter is asked to zip up is the largest thing in the report and almost all of
                // it predates the bug. Five rotations of 5 MB bounds it at ~25 MB while still
                // covering several sessions back. `KeepSome(5)` is five archived files plus
                // the one currently being written, so the real ceiling is ~30 MB.
                .rotation_strategy(tauri_plugin_log::RotationStrategy::KeepSome(5))
                .max_file_size(5_000_000) // 5 MB per log file
                .build(),
        )
        .menu(close_guard::build_menu)
        .on_menu_event(close_guard::on_menu_event)
        .on_window_event(close_guard::on_window_event)
        .manage(state_manager.clone())
        .manage(Arc::new(report::prepared::PreparedUploads::default()))
        .setup(move |app| {
            use tauri::Manager as TauriManager;

            main_window::show_unless_headless(app)?;
            platform::watch_web_processes(app);

            let app_data_dir = app
                .path()
                .app_data_dir()
                .map_err(|_| std::io::Error::other(SAVE_MANAGER_UNAVAILABLE_ERROR))?;
            if let Some(root) = isolated_root.as_deref() {
                // Before the first write: a redirect the platform ignored must not reach real data.
                test_isolation::verify_app_data_inside(root, &app_data_dir)
                    .map_err(|error| std::io::Error::other(error.to_string()))?;
                log::info!("[isolation] app data dir: {}", app_data_dir.display());
            }
            std::fs::create_dir_all(&app_data_dir)
                .map_err(|_| std::io::Error::other(SAVE_MANAGER_UNAVAILABLE_ERROR))?;

            // Give the panic hook somewhere to write, then report and clear whatever the previous
            // launch left. Done here rather than later in `setup` so that a panic in any of the
            // startup work below — save manager init, the legacy migration — is itself recorded.
            crash::set_crash_file(crash::crash_file_in(&app_data_dir));
            // Held rather than dropped: the file has to be cleared here or the same crash is
            // reported on every launch, but the bug report is filed later in this same session.
            app.manage(crash::PreviousCrash(crash::take_previous_crash(
                &app_data_dir,
            )));
            app.manage(crash::CrashPromptDismissed::default());

            if let Ok(cache_dir) = app.path().app_cache_dir() {
                report::prepared::sweep_stale_uploads(&cache_dir);
            }

            let saves_dir = save_location::resolve_saves_dir(
                &app_data_dir,
                std::env::var_os(save_location::SAVES_DIR_VARIABLE),
            );
            if let Err(error) = save_location::record_launch(
                &app_data_dir,
                &saves_dir,
                env!("CARGO_PKG_VERSION"),
                chrono::Utc::now(),
            ) {
                // Syncing is only being prepared: a failure here must not stop the game opening.
                log::warn!("[setup] could not record the saves device info: {error}");
            }
            let mut save_manager = SaveManager::init(&saves_dir).map_err(std::io::Error::other)?;

            // Run legacy migration if old saves.db exists
            if db::legacy_migration::has_legacy_db(&app_data_dir) {
                log::info!("[setup] Legacy saves.db detected, migrating...");
                match db::legacy_migration::migrate_legacy_saves(&app_data_dir, &mut save_manager) {
                    Ok(results) => {
                        let success = results
                            .iter()
                            .filter(|r| {
                                matches!(
                                    r,
                                    db::legacy_migration::LegacyMigrationResult::Success { .. }
                                )
                            })
                            .count();
                        let failed = results
                            .iter()
                            .filter(|r| {
                                matches!(
                                    r,
                                    db::legacy_migration::LegacyMigrationResult::Failed { .. }
                                )
                            })
                            .count();
                        log::info!(
                            "[setup] Legacy migration complete: {} succeeded, {} failed",
                            success,
                            failed
                        );
                    }
                    Err(e) => log::error!("[setup] Legacy migration failed: {}", e),
                }
            }

            app.manage(Arc::new(SaveManagerState(Mutex::new(save_manager))));

            // --- MCP server startup (feature-flagged) ---
            #[cfg(feature = "mcp")]
            match mcp_server::config::parse_mcp_config_from_args() {
                Ok(Some(mcp_config)) => {
                    use tauri::Emitter;
                    use tauri::Manager as TauriManager;

                    let sm: Arc<StateManager> = app.state::<Arc<StateManager>>().inner().clone();
                    let save_mgr: Arc<SaveManagerState> =
                        app.state::<Arc<SaveManagerState>>().inner().clone();
                    let app_handle = app.handle().clone();

                    // --mcp-auto-start: bootstrap game
                    if let Some(ref auto_start) = mcp_config.auto_start {
                        log::info!(
                            "[mcp] Auto-starting: world={}, team={:?}",
                            auto_start.world_path,
                            auto_start.team_id
                        );

                        match crate::commands::game::start_career_for_mcp(
                            &sm,
                            &save_mgr,
                            &crate::commands::game::McpNewCareer {
                                world_source: Some(&auto_start.world_path),
                                team_id: auto_start.team_id.as_deref(),
                                manager_first_name: mcp_config.manager_name.as_deref(),
                                manager_last_name: mcp_config.manager_last_name.as_deref(),
                                manager_nationality: mcp_config.manager_nationality.as_deref(),
                                options: auto_start.options.clone(),
                            },
                        )
                        .and_then(|save_id| {
                            save_id.ok_or_else(|| {
                                crate::commands::game::AUTO_START_NEEDS_CLUB_ERROR.to_string()
                            })
                        }) {
                            Ok(save_id) => {
                                log::info!("[mcp] Bootstrap complete, save_id={}", save_id);
                                // Notify GUI that a game is now active
                                let _ = app_handle.emit("game-state-changed", ());
                            }
                            Err(e) => {
                                log::error!("[mcp] Bootstrap failed: {}", e);
                                return Err(Box::new(std::io::Error::other(format!(
                                    "MCP auto-start failed: {}",
                                    e
                                )))
                                    as Box<dyn std::error::Error + Send + Sync>);
                            }
                        }
                    }

                    // Spawn MCP server on the tokio runtime
                    let mcp_port = mcp_config.port;
                    // An automation client drives the game with no window and idle gaps between
                    // calls, which is exactly what App Nap throttles.
                    platform::keep_simulation_awake();
                    tauri::async_runtime::spawn(async move {
                        if let Err(e) =
                            mcp_server::start_mcp_server(mcp_config, sm, save_mgr, app_handle).await
                        {
                            log::error!("[mcp] MCP server failed: {}", e);
                        }
                    });

                    log::info!("[mcp] Starting MCP server on port {}", mcp_port);
                }
                Ok(None) => {
                    // No --mcp-port, MCP server not requested
                }
                Err(e) => {
                    log::error!("[mcp-config] {}", e);
                    return Err(
                        Box::new(std::io::Error::new(std::io::ErrorKind::InvalidInput, e))
                            as Box<dyn std::error::Error + Send + Sync>,
                    );
                }
            }

            // Last, deliberately: everything above can abort startup for reasons that have
            // nothing to do with rendering — an unreadable save directory, a failed migration, a
            // bad MCP config. Clearing the graphics marker only once past all of them keeps those
            // failures from being counted as evidence that the GPU path is broken and eventually
            // dropping the player onto CPU compositing for a save-system fault.
            platform::watch_startup();

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            list_world_databases,
            find_fm24_world_source,
            install_fm24_world,
            get_fm24_install_status,
            search_external_players,
            get_external_player,
            preview_external_recruitment,
            recruit_external_player,
            negotiate_external_transfer,
            finalize_external_transfer,
            get_external_registry_status,
            install_package,
            list_installed_packages,
            uninstall_package,
            check_package_stack,
            get_nations,
            start_new_game,
            validate_competition_definitions,
            validate_manager_dob,
            validate_world_package,
            inspect_world_package,
            export_world_database,
            write_temp_database,
            select_team,
            get_saves,
            load_game,
            take_match_restore_notice,
            get_resumable_match,
            get_active_game,
            get_career_stage,
            get_players_page,
            get_teams_directory,
            get_schedule,
            get_user_schedule,
            get_news_feed,
            get_messages_page,
            get_competitions_view,
            get_session_state,
            get_club_league_standing,
            get_scouted_report,
            get_player_history,
            get_player_timeline,
            get_player_development,
            get_player_knowledge,
            get_player_ratings,
            get_youth_prospect_readings,
            get_squad,
            get_staff,
            get_active_save_id,
            advance_time,
            advance_time_with_mode,
            upgrade_facility,
            get_finance_snapshot,
            request_board_support,
            request_marketing_campaign,
            request_sponsor_pitch,
            propose_renewal,
            delegate_renewals,
            preview_renewal_financial_impact,
            offer_free_agent_contract,
            accept_free_agent_counter,
            withdraw_free_agent_offer,
            preview_free_agent_contract_impact,
            set_contract_exit_intent,
            clear_contract_exit_intent,
            preview_contract_termination,
            get_contract_warning_stages,
            terminate_contract_now,
            set_formation,
            set_out_of_possession_formation,
            list_custom_tactics,
            save_custom_tactic,
            delete_custom_tactic,
            legacy_tactics_import_pending,
            mark_legacy_tactics_imported,
            set_starting_xi,
            set_play_style,
            apply_tactic_preset,
            apply_custom_tactic,
            get_tactics_blueprint_status,
            set_team_match_roles,
            set_training,
            get_squad_fitness,
            set_training_schedule,
            get_training_focus_attributes,
            get_training_outlook,
            get_rating_tiers,
            set_training_groups,
            set_player_training_focus,
            set_player_squad_role,
            set_player_role,
            set_tactics_phase,
            assign_jersey_number,
            set_team_kit_pattern,
            get_staff_overview,
            search_staff_candidates,
            propose_staff_contract,
            renew_staff_contract,
            release_staff,
            set_duty_delegation,
            set_duty_owner,
            set_delegation_mode,
            set_delegation_limits,
            set_player_protected,
            get_senior_places,
            get_signing_place,
            get_recruitment_status,
            set_loan_return_place,
            set_negotiation_policy,
            resolve_delegation_proposal,
            get_assistant_recommendations,
            apply_assistant_recommendation,
            mark_message_read,
            get_archived_messages,
            delete_message,
            delete_messages,
            mark_all_messages_read,
            clear_old_messages,
            save_game,
            auto_select_set_pieces,
            toggle_transfer_list,
            toggle_loan_list,
            make_transfer_bid,
            make_loan_offer,
            exercise_loan_buy_option,
            preview_transfer_bid_financial_impact,
            get_bid_negotiation_status,
            get_transfer_deadline_summary,
            get_transaction_status,
            settle_transaction,
            get_departure_blockers,
            respond_to_offer,
            respond_to_loan_offer,
            counter_loan_offer,
            counter_offer,
            send_scout,
            commands::scouting::get_scouting_dossier,
            commands::scouting::get_scouting_targets,
            commands::scouting::get_academy_review,
            commands::scouting::shortlist_player,
            commands::scouting::unshortlist_player,
            commands::scouting::cancel_scouting,
            commands::scouting::reassign_scouting,
            start_youth_scouting,
            cancel_youth_scouting,
            reassign_youth_scouting,
            check_season_complete,
            advance_to_next_season,
            get_season_review_seasons,
            get_season_review,
            get_season_awards,
            get_hall_of_fame_legends,
            get_retired_player,
            resolve_message_action,
            start_live_match,
            get_player_match_history,
            get_player_stats_overview,
            get_team_match_history,
            get_team_analysis,
            get_player_statistics,
            get_opponent_report,
            get_match_analysis,
            compare_players,
            save_export,
            get_team_stats_overview,
            step_live_match,
            apply_match_command,
            get_match_snapshot,
            finish_live_match,
            start_interactive_match,
            get_interactive_match_state,
            advance_interactive_match,
            submit_match_command,
            set_interactive_pause,
            set_interactive_assistant,
            finish_interactive_match,
            simulate_spatial_match,
            prepare_spatial_replay,
            finish_spatial_replay,
            load_spatial_replay,
            list_match_replays,
            generate_player_portrait,
            prewarm_player_portraits,
            delete_save,
            list_save_backups,
            backup_save,
            duplicate_save,
            restore_save_backup,
            skip_to_match_day,
            advance_to_next_event,
            advance_one_day,
            acknowledge_contract_warnings,
            commands::fast_forward::fast_forward_to_date,
            commands::fast_forward::cancel_fast_forward,
            check_blocking_actions,
            commands::interactions::get_interaction_offer,
            commands::interactions::commit_interaction,
            commands::dynamics::get_dressing_room,
            commands::dynamics::welcome_newcomer,
            commands::dynamics::respond_to_concern,
            exit_to_menu,
            close_session,
            close_guard::set_quit_menu_text,
            get_settings,
            save_settings,
            clear_all_saves,
            get_available_jobs,
            get_club_playability,
            apply_for_job,
            get_manager_profiles,
            save_manager_profile,
            update_manager_profile,
            delete_manager_profile,
            touch_manager_profile,
            run_sim_batch,
            run_single_seeded_match,
            create_package_project,
            create_world_project,
            read_package_project,
            save_package_project,
            build_ofm,
            extract_ofm_for_editing,
            copy_package_asset,
            export_teams_csv,
            export_players_csv,
            read_file_as_data_url,
            commands::report::collect_diagnostics,
            commands::report::export_report_bundle,
            commands::report::discard_prepared_report,
            commands::report::redact_report_fields,
            commands::report::suggested_report_file_name,
            commands::report::report_upload_available,
            commands::report::upload_report_bundle,
            commands::report::list_submitted_reports,
            commands::report::crash_notice,
            commands::report::dismiss_crash_notice
        ])
        .build(context)
        .map(|app| app.run(close_guard::on_run_event));

    if let Err(error) = result {
        // `panic_any(error)` used to be the whole of this. It carried a `tauri::Error`, which no
        // panic handler can print — so the one failure that guarantees the player sees nothing at
        // all was also the one that told us least. Panicking with the formatted message puts the
        // reason in the log file, in `last-crash.json`, and on stderr.
        panic!("Tauri failed to start: {error}");
    }
}
