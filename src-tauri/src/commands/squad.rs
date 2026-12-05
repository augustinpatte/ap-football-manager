use log::info;
use std::sync::Arc;
use tauri::State;

use ofm_core::game::Game;
use ofm_core::state::StateManager;
use ofm_core::training::{SquadFitness, TrainingOutlook};

use crate::commands::util::{mutate_active_game, user_team_id, user_team_mut};

fn parse_squad_role(squad_role: &str) -> Option<domain::player::SquadRole> {
    match squad_role {
        "Senior" => Some(domain::player::SquadRole::Senior),
        "Youth" => Some(domain::player::SquadRole::Youth),
        "Unregistered" => Some(domain::player::SquadRole::Unregistered),
        _ => None,
    }
}

/// Sets the user's formation and drops roles the new shape no longer admits.
fn apply_formation(game: &mut Game, formation: &str) -> Result<(), String> {
    if ofm_core::player_rating::parse_formation(formation).is_none() {
        return Err(ofm_core::custom_tactics::INVALID_FORMATION_ERROR.to_string());
    }
    let team_id = user_team_id(game)?;

    // Note: `player.position` is intentionally NOT mutated here. A player's
    // stored position is their natural position; the position they are
    // *deployed* in is derived on demand from the formation + starting XI
    // (see `player_rating::deployed_position`). The previous stat-ranked
    // bucket overwrite corrupted role validation and match simulation
    // (issue #257).
    let team = user_team_mut(game)?;
    team.formation = formation.to_string();

    reconcile_player_roles(game, &team_id);

    Ok(())
}

fn parse_play_style(play_style: &str) -> domain::team::PlayStyle {
    match play_style {
        "Attacking" => domain::team::PlayStyle::Attacking,
        "Defensive" => domain::team::PlayStyle::Defensive,
        "Possession" => domain::team::PlayStyle::Possession,
        "Counter" => domain::team::PlayStyle::Counter,
        "HighPress" => domain::team::PlayStyle::HighPress,
        _ => domain::team::PlayStyle::Balanced,
    }
}

pub fn set_formation_internal(state: &StateManager, formation: &str) -> Result<Game, String> {
    mutate_active_game(state, |game| apply_formation(game, formation))
}

/// Sets the formation the M12 positioning planner uses when this side is
/// defending. Slot i remains the same player in both shapes; M12 moves that
/// player between the two anchors as possession changes.
pub fn set_out_of_possession_formation_internal(
    state: &StateManager,
    formation: &str,
) -> Result<Game, String> {
    if ofm_core::player_rating::parse_formation(formation).is_none() {
        return Err(ofm_core::custom_tactics::INVALID_FORMATION_ERROR.to_string());
    }
    mutate_active_game(state, |game| {
        let team = user_team_mut(game)?;
        team.out_of_possession_formation = formation.to_string();
        Ok(())
    })
}

/// Picks a tactic preset: its formation and play style, and the phase blueprint
/// that style implies (`blueprint_for`, the same one AI clubs take the field with).
///
/// Distinct from `set_play_style_internal` on purpose: tweaking the style alone
/// must not wipe dials a manager tuned by hand, but choosing a whole preset is
/// a request for that preset's setup (#365).
pub fn apply_tactic_preset_internal(
    state: &StateManager,
    formation: &str,
    play_style: &str,
) -> Result<Game, String> {
    apply_tactic_preset_configuration_internal(state, formation, play_style, None, None)
}

fn apply_tactic_preset_configuration_internal(
    state: &StateManager,
    formation: &str,
    play_style: &str,
    tactics_phase: Option<domain::team::TacticsPhaseSettings>,
    out_of_possession_formation: Option<String>,
) -> Result<Game, String> {
    mutate_active_game(state, |game| {
        apply_formation(game, formation)?;

        let style = parse_play_style(play_style);
        let team = user_team_mut(game)?;
        if let Some(defensive_formation) = out_of_possession_formation {
            if ofm_core::player_rating::parse_formation(&defensive_formation).is_none() {
                return Err(ofm_core::custom_tactics::INVALID_FORMATION_ERROR.to_string());
            }
            team.out_of_possession_formation = defensive_formation;
        }
        team.tactics_phase =
            tactics_phase.unwrap_or_else(|| ofm_core::ai_tactics::blueprint_for(&style));
        team.play_style = style;

        Ok(())
    })
}

/// Applies a saved tactic as one coherent configuration. Legacy tactics did
/// not retain editable dials, so they intentionally fall back to their
/// play-style blueprint rather than inheriting whichever dials were active.
pub fn apply_custom_tactic_internal(state: &StateManager, id: &str) -> Result<Game, String> {
    mutate_active_game(state, |game| {
        let tactic = game
            .custom_tactics
            .iter()
            .find(|tactic| tactic.id == id.trim())
            .cloned()
            .ok_or_else(|| ofm_core::custom_tactics::NOT_FOUND_ERROR.to_string())?;
        apply_formation(game, &tactic.formation)?;

        let defensive_formation = if tactic.out_of_possession_formation.trim().is_empty() {
            tactic.formation.clone()
        } else {
            tactic.out_of_possession_formation
        };
        if ofm_core::player_rating::parse_formation(&defensive_formation).is_none() {
            return Err(ofm_core::custom_tactics::INVALID_FORMATION_ERROR.to_string());
        }

        let style = parse_play_style(&tactic.play_style);
        let team = user_team_mut(game)?;
        team.out_of_possession_formation = defensive_formation;
        team.tactics_phase = tactic
            .tactics_phase
            .unwrap_or_else(|| ofm_core::ai_tactics::blueprint_for(&style));
        team.play_style = style;
        Ok(())
    })
}

#[tauri::command]
pub fn apply_tactic_preset(
    state: State<'_, Arc<StateManager>>,
    formation: String,
    play_style: String,
    tactics_phase: Option<domain::team::TacticsPhaseSettings>,
    out_of_possession_formation: Option<String>,
) -> Result<Game, String> {
    info!("[cmd] apply_tactic_preset: {} / {}", formation, play_style);
    if tactics_phase.is_none() && out_of_possession_formation.is_none() {
        return apply_tactic_preset_internal(&state, &formation, &play_style);
    }
    apply_tactic_preset_configuration_internal(
        &state,
        &formation,
        &play_style,
        tactics_phase,
        out_of_possession_formation,
    )
}

/// Loads every persisted instruction of a tactic saved in this career.
#[tauri::command]
pub fn apply_custom_tactic(
    state: State<'_, Arc<StateManager>>,
    id: String,
) -> Result<Game, String> {
    info!("[cmd] apply_custom_tactic: {id}");
    apply_custom_tactic_internal(&state, &id)
}

/// Whether the manager's phase dials differ from the blueprint their play style implies.
///
/// The Tactics screen's unsaved-changes badge compares formation and style on its own; this is the
/// part only the backend can answer, because `blueprint_for` is the rule that defines a style's
/// dials and the frontend holds no copy of it.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct TacticsBlueprintStatus {
    pub modified: bool,
}

pub fn get_tactics_blueprint_status_internal(
    state: &StateManager,
) -> Result<TacticsBlueprintStatus, String> {
    state
        .get_game(|game| {
            let team_id = user_team_id(game)?;
            let team = game
                .teams
                .iter()
                .find(|team| team.id == team_id)
                .ok_or_else(|| "be.error.managedTeamNotFound".to_string())?;
            Ok(TacticsBlueprintStatus {
                modified: team.tactics_phase
                    != ofm_core::ai_tactics::blueprint_for(&team.play_style),
            })
        })
        .ok_or_else(|| "be.error.noActiveGameSession".to_string())?
}

#[tauri::command]
pub fn get_tactics_blueprint_status(
    state: State<'_, Arc<StateManager>>,
) -> Result<TacticsBlueprintStatus, String> {
    get_tactics_blueprint_status_internal(&state)
}

pub fn set_starting_xi_internal(
    state: &StateManager,
    player_ids: Vec<String>,
) -> Result<Game, String> {
    mutate_active_game(state, |game| {
        let team_id = user_team_id(game)?;

        // Only the match-day pool can be named: a player the club left off its senior list is not
        // registered to play, and silently dropping him at kick-off would field a different eleven.
        let names_an_unregistered_player = game.players.iter().any(|player| {
            player.squad_role == domain::player::SquadRole::Unregistered
                && player_ids.contains(&player.id)
        });
        if names_an_unregistered_player {
            return Err("be.error.unregisteredInEleven".to_string());
        }
        let team = user_team_mut(game)?;
        team.starting_xi_ids = player_ids;

        reconcile_player_roles(game, &team_id);

        Ok(())
    })
}

#[tauri::command]
pub fn set_formation(
    state: State<'_, Arc<StateManager>>,
    formation: String,
) -> Result<Game, String> {
    info!("[cmd] set_formation: {}", formation);
    set_formation_internal(&state, &formation)
}

#[tauri::command]
pub fn set_out_of_possession_formation(
    state: State<'_, Arc<StateManager>>,
    formation: String,
) -> Result<Game, String> {
    info!("[cmd] set_out_of_possession_formation: {formation}");
    set_out_of_possession_formation_internal(&state, &formation)
}

