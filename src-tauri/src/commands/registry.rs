//! The external player registry, from the screen's side.
//!
//! Search, detail, preview and recruit all read the same local sidecar (see
//! `fm24_adapter::registry`). Nothing here loads the registry into the game: a search returns one
//! page, and only the player the manager actually signs becomes a `Game` player. The rule that
//! decides whether a source player may join lives in `ofm_core::external_registry`; this file only
//! joins the active game's clock and roster to it.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use chrono::NaiveDate;
use log::info;
use serde::{Deserialize, Serialize};
use tauri::{Manager, State};

use fm24_adapter::career;
use fm24_adapter::registry::{
    self, RegistryAvailability, RegistryCounts, RegistryPage, RegistryPlayerDetail,
    RegistryPositionFilter, RegistryQuery, RegistrySort, RegistrySummary,
};
use ofm_core::external_registry::{
    finalize_external_transfer as finalize_promotion,
    negotiate_external_transfer as negotiate_promotion,
    preview_external_recruitment as preview_promotion, recruit_external_player as promote_player,
    ExternalNegotiationOutcome, ExternalNegotiationRequest, ExternalPlayer, ExternalRecruitOutcome,
    ExternalRecruitPreview,
};
use ofm_core::game::Game;
use ofm_core::rating_view::PublicStanding;
use ofm_core::state::StateManager;

use crate::commands::fm24_world::registry_path;
use crate::commands::util::{mutate_active_game, user_team_id};

const NO_ACTIVE_GAME: &str = "be.error.noActiveGameSession";
const REGISTRY_READ_FAILED: &str = "be.error.fm24.registryQueryFailed";
const PLAYER_INCOMPLETE: &str = "be.error.registry.playerIncomplete";

/// What a search screen sends. `today`, the roster and the page clamp are decided on this side, so a
/// stale or hostile screen cannot search a different clock or a different exclusion set.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct RegistrySearchRequest {
    pub text: String,
    pub nation: Option<String>,
    pub position: RegistryPositionFilter,
    pub min_age: Option<u32>,
    pub max_age: Option<u32>,
    pub club: String,
    pub availability: RegistryAvailability,
    pub sort: RegistrySort,
    pub descending: bool,
    pub page: u32,
    pub page_size: u32,
    pub include_incomplete: bool,
}

/// The clock and the identities the active career already owns.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RegistryContext {
    pub today: NaiveDate,
    /// The career's own deterministic seed. The external world's projection is a function of it,
    /// so two saves of the same source but different seeds see different markets.
    pub seed: u64,
    pub excluded_ids: Vec<String>,
}

/// One row of the market as the manager reads it. The registry holds every player's rating,
/// potential and attributes; nobody in the market has been scouted, so the screen gets the public
/// standing and the facts a market shows (club, contract, value), and nothing it could rank by.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct RegistryPublicSummary {
    pub id: String,
    pub name: String,
    pub age: Option<u32>,
    pub nationality: Option<String>,
    pub position: Option<String>,
    pub position_group: Option<String>,
    pub standing: PublicStanding,
    pub club: Option<String>,
    pub ownership: String,
    pub contract_end: Option<String>,
    pub market_value: u64,
    pub weekly_wage: u64,
    pub asking_price: u64,
    pub status: String,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct RegistryPublicPage {
    pub items: Vec<RegistryPublicSummary>,
    pub total: u32,
    pub page: u32,
    pub page_size: u32,
    pub counts: RegistryCounts,
}

/// One market player as the manager reads him: no rating, no potential, no attribute block.
/// It re-lists `RegistryPlayerDetail`'s other fields on purpose (a hidden field must be left out by
/// name, not by a skip attribute), so a field added there is added here too.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct RegistryPublicDetail {
    pub id: String,
    pub name: String,
    pub first_name: String,
    pub last_name: String,
    pub common_name: Option<String>,
    pub age: Option<u32>,
    pub birth_date: Option<String>,
    pub nation: Option<String>,
    pub nationality: Option<String>,
    pub position: Option<String>,
    pub position_group: Option<String>,
    pub natural_position: Option<domain::player::Position>,
    pub alternate_positions: Vec<domain::player::Position>,
    pub footedness: domain::player::Footedness,
    pub weak_foot: u8,
    pub standing: PublicStanding,
    pub club_id: Option<i64>,
    pub club_name: Option<String>,
    pub club_nation: Option<String>,
    pub club_reputation: i64,
    pub ownership: String,
    pub contract_end: Option<String>,
    pub market_value: u64,
    pub weekly_wage: u64,
    pub value_source: String,
    pub wage_source: String,
    pub asking_price: u64,
    pub status: String,
    pub exclusion_reason: Option<String>,
    pub fm_uid: Option<i64>,
    pub fm_uid_status: String,
    pub source_row_hash: String,
}

