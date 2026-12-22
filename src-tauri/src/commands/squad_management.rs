//! The senior list, place by place, the recruiter's status, and the manager's market policy.

use log::info;
use std::sync::Arc;
use tauri::State;

use domain::negotiation_policy::NegotiationPolicy;
use ofm_core::game::Game;
use ofm_core::senior_places::{self, SeniorPlaces};
use ofm_core::signing_place::{self, SigningPlace};
use ofm_core::staff_system::delegation;
use ofm_core::staff_system::delegation_status::{self, RecruitmentStatus};
use ofm_core::state::StateManager;

use crate::commands::util::{mutate_active_game, user_team_id};

const NO_ACTIVE_GAME: &str = "be.error.noActiveGameSession";

#[tauri::command]
pub fn get_senior_places(state: State<'_, Arc<StateManager>>) -> Result<SeniorPlaces, String> {
    get_senior_places_internal(&state)
}

pub fn get_senior_places_internal(state: &StateManager) -> Result<SeniorPlaces, String> {
    state
        .get_game(|game| {
            user_team_id(game).map(|team_id| senior_places::senior_places(game, &team_id))
        })
        .ok_or_else(|| NO_ACTIVE_GAME.to_string())?
}

/// Whether signing `player_id` would have a place on the manager's senior list, before he bids.
#[tauri::command]
pub fn get_signing_place(
    state: State<'_, Arc<StateManager>>,
    player_id: String,
) -> Result<SigningPlace, String> {
    get_signing_place_internal(&state, &player_id)
}

pub fn get_signing_place_internal(
    state: &StateManager,
    player_id: &str,
) -> Result<SigningPlace, String> {
    state
        .get_game(|game| {
            user_team_id(game)
                .and_then(|team_id| signing_place::signing_place(game, &team_id, player_id))
        })
        .ok_or_else(|| NO_ACTIVE_GAME.to_string())?
}

#[tauri::command]
pub fn get_recruitment_status(
    state: State<'_, Arc<StateManager>>,
) -> Result<RecruitmentStatus, String> {
    get_recruitment_status_internal(&state)
}

pub fn get_recruitment_status_internal(state: &StateManager) -> Result<RecruitmentStatus, String> {
    state
        .get_game(|game| {
            delegation_status::recruitment_status(game)
                .ok_or_else(|| "be.error.noTeamAssigned".to_string())
        })
        .ok_or_else(|| NO_ACTIVE_GAME.to_string())?
}

/// Gives up, or takes back, the senior place held for one of the manager's players out on loan.
#[tauri::command]
pub fn set_loan_return_place(
    state: State<'_, Arc<StateManager>>,
    player_id: String,
    held: bool,
) -> Result<Game, String> {
    set_loan_return_place_internal(&state, &player_id, held)
}

pub fn set_loan_return_place_internal(
    state: &StateManager,
    player_id: &str,
    held: bool,
) -> Result<Game, String> {
    info!("[cmd] set_loan_return_place: player={player_id} held={held}");
    mutate_active_game(state, |game| {
        let team_id = user_team_id(game)?;
        senior_places::set_return_place(game, &team_id, player_id, held)?;
        // A place the manager took back is his decision: the assistant leaves it alone.
        if held {
            delegation::leave_to_manager(game, player_id);
        }
        Ok(())
    })
}

/// Sets how the staff negotiates and how big a squad it keeps.
#[tauri::command]
pub fn set_negotiation_policy(
    state: State<'_, Arc<StateManager>>,
    policy: NegotiationPolicy,
) -> Result<Game, String> {
    set_negotiation_policy_internal(&state, policy)
}

