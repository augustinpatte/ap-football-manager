//! A career saved by a build that ran the exchange, opened by one that does not.
//!
//! These are integration tests on purpose: they link `ofm_core` as an ordinary dependency, so
//! `cfg(test)` is off inside it and the exchange is switched off exactly as in the game. The unit
//! tests in the crate run with the exchange on (they exercise its machinery) and cannot say what
//! the game does with a plan an earlier build left in a save.
//!
//! The fixtures are saved-state JSON, the way a v080/v081 career stores them, not values built in
//! memory: the plan, the assistant's own listing, and the request in the manager's inbox.

use chrono::{TimeZone, Utc};
use domain::delegation::{DelegationState, Duty};
use domain::manager::Manager;
use domain::player::{Player, PlayerAttributes, Position};
use domain::team::Team;
use ofm_core::clock::GameClock;
use ofm_core::game::Game;
use ofm_core::staff_system::delegation::{retire_switched_off_exchange, run_after_day};
use serde_json::json;

const OUTGOING: &str = "p-out";
const TARGET: &str = "p-in";
const BYSTANDER: &str = "p-other";
const EXCHANGE_REASON: &str = "delegation.reason.listForExchange";

fn attrs() -> PlayerAttributes {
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

fn player(id: &str, team: Option<&str>) -> Player {
    let mut player = Player::new(
        id.to_string(),
        id.to_string(),
        format!("Player {id}"),
        "2000-01-01".to_string(),
        "England".to_string(),
        Position::Midfielder,
        attrs(),
    );
    player.team_id = team.map(str::to_string);
    player.market_value = 400_000;
    player
}

/// The user's club with the outgoing player, a bystander, and the target at another club; nothing
/// is delegated, so the recruitment duty (and with it the plan's only way out) never runs.
fn career() -> Game {
    let mut manager = Manager::new(
        "manager-1".to_string(),
        "Jane".to_string(),
        "Doe".to_string(),
        "1980-01-01".to_string(),
        "England".to_string(),
    );
    manager.hire("team-1".to_string());
    let mut team = Team::new(
        "team-1".to_string(),
        "Alpha FC".to_string(),
        "ALP".to_string(),
        "England".to_string(),
        "London".to_string(),
        "Ground".to_string(),
        30_000,
    );
    team.manager_id = Some("manager-1".to_string());
    let other = Team::new(
        "team-2".to_string(),
        "Beta FC".to_string(),
        "BET".to_string(),
        "England".to_string(),
        "Leeds".to_string(),
        "Park".to_string(),
        20_000,
    );
    Game::new(
        GameClock::new(Utc.with_ymd_and_hms(2026, 7, 1, 12, 0, 0).unwrap()),
        manager,
        vec![team, other],
        vec![
            player(OUTGOING, Some("team-1")),
            player(BYSTANDER, Some("team-1")),
            player(TARGET, Some("team-2")),
        ],
        vec![],
        vec![],
    )
}

fn proposal(id: &str, player_id: &str, reason_key: &str) -> serde_json::Value {
    json!({
        "id": id,
        "duty": "PlayerRecruitment",
        "created": "2026-06-20",
        "action": { "kind": "listForSale", "player_id": player_id },
        "title_key": "delegation.proposal.listForExchange",
        "params": [["player", "Player p-out"]],
        "reason_key": reason_key,
    })
}

/// What an earlier build saved while an exchange was in hand, written into the delegation state
/// of a game the way a load would restore it.
fn save_with_an_exchange_in(stage: &str, listed_by_assistant: bool) -> Game {
    let mut game = career();
    let mut state = serde_json::to_value(&game.delegation).expect("the state serializes");
    state["recruitment"]["replacement"] = json!({
        "target_id": TARGET,
        "outgoing_id": OUTGOING,
        "stage": stage,
        "role": "Midfielder",
        "gain": 3,
        "started": "2026-06-20",
        "expires": "2026-08-04",
        "listed_by_assistant": listed_by_assistant,
        "asked": false,
    });
    if listed_by_assistant {
        state["sales"]["listed"] = json!([OUTGOING]);
    }
    state["proposals"] = json!([
        proposal("exchange-request", OUTGOING, EXCHANGE_REASON),
        proposal("ordinary-surplus", OUTGOING, "delegation.reason.surplus"),
    ]);
    game.delegation = serde_json::from_value::<DelegationState>(state)
        .expect("a state with an exchange in hand still loads");
    if listed_by_assistant {
        game.players
            .iter_mut()
            .find(|p| p.id == OUTGOING)
            .expect("the outgoing player")
            .transfer_listed = true;
    }
    game
}

fn is_listed(game: &Game, id: &str) -> bool {
    game.players
        .iter()
        .find(|p| p.id == id)
        .expect("the player exists")
        .transfer_listed
}

fn proposal_ids(game: &Game) -> Vec<String> {
    game.delegation
        .proposals
        .iter()
        .map(|p| p.id.clone())
        .collect()
}

/// Given a career saved mid-exchange (making room) with recruitment not delegated,
/// When a day is played,
/// Then the plan is gone, the assistant's listing for it is taken back, and the exchange's
///      request is withdrawn, although the duty that used to tend the plan never ran.
#[test]
fn a_saved_exchange_is_retired_by_the_day_even_when_recruitment_never_runs() {
    let mut game = save_with_an_exchange_in("MakingRoom", true);
    assert!(
        !game.delegation.is_delegated(Duty::PlayerRecruitment),
        "the fixture must not delegate recruitment, or the tending path would run"
    );
    assert!(game.delegation.recruitment.replacement.is_some());
    assert!(is_listed(&game, OUTGOING));

    run_after_day(&mut game);

    assert!(game.delegation.recruitment.replacement.is_none());
    assert!(
        !is_listed(&game, OUTGOING),
        "his listing was the exchange's"
    );
    assert!(!game.delegation.sales.listed.contains(&OUTGOING.to_string()));
    assert!(
        !proposal_ids(&game).contains(&"exchange-request".to_string()),
        "the manager can no longer approve a listing made for an exchange"
    );
}

/// Given the same save,
/// Then what is not the exchange's stays: an ordinary proposal about the same player, a player
///      the manager listed himself, and the target as a candidate (he is not set aside).
#[test]
fn only_what_the_exchange_made_is_retired() {
    let mut game = save_with_an_exchange_in("MakingRoom", true);
    game.players
        .iter_mut()
        .find(|p| p.id == BYSTANDER)
        .expect("the bystander")
        .transfer_listed = true;

    run_after_day(&mut game);

    assert_eq!(
        proposal_ids(&game),
        vec!["ordinary-surplus".to_string()],
        "a proposal with another reason is another decision, even about the same player"
    );
    assert!(is_listed(&game, BYSTANDER), "the manager's own listing");
    assert!(
        !game.delegation.recruitment.is_shelved(TARGET, "2026-07-02"),
        "the target is not set aside as if he could not be had"
    );
}

/// Given a plan whose outgoing player the MANAGER had listed (the assistant did not),
/// Then the plan goes and his listing stays: it is the manager's.
#[test]
fn a_listing_the_manager_made_is_not_taken_back() {
    let mut game = save_with_an_exchange_in("MakingRoom", false);
    game.players
        .iter_mut()
        .find(|p| p.id == OUTGOING)
        .expect("the outgoing player")
        .transfer_listed = true;

    run_after_day(&mut game);

    assert!(game.delegation.recruitment.replacement.is_none());
    assert!(is_listed(&game, OUTGOING));
}

/// Given the plan in its buying stage (the place was made),
/// Then it is retired as well, and nothing of the exchange is left to approach or reserve.
#[test]
fn a_plan_in_its_buying_stage_is_retired_too() {
    let mut game = save_with_an_exchange_in("Buying", false);

    run_after_day(&mut game);

    assert!(game.delegation.recruitment.replacement.is_none());
    assert!(!proposal_ids(&game).contains(&"exchange-request".to_string()));
}

/// Given a retired exchange,
/// Then the manager's history says so once, in the dedicated words, and a second day neither
///      repeats it nor removes anything else.
#[test]
fn the_retirement_is_reported_once_and_is_idempotent() {
    let mut game = save_with_an_exchange_in("MakingRoom", true);

    assert!(retire_switched_off_exchange(&mut game));
    let after_first = proposal_ids(&game);
    let notices = |game: &Game| {
        game.delegation
            .log
            .iter()
            .filter(|entry| entry.title_key == "delegation.log.exchangeCancelled.switchedOff")
            .count()
    };
    assert_eq!(notices(&game), 1);

    assert!(
        !retire_switched_off_exchange(&mut game),
        "nothing left to retire"
    );
    run_after_day(&mut game);

    assert_eq!(notices(&game), 1);
    assert_eq!(proposal_ids(&game), after_first);
}

/// Given a career with no exchange in it,
/// Then a day changes none of the delegation state this cleanup owns.
#[test]
fn a_career_without_an_exchange_is_left_alone() {
    let mut game = career();
    let before = serde_json::to_value(&game.delegation).expect("serializes");

    assert!(!retire_switched_off_exchange(&mut game));

    assert_eq!(
        serde_json::to_value(&game.delegation).expect("serializes"),
        before
    );
}