fn public_summary(summary: RegistrySummary) -> RegistryPublicSummary {
    RegistryPublicSummary {
        standing: PublicStanding::of(summary.ovr),
        id: summary.id,
        name: summary.name,
        age: summary.age,
        nationality: summary.nationality,
        position: summary.position,
        position_group: summary.position_group,
        club: summary.club,
        ownership: summary.ownership,
        contract_end: summary.contract_end,
        market_value: summary.market_value,
        weekly_wage: summary.weekly_wage,
        asking_price: summary.asking_price,
        status: summary.status,
    }
}

/// The page the screen may read; the totals and counts are public.
pub fn public_page(page: RegistryPage) -> RegistryPublicPage {
    RegistryPublicPage {
        items: page.items.into_iter().map(public_summary).collect(),
        total: page.total,
        page: page.page,
        page_size: page.page_size,
        counts: page.counts,
    }
}

/// The player the screen may read. The recruitment commands load the full record themselves.
pub fn public_detail(detail: RegistryPlayerDetail) -> RegistryPublicDetail {
    RegistryPublicDetail {
        standing: PublicStanding::of(detail.ovr),
        id: detail.id,
        name: detail.name,
        first_name: detail.first_name,
        last_name: detail.last_name,
        common_name: detail.common_name,
        age: detail.age,
        birth_date: detail.birth_date,
        nation: detail.nation,
        nationality: detail.nationality,
        position: detail.position,
        position_group: detail.position_group,
        natural_position: detail.natural_position,
        alternate_positions: detail.alternate_positions,
        footedness: detail.footedness,
        weak_foot: detail.weak_foot,
        club_id: detail.club_id,
        club_name: detail.club_name,
        club_nation: detail.club_nation,
        club_reputation: detail.club_reputation,
        ownership: detail.ownership,
        contract_end: detail.contract_end,
        market_value: detail.market_value,
        weekly_wage: detail.weekly_wage,
        value_source: detail.value_source,
        wage_source: detail.wage_source,
        asking_price: detail.asking_price,
        status: detail.status,
        exclusion_reason: detail.exclusion_reason,
        fm_uid: detail.fm_uid,
        fm_uid_status: detail.fm_uid_status,
        source_row_hash: detail.source_row_hash,
    }
}

/// Every source identity already in the career, on a roster or in the retired archive.
///
/// The base world imports most of the perimeter as `fm-p-*`, so this is a few thousand ids; sending
/// them to the local SQLite query is far cheaper than a second copy of the roster in the sidecar.
/// The filter only ever hides a player the career genuinely has, which is the duplicate guard the
/// promotion path enforces again before mutating.
pub fn registry_context(game: &Game) -> RegistryContext {
    let mut excluded_ids: Vec<String> = game
        .players
        .iter()
        .map(|player| player.id.as_str())
        .chain(game.retired_players.iter().map(|player| player.id.as_str()))
        .filter(|id| id.starts_with("fm-p-") || id.starts_with("fm-n-"))
        .map(str::to_string)
        .collect();
    excluded_ids.sort_unstable();
    excluded_ids.dedup();
    RegistryContext {
        today: game.clock.current_date.date_naive(),
        seed: game.seed,
        excluded_ids,
    }
}

/// The adapter query for a screen request and the career context. Pure, so the wire contract and the
/// projection can be tested without a registry file.
pub fn registry_query(request: RegistrySearchRequest, context: &RegistryContext) -> RegistryQuery {
    RegistryQuery {
        text: request.text,
        nation: request.nation,
        position: request.position,
        min_age: request.min_age,
        max_age: request.max_age,
        club: request.club,
        availability: request.availability,
        sort: request.sort,
        descending: request.descending,
        page: request.page,
        page_size: request.page_size,
        include_incomplete: request.include_incomplete,
        today: context.today,
    }
}