#[tauri::command]
pub fn set_starting_xi(
    state: State<'_, Arc<StateManager>>,
    player_ids: Vec<String>,
) -> Result<Game, String> {
    info!("[cmd] set_starting_xi: {} players", player_ids.len());
    set_starting_xi_internal(&state, player_ids)
}

#[tauri::command]
pub fn set_play_style(
    state: State<'_, Arc<StateManager>>,
    play_style: String,
) -> Result<Game, String> {
    info!("[cmd] set_play_style: {}", play_style);
    set_play_style_internal(&state, &play_style)
}

pub fn set_play_style_internal(state: &StateManager, play_style: &str) -> Result<Game, String> {
    mutate_active_game(state, |game| {
        let team = user_team_mut(game)?;
        team.play_style = parse_play_style(play_style);

        Ok(())
    })
}

#[tauri::command]
pub fn set_team_match_roles(
    state: State<'_, Arc<StateManager>>,
    match_roles: domain::team::MatchRoles,
) -> Result<Game, String> {
    info!("[cmd] set_team_match_roles");
    set_team_match_roles_internal(&state, match_roles)
}

pub fn set_team_match_roles_internal(
    state: &StateManager,
    match_roles: domain::team::MatchRoles,
) -> Result<Game, String> {
    mutate_active_game(state, |game| {
        let team = user_team_mut(game)?;
        team.match_roles = match_roles;

        Ok(())
    })
}

/// What the club's training will really do today and this week (the stored plan after the taper,
/// the fixtures and the coaching staff); none when the user has no club.
#[tauri::command]
pub fn get_training_outlook(
    state: State<'_, Arc<StateManager>>,
) -> Result<Option<TrainingOutlook>, String> {
    get_training_outlook_internal(&state)
}

pub fn get_training_outlook_internal(
    state: &StateManager,
) -> Result<Option<TrainingOutlook>, String> {
    state
        .get_game(|game| {
            let team_id = game.manager.team_id.as_deref()?;
            ofm_core::training::training_outlook(game, team_id)
        })
        .ok_or_else(|| "be.error.noActiveGameSession".to_string())
}

#[tauri::command]
pub fn get_squad_fitness(
    state: State<'_, Arc<StateManager>>,
) -> Result<Option<SquadFitness>, String> {
    get_squad_fitness_internal(&state)
}

/// How fit the user's squad is, from the one summary the staff's warnings read too; none when the
/// user has no club.
pub fn get_squad_fitness_internal(state: &StateManager) -> Result<Option<SquadFitness>, String> {
    state
        .get_game(|game| {
            let team_id = game.manager.team_id.as_deref()?;
            Some(ofm_core::training::squad_fitness(game, team_id))
        })
        .ok_or_else(|| "be.error.noActiveGameSession".to_string())
}

#[tauri::command]
pub fn set_training(
    state: State<'_, Arc<StateManager>>,
    focus: String,
    intensity: String,
) -> Result<Game, String> {
    info!(
        "[cmd] set_training: focus={}, intensity={}",
        focus, intensity
    );
    set_training_internal(&state, &focus, &intensity)
}

pub fn set_training_internal(
    state: &StateManager,
    focus: &str,
    intensity: &str,
) -> Result<Game, String> {
    mutate_active_game(state, |game| {
        let training_focus = match focus {
            "Physical" => domain::team::TrainingFocus::Physical,
            "Technical" => domain::team::TrainingFocus::Technical,
            "Tactical" => domain::team::TrainingFocus::Tactical,
            "Defending" => domain::team::TrainingFocus::Defending,
            "Attacking" => domain::team::TrainingFocus::Attacking,
            "Recovery" => domain::team::TrainingFocus::Recovery,
            _ => domain::team::TrainingFocus::Physical,
        };

        let training_intensity = match intensity {
            "Low" => domain::team::TrainingIntensity::Low,
            "Medium" => domain::team::TrainingIntensity::Medium,
            "High" => domain::team::TrainingIntensity::High,
            _ => domain::team::TrainingIntensity::Medium,
        };

        let team = user_team_mut(game)?;
        team.training_focus = training_focus;
        team.training_intensity = training_intensity;

        Ok(())
    })
}

/// Every rating's tier, 0 to 99, for the screens that colour a rating. Needs no game, so the
/// package editor, which works on package data alone, reads it too.
#[tauri::command]
pub fn get_rating_tiers() -> Vec<ofm_core::player_tier::PlayerTier> {
    ofm_core::player_tier::rating_tiers()
}

#[tauri::command]
pub fn get_training_focus_attributes() -> Vec<ofm_core::training::TrainingFocusAttributes> {
    ofm_core::training::training_focus_attributes()
}

#[tauri::command]
pub fn set_training_schedule(
    state: State<'_, Arc<StateManager>>,
    schedule: String,
) -> Result<Game, String> {
    info!("[cmd] set_training_schedule: {}", schedule);
    set_training_schedule_internal(&state, &schedule)
}

pub fn set_training_schedule_internal(
    state: &StateManager,
    schedule: &str,
) -> Result<Game, String> {
    mutate_active_game(state, |game| {
        let training_schedule = match schedule {
            "Intense" => domain::team::TrainingSchedule::Intense,
            "Balanced" => domain::team::TrainingSchedule::Balanced,
            "Light" => domain::team::TrainingSchedule::Light,
            _ => domain::team::TrainingSchedule::Balanced,
        };

        let team = user_team_mut(game)?;
        team.training_schedule = training_schedule;

        Ok(())
    })
}

#[tauri::command]
pub fn set_training_groups(
    state: State<'_, Arc<StateManager>>,
    groups: Vec<domain::team::TrainingGroup>,
) -> Result<Game, String> {
    info!("[cmd] set_training_groups: {} groups", groups.len());
    set_training_groups_internal(&state, groups)
}

pub fn set_training_groups_internal(
    state: &StateManager,
    groups: Vec<domain::team::TrainingGroup>,
) -> Result<Game, String> {
    mutate_active_game(state, |game| {
        let team = user_team_mut(game)?;
        team.training_groups = groups;

        Ok(())
    })
}

#[tauri::command]
pub fn set_player_training_focus(
    state: State<'_, Arc<StateManager>>,
    player_id: String,
    focus: Option<String>,
) -> Result<Game, String> {
    set_player_training_focus_internal(&state, &player_id, focus.as_deref())
}

pub fn set_player_training_focus_internal(
    state: &StateManager,
    player_id: &str,
    focus: Option<&str>,
) -> Result<Game, String> {
    info!(
        "[cmd] set_player_training_focus: player={}, focus={:?}",
        player_id, focus
    );
    mutate_active_game(state, |game| {
        let team_id = user_team_id(game)?;

        let training_focus = focus.and_then(|f| match f {
            "Physical" => Some(domain::team::TrainingFocus::Physical),
            "Technical" => Some(domain::team::TrainingFocus::Technical),
            "Tactical" => Some(domain::team::TrainingFocus::Tactical),
            "Defending" => Some(domain::team::TrainingFocus::Defending),
            "Attacking" => Some(domain::team::TrainingFocus::Attacking),
            "Recovery" => Some(domain::team::TrainingFocus::Recovery),
            _ => None,
        });

        if let Some(player) = game
            .players
            .iter_mut()
            .find(|p| p.id == player_id && p.team_id.as_deref() == Some(team_id.as_str()))
        {
            player.training_focus = training_focus;
        } else {
            return Err("be.error.playerNotFound".to_string());
        }

        Ok(())
    })
}

#[tauri::command]
pub fn set_player_squad_role(
    state: State<'_, Arc<StateManager>>,
    player_id: String,
    squad_role: String,
) -> Result<Game, String> {
    set_player_squad_role_internal(&state, &player_id, &squad_role)
}

pub fn set_player_squad_role_internal(
    state: &StateManager,
    player_id: &str,
    squad_role: &str,
) -> Result<Game, String> {
    info!(
        "[cmd] set_player_squad_role: player={}, squad_role={}",
        player_id, squad_role
    );
    mutate_active_game(state, |game| {
        let team_id = user_team_id(game)?;
        let target_role =
            parse_squad_role(squad_role).ok_or("be.error.invalidSquadRole".to_string())?;

        let player_index = game
            .players
            .iter()
            .position(|player| player.id == player_id)
            .ok_or("be.error.playerNotFound".to_string())?;

        if game.players[player_index].team_id.as_deref() != Some(team_id.as_str()) {
            return Err("be.error.playerNotInSquad".to_string());
        }
        ensure_squad_role_change_allowed(game, &team_id, player_index, target_role)?;

        // Drop every reference the club holds to the player first (the eleven, his function,
        // his training group, captain and set pieces): the one cleanup a registration with the
        // academy has, the same the market uses when an AI club does it. It is the only step
        // here that can fail, and mutate_active_game mutates the live game, so doing it after
        // the squad-role write would leave that write in place on an error. A player off the
        // senior list is not in the first-team pool either, so he leaves them the same way.
        if target_role != domain::player::SquadRole::Senior {
            user_team_mut(game)?.remove_player_references(player_id);
        }

        game.players[player_index].squad_role = target_role;
        // What the manager did by hand stands: the assistant does not move him back.
        ofm_core::staff_system::delegation::leave_to_manager(game, player_id);

        Ok(())
    })
}

