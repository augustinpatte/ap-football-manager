#![cfg(test)]

//! FINAL15 B: an agreed transfer waiting to register must not lose its funding because the board
//! renews its annual transfer envelope in between.
//!
//! The deals here are in the state the bid path stores for an agreed purchase when the window is
//! closed (`PendingRegistration`, a registration date, the terms), and the steps are the game's own:
//! `transfer_envelope::renew_envelopes` for the rollover, `process_pending_transfer_registrations`
//! for the registration day.

use super::tests::{make_game, sample_attributes};
use super::{pending_fee_commitments, process_pending_transfer_registrations};
use crate::game::Game;
use chrono::{TimeZone, Utc};
use domain::player::{Player, Position, TransferOfferStatus, TransferRegistrationFailureReason};
use domain::season::TransferWindowStatus;

const BUYER: &str = "team1";
const FEE: u64 = 800_000;

/// Cash and transfer budget of the buyer before anything happens, as `make_team` sets them.
const CASH: i64 = 5_000_000;

fn target(id: &str, terms: serde_json::Value) -> Player {
    let mut player = Player::new(
        id.to_string(),
        id.to_string(),
        id.to_string(),
        "1998-04-01".to_string(),
        "England".to_string(),
        Position::Midfielder,
        sample_attributes(),
    );
    player.team_id = Some("team2".to_string());
    player.adopt_legacy_contract();
    player.transfer_offers.push(
        serde_json::from_value(serde_json::json!({
            "id": format!("offer-{id}"), "from_team_id": BUYER, "fee": FEE,
            "wage_offered": 0, "status": "PendingRegistration", "date": "2026-01-12",
            "registration_date": "2026-07-01", "terms": terms
        }))
        .unwrap(),
    );
    player
}

/// A buyer with `deals` purchases agreed in January for the summer window, on `terms`, and a
/// seller deep enough to let each go.
fn game_with_agreed_deals(deals: usize, terms: serde_json::Value) -> Game {
    let mut game = make_game();
    game.season_context.transfer_window.status = TransferWindowStatus::Closed;
    game.season_context.transfer_window.opens_on = Some("2026-07-01".to_string());
    for index in 0..deals {
        game.players
            .push(target(&format!("target-{index}"), terms.clone()));
    }
    for (position, count) in [
        (Position::Goalkeeper, 3),
        (Position::Defender, 5),
        (Position::Midfielder, 5),
        (Position::Forward, 3),
    ] {
        for index in 0..count {
            let id = format!("depth-{position:?}-{index}");
            let mut player = Player::new(
                id.clone(),
                id.clone(),
                id,
                "1998-01-01".to_string(),
                "England".to_string(),
                position.clone(),
                sample_attributes(),
            );
            player.team_id = Some("team2".to_string());
            game.players.push(player);
        }
    }
    game
}

/// The board's yearly renewal, run for the buyer, as the rollover does it.
fn the_board_renews_the_envelope(game: &mut Game) {
    crate::transfer_envelope::renew_envelopes(game, &[BUYER.to_string()]);
}

/// The registration day arrives with the window open, and the day's registrations run.
fn registration_day(game: &mut Game) {
    game.clock.current_date = Utc.with_ymd_and_hms(2026, 7, 1, 12, 0, 0).unwrap();
    game.season_context.transfer_window.status = TransferWindowStatus::Open;
    process_pending_transfer_registrations(game);
}

fn offer_status(game: &Game, player_id: &str) -> TransferOfferStatus {
    game.players
        .iter()
        .find(|player| player.id == player_id)
        .and_then(|player| player.transfer_offers.first())
        .map(|offer| offer.status.clone())
        .expect("the offer")
}

fn buyer(game: &Game) -> &domain::team::Team {
    game.teams.iter().find(|team| team.id == BUYER).unwrap()
}

/// The discretionary part of the new envelope for these books: what the board allows a club with
/// this cash, once the cash promised to the agreed deals is set aside.
fn new_allowance(cash_promised: i64) -> i64 {
    crate::transfer_envelope::cash_allowance(CASH - cash_promised)
}

/// The control for the tests below: the same deal with no rollover in between registers and
/// charges exactly what the terms say, so a failure below is the rollover's, not the fixture's.
#[test]
fn the_same_deal_registers_when_no_rollover_intervenes() {
    let mut game = game_with_agreed_deals(1, serde_json::json!({}));

    registration_day(&mut game);

    assert_eq!(
        offer_status(&game, "target-0"),
        TransferOfferStatus::Accepted
    );
    assert_eq!(buyer(&game).finance, CASH - FEE as i64);
    assert_eq!(buyer(&game).transfer_budget, CASH - FEE as i64);
}