/// Where the sidecar lives, resolved once per command.
fn registry_file(app_handle: &tauri::AppHandle) -> Result<PathBuf, String> {
    app_handle
        .path()
        .app_data_dir()
        .map(|dir| registry_path(&dir))
        .map_err(|_| "be.error.fm24.writeFailed".to_string())
}

/// The career's materialised market, rebuilt or advanced at most once per season. Blocking: call
/// it from `spawn_blocking`, never on the async executor.
fn career_registry_path(base: &Path, seed: u64, today: NaiveDate) -> Result<PathBuf, String> {
    let cache_dir = base
        .parent()
        .ok_or_else(|| "be.error.fm24.writeFailed".to_string())?;
    Ok(career::ensure_career_cache(base, cache_dir, seed, today)?.path)
}

fn context_for(state: &StateManager) -> Result<RegistryContext, String> {
    state
        .get_game(registry_context)
        .ok_or_else(|| NO_ACTIVE_GAME.to_string())
}

#[tauri::command]
pub async fn search_external_players(
    app_handle: tauri::AppHandle,
    state: State<'_, Arc<StateManager>>,
    request: RegistrySearchRequest,
) -> Result<RegistryPublicPage, String> {
    info!("[cmd] search_external_players");
    let base = registry_file(&app_handle)?;
    let context = context_for(&state)?;
    tauri::async_runtime::spawn_blocking(move || search_internal(&base, &context, request))
        .await
        .map_err(|_| REGISTRY_READ_FAILED.to_string())?
        .map(public_page)
}

/// One page of this career's market: the cache at the career's season, the screen's filters and the
/// career's own exclusion set. Blocking, for `spawn_blocking`; shared with the integration tests so
/// they run the code the command runs.
pub fn search_internal(
    base: &Path,
    context: &RegistryContext,
    request: RegistrySearchRequest,
) -> Result<RegistryPage, String> {
    let query = registry_query(request, context);
    let path = career_registry_path(base, context.seed, query.today)?;
    let conn = registry::open_registry(&path)?;
    registry::query_registry(&conn, &query, &context.excluded_ids)
}

/// One player of this career's market, read at the career's season. Blocking, like
/// [`search_internal`].
pub fn detail_internal(
    base: &Path,
    context: &RegistryContext,
    player_id: &str,
) -> Result<Option<RegistryPlayerDetail>, String> {
    let path = career_registry_path(base, context.seed, context.today)?;
    let conn = registry::open_registry(&path)?;
    registry::get_registry_player(&conn, player_id, context.today)
}

#[tauri::command]
pub async fn get_external_player(
    app_handle: tauri::AppHandle,
    state: State<'_, Arc<StateManager>>,
    player_id: String,
) -> Result<Option<RegistryPublicDetail>, String> {
    info!("[cmd] get_external_player: player_id={player_id}");
    let base = registry_file(&app_handle)?;
    let context = context_for(&state)?;
    tauri::async_runtime::spawn_blocking(move || detail_internal(&base, &context, &player_id))
        .await
        .map_err(|_| REGISTRY_READ_FAILED.to_string())?
        .map(|detail| detail.map(public_detail))
}

/// The promotion payload, or the key that says why the stored record cannot be one.
pub fn external_from_detail(detail: RegistryPlayerDetail) -> Result<ExternalPlayer, String> {
    detail
        .into_external_player()
        .ok_or_else(|| PLAYER_INCOMPLETE.to_string())
}

/// Preview a recruitment against the active game. No mutation, so a screen can show the fee, wage
/// and the one reason the move is blocked without changing anything.
pub fn preview_recruitment_internal(
    state: &StateManager,
    external: &ExternalPlayer,
) -> Result<ExternalRecruitPreview, String> {
    state
        .get_game(|game| preview_promotion(game, external))
        .ok_or_else(|| NO_ACTIVE_GAME.to_string())?
}

/// Negotiate with the selling club and the player. Pure: previewing a negotiation twice answers
/// the same, and no counter can move money or sign anyone.
pub fn negotiate_recruitment_internal(
    state: &StateManager,
    external: &ExternalPlayer,
    request: ExternalNegotiationRequest,
) -> Result<ExternalNegotiationOutcome, String> {
    state
        .get_game(|game| negotiate_promotion(game, external, request))
        .ok_or_else(|| NO_ACTIVE_GAME.to_string())?
}