/// Whether the manager may move this player of his club to `target_role`; the refusal is a
/// translation key. Nothing is changed.
///
/// * the academy takes only players within its age limit, wherever they come from;
/// * a place on the senior list is taken like any signing's, from the academy or from the
///   unregistered alike;
/// * only a registered senior of the club's own can be left off the list, and not one the squad
///   floor needs; a loanee's registration is his owner's to keep.
fn ensure_squad_role_change_allowed(
    game: &Game,
    team_id: &str,
    player_index: usize,
    target_role: domain::player::SquadRole,
) -> Result<(), String> {
    use domain::player::SquadRole;
    let player = &game.players[player_index];
    match target_role {
        SquadRole::Youth => {
            let age =
                domain::age::age_on(game.clock.current_date.date_naive(), &player.date_of_birth)
                    .ok_or("be.error.invalidDateOfBirth".to_string())?;
            if age > ofm_core::roster::YOUTH_ACADEMY_MAX_AGE {
                return Err("be.error.youthAcademyOverage".to_string());
            }
        }
        SquadRole::Senior => {
            // A promotion takes a senior place like any signing: a manager at the 30-player limit
            // cannot register a 31st through the academy, whatever the screen offered.
            if player.squad_role != SquadRole::Senior {
                if let Some(refusal) =
                    ofm_core::academy_review::promotion_place_refusal(game, team_id)
                {
                    return Err(refusal);
                }
            }
        }
        SquadRole::Unregistered => {
            if player.squad_role != SquadRole::Senior {
                return Err("be.error.invalidSquadRole".to_string());
            }
            if player.active_loan.is_some() {
                return Err("be.error.unregisterLoanee".to_string());
            }
            ofm_core::squad_floor::ensure_departure_keeps_floor(game, &player.id)?;
        }
    }
    Ok(())
}

#[tauri::command]
pub fn auto_select_set_pieces(
    state: State<'_, Arc<StateManager>>,
    player_ids: Vec<String>,
) -> Result<serde_json::Value, String> {
    log::debug!("[cmd] auto_select_set_pieces: {} players", player_ids.len());
    auto_select_set_pieces_internal(&state, &player_ids)
}

pub fn auto_select_set_pieces_internal(
    state: &StateManager,
    player_ids: &[String],
) -> Result<serde_json::Value, String> {
    state
        .get_game(|game| {
            let (captain, penalty, free_kick, corner) =
                ofm_core::live_match_manager::auto_select_set_pieces(game, player_ids);
            serde_json::json!({
                "captain": captain,
                "penalty_taker": penalty,
                "free_kick_taker": free_kick,
                "corner_taker": corner,
            })
        })
        .ok_or_else(|| "be.error.noActiveGameSession".to_string())
}

pub fn assign_jersey_number_internal(
    state: &StateManager,
    player_id: &str,
    jersey_number: Option<u8>,
) -> Result<Game, String> {
    mutate_active_game(state, |game| {
        let team_id = user_team_id(game)?;

        if let Some(n) = jersey_number {
            if !(1..=99).contains(&n) {
                return Err("be.error.jerseyNumberOutOfRange".to_string());
            }
            let conflict = game.players.iter().any(|p| {
                p.id != player_id
                    && p.team_id.as_deref() == Some(team_id.as_str())
                    && p.jersey_number == Some(n)
            });
            if conflict {
                return Err("be.error.jerseyNumberTaken".to_string());
            }
        }

        let player = game
            .players
            .iter_mut()
            .find(|p| p.id == player_id && p.team_id.as_deref() == Some(team_id.as_str()))
            .ok_or("be.error.playerNotFound".to_string())?;

        player.jersey_number = jersey_number;
        Ok(())
    })
}

#[tauri::command]
pub fn assign_jersey_number(
    state: State<'_, Arc<StateManager>>,
    player_id: String,
    jersey_number: Option<u8>,
) -> Result<Game, String> {
    info!(
        "[cmd] assign_jersey_number: player={}, number={:?}",
        player_id, jersey_number
    );
    assign_jersey_number_internal(&state, &player_id, jersey_number)
}

pub fn set_team_kit_pattern_internal(
    state: &StateManager,
    kit_pattern: domain::team::KitPattern,
) -> Result<Game, String> {
    mutate_active_game(state, |game| {
        if game.season_context.phase != domain::season::SeasonPhase::Preseason {
            return Err("be.error.kitChangesLockedInSeason".to_string());
        }

        let team_id = user_team_id(game)?;

        let team = game
            .teams
            .iter_mut()
            .find(|t| t.id == team_id)
            .ok_or("be.error.teamNotFound".to_string())?;

        team.kit_pattern = kit_pattern;
        Ok(())
    })
}

#[tauri::command]
pub fn set_team_kit_pattern(
    state: State<'_, Arc<StateManager>>,
    kit_pattern: domain::team::KitPattern,
) -> Result<Game, String> {
    info!("[cmd] set_team_kit_pattern: {:?}", kit_pattern);
    set_team_kit_pattern_internal(&state, kit_pattern)
}

/// Drop any assigned player function (role) that is no longer valid for the
/// granular field position the player now occupies in the starting XI.
///
/// The backend only tracks coarse position buckets on `player.position`, so the
/// granular slot is derived from the team's formation + starting XI order (the
/// same mapping the UI uses). This keeps player functions dependent on the
/// player's *current* field position: e.g. a striker's `Poacher` is cleared
/// when they are moved into a defensive slot.
fn reconcile_player_roles(game: &mut Game, team_id: &str) {
    // Natural position of every player on the team, for validating roles of
    // players who are not in the starting XI (bench players have no slot).
    let natural_positions: std::collections::HashMap<String, domain::player::Position> = game
        .players
        .iter()
        .filter(|p| p.team_id.as_deref() == Some(team_id))
        .map(|p| (p.id.clone(), p.natural_position.clone()))
        .collect();

    let Some(team) = game.teams.iter_mut().find(|t| t.id == team_id) else {
        return;
    };
    if team.player_roles.is_empty() {
        return;
    }

    let slots = ofm_core::player_rating::formation_slots(&team.formation);
    // Validate EVERY assigned role, not just starters: a role that was valid in
    // a player's slot must be cleared once they are benched (validated against
    // their natural position there), otherwise the stale assignment persists and
    // leaks back into match simulation.
    let invalid: Vec<String> = team
        .player_roles
        .iter()
        .filter_map(|(player_id, role)| {
            let position = team
                .starting_xi_ids
                .iter()
                .position(|id| id == player_id)
                .and_then(|slot_index| slots.get(slot_index).cloned())
                .or_else(|| natural_positions.get(player_id).cloned())?;
            if role_valid_for_position(role, &position) {
                None
            } else {
                Some(player_id.clone())
            }
        })
        .collect();

    for player_id in invalid {
        team.player_roles.remove(&player_id);
    }
}

/// Whether a role may be given to a player in this position.
///
/// The table itself lives on `domain::player::Position::valid_roles` — it used
/// to live here, which put it out of reach of `ofm_core` and made a second
/// backend copy the only way to assign a role below the command layer.
fn role_valid_for_position(
    role: &domain::team::PlayerRole,
    pos: &domain::player::Position,
) -> bool {
    pos.admits_role(role)
}

#[tauri::command]
pub fn set_player_role(
    state: State<'_, Arc<StateManager>>,
    player_id: String,
    role: Option<String>,
) -> Result<Game, String> {
    set_player_role_internal(&state, player_id, role)
}

pub fn set_player_role_internal(
    state: &StateManager,
    player_id: String,
    role: Option<String>,
) -> Result<Game, String> {
    info!(
        "[cmd] set_player_role: player={} role={:?}",
        player_id, role
    );
    mutate_active_game(state, |game| {
        let team_id = user_team_id(game)?;

        // Validate the role against where the player is actually deployed (the
        // granular slot from formation + starting XI), falling back to their
        // natural position when they are not in the starting XI. Using the
        // deployed slot keeps the validator in agreement with the role options
        // the UI offers and fixes spurious rejections (issue #257).
        let natural_position = game
            .players
            .iter()
            .find(|p| p.id == player_id && p.team_id.as_deref() == Some(&team_id))
            .map(|p| p.natural_position.clone())
            .ok_or_else(|| "be.error.playerNotOnTeam".to_string())?;
        let team = user_team_mut(game)?;
        let validation_position = ofm_core::player_rating::deployed_position(team, &player_id)
            .unwrap_or(natural_position);

        match role {
            Some(r) => {
                let role_enum = r
                    .parse::<domain::team::PlayerRole>()
                    .map_err(|_| "be.error.invalidPlayerRole".to_string())?;
                if !role_valid_for_position(&role_enum, &validation_position) {
                    return Err("be.error.roleNotValidForPosition".to_string());
                }
                team.player_roles.insert(player_id.clone(), role_enum);
            }
            None => {
                team.player_roles.remove(&player_id);
            }
        }

        Ok(())
    })
}

