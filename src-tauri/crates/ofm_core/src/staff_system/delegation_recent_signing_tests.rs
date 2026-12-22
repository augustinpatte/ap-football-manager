//! RC31: the assistant does not sell on, at a loss, a player the club has just signed.
//!
//! Found by the A3 archetype study (Real Madrid, Total authority, seed 1): a goalkeeper signed for
//! 45.5 M on 19 July was sold to Barcelona for 35 M on 20 August "to fund" a stronger side, and a
//! midfielder signed for 43.85 M was sold for 30.33 M two weeks later. The sale test judged the
//! player by what the money could buy and what the side would lose, and never asked what the club
//! had just paid.

#![cfg(test)]

use chrono::Duration;
use domain::delegation::DelegationMode;
use domain::player::{PlayerMovementEntry, PlayerMovementKind, TransferOfferStatus};

use super::delegation_scenarios::{
    days, fair, is_sold_or_agreed, logged, offer_for, status, world,
};
use crate::game::Game;

/// Records that the manager's club signed `player_id` for `paid`, `days_ago` days before today.
fn signed(g: &mut Game, player_id: &str, paid: u64, days_ago: i64) {
    signed_with_fee(g, player_id, Some(paid), days_ago);
}

/// As [`signed`], with a fee that may be missing; `days_ago` may be negative (a date in the future).
fn signed_with_fee(g: &mut Game, player_id: &str, paid: Option<u64>, days_ago: i64) {
    let date = (g.clock.current_date.date_naive() - Duration::days(days_ago))
        .format("%Y-%m-%d")
        .to_string();
    let player = g.players.iter_mut().find(|p| p.id == player_id).unwrap();
    player
        .record_movement(PlayerMovementEntry {
            to_team_id: Some("team1".to_string()),
            fee: paid,
            ..PlayerMovementEntry::new(date, PlayerMovementKind::PermanentTransfer)
        })
        .expect("a transfer entry with no contract is accepted");
}

/// The same signing, but into another club.
fn signed_elsewhere(g: &mut Game, player_id: &str, paid: u64) {
    let date = (g.clock.current_date.date_naive() - Duration::days(20))
        .format("%Y-%m-%d")
        .to_string();
    let player = g.players.iter_mut().find(|p| p.id == player_id).unwrap();
    player
        .record_movement(PlayerMovementEntry {
            to_team_id: Some("team2".to_string()),
            fee: Some(paid),
            ..PlayerMovementEntry::new(date, PlayerMovementKind::PermanentTransfer)
        })
        .expect("a transfer entry with no contract is accepted");
}

/// Given the club signed its second keeper for twice his fair price a few weeks ago
/// When an offer well above fair but below what was paid arrives and Total authority plays a day
/// Then it is turned down, for the recent signing, and nothing is sold.
#[test]
fn a_player_signed_weeks_ago_is_not_sold_for_less_than_was_paid() {
    let mut g = world(80);
    g.delegation.apply_mode(DelegationMode::Full);
    let paid = fair(&g, "gk1") * 2;
    signed(&mut g, "gk1", paid, 20);
    let offered = fair(&g, "gk1") * 13 / 10;
    offer_for(&mut g, "gk1", "flip", offered);

    days(&mut g, 1);

    assert_eq!(status(&g, "gk1", "flip"), TransferOfferStatus::Rejected);
    assert_eq!(logged(&g, "delegation.log.offerRecentSigning"), 1);
    assert_eq!(logged(&g, "delegation.log.offerAcceptedFunds"), 0);
}

/// Given the same offer for a player the club signed long ago
/// When Total authority plays a day
/// Then it is sold as before: the protection is for a recent signing, not for ever.
#[test]
fn an_old_signing_is_sold_as_before() {
    let mut g = world(80);
    g.delegation.apply_mode(DelegationMode::Full);
    let paid = fair(&g, "gk1") * 2;
    signed(&mut g, "gk1", paid, 400);
    let offered = fair(&g, "gk1") * 13 / 10;
    offer_for(&mut g, "gk1", "fortune", offered);

    days(&mut g, 1);

    assert!(is_sold_or_agreed(&g, "gk1", "fortune"));
    assert_eq!(logged(&g, "delegation.log.offerRecentSigning"), 0);
}