/// Given a purchase agreed in January for the summer window, and a rollover that renews the
///       envelope to an amount smaller than the fee
/// When the registration day comes
/// Then the deal registers: the board's new allowance does not take back what the deal reserved.
#[test]
fn an_agreed_deal_registers_after_a_rollover_that_renews_the_envelope_below_its_fee() {
    let mut game = game_with_agreed_deals(1, serde_json::json!({}));
    assert!(
        new_allowance(FEE as i64) < FEE as i64,
        "the fixture's envelope is below the fee"
    );

    the_board_renews_the_envelope(&mut game);
    registration_day(&mut game);

    assert_eq!(
        offer_status(&game, "target-0"),
        TransferOfferStatus::Accepted
    );
    assert_eq!(
        game.players
            .iter()
            .find(|p| p.id == "target-0")
            .unwrap()
            .team_id
            .as_deref(),
        Some(BUYER)
    );
}

/// Given the same deal
/// When it registers after the rollover
/// Then the cash is charged once (the fee) and the budget is left at exactly the new
///      discretionary allowance: the reservation was deducted once, not twice and not zero times.
#[test]
fn registration_after_a_rollover_charges_the_fee_once_and_leaves_the_new_allowance() {
    let mut game = game_with_agreed_deals(1, serde_json::json!({}));
    let allowance = new_allowance(FEE as i64);

    the_board_renews_the_envelope(&mut game);
    registration_day(&mut game);

    assert_eq!(
        buyer(&game).finance,
        CASH - FEE as i64,
        "the fee leaves the cash once"
    );
    assert_eq!(
        buyer(&game).transfer_budget,
        allowance,
        "only the discretionary allowance is left"
    );
}

/// Given an agreed deal and a renewed envelope
/// When another purchase is judged before registration
/// Then it sees only the new discretionary allowance: the money reserved for the agreed deal is
///      not available to it (previously committed money never becomes spendable twice).
#[test]
fn money_committed_to_an_agreed_deal_is_not_available_to_another_purchase() {
    let mut game = game_with_agreed_deals(1, serde_json::json!({}));
    let allowance = new_allowance(FEE as i64);
    the_board_renews_the_envelope(&mut game);
    let reserved = pending_fee_commitments(&game, BUYER);
    let terms = domain::transfer_terms::TransferTerms::default();

    let within = super::terms::fund_block_after(buyer(&game), &reserved, allowance as u64, &terms);
    let beyond =
        super::terms::fund_block_after(buyer(&game), &reserved, allowance as u64 + 1, &terms);

    assert!(within.is_ok(), "{within:?}");
    assert_eq!(beyond, Err(super::FeeBlock::TransferBudgetTooLow));
}

/// Given three deals agreed together and a rollover
/// When registration runs
/// Then all three register, each charged once, and the budget ends at the new allowance: no deal
///      is the one that "finds the budget already spent".
#[test]
fn several_agreed_deals_all_register_after_the_rollover() {
    let mut game = game_with_agreed_deals(3, serde_json::json!({}));
    let allowance = new_allowance(3 * FEE as i64);

    the_board_renews_the_envelope(&mut game);
    registration_day(&mut game);

    for index in 0..3 {
        assert_eq!(
            offer_status(&game, &format!("target-{index}")),
            TransferOfferStatus::Accepted,
            "deal {index}"
        );
    }
    assert_eq!(buyer(&game).finance, CASH - 3 * FEE as i64);
    assert_eq!(buyer(&game).transfer_budget, allowance);
}

/// Given an agreed deal and a club whose cash has gone after the rollover
/// When registration runs
/// Then the deal still fails for want of cash, as it always did, nothing is charged, and the
///      player stays: the carried reservation guarantees no registration regardless of money.
#[test]
fn a_club_that_has_lost_the_cash_still_fails_registration() {
    let mut game = game_with_agreed_deals(1, serde_json::json!({}));
    the_board_renews_the_envelope(&mut game);
    game.teams[0].finance = FEE as i64 - 1;

    registration_day(&mut game);

    let offer = &game
        .players
        .iter()
        .find(|p| p.id == "target-0")
        .unwrap()
        .transfer_offers[0];
    assert_eq!(offer.status, TransferOfferStatus::Withdrawn);
    assert_eq!(
        offer.registration_failure_reason,
        Some(TransferRegistrationFailureReason::InsufficientFunds)
    );
    assert_eq!(buyer(&game).finance, FEE as i64 - 1, "nothing was charged");
    assert_eq!(
        game.players
            .iter()
            .find(|p| p.id == "target-0")
            .unwrap()
            .team_id
            .as_deref(),
        Some("team2")
    );
}