// One `Option<String>` per tactical dial: this is the IPC signature the UI sends,
// and each dial is independently optional. Bundling them into a struct would move
// the same field count behind a serde type without making any call site simpler.
#[allow(clippy::too_many_arguments)]
#[tauri::command]
pub fn set_tactics_phase(
    state: State<'_, Arc<StateManager>>,
    build_up_style: Option<String>,
    width: Option<String>,
    tempo: Option<String>,
    defensive_line: Option<String>,
    pressing_intensity: Option<String>,
    defensive_shape: Option<String>,
    marking_style: Option<String>,
    counter_press_duration: Option<String>,
    break_speed: Option<String>,
) -> Result<Game, String> {
    use domain::team::*;
    info!("[cmd] set_tactics_phase");
    mutate_active_game(&state, |game| {
        let team = user_team_mut(game)?;
        let p = &mut team.tactics_phase;
        if let Some(v) = build_up_style {
            p.build_up_style = match v.as_str() {
                "Short" => BuildUpStyle::Short,
                "Long" => BuildUpStyle::Long,
                _ => BuildUpStyle::Mixed,
            };
        }
        if let Some(v) = width {
            p.width = match v.as_str() {
                "Narrow" => PitchWidth::Narrow,
                "Wide" => PitchWidth::Wide,
                _ => PitchWidth::Normal,
            };
        }
        if let Some(v) = tempo {
            p.tempo = match v.as_str() {
                "Patient" => Tempo::Patient,
                _ => Tempo::Direct,
            };
        }
        if let Some(v) = defensive_line {
            p.defensive_line = match v.as_str() {
                "VeryLow" => DefensiveLine::VeryLow,
                "Low" => DefensiveLine::Low,
                "High" => DefensiveLine::High,
                _ => DefensiveLine::Medium,
            };
        }
        if let Some(v) = pressing_intensity {
            p.pressing_intensity = match v.as_str() {
                "Passive" => PressingIntensity::Passive,
                "Aggressive" => PressingIntensity::Aggressive,
                _ => PressingIntensity::Medium,
            };
        }
        if let Some(v) = defensive_shape {
            p.defensive_shape = match v.as_str() {
                "Stretched" => DefensiveShape::Stretched,
                "Compact" => DefensiveShape::Compact,
                _ => DefensiveShape::Normal,
            };
        }
        if let Some(v) = marking_style {
            p.marking_style = match v.as_str() {
                "ManToMan" => MarkingStyle::ManToMan,
                "Mixed" => MarkingStyle::Mixed,
                _ => MarkingStyle::Zonal,
            };
        }
        if let Some(v) = counter_press_duration {
            p.counter_press_duration = match v.as_str() {
                "Short" => CounterPressDuration::Short,
                "Long" => CounterPressDuration::Long,
                _ => CounterPressDuration::None,
            };
        }
        if let Some(v) = break_speed {
            p.break_speed = match v.as_str() {
                "Slow" => BreakSpeed::Slow,
                "Fast" => BreakSpeed::Fast,
                _ => BreakSpeed::Medium,
            };
        }

        Ok(())
    })
}

#[cfg(test)]
mod tests {
    use super::TacticsBlueprintStatus;
    use super::{
        apply_custom_tactic_internal, apply_tactic_preset_configuration_internal,
        apply_tactic_preset_internal, get_rating_tiers, get_squad_fitness_internal,
        get_tactics_blueprint_status_internal, get_training_outlook_internal,
        set_formation_internal, set_out_of_possession_formation_internal, set_play_style_internal,
        set_player_role_internal, set_player_squad_role_internal,
        set_player_training_focus_internal,
    };
    use chrono::{TimeZone, Utc};
    use domain::manager::Manager;
    use domain::player::{Player, PlayerAttributes, Position, SquadRole};
    use domain::team::Team;
    use domain::team::TrainingFocus;
    use domain::team::{PitchWidth, PlayStyle, Tempo};
    use ofm_core::ai_tactics::blueprint_for;
    use ofm_core::clock::GameClock;
    use ofm_core::game::Game;
    use ofm_core::state::StateManager;

    fn default_attrs() -> PlayerAttributes {
        PlayerAttributes {
            pace: 60,
            stamina: 60,
            strength: 60,
            agility: 60,
            passing: 60,
            shooting: 60,
            tackling: 60,
            dribbling: 60,
            defending: 60,
            positioning: 60,
            vision: 60,
            decisions: 60,
            composure: 60,
            aggression: 60,
            teamwork: 60,
            leadership: 60,
            handling: 30,
            reflexes: 30,
            aerial: 60,
        }
    }

    fn make_user_team() -> Team {
        let mut team = make_team("team-1", "User FC", "USR");
        team.manager_id = Some("manager-1".to_string());
        team.starting_xi_ids = vec!["player-1".to_string()];
        team
    }

    fn make_team(id: &str, name: &str, short_name: &str) -> Team {
        Team::new(
            id.to_string(),
            name.to_string(),
            short_name.to_string(),
            "England".to_string(),
            "London".to_string(),
            format!("{} Ground", name),
            25_000,
        )
    }

    fn make_player(date_of_birth: &str) -> Player {
        make_player_for_team("player-1", "team-1", date_of_birth)
    }

    fn make_player_for_team(id: &str, team_id: &str, date_of_birth: &str) -> Player {
        let mut player = Player::new(
            id.to_string(),
            "P. One".to_string(),
            "Player One".to_string(),
            date_of_birth.to_string(),
            "England".to_string(),
            Position::Forward,
            default_attrs(),
        );
        player.team_id = Some(team_id.to_string());
        player
    }

    fn make_game(player: Player) -> Game {
        let clock = GameClock::new(Utc.with_ymd_and_hms(2026, 8, 1, 12, 0, 0).unwrap());
        let mut manager = Manager::new(
            "manager-1".to_string(),
            "Test".to_string(),
            "Manager".to_string(),
            "1980-01-01".to_string(),
            "England".to_string(),
        );
        manager.hire("team-1".to_string());

        Game::new(
            clock,
            manager,
            vec![make_user_team()],
            vec![player],
            vec![],
            vec![],
        )
    }

    /// The manager holds a team id, but no club in the world has it. This used
    /// to be a silent no-op: the lookup was written `if let Some(team) = ...`
    /// with no else, so the command reported success having changed nothing.
    fn make_game_with_dangling_team_id(player: Player) -> Game {
        let mut game = make_game(player);
        game.teams[0].id = "team-elsewhere".to_string();
        game
    }

    /// Given no game, then a game whose club trains at High
    /// When the outlook is asked for
    /// Then without a game it says so, and with one it reports the club's own session and
    ///      stored coaching effect.
    #[test]
    fn get_training_outlook_internal_answers_from_the_users_club() {
        let state = StateManager::new();
        assert_eq!(
            get_training_outlook_internal(&state).err().as_deref(),
            Some("be.error.noActiveGameSession")
        );
        let mut game = make_game(make_player("1998-01-01"));
        game.teams[0].training_intensity = domain::team::TrainingIntensity::High;
        state.set_game(game);

        let outlook = get_training_outlook_internal(&state)
            .expect("an outlook")
            .expect("the user has a club");

        assert_eq!(outlook.fixtures_this_week, 0);
        assert_eq!(
            outlook.session_intensity,
            domain::team::TrainingIntensity::High
        );
    }

    /// Given an active game whose club has one fit player on 30 and one injured player on 10
    /// When the squad fitness is asked for
    /// Then the figures are over the fit player alone; with no game the command says so, and a
    ///      manager with no club has none.
    #[test]
    fn get_squad_fitness_internal_answers_from_the_users_club() {
        let state = StateManager::new();
        assert_eq!(
            get_squad_fitness_internal(&state).err().as_deref(),
            Some("be.error.noActiveGameSession")
        );

        let mut fit = make_player("1998-01-01");
        fit.condition = 30;
        let mut injured = make_player_for_team("player-2", "team-1", "1998-01-01");
        injured.condition = 10;
        injured.injury = Some(domain::player::Injury {
            name: "knock".to_string(),
            days_remaining: 5,
        });
        let mut game = make_game(fit);
        game.players.push(injured);
        state.set_game(game.clone());

        let fitness = get_squad_fitness_internal(&state)
            .expect("fitness")
            .expect("a summary");

        assert_eq!(fitness.players, 1);
        assert_eq!(fitness.average_condition, Some(30.0));
        assert_eq!(fitness.exhausted_count, 1);
        assert_eq!(fitness.critical_count, 0);
        // The injured player is outside the figures but not outside the lists.
        assert_eq!(fitness.statuses.len(), 2);
        assert_eq!(
            fitness.statuses["player-2"],
            ofm_core::training::FitnessStatus::Critical
        );

        game.manager.team_id = None;
        state.set_game(game);
        assert_eq!(get_squad_fitness_internal(&state), Ok(None));
    }