/// Given the club signed a player recently for less than an offer now on the table
/// When Total authority plays a day
/// Then the sale goes ahead: selling a recent signing at a profit is no loss to guard against.
#[test]
fn a_recent_signing_is_sold_when_the_offer_is_above_what_was_paid() {
    let mut g = world(80);
    g.delegation.apply_mode(DelegationMode::Full);
    let value = fair(&g, "gk1");
    signed(&mut g, "gk1", value, 20);
    offer_for(&mut g, "gk1", "profit", value * 13 / 10);

    days(&mut g, 1);

    assert!(is_sold_or_agreed(&g, "gk1", "profit"));
    assert_eq!(logged(&g, "delegation.log.offerRecentSigning"), 0);
}

/// Given a signing the club did not make (a loan return or a player it has always had)
/// When an offer arrives
/// Then nothing about the history of fees changes the verdict: only a transfer into this club counts.
#[test]
fn a_transfer_into_another_club_does_not_protect_the_player() {
    let mut g = world(80);
    g.delegation.apply_mode(DelegationMode::Full);
    let paid = fair(&g, "gk1") * 2;
    signed_elsewhere(&mut g, "gk1", paid);
    let offered = fair(&g, "gk1") * 13 / 10;
    offer_for(&mut g, "gk1", "fortune", offered);

    days(&mut g, 1);

    assert!(is_sold_or_agreed(&g, "gk1", "fortune"));
}

fn listed_after_a_week(g: &mut Game) -> Vec<String> {
    days(g, 8);
    g.players
        .iter()
        .filter(|p| p.transfer_listed && p.team_id.as_deref() == Some("team1"))
        .map(|p| p.id.clone())
        .collect()
}

/// Given a squad whose spare third keeper the assistant lists as surplus
/// When he was signed weeks ago for far more than his worth
/// Then he is not listed (the same squad without that signing lists him, so the guard is what holds).
#[test]
fn a_recent_signing_worth_less_than_was_paid_is_not_listed() {
    let mut control = world(80);
    control.delegation.apply_mode(DelegationMode::Full);
    let listed = listed_after_a_week(&mut control);
    assert!(
        !listed.is_empty(),
        "the control squad lists somebody as surplus: {listed:?}"
    );
    let spare = listed[0].clone();

    let mut g = world(80);
    g.delegation.apply_mode(DelegationMode::Full);
    let worth = g
        .players
        .iter()
        .find(|p| p.id == spare)
        .unwrap()
        .market_value;
    signed(&mut g, &spare, worth * 10, 20);

    let listed = listed_after_a_week(&mut g);

    assert!(!listed.contains(&spare), "{spare} was listed: {listed:?}");
}

/// Whether Total authority sells `gk1` for 1.3 x fair a day after a signing for twice his fair price
/// dated `days_ago` days back (`fee` as recorded).
fn sells_a_signing(days_ago: i64, fee_recorded: bool) -> (bool, usize) {
    let mut g = world(80);
    g.delegation.apply_mode(DelegationMode::Full);
    let paid = fee_recorded.then(|| fair(&g, "gk1") * 2);
    signed_with_fee(&mut g, "gk1", paid, days_ago);
    let offered = fair(&g, "gk1") * 13 / 10;
    offer_for(&mut g, "gk1", "flip", offered);
    days(&mut g, 1);
    (
        is_sold_or_agreed(&g, "gk1", "flip"),
        logged(&g, "delegation.log.offerRecentSigning"),
    )
}

/// Given a signing whose recorded date is in the future (a clock or data fault)
/// When an offer below the recorded fee arrives
/// Then the entry is no evidence of a recent purchase: it does not protect the player (the old test
/// read a negative age as "recent").
#[test]
fn a_signing_dated_in_the_future_protects_nobody() {
    assert_eq!(sells_a_signing(-30, true), (true, 0));
}

/// Given a signing with no recorded fee
/// When an offer arrives
/// Then no price is invented for it: the sale is judged as for any other player.
#[test]
fn a_signing_without_a_recorded_fee_protects_nobody() {
    assert_eq!(sells_a_signing(20, false), (true, 0));
}

/// Given signings 179, 180 and 181 days old, and one made today
/// When an offer below the fee arrives
/// Then the protection holds through the 180th day (and the day of the signing) and ends on the 181st.
#[test]
fn the_protection_lasts_180_days_inclusive() {
    assert_eq!(
        sells_a_signing(0, true),
        (false, 1),
        "the day of the signing"
    );
    assert_eq!(sells_a_signing(179, true), (false, 1));
    assert_eq!(sells_a_signing(180, true), (false, 1), "the 180th day");
    assert_eq!(sells_a_signing(181, true), (true, 0), "the 181st day");
}

fn into_the_red(g: &mut Game) {
    g.teams
        .iter_mut()
        .find(|t| t.id == "team1")
        .unwrap()
        .finance = -5_000_000;
}