/// Given instalments (three) and a signing bonus, agreed before the rollover
/// When registration runs after it
/// Then the cash leaves as the terms say (the first instalment and the bonus), the budget is
///      charged the whole fee and bonus, and the later instalments are scheduled.
#[test]
fn instalment_terms_survive_the_rollover() {
    let bonus = 50_000_u64;
    let terms = serde_json::json!({ "instalments": 3, "signing_bonus": bonus });
    let mut game = game_with_agreed_deals(1, terms);
    let first = FEE - (FEE / 3) * 2;
    let promised_cash = (first + bonus) as i64;
    let allowance = new_allowance(promised_cash);

    the_board_renews_the_envelope(&mut game);
    registration_day(&mut game);

    assert_eq!(
        offer_status(&game, "target-0"),
        TransferOfferStatus::Accepted
    );
    assert_eq!(buyer(&game).finance, CASH - promised_cash);
    assert_eq!(
        buyer(&game).transfer_budget,
        allowance,
        "the whole fee and bonus came off the budget"
    );
    let owed = game
        .transfer_obligations
        .iter()
        .filter(|obligation| {
            matches!(
                obligation,
                domain::transfer_terms::TransferObligation::Instalment { .. }
            )
        })
        .count();
    assert_eq!(owed, 2, "the two later instalments are owed");
}

/// Given an agreed deal that is cancelled before registration (the player's club withdraws it)
/// When the rollover had already renewed the envelope
/// Then the buyer holds no reservation any more and nothing is charged, and the budget the deal
///      reserved stays with the club until the next renewal: exactly what a deal that fails in
///      mid-season leaves (its budget was never deducted). That is the design's one bounded cost
///      (at most one fee, once per rollover, only when a carried deal falls through), so it is pinned
///      here rather than left implicit.
#[test]
fn a_cancelled_deal_releases_its_reservation_but_not_its_cash() {
    let mut game = game_with_agreed_deals(1, serde_json::json!({}));
    let allowance = new_allowance(FEE as i64);
    the_board_renews_the_envelope(&mut game);
    assert_eq!(pending_fee_commitments(&game, BUYER).budget, FEE as i64);

    game.players
        .iter_mut()
        .find(|p| p.id == "target-0")
        .unwrap()
        .transfer_offers[0]
        .status = TransferOfferStatus::Withdrawn;
    registration_day(&mut game);

    assert_eq!(pending_fee_commitments(&game, BUYER), Default::default());
    assert_eq!(buyer(&game).finance, CASH, "a cancelled deal costs nothing");
    assert_eq!(
        buyer(&game).transfer_budget,
        allowance + FEE as i64,
        "the released reservation stays in the budget until the next renewal"
    );
}

/// Given an agreed deal and a rollover, then a save and a reload of the game
/// When registration runs on the reloaded game
/// Then it registers exactly as on the original: the carried reservation lives in the budget the
///      save holds and in the offer, not in memory.
#[test]
fn the_reservation_survives_a_save_and_reload() {
    let mut game = game_with_agreed_deals(1, serde_json::json!({}));
    let allowance = new_allowance(FEE as i64);
    the_board_renews_the_envelope(&mut game);
    let mut reloaded: Game = serde_json::from_str(&serde_json::to_string(&game).unwrap()).unwrap();

    registration_day(&mut reloaded);

    assert_eq!(
        offer_status(&reloaded, "target-0"),
        TransferOfferStatus::Accepted
    );
    assert_eq!(buyer(&reloaded).transfer_budget, allowance);
    assert_eq!(buyer(&reloaded).finance, CASH - FEE as i64);
}

/// Given a club with no agreed deal
/// When the board renews its envelope
/// Then the envelope is exactly the allowance it always was: nothing is added to a club that has
///      nothing reserved (the 20 % ceiling's discretionary allocation is unchanged).
#[test]
fn a_club_with_no_agreed_deal_gets_exactly_the_allowance() {
    let mut game = game_with_agreed_deals(0, serde_json::json!({}));

    the_board_renews_the_envelope(&mut game);

    assert_eq!(buyer(&game).transfer_budget, new_allowance(0));
}