    #[test]
    fn set_formation_internal_reports_a_team_id_that_matches_no_club() {
        let state = StateManager::new();
        state.set_game(make_game_with_dangling_team_id(make_player("1998-01-01")));

        let result = set_formation_internal(&state, "4-3-3");

        assert_eq!(result.err(), Some("be.error.teamNotFound".into()));

        let stored = state.get_game(|game| game.clone()).expect("stored game");
        assert_ne!(stored.teams[0].formation, "4-3-3");
    }

    /// A club whose manager has hand-tuned two dials away from its style's blueprint.
    fn state_with_custom_dials() -> StateManager {
        let state = StateManager::new();
        let mut game = make_game(make_player("1998-01-01"));
        game.teams[0].play_style = PlayStyle::Balanced;
        game.teams[0].tactics_phase.width = PitchWidth::Wide;
        game.teams[0].tactics_phase.tempo = Tempo::Patient;
        state.set_game(game);
        state
    }

    fn stored_team(state: &StateManager) -> Team {
        state
            .get_game(|game| game.teams[0].clone())
            .expect("stored game")
    }

    /// Given a managed club
    /// When a valid defensive shape is selected
    /// Then it is saved independently, while an unknown shape leaves the prior setting intact.
    #[test]
    fn out_of_possession_formation_is_validated_and_persisted() {
        let state = StateManager::new();
        state.set_game(make_game(make_player("2000-01-01")));

        set_out_of_possession_formation_internal(&state, "5-4-1").unwrap();
        assert_eq!(stored_team(&state).out_of_possession_formation, "5-4-1");

        assert_eq!(
            set_out_of_possession_formation_internal(&state, "not-a-shape").err(),
            Some(ofm_core::custom_tactics::INVALID_FORMATION_ERROR.to_string())
        );
        assert_eq!(stored_team(&state).out_of_possession_formation, "5-4-1");
    }

    /// Given a manager with custom dials
    /// When they pick a tactic preset
    /// Then formation and play style change and the phase blueprint becomes that
    ///      style's blueprint
    #[test]
    fn apply_tactic_preset_resets_the_blueprint_to_the_presets_style() {
        let state = state_with_custom_dials();

        apply_tactic_preset_internal(&state, "3-4-3", "Defensive").expect("preset applies");

        let team = stored_team(&state);
        assert_eq!(team.formation, "3-4-3");
        assert_eq!(team.play_style, PlayStyle::Defensive);
        assert_eq!(team.tactics_phase, blueprint_for(&PlayStyle::Defensive));
    }

    /// Given a club with a chosen starting XI, a defensive shape the manager picked and a training
    ///       plan
    /// When a preset that names only a formation and a style is applied
    /// Then the lineup, the defensive shape and the training are exactly as the manager left them:
    ///      a preset replaces the formation, the style and the dials, nothing else.
    #[test]
    fn applying_a_preset_leaves_the_lineup_the_defensive_shape_and_training_alone() {
        let state = state_with_custom_dials();
        state.update_game(|game| {
            let team = &mut game.teams[0];
            team.starting_xi_ids = vec!["player-1".to_string()];
            team.out_of_possession_formation = "5-4-1".to_string();
            team.training_focus = TrainingFocus::Defending;
        });

        apply_tactic_preset_internal(&state, "3-4-3", "Attacking").expect("preset applies");

        let team = stored_team(&state);
        assert_eq!(team.formation, "3-4-3");
        assert_eq!(team.starting_xi_ids, vec!["player-1".to_string()]);
        assert_eq!(team.out_of_possession_formation, "5-4-1");
        assert_eq!(team.training_focus, TrainingFocus::Defending);
    }

    /// Given a preset with its own defensive shape and instruction blueprint,
    /// when it is selected, then all four tactical inputs are saved together.
    #[test]
    fn applying_a_complete_preset_keeps_its_defensive_shape_and_dials() {
        let state = state_with_custom_dials();
        let phase = domain::team::TacticsPhaseSettings {
            width: PitchWidth::Narrow,
            tempo: Tempo::Patient,
            ..domain::team::TacticsPhaseSettings::default()
        };

        apply_tactic_preset_configuration_internal(
            &state,
            "5-4-1",
            "Defensive",
            Some(phase.clone()),
            Some("5-4-1".to_string()),
        )
        .expect("complete preset applies");

        let team = stored_team(&state);
        assert_eq!(team.formation, "5-4-1");
        assert_eq!(team.out_of_possession_formation, "5-4-1");
        assert_eq!(team.play_style, PlayStyle::Defensive);
        assert_eq!(team.tactics_phase, phase);
    }

    /// Given a custom tactic with an independently tuned defensive shape and phase dials
    /// When the manager applies it after changing the active configuration
    /// Then the exact saved instructions replace the active ones.
    #[test]
    fn applying_a_saved_tactic_restores_its_complete_configuration() {
        let state = state_with_custom_dials();
        let saved_phase = domain::team::TacticsPhaseSettings {
            width: PitchWidth::Narrow,
            tempo: Tempo::Patient,
            ..domain::team::TacticsPhaseSettings::default()
        };
        state.update_game(|game| {
            game.custom_tactics
                .push(domain::custom_tactic::CustomTactic {
                    id: "locked-block".to_string(),
                    name: "Locked block".to_string(),
                    description: String::new(),
                    formation: "4-2-3-1".to_string(),
                    play_style: "Counter".to_string(),
                    out_of_possession_formation: "5-4-1".to_string(),
                    tactics_phase: Some(saved_phase.clone()),
                    source_preset_name: None,
                });
        });

        apply_custom_tactic_internal(&state, "locked-block").expect("saved tactic applies");

        let team = stored_team(&state);
        assert_eq!(team.formation, "4-2-3-1");
        assert_eq!(team.out_of_possession_formation, "5-4-1");
        assert_eq!(team.play_style, PlayStyle::Counter);
        assert_eq!(team.tactics_phase, saved_phase);
    }

    /// Given a manager whose phase dials were tuned away from their style's blueprint
    /// When the blueprint status is read
    /// Then it reports the blueprint as modified
    #[test]
    fn tuned_dials_report_the_blueprint_as_modified() {
        let state = state_with_custom_dials();

        assert_eq!(
            get_tactics_blueprint_status_internal(&state),
            Ok(TacticsBlueprintStatus { modified: true })
        );
    }

    /// Given a manager whose dials are exactly their style's blueprint
    /// When the blueprint status is read
    /// Then it reports the blueprint as unmodified
    #[test]
    fn a_style_blueprint_left_alone_is_not_modified() {
        let state = state_with_custom_dials();
        apply_tactic_preset_internal(&state, "4-4-2", "Defensive").expect("preset applies");

        assert_eq!(
            get_tactics_blueprint_status_internal(&state),
            Ok(TacticsBlueprintStatus { modified: false })
        );
    }

    /// Given dials that equal the blueprint of the previous style
    /// When only the play style changes
    /// Then the blueprint reads as modified, because it no longer matches the new style
    #[test]
    fn changing_the_style_alone_leaves_the_old_blueprint_modified() {
        let state = state_with_custom_dials();
        apply_tactic_preset_internal(&state, "4-4-2", "Balanced").expect("preset applies");
        set_play_style_internal(&state, "Attacking").expect("style applies");

        assert_eq!(
            get_tactics_blueprint_status_internal(&state),
            Ok(TacticsBlueprintStatus { modified: true })
        );
    }

    /// Given no active game session
    /// When the blueprint status is read
    /// Then it fails with the no-session key
    #[test]
    fn the_blueprint_status_needs_a_session() {
        assert_eq!(
            get_tactics_blueprint_status_internal(&StateManager::new()),
            Err("be.error.noActiveGameSession".to_string())
        );
    }

    /// Given a manager with custom dials
    /// When they change the play style alone
    /// Then the custom dials are kept
    #[test]
    fn changing_the_play_style_alone_keeps_the_custom_dials() {
        let state = state_with_custom_dials();

        set_play_style_internal(&state, "Defensive").expect("style applies");

        let team = stored_team(&state);
        assert_eq!(team.play_style, PlayStyle::Defensive);
        assert_eq!(team.tactics_phase.width, PitchWidth::Wide);
        assert_eq!(team.tactics_phase.tempo, Tempo::Patient);
    }

    /// Given a manager whose club already plays the preset's style with custom dials
    /// When they pick that same preset again
    /// Then the dials return to the preset's blueprint
    #[test]
    fn re_picking_the_active_preset_restores_its_blueprint() {
        let state = state_with_custom_dials();

        apply_tactic_preset_internal(&state, "4-4-2", "Balanced").expect("preset applies");

        assert_eq!(
            stored_team(&state).tactics_phase,
            blueprint_for(&PlayStyle::Balanced)
        );
    }

    /// Given a manager holding a club that does not exist
    /// When a preset is applied
    /// Then it reports the missing club and changes nothing
    #[test]
    fn apply_tactic_preset_reports_a_team_id_that_matches_no_club() {
        let state = StateManager::new();
        state.set_game(make_game_with_dangling_team_id(make_player("1998-01-01")));

        let result = apply_tactic_preset_internal(&state, "3-4-3", "Attacking");

        assert_eq!(result.err(), Some("be.error.teamNotFound".into()));
        let team = stored_team(&state);
        assert_ne!(team.formation, "3-4-3");
        assert_eq!(team.tactics_phase, blueprint_for(&PlayStyle::Balanced));
    }