/// Given a club in the red that signed its second keeper for twice his price a few weeks ago
/// When a below-fee offer, still above his fair price, arrives and Total authority plays a day
/// Then it is not refused as if it were impossible and not sold on the assistant's own say-so: the
/// loss goes to the manager as a proposal that names what was paid.
#[test]
fn a_below_fee_sale_the_books_force_goes_to_the_manager() {
    let mut g = world(80);
    g.delegation.apply_mode(DelegationMode::Full);
    let paid = fair(&g, "gk1") * 2;
    signed(&mut g, "gk1", paid, 20);
    into_the_red(&mut g);
    let offered = fair(&g, "gk1") * 13 / 10;
    offer_for(&mut g, "gk1", "forced", offered);

    days(&mut g, 1);

    assert_eq!(logged(&g, "delegation.log.offerRecentSigning"), 0);
    assert!(
        !is_sold_or_agreed(&g, "gk1", "forced"),
        "a loss on a fresh signing is not booked without the manager"
    );
    let proposals = super::delegation_scenarios::proposals_of(&g, domain::delegation::Duty::Offers);
    let sale = proposals
        .iter()
        .find(|p| {
            matches!(
                p.action,
                domain::delegation::ProposalAction::AcceptOffer { .. }
            )
        })
        .expect("the forced sale is proposed");
    assert_eq!(sale.reason_key, "delegation.reason.saleBelowFee");
    assert!(
        sale.params
            .iter()
            .any(|(k, v)| k == "paid" && *v == paid.to_string()),
        "{:?}",
        sale.params
    );
}

/// Given the same club in the red, but an offer that is derisory
/// When Total authority plays a day
/// Then the emergency does not make a bad offer acceptable: it is turned down on its merits.
#[test]
fn an_emergency_does_not_make_a_derisory_offer_acceptable() {
    let mut g = world(80);
    g.delegation.apply_mode(DelegationMode::Full);
    let paid = fair(&g, "gk1") * 2;
    signed(&mut g, "gk1", paid, 20);
    into_the_red(&mut g);
    let lowball = fair(&g, "gk1") / 4;
    offer_for(&mut g, "gk1", "lowball", lowball);

    days(&mut g, 1);

    assert_eq!(status(&g, "gk1", "lowball"), TransferOfferStatus::Rejected);
    assert!(!is_sold_or_agreed(&g, "gk1", "lowball"));
    // Refused as derisory, not as a recent signing: the emergency lifted that one guard only.
    assert_eq!(logged(&g, "delegation.log.offerDeclined"), 1);
    assert_eq!(logged(&g, "delegation.log.offerRecentSigning"), 0);
}

/// Given the same spare keeper signed at ten times his worth, but a club in the red
/// When the assistant looks for surplus to list
/// Then the signing no longer blocks the listing: a constrained sale is not impossible.
#[test]
fn a_club_in_the_red_may_list_a_recent_signing_below_its_fee() {
    let mut control = world(80);
    control.delegation.apply_mode(DelegationMode::Full);
    into_the_red(&mut control);
    let listed = listed_after_a_week(&mut control);
    assert!(!listed.is_empty(), "the control lists somebody: {listed:?}");
    let spare = listed[0].clone();

    let mut g = world(80);
    g.delegation.apply_mode(DelegationMode::Full);
    into_the_red(&mut g);
    let worth = g
        .players
        .iter()
        .find(|p| p.id == spare)
        .unwrap()
        .market_value;
    signed(&mut g, &spare, worth * 10, 20);

    let listed = listed_after_a_week(&mut g);

    assert!(
        listed.contains(&spare),
        "{spare} was not listed: {listed:?}"
    );
}

/// Given a club with money in the bank whose wage bill is over its wage budget
/// When a below-fee offer arrives for a recent signing
/// Then it counts as the books forcing a sale, as a negative balance does: the proposal goes to the
///   manager (the second half of the emergency test).
#[test]
fn a_wage_bill_over_budget_is_an_emergency_too() {
    let mut g = world(80);
    g.delegation.apply_mode(DelegationMode::Full);
    let paid = fair(&g, "gk1") * 2;
    signed(&mut g, "gk1", paid, 20);
    g.teams
        .iter_mut()
        .find(|t| t.id == "team1")
        .unwrap()
        .wage_budget = 0;
    let offered = fair(&g, "gk1") * 13 / 10;
    offer_for(&mut g, "gk1", "wages", offered);

    days(&mut g, 1);

    assert_eq!(logged(&g, "delegation.log.offerRecentSigning"), 0);
    assert!(!is_sold_or_agreed(&g, "gk1", "wages"));
}
