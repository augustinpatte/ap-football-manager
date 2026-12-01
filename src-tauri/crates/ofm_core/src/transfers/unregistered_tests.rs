//! What a purchase does to a player a club has left off its senior list (DATA8): the buyer's place
//! is checked before he moves, and arriving there registers him.

use super::execution::execute_transfer_with_terms;
use super::tests::make_game;
use crate::game::Game;
use domain::player::SquadRole;

/// A game whose one player is unregistered at "team1", with forwards enough behind him to keep the
/// seller above the squad floor, and a buyer, "team2", whose list is empty.
fn game_with_an_unregistered_player() -> Game {
    let mut game = make_game();
    game.players[0].squad_role = SquadRole::Unregistered;
    for n in 0..16 {
        let mut cover = game.players[0].clone();
        cover.id = format!("cover-{n}");
        cover.squad_role = SquadRole::Senior;
        cover.transfer_offers.clear();
        game.players.push(cover);
    }
    game
}

/// Given a player the seller left off its list and a buyer with a place
/// When the purchase completes
/// Then he is the buyer's registered senior: a club does not pay for a man it cannot field.
#[test]
fn a_bought_unregistered_player_is_registered_at_his_new_club() {
    let mut game = game_with_an_unregistered_player();
    let terms = domain::transfer_terms::TransferTerms::default();
    execute_transfer_with_terms(&mut game, "player-award", "team2", "team1", 600_000, &terms)
        .expect("the purchase completes");
    let bought = &game.players[0];
    assert_eq!(bought.team_id.as_deref(), Some("team2"));
    assert_eq!(bought.squad_role, SquadRole::Senior);
}

/// Given the same player and a buyer whose senior list is full
/// When the purchase is attempted
/// Then it is refused and nothing moves: his arrival would take a 31st place.
#[test]
fn a_buyer_with_a_full_list_cannot_sign_an_unregistered_player() {
    let mut game = game_with_an_unregistered_player();
    for n in 0..30 {
        let mut senior = game.players[1].clone();
        senior.id = format!("buyer-senior-{n}");
        senior.team_id = Some("team2".to_string());
        game.players.push(senior);
    }
    let terms = domain::transfer_terms::TransferTerms::default();
    let outcome =
        execute_transfer_with_terms(&mut game, "player-award", "team2", "team1", 600_000, &terms);
    assert!(outcome.is_err(), "a full list took a 31st player");
    assert_eq!(game.players[0].team_id.as_deref(), Some("team1"));
    assert_eq!(game.players[0].squad_role, SquadRole::Unregistered);
}

/// A game whose `players[0]` is on loan from "team1" to "team2", ending today, with the return place
/// held or given up, and `parent_seniors` other registered seniors at "team1".
fn loan_ending_today(parent_seniors: usize, return_place_held: bool) -> Game {
    let mut game = make_game();
    for index in 0..parent_seniors {
        let mut senior = game.players[0].clone();
        senior.id = format!("parent-senior-{index}");
        senior.team_id = Some("team1".to_string());
        senior.transfer_offers.clear();
        game.players.push(senior);
    }
    let today = game.clock.current_date.format("%Y-%m-%d").to_string();
    let player = &mut game.players[0];
    player.team_id = Some("team2".to_string());
    player.active_loan = Some(domain::player::ActiveLoan {
        parent_team_id: "team1".to_string(),
        loan_team_id: "team2".to_string(),
        loan_team_name: None,
        start_date: "2025-08-01".to_string(),
        end_date: today,
        wage_contribution_pct: 50,
        buy_option_fee: None,
        loan_start_minutes: 0,
        loan_start_appearances: 0,
        development_reported_minutes: 0,
        development_reported_appearances: 0,
        terms_source: Default::default(),
        return_place_held,
    });
    game
}

/// Given a club with 29 registered seniors and a senior of its own out on loan
/// When the club asks whether it has a place for a signing
/// Then it has none while his return place is held (29 + 1 = 30) and has one once the club has given
///      it up: the gate counts exactly the places a club holds.
#[test]
fn a_return_place_a_club_gave_up_is_not_counted_by_the_gate() {
    let mut game = loan_ending_today(29, true);
    assert!(super::signing_place_refusal(&game, "team1", "newcomer").is_some());
    game.players[0]
        .active_loan
        .as_mut()
        .unwrap()
        .return_place_held = false;
    assert!(super::signing_place_refusal(&game, "team1", "newcomer").is_none());
}

/// Given a loan whose return place the owner gave up and an owner with a place free the day it ends
/// When the loan ends
/// Then he comes home a registered senior, still a loanee on the borrower's list until then.
#[test]
fn a_loanee_whose_place_was_given_up_returns_registered_when_a_place_is_free() {
    let mut game = loan_ending_today(28, false);
    assert_eq!(game.players[0].squad_role, SquadRole::Senior);
    super::process_loan_returns(&mut game);
    assert_eq!(game.players[0].team_id.as_deref(), Some("team1"));
    assert_eq!(game.players[0].squad_role, SquadRole::Senior);
}

/// Given the same loan and an owner whose list is full when it ends
/// When the loan ends
/// Then he comes home under contract and off the list: the return never makes a 31st senior.
#[test]
fn a_loanee_whose_place_was_given_up_returns_unregistered_when_the_list_is_full() {
    let mut game = loan_ending_today(30, false);
    super::process_loan_returns(&mut game);
    assert_eq!(game.players[0].team_id.as_deref(), Some("team1"));
    assert_eq!(game.players[0].squad_role, SquadRole::Unregistered);
}

/// Given a player the parent club left off its senior list
/// When he goes on loan
/// Then his borrower registers him (he is a senior there and can play) and his parent holds no place
///      for his return: before, he arrived unregistered and sat out the loan.
#[test]
fn a_loan_registers_an_unregistered_player_at_his_borrower_and_holds_no_place_for_him() {
    let mut game = game_with_an_unregistered_player();
    super::execution::execute_loan(
        &mut game,
        "player-award",
        "team1",
        "team2",
        "2026-01-12",
        "2026-06-30",
        50,
        None,
    )
    .expect("the loan starts");
    let loanee = &game.players[0];
    assert_eq!(loanee.team_id.as_deref(), Some("team2"));
    assert_eq!(loanee.squad_role, SquadRole::Senior);
    assert!(!super::holds_return_place(loanee, "team1"));
}