    /// Given an unemployed manager
    /// When a preset is applied
    /// Then it reports that no team is assigned
    #[test]
    fn apply_tactic_preset_reports_an_unemployed_manager() {
        let state = StateManager::new();
        let mut game = make_game(make_player("1998-01-01"));
        game.manager.team_id = None;
        state.set_game(game);

        assert_eq!(
            apply_tactic_preset_internal(&state, "3-4-3", "Attacking").err(),
            Some("be.error.noTeamAssigned".into())
        );
    }

    /// Given a managed club
    /// When a formation the game cannot lay out is set
    /// Then it is refused and the club keeps the one it had.
    #[test]
    fn set_formation_internal_refuses_a_formation_that_does_not_parse() {
        let state = state_with_custom_dials();
        let before = stored_team(&state).formation;

        let result = set_formation_internal(&state, "10-0-0");

        assert_eq!(
            result.err(),
            Some("be.error.customTactic.invalidFormation".to_string())
        );
        assert_eq!(stored_team(&state).formation, before);
    }

    #[test]
    fn set_formation_internal_reports_an_unemployed_manager() {
        let state = StateManager::new();
        let mut game = make_game(make_player("1998-01-01"));
        game.manager.team_id = None;
        state.set_game(game);

        assert_eq!(
            set_formation_internal(&state, "4-3-3").err(),
            Some("be.error.noTeamAssigned".into())
        );
    }

    #[test]
    fn set_player_squad_role_internal_reports_a_team_id_that_matches_no_club() {
        let state = StateManager::new();
        state.set_game(make_game_with_dangling_team_id(make_player("2008-01-01")));

        let result = set_player_squad_role_internal(&state, "player-1", "Youth");

        assert_eq!(result.err(), Some("be.error.teamNotFound".into()));

        // The XI edit is the fallible step and runs first, so the squad-role
        // write must not have happened either.
        let stored = state.get_game(|game| game.clone()).expect("stored game");
        assert_ne!(stored.players[0].squad_role, SquadRole::Youth);
    }

    #[test]
    fn set_player_squad_role_internal_updates_state_and_removes_from_xi() {
        let state = StateManager::new();
        state.set_game(make_game(make_player("2008-01-01")));

        let response =
            set_player_squad_role_internal(&state, "player-1", "Youth").expect("response");

        assert_eq!(response.players[0].squad_role, SquadRole::Youth);
        assert!(response.teams[0].starting_xi_ids.is_empty());

        let stored_game = state.get_game(|game| game.clone()).expect("stored game");
        assert_eq!(stored_game.players[0].squad_role, SquadRole::Youth);
        assert!(stored_game.teams[0].starting_xi_ids.is_empty());
    }

    /// Given a player the manager moves to the academy by hand
    /// When the move is made
    /// Then the assistant is told to leave him where he is for the months ahead.
    #[test]
    fn a_player_moved_by_hand_is_left_to_the_manager() {
        let state = StateManager::new();
        state.set_game(make_game(make_player("2008-01-01")));

        let game = set_player_squad_role_internal(&state, "player-1", "Youth").expect("moved");

        assert!(game
            .delegation
            .recruitment
            .is_shelved("player-1", "2026-12-01"));
        assert!(!game
            .delegation
            .recruitment
            .is_shelved("player-1", "2027-06-01"));
    }

    /// Given a senior who is the club's captain, vice-captain and penalty, free-kick and corner
    ///       taker, is in its eleven, has a function and a training group, beside teammates who
    ///       hold the other places
    /// When the manager registers him with the academy
    /// Then no reference to him is left (a youth cannot captain a side or take its set pieces),
    ///      while the teammates' places, functions and groups and the club's tactics are untouched.
    #[test]
    fn registering_a_player_with_the_academy_leaves_no_stale_squad_role_reference() {
        use domain::team::{PlayerRole, TrainingGroup};

        let mut game = make_game(make_player("2008-01-01"));
        game.players
            .push(make_player_for_team("player-2", "team-1", "1998-01-01"));
        {
            let team = &mut game.teams[0];
            team.starting_xi_ids = vec!["player-1".to_string(), "player-2".to_string()];
            team.player_roles
                .insert("player-1".to_string(), PlayerRole::Poacher);
            team.player_roles
                .insert("player-2".to_string(), PlayerRole::Poacher);
            team.match_roles.captain = Some("player-1".to_string());
            team.match_roles.vice_captain = Some("player-1".to_string());
            team.match_roles.penalty_taker = Some("player-1".to_string());
            team.match_roles.free_kick_taker = Some("player-1".to_string());
            team.match_roles.corner_taker = Some("player-1".to_string());
            team.training_groups = vec![TrainingGroup {
                id: "group-1".to_string(),
                name: "Finishing".to_string(),
                focus: domain::team::TrainingFocus::default(),
                player_ids: vec!["player-1".to_string(), "player-2".to_string()],
            }];
            team.formation = "4-4-2".to_string();
        }
        let state = StateManager::new();
        state.set_game(game);

        set_player_squad_role_internal(&state, "player-1", "Youth").expect("registered");

        let stored = state.get_game(|game| game.clone()).expect("stored game");
        let team = &stored.teams[0];
        assert_eq!(team.starting_xi_ids, vec!["player-2".to_string()]);
        assert!(!team.player_roles.contains_key("player-1"));
        assert_eq!(
            team.player_roles.get("player-2"),
            Some(&PlayerRole::Poacher)
        );
        assert_eq!(team.match_roles.captain, None);
        assert_eq!(team.match_roles.vice_captain, None);
        assert_eq!(team.match_roles.penalty_taker, None);
        assert_eq!(team.match_roles.free_kick_taker, None);
        assert_eq!(team.match_roles.corner_taker, None);
        assert_eq!(
            team.training_groups[0].player_ids,
            vec!["player-2".to_string()]
        );
        assert_eq!(team.formation, "4-4-2", "the tactics are not reset");
    }

    /// Given the manager's club and a teammate who is the club's captain
    /// When the manager registers a different player with the academy
    /// Then the captain is unchanged: only the moved player's references go.
    #[test]
    fn registering_one_player_with_the_academy_keeps_the_other_squad_roles() {
        let mut game = make_game(make_player("2008-01-01"));
        game.players
            .push(make_player_for_team("player-2", "team-1", "1998-01-01"));
        game.teams[0].match_roles.captain = Some("player-2".to_string());
        game.teams[0].match_roles.penalty_taker = Some("player-1".to_string());
        let state = StateManager::new();
        state.set_game(game);

        set_player_squad_role_internal(&state, "player-1", "Youth").expect("registered");

        let stored = state.get_game(|game| game.clone()).expect("stored game");
        assert_eq!(
            stored.teams[0].match_roles.captain,
            Some("player-2".to_string())
        );
        assert_eq!(stored.teams[0].match_roles.penalty_taker, None);
    }

    /// Given the manager's club
    /// When the manager registers several players with the academy in one season
    /// Then every registration the rules allow succeeds: the AI clubs' one-a-season allowance
    ///      does not apply to the manager's own command, and nothing is written to a ledger.
    #[test]
    fn the_managers_academy_command_has_no_seasonal_allowance() {
        let mut game = make_game(make_player("2008-01-01"));
        for n in 2..=4 {
            game.players.push(make_player_for_team(
                &format!("player-{n}"),
                "team-1",
                "2008-01-01",
            ));
        }
        let state = StateManager::new();
        state.set_game(game);

        for n in 1..=4 {
            set_player_squad_role_internal(&state, &format!("player-{n}"), "Youth")
                .expect("registered");
        }

        let stored = state.get_game(|game| game.clone()).expect("stored game");
        assert!(stored
            .players
            .iter()
            .all(|p| p.squad_role == SquadRole::Youth));
        assert!(stored
            .players
            .iter()
            .all(|p| p.movement_history.iter().all(
                |entry| entry.kind != domain::player::PlayerMovementKind::AcademyReassignment
            )));
    }

    #[test]
    fn reconcile_player_roles_clears_function_invalid_for_current_slot() {
        use domain::team::PlayerRole;

        let mut game = make_game(make_player("1998-01-01"));
        {
            let team = &mut game.teams[0];
            team.formation = "4-4-2".to_string();
            // Slot 0 in 4-4-2 is the Goalkeeper; a striker function is invalid there.
            team.starting_xi_ids = vec!["player-1".to_string()];
            team.player_roles
                .insert("player-1".to_string(), PlayerRole::Poacher);
        }

        super::reconcile_player_roles(&mut game, "team-1");

        assert!(!game.teams[0].player_roles.contains_key("player-1"));
    }

    #[test]
    fn reconcile_player_roles_keeps_function_valid_for_current_slot() {
        use domain::team::PlayerRole;

        let mut game = make_game(make_player("1998-01-01"));
        {
            let team = &mut game.teams[0];
            team.formation = "4-4-2".to_string();
            // Standard is valid for every position and must be preserved.
            team.starting_xi_ids = vec!["player-1".to_string()];
            team.player_roles
                .insert("player-1".to_string(), PlayerRole::Standard);
        }

        super::reconcile_player_roles(&mut game, "team-1");

        assert_eq!(
            game.teams[0].player_roles.get("player-1"),
            Some(&PlayerRole::Standard)
        );
    }

