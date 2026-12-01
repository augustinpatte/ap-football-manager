//! The winter window, seen through the market's own entry points: a deal agreed while the market
//! is shut registers on the day the next window opens, once, and never past a window's last day.
//!
//! The context is derived by the real refresh from the career's pinned calendar (anchor 12 August
//! 2026: the summer window is 1 July to 11 September, the winter window the whole of January), not
//! assembled by hand, so what these tests see is what a played career sees.

#[expect(
    dead_code,
    reason = "a shared fixture: this file uses only part of it; owner=#589"
)]
mod market_fixtures;

use chrono::{Datelike, NaiveDate};
use domain::player::TransferOfferStatus;
use domain::season::{TransferWindowKind, TransferWindowStatus};
use domain::transfer_terms::TransferTerms;
use market_fixtures::{PLAYER_ID, game_with, prospect, set_date};
use ofm_core::game::Game;
use ofm_core::season_context::refresh_game_context;
use ofm_core::transfers::{
    TransferNegotiationDecision, make_manager_transfer_bid, process_pending_transfer_registrations,
};

const FEE: u64 = 12_000_000;

/// A career whose calendar is pinned, on `(year, month, day)`: the player belongs to the small
/// club, the user's club can afford him.
fn career_on(year: i32, month: u32, day: u32) -> Game {
    let mut owned = market_fixtures::player("1999-01-01");
    owned.team_id = Some("small-club".to_string());
    owned.stage_contract_end(Some("2029-06-30".to_string()));
    owned.stage_wage(10_000);
    owned.ovr = 70;
    owned.potential = 70;
    owned.market_value = 8_000_000;
    owned.morale = 75;
    let mut game = game_with(owned);
    game.teams[0].reputation = 500;
    game.teams[0].transfer_budget = 60_000_000;
    game.teams[0].finance = 80_000_000;
    game.teams[0].wage_budget = 60_000_000;
    game.transfer_calendar_anchor = Some("2026-08-12".to_string());
    go_to(&mut game, year, month, day);
    game
}

fn go_to(game: &mut Game, year: i32, month: u32, day: u32) {
    set_date(game, year, month, day);
    refresh_game_context(game);
}

fn agreed_bid(game: &mut Game) -> ofm_core::transfers::TransferNegotiationOutcome {
    let shown = make_manager_transfer_bid(game, PLAYER_ID, FEE, TransferTerms::default())
        .unwrap()
        .player_demand
        .expect("his contract");
    let terms = TransferTerms {
        player_weekly_wage: shown.weekly_wage,
        player_contract_years: u8::try_from(shown.contract_years).unwrap(),
        ..TransferTerms::default()
    };
    make_manager_transfer_bid(game, PLAYER_ID, FEE, terms).unwrap()
}

fn date_of(text: &str) -> NaiveDate {
    NaiveDate::parse_from_str(text, "%Y-%m-%d").unwrap()
}

fn club_of_prospect(game: &Game) -> Option<&str> {
    prospect(game).team_id.as_deref()
}

/// Given a deal agreed in December, with the market shut
/// When the days pass through the new year
/// Then the player does not move before the winter window opens, moves on its first day, and the
///      fee is paid once however many days follow.
#[test]
fn a_deal_agreed_in_december_registers_when_the_winter_window_opens_and_pays_once() {
    let mut game = career_on(2026, 12, 10);
    assert_eq!(
        game.season_context.transfer_window.status,
        TransferWindowStatus::Closed
    );
    let cash = game.teams[0].finance;

    let outcome = agreed_bid(&mut game);

    assert_eq!(outcome.decision, TransferNegotiationDecision::Accepted);
    assert_eq!(outcome.registration_date.as_deref(), Some("2027-01-01"));
    assert_eq!(club_of_prospect(&game), Some("small-club"));
    assert_eq!(
        game.teams[0].finance, cash,
        "nothing is paid by an agreement"
    );

    go_to(&mut game, 2026, 12, 31);
    process_pending_transfer_registrations(&mut game);
    assert_eq!(
        club_of_prospect(&game),
        Some("small-club"),
        "the market is shut"
    );

    go_to(&mut game, 2027, 1, 1);
    assert_eq!(
        game.season_context.transfer_window.kind,
        Some(TransferWindowKind::Winter)
    );
    process_pending_transfer_registrations(&mut game);
    assert_eq!(club_of_prospect(&game), Some("team-1"));
    let paid = game.teams[0].finance;
    assert!(paid < cash, "the fee left the buyer");

    for day in 2..=31 {
        go_to(&mut game, 2027, 1, day);
        process_pending_transfer_registrations(&mut game);
    }
    assert_eq!(
        game.teams[0].finance, paid,
        "paid once, not on every later day"
    );
    assert_eq!(
        prospect(&game)
            .transfer_offers
            .iter()
            .filter(|offer| offer.status == TransferOfferStatus::Accepted)
            .count(),
        1
    );
}