/// Complete a negotiation that ended in agreement, returning the new game and what it cost.
pub fn finalize_recruitment_internal(
    state: &StateManager,
    external: &ExternalPlayer,
    request: ExternalNegotiationRequest,
) -> Result<(Game, ExternalRecruitOutcome), String> {
    let mut outcome = None;
    let game = mutate_active_game(state, |game| {
        outcome = Some(finalize_promotion(game, external, request)?);
        Ok(())
    })?;
    let outcome = outcome.ok_or_else(|| NO_ACTIVE_GAME.to_string())?;
    Ok((game, outcome))
}

/// Promote the player into the active game for the manager's club, returning the new game and what
/// the move cost.
pub fn recruit_internal(
    state: &StateManager,
    external: &ExternalPlayer,
) -> Result<(Game, ExternalRecruitOutcome), String> {
    let mut outcome = None;
    let game = mutate_active_game(state, |game| {
        outcome = Some(promote_player(game, external)?);
        Ok(())
    })?;
    let outcome = outcome.ok_or_else(|| NO_ACTIVE_GAME.to_string())?;
    Ok((game, outcome))
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RecruitExternalResponse {
    pub game: Game,
    pub outcome: ExternalRecruitOutcome,
}

#[tauri::command]
pub async fn preview_external_recruitment(
    app_handle: tauri::AppHandle,
    state: State<'_, Arc<StateManager>>,
    player_id: String,
) -> Result<ExternalRecruitPreview, String> {
    info!("[cmd] preview_external_recruitment: player_id={player_id}");
    let detail = load_detail(&app_handle, &state, &player_id).await?;
    let external = external_from_detail(detail)?;
    preview_recruitment_internal(&state, &external)
}

#[tauri::command]
pub async fn recruit_external_player(
    app_handle: tauri::AppHandle,
    state: State<'_, Arc<StateManager>>,
    player_id: String,
) -> Result<RecruitExternalResponse, String> {
    info!("[cmd] recruit_external_player: player_id={player_id}");
    // The managed club is checked before the registry is read so an unemployed manager gets the
    // meaningful key rather than a registry error.
    let _managed_team = state
        .get_game(user_team_id)
        .ok_or_else(|| NO_ACTIVE_GAME.to_string())??;
    let detail = load_detail(&app_handle, &state, &player_id).await?;
    let external = external_from_detail(detail)?;
    let (game, outcome) = recruit_internal(&state, &external)?;
    Ok(RecruitExternalResponse { game, outcome })
}

#[tauri::command]
pub async fn negotiate_external_transfer(
    app_handle: tauri::AppHandle,
    state: State<'_, Arc<StateManager>>,
    player_id: String,
    request: ExternalNegotiationRequest,
) -> Result<ExternalNegotiationOutcome, String> {
    info!("[cmd] negotiate_external_transfer: player_id={player_id}");
    let _managed_team = state
        .get_game(user_team_id)
        .ok_or_else(|| NO_ACTIVE_GAME.to_string())??;
    let detail = load_detail(&app_handle, &state, &player_id).await?;
    let external = external_from_detail(detail)?;
    negotiate_recruitment_internal(&state, &external, request)
}

#[tauri::command]
pub async fn finalize_external_transfer(
    app_handle: tauri::AppHandle,
    state: State<'_, Arc<StateManager>>,
    player_id: String,
    request: ExternalNegotiationRequest,
) -> Result<RecruitExternalResponse, String> {
    info!("[cmd] finalize_external_transfer: player_id={player_id}");
    let _managed_team = state
        .get_game(user_team_id)
        .ok_or_else(|| NO_ACTIVE_GAME.to_string())??;
    let detail = load_detail(&app_handle, &state, &player_id).await?;
    let external = external_from_detail(detail)?;
    let (game, outcome) = finalize_recruitment_internal(&state, &external, request)?;
    Ok(RecruitExternalResponse { game, outcome })
}

async fn load_detail(
    app_handle: &tauri::AppHandle,
    state: &State<'_, Arc<StateManager>>,
    player_id: &str,
) -> Result<RegistryPlayerDetail, String> {
    let base = registry_file(app_handle)?;
    let context = context_for(state)?;
    let player_id = player_id.to_string();
    let detail =
        tauri::async_runtime::spawn_blocking(move || detail_internal(&base, &context, &player_id))
            .await
            .map_err(|_| REGISTRY_READ_FAILED.to_string())??;
    detail.ok_or_else(|| "be.error.registry.playerNotAvailable".to_string())
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExternalRegistryStatus {
    pub installed: bool,
    pub schema_version: Option<u32>,
    pub source_sha256: Option<String>,
    pub players_seen: u32,
    pub eligible: u32,
    pub free_agents: u32,
    pub active_world: u32,
    pub missing_identity: u32,
    pub missing_nation: u32,
    pub no_position: u32,
    pub outside_age_range: u32,
    pub bytes: u64,
}

#[tauri::command]
pub fn get_external_registry_status(
    app_handle: tauri::AppHandle,
) -> Result<ExternalRegistryStatus, String> {
    let path = registry_file(&app_handle)?;
    let installed = path.is_file();
    let bytes = std::fs::metadata(&path).map(|meta| meta.len()).unwrap_or(0);
    let mut status = ExternalRegistryStatus {
        installed,
        schema_version: None,
        source_sha256: None,
        players_seen: 0,
        eligible: 0,
        free_agents: 0,
        active_world: 0,
        missing_identity: 0,
        missing_nation: 0,
        no_position: 0,
        outside_age_range: 0,
        bytes,
    };
    if !installed {
        return Ok(status);
    }
    let conn = registry::open_registry(&path)?;
    for (key, value) in registry::registry_meta(&conn)? {
        let number = value.parse::<u32>().ok();
        match key.as_str() {
            "schema_version" => status.schema_version = number,
            "source_sha256" => status.source_sha256 = Some(value),
            "players_seen" => status.players_seen = number.unwrap_or(0),
            "eligible" => status.eligible = number.unwrap_or(0),
            "free_agents" => status.free_agents = number.unwrap_or(0),
            "active_world" => status.active_world = number.unwrap_or(0),
            "missing_identity" => status.missing_identity = number.unwrap_or(0),
            "missing_nation" => status.missing_nation = number.unwrap_or(0),
            "no_position" => status.no_position = number.unwrap_or(0),
            "outside_age_range" => status.outside_age_range = number.unwrap_or(0),
            _ => {}
        }
    }
    Ok(status)
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::{TimeZone, Utc};
    use domain::manager::Manager;
    use domain::player::{Footedness, PlayerAttributes, Position};
    use domain::team::Team;
    use ofm_core::clock::GameClock;
    use ofm_core::external_registry::{
        ExternalClub, ERR_INVALID_NEGOTIATION_TERMS, ERR_NEGOTIATION_NOT_AGREED,
        NEGOTIATION_AGREED, NEGOTIATION_BLOCKED, NEGOTIATION_PLAYER_COUNTERED,
    };

    fn attrs() -> PlayerAttributes {
        PlayerAttributes {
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
        }
    }

    fn team() -> Team {
        let mut team = Team::new(
            "team-1".to_string(),
            "Alpha FC".to_string(),
            "ALP".to_string(),
            "England".to_string(),
            "London".to_string(),
            "Alpha Ground".to_string(),
            30_000,
        );
        team.reputation = 600;
        team.wage_budget = 500_000;
        team.finance = 50_000_000;
        team.transfer_budget = 20_000_000;
        team
    }

    fn game() -> Game {
        let clock = GameClock::new(Utc.with_ymd_and_hms(2026, 8, 1, 12, 0, 0).unwrap());
        let mut manager = Manager::new(
            "manager-1".to_string(),
            "Jane".to_string(),
            "Doe".to_string(),
            "1980-01-01".to_string(),
            "England".to_string(),
        );
        manager.hire("team-1".to_string());
        let mut game = Game::new(clock, manager, vec![team()], vec![], vec![], vec![]);
        game.season_context.transfer_window.status = domain::season::TransferWindowStatus::Open;
        game.players.push(domain::player::Player::new(
            "fm-p-1".to_string(),
            "Base".to_string(),
            "Base Player".to_string(),
            "2000-01-01".to_string(),
            "GB".to_string(),
            Position::Striker,
            attrs(),
        ));
        game.retired_players.push(retired("fm-p-2"));
        game
    }

    fn retired(id: &str) -> domain::retired_player::RetiredPlayer {
        domain::retired_player::RetiredPlayer {
            id: id.to_string(),
            match_name: "Retired".to_string(),
            full_name: "Retired Player".to_string(),
            date_of_birth: "1980-01-01".to_string(),
            nationality: "GB".to_string(),
            football_nation: "GB".to_string(),
            birth_country: None,
            media: domain::player::PlayerMedia::default(),
            natural_position: Position::Striker,
            alternate_positions: vec![],
            footedness: Footedness::Right,
            weak_foot: 3,
            attributes: attrs(),
            ovr: 70,
            potential: 70,
            career: vec![],
            background: None,
            movements: vec![],
            retired_on: "2025-06-30".to_string(),
            retired_season: 2025,
            last_team_id: Some("team-1".to_string()),
        }
    }

    fn free_agent(id: &str) -> ExternalPlayer {
        ExternalPlayer {
            id: id.to_string(),
            match_name: "J. Free".to_string(),
            full_name: "John Free".to_string(),
            date_of_birth: "2000-01-01".to_string(),
            nationality: "GB".to_string(),
            position: Position::Striker,
            natural_position: Position::Striker,
            alternate_positions: vec![],
            footedness: Footedness::Right,
            weak_foot: 3,
            attributes: attrs(),
            ovr: 70,
            potential: 80,
            market_value: 2_000_000,
            club: None,
        }
    }

    fn registered_senior(id: usize) -> domain::player::Player {
        let mut player = domain::player::Player::new(
            format!("senior-{id}"),
            format!("Senior {id}"),
            format!("S{id}"),
            "1995-01-01".to_string(),
            "England".to_string(),
            Position::Midfielder,
            attrs(),
        );
        player.team_id = Some("team-1".to_string());
        player.squad_role = domain::player::SquadRole::Senior;
        player
    }

    fn detail(id: &str) -> RegistryPlayerDetail {
        RegistryPlayerDetail {
            id: id.to_string(),
            name: "John Free".to_string(),
            first_name: "John".to_string(),
            last_name: "Free".to_string(),
            common_name: None,
            age: Some(26),
            birth_date: Some("2000-01-01".to_string()),
            nation: Some("England".to_string()),
            nationality: Some("GB".to_string()),
            position: Some("Striker".to_string()),
            position_group: Some("forward".to_string()),
            natural_position: Some(Position::Striker),
            alternate_positions: vec![],
            footedness: Footedness::Right,
            weak_foot: 3,
            attributes: Some(attrs()),
            ovr: 70,
            potential: 80,
            club_id: None,
            club_name: None,
            club_nation: None,
            club_reputation: 0,
            ownership: "free_agent".to_string(),
            contract_end: None,
            market_value: 2_000_000,
            weekly_wage: 0,
            value_source: "save".to_string(),
            wage_source: "save".to_string(),
            asking_price: 0,
            status: "eligible".to_string(),
            exclusion_reason: None,
            fm_uid: Some(12),
            fm_uid_status: "unique".to_string(),
            source_row_hash: "hash".to_string(),
        }
    }

    /// Given the active game, when the excluded set is built, then it names the roster and the
    /// retired archive by source identity only, including a promoted external newgen.
    #[test]
    fn the_context_excludes_roster_and_retired_source_identities() {
        let mut game = game();
        game.players.push(domain::player::Player::new(
            "fm-n-2027-0001".to_string(),
            "Newgen".to_string(),
            "Newgen Player".to_string(),
            "2008-01-01".to_string(),
            "GB".to_string(),
            Position::Striker,
            attrs(),
        ));
        let context = registry_context(&game);
        assert_eq!(
            context.excluded_ids,
            vec!["fm-n-2027-0001", "fm-p-1", "fm-p-2"]
        );
        assert_eq!(context.today, NaiveDate::from_ymd_opt(2026, 8, 1).unwrap());
        assert_eq!(context.seed, game.seed);
    }

    /// Given a screen request, when it is mapped, then the clock and paging come from the career,
    /// never from the request.
    #[test]
    fn a_search_request_takes_its_clock_from_the_career() {
        let context = RegistryContext {
            today: NaiveDate::from_ymd_opt(2026, 9, 1).unwrap(),
            seed: 5,
            excluded_ids: vec![],
        };
        let request = RegistrySearchRequest {
            text: "free".to_string(),
            page: 2,
            page_size: 10,
            ..RegistrySearchRequest::default()
        };
        let query = registry_query(request, &context);
        assert_eq!(query.text, "free");
        assert_eq!(query.page, 2);
        assert_eq!(query.page_size, 10);
        assert_eq!(query.today, context.today);
    }

    /// Given a stored record of a free agent rated 70 with potential 80 and a full attribute block
    /// When the screen asks for him
    /// Then it receives his public standing and the facts a market shows (club, value, contract),
    ///      and the wire carries no rating, no potential and no attributes: he has not been scouted
    #[test]
    fn the_screens_detail_has_a_standing_and_no_hidden_values() {
        let public = public_detail(detail("fm-p-3"));

        assert_eq!(public.standing, PublicStanding::Good);
        let wire = serde_json::to_value(&public).unwrap();
        for hidden in ["ovr", "potential", "attributes"] {
            assert!(
                wire.get(hidden).is_none(),
                "{hidden} is on the wire: {wire}"
            );
        }
        assert_eq!(wire["marketValue"], 2_000_000);
        assert_eq!(wire["name"], "John Free");
        assert_eq!(wire["standing"], "good");
    }

    /// Given a page whose rows are rated 55, 70 and 90
    /// When the screen receives it
    /// Then each row has a standing, the totals are untouched and no row carries a rating or a
    ///      potential
    #[test]
    fn the_screens_page_has_standings_and_no_hidden_values() {
        let row = |id: &str, ovr: u8| RegistrySummary {
            id: id.to_string(),
            name: id.to_string(),
            age: Some(24),
            nationality: None,
            position: None,
            position_group: None,
            ovr,
            potential: 99,
            club: None,
            ownership: "free_agent".to_string(),
            contract_end: None,
            market_value: 1_000,
            weekly_wage: 10,
            asking_price: 0,
            status: "eligible".to_string(),
        };
        let page = RegistryPage {
            items: vec![row("a", 55), row("b", 70), row("c", 90)],
            total: 3,
            page: 1,
            page_size: 25,
            counts: Default::default(),
        };

        let public = public_page(page);

        let standings: Vec<PublicStanding> = public.items.iter().map(|i| i.standing).collect();
        assert_eq!(
            standings,
            vec![
                PublicStanding::Limited,
                PublicStanding::Good,
                PublicStanding::Elite
            ]
        );
        assert_eq!(public.total, 3);
        let wire = serde_json::to_string(&public).unwrap();
        assert!(
            !wire.contains("\"ovr\"") && !wire.contains("potential"),
            "{wire}"
        );
    }

    /// Given a stored record missing an attribute block, when it is promoted, then the refusal is
    /// the incomplete-player key rather than a fabricated player.
    #[test]
    fn an_incomplete_detail_is_refused_with_a_key() {
        let mut record = detail("fm-p-3");
        record.attributes = None;
        assert_eq!(
            external_from_detail(record).err(),
            Some("be.error.registry.playerIncomplete".to_string())
        );
    }

    /// Given a free agent from the registry, when the command promotes him, then the active game
    /// holds him under his source identity and the preview said a free signing.
    #[test]
    fn recruiting_through_the_command_mutates_the_active_game_once() {
        let state = StateManager::new();
        state.set_game(game());
        let external = free_agent("fm-p-3");

        let preview = preview_recruitment_internal(&state, &external).unwrap();
        assert!(preview.free_agent);
        assert_eq!(preview.blocker, None);

        let (game, outcome) = recruit_internal(&state, &external).unwrap();
        assert!(outcome.free_agent);
        assert!(game.players.iter().any(|player| player.id == "fm-p-3"));

        let error = recruit_internal(&state, &external).unwrap_err();
        assert_eq!(error, "be.error.registry.playerAlreadyInWorld");
    }

    /// Given a contracted external player, when he is bought through the command, then the outcome
    /// names the external club and the game carries the completed transfer.
    #[test]
    fn a_contracted_player_recruited_through_the_command_names_his_club() {
        let state = StateManager::new();
        state.set_game(game());
        let mut external = free_agent("fm-p-4");
        external.club = Some(ExternalClub {
            id: "fm-c-900".to_string(),
            name: "External United".to_string(),
            contract_end: Some("2028-06-30".to_string()),
            weekly_wage: 8_000,
            reputation: 620,
        });

        let (game, outcome) = recruit_internal(&state, &external).unwrap();

        assert!(!outcome.free_agent);
        assert_eq!(outcome.from_club.as_deref(), Some("External United"));
        assert!(outcome.fee > 0);
        let player = game
            .players
            .iter()
            .find(|player| player.id == "fm-p-4")
            .expect("promoted");
        assert_eq!(player.team_id.as_deref(), Some("team-1"));
    }

    /// Given a club whose senior list is full, when a contracted external player is recruited
    /// through the command, then the command answers with the senior-list key and the game is
    /// unchanged.
    #[test]
    fn a_full_senior_list_blocks_a_contracted_command_signing() {
        let state = StateManager::new();
        let mut active = game();
        active.players.extend((0..30).map(registered_senior));
        state.set_game(active);
        let mut external = free_agent("fm-p-4b");
        external.club = Some(ExternalClub {
            id: "fm-c-900".to_string(),
            name: "External United".to_string(),
            contract_end: Some("2028-06-30".to_string()),
            weekly_wage: 8_000,
            reputation: 620,
        });

        let outcome =
            negotiate_recruitment_internal(&state, &external, Default::default()).unwrap();
        assert_eq!(outcome.status, NEGOTIATION_BLOCKED);
        assert!(
            outcome
                .blocker
                .as_deref()
                .is_some_and(|key| key.starts_with("be.error.freeAgents.squadFull")),
            "blocker was {:?}",
            outcome.blocker
        );

        let error = recruit_internal(&state, &external).unwrap_err();
        assert!(error.starts_with("be.error.freeAgents.squadFull"));
        let held = state.get_game(Game::clone).unwrap();
        assert!(!held.players.iter().any(|player| player.id == "fm-p-4b"));
        assert_eq!(held.players.len(), 31);
    }

    /// Given a free agent and a wage well below his standard term, when the command negotiates,
    /// then the player counters, the counter is repeatable, nothing mutates, and only the countered
    /// terms sign him.
    #[test]
    fn negotiating_through_the_command_needs_the_counter_put_back_on_the_table() {
        let state = StateManager::new();
        state.set_game(game());
        let external = free_agent("fm-p-5");
        let standard =
            negotiate_recruitment_internal(&state, &external, Default::default()).unwrap();
        assert_eq!(standard.status, NEGOTIATION_AGREED);

        let low = ExternalNegotiationRequest {
            weekly_wage: Some(standard.weekly_wage / 2),
            ..ExternalNegotiationRequest::default()
        };
        let counter = negotiate_recruitment_internal(&state, &external, low).unwrap();
        let again = negotiate_recruitment_internal(&state, &external, low).unwrap();
        assert_eq!(counter, again, "a repeated preview re-rolled the player");
        assert_eq!(counter.status, NEGOTIATION_PLAYER_COUNTERED);

        let error = finalize_recruitment_internal(&state, &external, low).unwrap_err();
        assert_eq!(error, ERR_NEGOTIATION_NOT_AGREED);
        let held = state.get_game(Game::clone).unwrap();
        assert!(!held.players.iter().any(|player| player.id == "fm-p-5"));

        let accepted = ExternalNegotiationRequest {
            weekly_wage: Some(counter.weekly_wage),
            contract_years: Some(counter.contract_years),
            ..ExternalNegotiationRequest::default()
        };
        let (game, outcome) = finalize_recruitment_internal(&state, &external, accepted).unwrap();
        assert!(outcome.free_agent);
        assert_eq!(outcome.weekly_wage, counter.weekly_wage);
        assert!(game.players.iter().any(|player| player.id == "fm-p-5"));
    }

    /// Given contract terms a contract cannot carry, when the command negotiates, then it answers
    /// with the translation key and no party is asked.
    #[test]
    fn invalid_negotiation_terms_reach_the_command_with_a_key() {
        let state = StateManager::new();
        state.set_game(game());
        let external = free_agent("fm-p-6");
        let request = ExternalNegotiationRequest {
            contract_years: Some(9),
            ..ExternalNegotiationRequest::default()
        };
        assert_eq!(
            negotiate_recruitment_internal(&state, &external, request).unwrap_err(),
            ERR_INVALID_NEGOTIATION_TERMS
        );
    }
}

#[cfg(test)]
mod integration_tests;

#[cfg(test)]
mod combined_career;