    #[test]
    fn reconcile_player_roles_clears_invalid_role_for_benched_player() {
        use domain::team::PlayerRole;

        let mut game = make_game(make_player("1998-01-01"));
        {
            let team = &mut game.teams[0];
            team.formation = "4-4-2".to_string();
            // player-1 (a natural Forward) is benched; a centre-back function is
            // invalid for their natural position and must be cleared.
            team.starting_xi_ids = vec![];
            team.player_roles
                .insert("player-1".to_string(), PlayerRole::Stopper);
        }

        super::reconcile_player_roles(&mut game, "team-1");

        assert!(!game.teams[0].player_roles.contains_key("player-1"));
    }

    #[test]
    fn reconcile_player_roles_keeps_valid_role_for_benched_player() {
        use domain::team::PlayerRole;

        let mut game = make_game(make_player("1998-01-01"));
        {
            let team = &mut game.teams[0];
            team.formation = "4-4-2".to_string();
            // A forward function is valid for a benched forward and is preserved.
            team.starting_xi_ids = vec![];
            team.player_roles
                .insert("player-1".to_string(), PlayerRole::Poacher);
        }

        super::reconcile_player_roles(&mut game, "team-1");

        assert_eq!(
            game.teams[0].player_roles.get("player-1"),
            Some(&PlayerRole::Poacher)
        );
    }

    #[test]
    fn set_formation_internal_does_not_mutate_player_position() {
        let state = StateManager::new();
        // player-1 is a Forward and the only outfield player on the team.
        state.set_game(make_game(make_player("1998-01-01")));

        set_formation_internal(&state, "4-4-2").expect("formation set");

        let stored = state.get_game(|game| game.clone()).expect("stored game");
        // Previously set_formation stat-ranked this player into the Defender
        // bucket; their stored position must now be left untouched.
        assert_eq!(stored.players[0].position, Position::Forward);
        assert_eq!(stored.teams[0].formation, "4-4-2");
    }

    #[test]
    fn set_player_role_internal_validates_against_deployed_slot() {
        use domain::team::PlayerRole;

        let mut game = make_game(make_player("1998-01-01"));
        {
            // Deploy the (natural Forward) player at the right-back slot of 4-4-2
            // (slot index 4). The validator must judge the role by that slot.
            let team = &mut game.teams[0];
            team.formation = "4-4-2".to_string();
            team.starting_xi_ids = vec![
                "x0".to_string(),
                "x1".to_string(),
                "x2".to_string(),
                "x3".to_string(),
                "player-1".to_string(),
            ];
        }
        let state = StateManager::new();
        state.set_game(game);

        // A full-back role is valid at the RB slot even though the player's
        // natural position is Forward (the issue #257 repro).
        let result = set_player_role_internal(
            &state,
            "player-1".to_string(),
            Some("DefensiveFB".to_string()),
        )
        .expect("DefensiveFB is valid at the RB slot");
        assert_eq!(
            result.teams[0].player_roles.get("player-1"),
            Some(&PlayerRole::DefensiveFB)
        );

        // A midfield role is not valid at the RB slot.
        let error =
            set_player_role_internal(&state, "player-1".to_string(), Some("BoxToBox".to_string()))
                .expect_err("BoxToBox is not valid at the RB slot");
        assert_eq!(error, "be.error.roleNotValidForPosition");
    }

    /// Pins the backend validator to the canonical position->roles table. This
    /// MUST stay in lock-step with the front-end mirror in
    /// src/lib/playerRoles.ts (guarded there by playerRoles.test.ts). If you
    /// change one side, change the other.
    #[test]
    fn role_valid_for_position_matches_canonical_table() {
        use domain::player::Position as P;
        use domain::team::PlayerRole as R;

        let all_roles = [
            R::Standard,
            R::BallPlayingKeeper,
            R::SweeperKeeper,
            R::Stopper,
            R::CoverCB,
            R::BallPlayingCB,
            R::AttackingFB,
            R::DefensiveFB,
            R::InvertedFB,
            R::WingBack,
            R::AnchorMan,
            R::BallWinner,
            R::DeepLyingPlaymaker,
            R::BoxToBox,
            R::Carrilero,
            R::Mezzala,
            R::AdvancedPlaymaker,
            R::ShadowStriker,
            R::WideForward,
            R::InsideForward,
            R::InvertedWinger,
            R::Poacher,
            R::TargetMan,
            R::DeepLyingForward,
            R::False9,
            R::PressingForward,
            R::CompleteForward,
        ];

        // One representative per granular branch (FB and wide-mid positions share
        // a branch in role_valid_for_position).
        let canonical: &[(P, &[R])] = &[
            (
                P::Goalkeeper,
                &[R::Standard, R::BallPlayingKeeper, R::SweeperKeeper],
            ),
            (
                P::CenterBack,
                &[R::Standard, R::Stopper, R::CoverCB, R::BallPlayingCB],
            ),
            (
                P::RightBack,
                &[
                    R::Standard,
                    R::AttackingFB,
                    R::DefensiveFB,
                    R::InvertedFB,
                    R::WingBack,
                ],
            ),
            (
                P::DefensiveMidfielder,
                &[
                    R::Standard,
                    R::AnchorMan,
                    R::BallWinner,
                    R::DeepLyingPlaymaker,
                ],
            ),
            (
                P::CentralMidfielder,
                &[R::Standard, R::BoxToBox, R::Carrilero, R::Mezzala],
            ),
            (
                P::AttackingMidfielder,
                &[R::Standard, R::AdvancedPlaymaker, R::ShadowStriker],
            ),
            (
                P::RightMidfielder,
                &[
                    R::Standard,
                    R::WideForward,
                    R::InsideForward,
                    R::InvertedWinger,
                ],
            ),
            (
                P::Striker,
                &[
                    R::Standard,
                    R::Poacher,
                    R::TargetMan,
                    R::DeepLyingForward,
                    R::False9,
                    R::PressingForward,
                    R::CompleteForward,
                ],
            ),
            // Legacy coarse buckets (deny-list branches): the union of the
            // group's detailed roles.
            (
                P::Defender,
                &[
                    R::Standard,
                    R::Stopper,
                    R::CoverCB,
                    R::BallPlayingCB,
                    R::AttackingFB,
                    R::DefensiveFB,
                    R::InvertedFB,
                    R::WingBack,
                ],
            ),
            (
                P::Midfielder,
                &[
                    R::Standard,
                    R::AnchorMan,
                    R::BallWinner,
                    R::DeepLyingPlaymaker,
                    R::BoxToBox,
                    R::Carrilero,
                    R::Mezzala,
                    R::AdvancedPlaymaker,
                    R::ShadowStriker,
                    R::WideForward,
                    R::InsideForward,
                    R::InvertedWinger,
                ],
            ),
            (
                P::Forward,
                &[
                    R::Standard,
                    R::WideForward,
                    R::InsideForward,
                    R::InvertedWinger,
                    R::Poacher,
                    R::TargetMan,
                    R::DeepLyingForward,
                    R::False9,
                    R::PressingForward,
                    R::CompleteForward,
                ],
            ),
        ];

        for (pos, expected) in canonical {
            for role in &all_roles {
                let want = expected.contains(role);
                assert_eq!(
                    super::role_valid_for_position(role, pos),
                    want,
                    "role {:?} at {:?}: expected valid={}",
                    role,
                    pos,
                    want
                );
            }
        }
    }

    #[test]
    fn set_player_squad_role_internal_rejects_overage_youth_assignment() {
        let state = StateManager::new();
        state.set_game(make_game(make_player("1998-01-01")));

        let error = set_player_squad_role_internal(&state, "player-1", "Youth").expect_err("error");

        assert_eq!(error, "be.error.youthAcademyOverage");
    }

    /// Given a club with thirty seniors and a youngster in its academy
    /// When the manager promotes the youngster
    /// Then the promotion is refused with the squad-full key and he stays in the academy; with a
    ///      place free the same promotion goes through.
    #[test]
    fn promoting_an_academy_player_respects_the_senior_limit() {
        let state = StateManager::new();
        let mut game = make_game(make_player("2008-01-01"));
        game.players[0].squad_role = SquadRole::Youth;
        let team_id = game.players[0].team_id.clone().expect("club");
        for n in 0..30 {
            let mut senior = make_player("1998-01-01");
            senior.id = format!("senior-{n}");
            senior.squad_role = SquadRole::Senior;
            senior.team_id = Some(team_id.clone());
            game.players.push(senior);
        }
        state.set_game(game);

        let error = set_player_squad_role_internal(&state, "player-1", "Senior").expect_err("full");
        assert!(
            error.starts_with("be.error.freeAgents.squadFull"),
            "{error}"
        );
        let stored = state.get_game(|game| game.clone()).expect("stored game");
        assert_eq!(stored.players[0].squad_role, SquadRole::Youth);

        state
            .update_game(|game| {
                game.players.retain(|p| p.id != "senior-0");
            })
            .expect("game");
        set_player_squad_role_internal(&state, "player-1", "Senior").expect("a place is free");
    }