/// Given a deal agreed on the winter window's last-but-three day
/// When it is agreed
/// Then its registration date is inside the window: an agreement is never registered after the
///      deadline it was struck before.
#[test]
fn a_deal_agreed_just_before_the_winter_deadline_registers_inside_the_window() {
    let mut game = career_on(2027, 1, 28);
    assert_eq!(
        game.season_context.transfer_window.status,
        TransferWindowStatus::Open
    );

    let outcome = agreed_bid(&mut game);

    let registration = date_of(&outcome.registration_date.expect("a date"));
    assert!(registration >= date_of("2027-01-28"));
    assert!(
        registration <= date_of("2027-01-31"),
        "{registration} is past the deadline"
    );
    let mut day = date_of("2027-01-28");
    while day <= registration {
        go_to(&mut game, day.year(), day.month(), day.day());
        process_pending_transfer_registrations(&mut game);
        day += chrono::Duration::days(1);
    }
    assert_eq!(club_of_prospect(&game), Some("team-1"));
}

/// Given a deal agreed on the winter deadline day itself
/// When the same day is processed, and then every day into February
/// Then it completes that day (there is no later day in the window), and the closed market
///      registers nothing more.
#[test]
fn a_deal_agreed_on_the_deadline_day_registers_that_day() {
    let mut game = career_on(2027, 1, 31);
    assert_eq!(
        game.season_context.transfer_window.status,
        TransferWindowStatus::DeadlineDay
    );

    let outcome = agreed_bid(&mut game);
    assert_eq!(outcome.decision, TransferNegotiationDecision::Accepted);
    // No later registration date: there is no later day in this window, so it completes today.
    assert_eq!(outcome.registration_date, None);
    assert_eq!(club_of_prospect(&game), Some("team-1"));
    process_pending_transfer_registrations(&mut game);
    assert_eq!(club_of_prospect(&game), Some("team-1"));

    go_to(&mut game, 2027, 2, 1);
    assert_eq!(
        game.season_context.transfer_window.status,
        TransferWindowStatus::Closed
    );
    let cash = game.teams[0].finance;
    process_pending_transfer_registrations(&mut game);
    assert_eq!(game.teams[0].finance, cash);
}

/// Given a deal agreed in December whose buyer can no longer pay when the window opens
/// When the first day of January registers
/// Then the player stays, nothing is paid, and the agreement is withdrawn with a reason rather
///      than left to try again on every day of the window.
#[test]
fn a_registration_the_buyer_can_no_longer_afford_is_withdrawn_when_the_window_opens() {
    let mut game = career_on(2026, 12, 10);
    agreed_bid(&mut game);
    game.teams[0].finance = 0;
    game.teams[0].transfer_budget = 0;

    go_to(&mut game, 2027, 1, 1);
    process_pending_transfer_registrations(&mut game);

    assert_eq!(club_of_prospect(&game), Some("small-club"));
    assert_eq!(game.teams[0].finance, 0);
    let offers = &prospect(&game).transfer_offers;
    assert!(
        offers
            .iter()
            .all(|offer| offer.status != TransferOfferStatus::PendingRegistration),
        "no agreement is left waiting"
    );
    assert!(
        offers
            .iter()
            .any(|offer| offer.registration_failure_reason.is_some())
    );
}

/// Given a career that is saved and reloaded between the agreement and the window
/// When the reloaded career reaches 1 January
/// Then the deal registers exactly as it would have without the reload.
#[test]
fn a_deal_agreed_before_a_reload_still_registers_in_the_winter_window() {
    let mut game = career_on(2026, 12, 10);
    agreed_bid(&mut game);
    let mut reloaded: Game = serde_json::from_str(&serde_json::to_string(&game).unwrap()).unwrap();

    go_to(&mut reloaded, 2027, 1, 1);
    process_pending_transfer_registrations(&mut reloaded);

    assert_eq!(club_of_prospect(&reloaded), Some("team-1"));
    assert_eq!(
        reloaded.transfer_calendar_anchor.as_deref(),
        Some("2026-08-12"),
        "the calendar survived the reload"
    );
}