pub fn set_negotiation_policy_internal(
    state: &StateManager,
    policy: NegotiationPolicy,
) -> Result<Game, String> {
    info!("[cmd] set_negotiation_policy: {policy:?}");
    mutate_active_game(state, |game| {
        user_team_id(game)?;
        if !policy.is_valid() {
            return Err("be.error.delegation.invalidPolicy".to_string());
        }
        game.delegation.negotiation = policy;
        Ok(())
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use domain::negotiation_policy::{BuyingStance, SellingStance};
    use domain::player::{ActiveLoan, SquadRole};
    use ofm_core::clock::GameClock;

    fn state() -> StateManager {
        let team = domain::team::Team::new(
            "team-1".into(),
            "Club".into(),
            "CLB".into(),
            "England".into(),
            "London".into(),
            "Ground".into(),
            20_000,
        );
        let mut manager = domain::manager::Manager::new(
            "m".into(),
            "A".into(),
            "B".into(),
            "1980-01-01".into(),
            "England".into(),
        );
        manager.hire("team-1".into());
        let mut away = domain::player::Player::new(
            "away".into(),
            "Away".into(),
            "Away Player".into(),
            "2004-01-01".into(),
            "England".into(),
            domain::player::Position::Striker,
            serde_json::from_value(serde_json::json!({
                "pace": 50, "stamina": 50, "strength": 50, "agility": 50, "passing": 50,
                "shooting": 50, "tackling": 50, "dribbling": 50, "defending": 50,
                "positioning": 50, "vision": 50, "decisions": 50, "composure": 50,
                "aggression": 50, "teamwork": 50, "leadership": 50, "handling": 50,
                "reflexes": 50, "aerial": 50
            }))
            .expect("attributes"),
        );
        away.team_id = Some("other".into());
        away.squad_role = SquadRole::Senior;
        away.active_loan = Some(ActiveLoan {
            parent_team_id: "team-1".into(),
            loan_team_id: "other".into(),
            loan_team_name: None,
            start_date: "2026-07-01".into(),
            end_date: "2027-06-30".into(),
            wage_contribution_pct: 0,
            buy_option_fee: None,
            loan_start_minutes: 0,
            loan_start_appearances: 0,
            development_reported_minutes: 0,
            development_reported_appearances: 0,
            terms_source: Default::default(),
            return_place_held: true,
        });
        let game = Game::new(
            GameClock::new(chrono::Utc::now()),
            manager,
            vec![team],
            vec![away],
            Vec::new(),
            Vec::new(),
        );
        let state = StateManager::new();
        state.set_game(game);
        state
    }

    /// Given a loanee whose return place is held
    /// When the manager gives it up and takes it back
    /// Then the projection follows, and taking it back tells the assistant to leave him alone.
    #[test]
    fn the_manager_can_give_up_and_take_back_a_return_place() {
        let state = state();
        assert_eq!(get_senior_places_internal(&state).unwrap().held.len(), 1);

        set_loan_return_place_internal(&state, "away", false).unwrap();
        let places = get_senior_places_internal(&state).unwrap();
        assert_eq!((places.held.len(), places.given_up.len()), (0, 1));

        let game = set_loan_return_place_internal(&state, "away", true).unwrap();
        assert_eq!(game.delegation.recruitment.shelved.len(), 1);
    }

    /// Given the manager's club and a player it has out on loan, then an unknown id and no club
    /// When the place for a deal is read
    /// Then the club's own count comes back, and the rest are refused with a key, never a figure.
    #[test]
    fn a_signing_place_is_read_for_the_managers_own_club() {
        let state = state();
        state.update_game(|game| {
            for (id, club) in [("a", "team-1"), ("b", "team-1"), ("c", "other")] {
                let mut senior = game.players[0].clone();
                senior.id = id.to_string();
                senior.team_id = Some(club.to_string());
                senior.active_loan = None;
                game.players.push(senior);
            }
        });
        // His own return place is his, so it is not among the places held against his deal.
        let place = get_signing_place_internal(&state, "away").unwrap();
        assert_eq!((place.limit, place.registered, place.held), (30, 2, 0));
        assert_eq!(
            get_signing_place_internal(&state, "nobody").unwrap_err(),
            "be.error.playerNotFound"
        );
        assert_eq!(
            get_signing_place_internal(&StateManager::new(), "away").unwrap_err(),
            NO_ACTIVE_GAME
        );
    }

    /// Given a policy with a squad size outside the allowed range
    /// When it is set
    /// Then it is refused and the saved policy is unchanged; a valid one is stored.
    #[test]
    fn only_a_valid_negotiation_policy_is_stored() {
        let state = state();
        let policy = NegotiationPolicy {
            selling: SellingStance::Firm,
            buying: BuyingStance::Ambitious,
            preferred_squad_size: 31,
            secure_replacements: false,
        };
        assert_eq!(
            set_negotiation_policy_internal(&state, policy.clone()).unwrap_err(),
            "be.error.delegation.invalidPolicy"
        );
        assert_eq!(
            state.get_game(|g| g.delegation.negotiation.clone()),
            Some(NegotiationPolicy::default())
        );

        let policy = NegotiationPolicy {
            preferred_squad_size: 27,
            ..policy
        };
        let game = set_negotiation_policy_internal(&state, policy.clone()).unwrap();
        assert_eq!(game.delegation.negotiation, policy);
    }
}