    /// A club of twenty seniors with a sound floor (3 keepers, 6 defenders, 6 midfielders, 5
    /// forwards), the manager's own, so one can be taken off the list without breaking it.
    fn game_with_a_sound_squad() -> Game {
        let mut game = make_game(make_player("1998-01-01"));
        let mut n = 0;
        for (position, count) in [
            (Position::Goalkeeper, 3),
            (Position::Defender, 6),
            (Position::Midfielder, 6),
            (Position::Forward, 4),
        ] {
            for _ in 0..count {
                n += 1;
                let mut player =
                    make_player_for_team(&format!("squad-{n}"), "team-1", "1998-01-01");
                player.position = position.clone();
                player.natural_position = position.clone();
                game.players.push(player);
            }
        }
        game
    }

    /// Given a sound squad and a senior who is the captain and in the saved eleven
    /// When the manager takes him off the senior list
    /// Then he is unregistered (still the club's player, not an academy one), and every reference
    ///      the club held to him is gone.
    #[test]
    fn the_manager_can_leave_a_senior_off_the_senior_list() {
        let state = StateManager::new();
        let mut game = game_with_a_sound_squad();
        game.teams[0].match_roles.captain = Some("player-1".to_string());
        state.set_game(game);

        set_player_squad_role_internal(&state, "player-1", "Unregistered").expect("unregistered");

        let stored = state.get_game(|game| game.clone()).expect("stored game");
        assert_eq!(stored.players[0].squad_role, SquadRole::Unregistered);
        assert_eq!(stored.players[0].team_id.as_deref(), Some("team-1"));
        assert!(stored.teams[0].starting_xi_ids.is_empty());
        assert_eq!(stored.teams[0].match_roles.captain, None);
    }

    /// Given a senior in the club's last place at his position
    /// When the manager takes him off the list
    /// Then it is refused: leaving him off would put the club below the squad floor.
    #[test]
    fn the_manager_cannot_unregister_a_player_the_squad_floor_needs() {
        let state = StateManager::new();
        let mut game = make_game(make_player("1998-01-01"));
        game.players[0].position = Position::Goalkeeper;
        state.set_game(game);

        let error =
            set_player_squad_role_internal(&state, "player-1", "Unregistered").expect_err("floor");

        assert!(error.starts_with("be.error.squadFloor"), "{error}");
        let stored = state.get_game(|game| game.clone()).expect("stored game");
        assert_eq!(stored.players[0].squad_role, SquadRole::Senior);
    }

    /// Given an academy player
    /// When the manager asks to leave him off the senior list
    /// Then it is refused: only a registered senior can be taken off the list.
    #[test]
    fn only_a_registered_senior_can_be_left_off_the_list() {
        let state = StateManager::new();
        let mut game = game_with_a_sound_squad();
        game.players[0].squad_role = SquadRole::Youth;
        state.set_game(game);

        let error =
            set_player_squad_role_internal(&state, "player-1", "Unregistered").expect_err("youth");

        assert_eq!(error, "be.error.invalidSquadRole");
    }

    /// Given a loanee registered with the club, who belongs to another club
    /// When the manager asks to leave him off the list
    /// Then it is refused: his registration is the lender's place to keep, not the borrower's.
    #[test]
    fn the_manager_cannot_unregister_a_player_on_loan_to_the_club() {
        let state = StateManager::new();
        let mut game = game_with_a_sound_squad();
        game.players[0].active_loan = Some(domain::player::ActiveLoan {
            parent_team_id: "team-2".to_string(),
            loan_team_id: "team-1".to_string(),
            loan_team_name: None,
            start_date: "2026-07-01".to_string(),
            end_date: "2027-06-30".to_string(),
            wage_contribution_pct: 50,
            buy_option_fee: None,
            loan_start_minutes: 0,
            loan_start_appearances: 0,
            development_reported_minutes: 0,
            development_reported_appearances: 0,
            terms_source: Default::default(),
            return_place_held: true,
        });
        state.set_game(game);

        let error =
            set_player_squad_role_internal(&state, "player-1", "Unregistered").expect_err("loan");

        assert_eq!(error, "be.error.unregisterLoanee");
    }

    /// Given a club with thirty seniors and an unregistered player of senior age
    /// When the manager registers him
    /// Then it is refused with the squad-full key; with a place free it goes through, and an adult
    ///      is registered with no academy age limit applied.
    #[test]
    fn registering_an_unregistered_player_respects_the_senior_limit() {
        let state = StateManager::new();
        let mut game = make_game(make_player("1990-01-01"));
        game.players[0].squad_role = SquadRole::Unregistered;
        for n in 0..30 {
            let mut senior = make_player("1998-01-01");
            senior.id = format!("senior-{n}");
            senior.squad_role = SquadRole::Senior;
            game.players.push(senior);
        }
        state.set_game(game);

        let error = set_player_squad_role_internal(&state, "player-1", "Senior").expect_err("full");
        assert!(
            error.starts_with("be.error.freeAgents.squadFull"),
            "{error}"
        );
        let stored = state.get_game(|game| game.clone()).expect("stored game");
        assert_eq!(stored.players[0].squad_role, SquadRole::Unregistered);

        state
            .update_game(|game| game.players.retain(|p| p.id != "senior-0"))
            .expect("game");
        set_player_squad_role_internal(&state, "player-1", "Senior").expect("a place is free");
    }

    /// Given an unregistered player of senior age
    /// When the manager asks to send him to the academy
    /// Then it is refused for his age: leaving a man off the list never makes him a youth.
    #[test]
    fn an_unregistered_adult_cannot_be_sent_to_the_academy() {
        let state = StateManager::new();
        let mut game = make_game(make_player("1990-01-01"));
        game.players[0].squad_role = SquadRole::Unregistered;
        state.set_game(game);

        let error = set_player_squad_role_internal(&state, "player-1", "Youth").expect_err("age");

        assert_eq!(error, "be.error.youthAcademyOverage");
    }

    /// Given an unregistered player
    /// When the manager names him in the starting eleven
    /// Then it is refused and the saved eleven is left as it was.
    #[test]
    fn an_unregistered_player_cannot_be_named_in_the_starting_eleven() {
        let state = StateManager::new();
        let mut game = game_with_a_sound_squad();
        game.players[1].squad_role = SquadRole::Unregistered;
        state.set_game(game);

        let error = super::set_starting_xi_internal(
            &state,
            vec!["player-1".to_string(), "squad-1".to_string()],
        )
        .expect_err("unregistered");

        assert_eq!(error, "be.error.unregisteredInEleven");
        let stored = state.get_game(|game| game.clone()).expect("stored game");
        assert_eq!(
            stored.teams[0].starting_xi_ids,
            vec!["player-1".to_string()]
        );
    }

    #[test]
    fn set_player_training_focus_internal_rejects_players_from_other_teams() {
        let state = StateManager::new();
        let clock = GameClock::new(Utc.with_ymd_and_hms(2026, 8, 1, 12, 0, 0).unwrap());
        let mut manager = Manager::new(
            "manager-1".to_string(),
            "Test".to_string(),
            "Manager".to_string(),
            "1980-01-01".to_string(),
            "England".to_string(),
        );
        manager.hire("team-1".to_string());

        let other_player = make_player_for_team("player-2", "team-2", "2004-01-01");
        let game = Game::new(
            clock,
            manager,
            vec![make_user_team(), make_team("team-2", "Rivals FC", "RIV")],
            vec![make_player("2008-01-01"), other_player],
            vec![],
            vec![],
        );
        state.set_game(game);

        let error = set_player_training_focus_internal(&state, "player-2", Some("Technical"))
            .expect_err("cross-team player should be rejected");

        assert_eq!(error, "be.error.playerNotFound");

        let stored_game = state.get_game(|game| game.clone()).expect("stored game");
        let other_player = stored_game
            .players
            .iter()
            .find(|player| player.id == "player-2")
            .expect("other player");
        assert_eq!(other_player.training_focus, None);

        let user_player = stored_game
            .players
            .iter()
            .find(|player| player.id == "player-1")
            .expect("user player");
        assert_ne!(user_player.training_focus, Some(TrainingFocus::Technical));
    }

    /// Given the command that names every rating's tier,
    /// When it is asked for,
    /// Then it is the backend's table: a 69 is the rest, a 70 and a 76 are B, a 77 an A, an 81 an S,
    ///      and it needs no game.
    #[test]
    fn get_rating_tiers_is_the_backends_table() {
        use ofm_core::player_tier::PlayerTier;

        let tiers = get_rating_tiers();

        assert_eq!(tiers.len(), 100);
        assert_eq!(tiers[69], PlayerTier::Rest);
        assert_eq!(tiers[70], PlayerTier::B);
        assert_eq!(tiers[76], PlayerTier::B);
        assert_eq!(tiers[77], PlayerTier::A);
        assert_eq!(tiers[81], PlayerTier::S);
    }
}