/// Given an agreed deal and a renewed envelope
/// When the owner prices another purchase
/// Then the projection says what is committed to the agreed deal (its fee in budget and in cash)
///      and its `after` figures already take it off: what the screen shows adds up.
#[test]
fn the_bid_projection_shows_what_the_agreed_deal_holds() {
    let mut game = game_with_agreed_deals(1, serde_json::json!({}));
    let other = target("another", serde_json::json!({}));
    let mut other = other;
    other.transfer_offers.clear();
    game.players.push(other);
    the_board_renews_the_envelope(&mut game);
    let before = buyer(&game).transfer_budget;

    let projection = super::project_transfer_bid_financial_impact(&game, "another", 100_000)
        .expect("a projection");

    assert_eq!(projection.pending_commitments_budget, FEE as i64);
    assert_eq!(projection.pending_commitments_cash, FEE as i64);
    assert_eq!(projection.transfer_budget_before, before);
    assert_eq!(
        projection.transfer_budget_after,
        before - FEE as i64 - 100_000,
        "the reservation and the new fee both come off the budget, once"
    );
}

/// Given a buyer whose recurring income would hold the board's 20 % ceiling below its 15 %-of-cash
///       allowance, and a purchase agreed before the rollover
/// When the board renews the envelope and the registration day comes
/// Then the ceiling bounds only the new discretionary part: the budget is the ceiling plus what the
///      deal reserved, the deal registers, and what the club can spend afterwards is the ceiling.
#[test]
fn the_revenue_ceiling_binds_the_discretionary_envelope_and_not_the_carried_reservation() {
    use domain::finance::CashKind;
    const WEEKLY_INCOME: i64 = 40_000;
    let mut game = game_with_agreed_deals(1, serde_json::json!({}));
    let today = game.clock.current_date.date_naive();
    for week in 1..=52 {
        crate::finances::journal::post(
            &mut game,
            BUYER,
            WEEKLY_INCOME,
            CashKind::Matchday,
            today - chrono::Duration::days(week * 7),
        )
        .expect("the matchday income posts");
    }
    let ceiling = 52 * WEEKLY_INCOME * crate::transfer_envelope::REVENUE_CEILING_PCT / 100;
    let cash = buyer(&game).finance;
    assert!(
        crate::transfer_envelope::cash_allowance(cash - FEE as i64) > ceiling,
        "the fixture's cash allowance is above the ceiling, so the ceiling is what binds"
    );

    the_board_renews_the_envelope(&mut game);

    assert_eq!(buyer(&game).transfer_budget, ceiling + FEE as i64);
    registration_day(&mut game);
    assert_eq!(
        offer_status(&game, "target-0"),
        TransferOfferStatus::Accepted
    );
    assert_eq!(buyer(&game).finance, cash - FEE as i64);
    assert_eq!(
        buyer(&game).transfer_budget,
        ceiling,
        "after the fee is charged once, the club holds exactly the ceiling"
    );
}

/// Given a deal carried over one rollover that then falls through, and a second rollover
/// When the board renews the envelope again
/// Then the reservation is gone: the club holds only the discretionary envelope, so a failed or
///      cancelled deal gives at most one fee of extra budget, once, and cannot be repeated by
///      cancelling and agreeing again across years.
#[test]
fn a_deal_that_falls_through_does_not_carry_its_reservation_into_the_next_rollover() {
    let mut game = game_with_agreed_deals(1, serde_json::json!({}));
    the_board_renews_the_envelope(&mut game);
    assert_eq!(
        buyer(&game).transfer_budget,
        new_allowance(FEE as i64) + FEE as i64
    );
    game.players
        .iter_mut()
        .find(|p| p.id == "target-0")
        .unwrap()
        .transfer_offers[0]
        .status = TransferOfferStatus::Withdrawn;
    registration_day(&mut game);
    assert_eq!(
        buyer(&game).transfer_budget,
        new_allowance(FEE as i64) + FEE as i64,
        "the one bounded cost: the released reservation stays until the next renewal"
    );

    the_board_renews_the_envelope(&mut game);

    assert_eq!(
        buyer(&game).transfer_budget,
        new_allowance(0),
        "the next renewal sets the budget to the discretionary envelope alone"
    );
    assert_eq!(buyer(&game).finance, CASH, "no money moved");
}
