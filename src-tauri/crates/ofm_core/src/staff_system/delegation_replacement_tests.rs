//! The exchange of an ambitious assistant, scenario by scenario: a full senior list, a clearly
//! better affordable player at another club, and a player the side hardly misses.
//!
//! "team1" is the elite squad of `delegation_ambition` (a level eleven of 76 and a bench as good)
//! topped up with five spare forwards to the thirty seniors the list allows. "team2" holds a
//! 90-rated striker priced well inside the budget. Every scenario names what is given, what is
//! done and what the manager sees; the first two are the reproduction of the report: before the
//! exchange existed the assistant went no further than "no place", whatever the squad held.

use chrono::Duration;
use domain::delegation::{DelegationMode, ProposalAction, ReplacementStage};
use domain::negotiation_policy::{BuyingStance, SellingStance};
use domain::player::{Position, TransferOfferStatus};
use domain::season::TransferWindowStatus;

use super::delegation::{resolve_proposal, run_after_day};
use super::delegation_ambition::{buying, elite_club_with_a_star_for_sale, member, went_for};
use super::delegation_scenarios::{fair, logged, offer_for};
use crate::game::Game;

const SPARES: [&str; 5] = ["spare0", "spare1", "spare2", "spare3", "spare4"];

/// The elite squad at its thirty: five forwards of 60 on top of its twenty-five.
fn full_list() -> Game {
    let mut g = elite_club_with_a_star_for_sale();
    for (i, id) in SPARES.iter().enumerate() {
        let mut spare = member(id, "team1", Position::Striker, 60, 400_000);
        spare.date_of_birth = format!("199{}-03-01", 3 + i % 5);
        g.players.push(spare);
    }
    buying(&mut g, BuyingStance::Ambitious);
    g.delegation.negotiation.selling = SellingStance::Balanced;
    // The manager is content with the squad size it has: the exchange is about quality.
    g.delegation.negotiation.preferred_squad_size = 25;
    g
}

/// Total authority over recruitment and the sale of what is not needed.
fn total(g: &mut Game) {
    let limits = g.delegation.limits.clone();
    g.delegation.apply_mode(DelegationMode::Full);
    g.delegation.limits.max_transfer_fee = limits.max_transfer_fee;
    g.delegation.limits.max_commitment = limits.max_commitment;
    g.delegation.limits.finance_bound = true;
}

/// Recruitment acts alone within the ceilings, but the sale of a player is the manager's call.
fn approval(g: &mut Game) {
    let limits = g.delegation.limits.clone();
    g.delegation.apply_mode(DelegationMode::Approval);
    g.delegation.limits.max_transfer_fee = limits.max_transfer_fee;
    g.delegation.limits.max_commitment = limits.max_commitment;
}

fn days(g: &mut Game, count: i64) {
    for _ in 0..count {
        run_after_day(g);
        g.clock.current_date += Duration::days(1);
        crate::transfers::process_pending_transfer_registrations(g);
    }
}

fn senior_count(g: &Game) -> usize {
    g.players
        .iter()
        .filter(|p| {
            p.team_id.as_deref() == Some("team1")
                && p.squad_role == domain::player::SquadRole::Senior
        })
        .count()
}

/// Players the exchange itself listed or asked to list (the ordinary surplus listing is another
/// duty with its own scenarios and may list a bench player on its own).
fn exchange_listings(g: &Game) -> usize {
    logged(g, "delegation.log.listedForExchange")
        + g.delegation
            .proposals
            .iter()
            .filter(|p| p.reason_key == "delegation.reason.listForExchange")
            .count()
}

fn listed_spares(g: &Game) -> Vec<String> {
    g.players
        .iter()
        .filter(|p| p.team_id.as_deref() == Some("team1") && p.transfer_listed)
        .map(|p| p.id.clone())
        .collect()
}

fn plan_of(g: &Game) -> Option<&domain::delegation::ReplacementPlan> {
    g.delegation.recruitment.replacement.as_ref()
}

/// Given a full thirty-man senior list, a clearly better affordable striker and spare forwards,
/// When an ambitious assistant with the authority to sell visits for a few weeks,
/// Then he makes a plan naming the striker and one spare forward, lists that forward, and has
///      bought nobody: no place has been freed yet and none is assumed.
#[test]
fn a_full_list_no_longer_ends_the_search_it_becomes_a_plan_that_lists_a_spare() {
    let mut g = full_list();
    total(&mut g);
    assert_eq!(senior_count(&g), 30, "the list is full");
    assert!(
        crate::transfers::signing_place_refusal(&g, "team1", "").is_some(),
        "the place gate refuses a signing"
    );

    days(&mut g, 12);

    let plan = plan_of(&g).expect("a plan was made");
    assert_eq!(plan.target_id, "star");
    assert!(SPARES.contains(&plan.outgoing_id.as_str()), "{plan:?}");
    assert_eq!(plan.stage, ReplacementStage::MakingRoom);
    assert!(plan.gain >= 2, "the exchange adds something: {plan:?}");
    assert!(listed_spares(&g).contains(&plan.outgoing_id));
    assert!(plan.listed_by_assistant);
    assert!(
        !went_for(&g, "star"),
        "nothing is bought before a place is free"
    );
    assert_eq!(logged(&g, "delegation.log.exchangePlanned"), 1);
    assert_eq!(logged(&g, "delegation.log.listedForExchange"), 1);
}

/// Given the plan above and a club that offers a fair price for the listed spare,
/// When the days are played on,
/// Then the spare is sold on the ordinary road (the proceeds are the club's real ones), the place
///      is free, and only then is the striker approached; the plan is handed to the negotiation.
#[test]
fn once_the_spare_has_gone_the_better_player_is_approached_through_the_ordinary_pipeline() {
    let mut g = full_list();
    total(&mut g);
    days(&mut g, 12);
    let outgoing = plan_of(&g).expect("a plan").outgoing_id.clone();
    let cash_before = g.teams[0].finance;
    let price = fair(&g, &outgoing);
    offer_for(&mut g, &outgoing, "bid", price);

    days(&mut g, 30);

    let spare = g.players.iter().find(|p| p.id == outgoing).unwrap();
    assert_ne!(spare.team_id.as_deref(), Some("team1"), "he has gone");
    assert!(
        g.teams[0].finance > cash_before - 1,
        "the sale's proceeds are real money, not assumed"
    );
    assert!(went_for(&g, "star"), "{:?}", g.delegation.recruitment);
    assert!(plan_of(&g).is_none(), "the negotiation owns him now");
    assert!(logged(&g, "delegation.log.exchangeRoomMade") >= 1);
    assert!(senior_count(&g) <= 30);
}

/// Given the same list and a manager who has kept the sale of players for himself (Approval),
/// When the assistant visits,
/// Then he asks once to list the spare, linked to the right proposal, and lists nobody himself.
#[test]
fn under_approval_the_assistant_asks_once_and_lists_nobody_himself() {
    let mut g = full_list();
    approval(&mut g);

    days(&mut g, 15);

    let plan = plan_of(&g).expect("a plan");
    let asks: Vec<_> = g
        .delegation
        .proposals
        .iter()
        .filter(|p| matches!(&p.action, ProposalAction::ListForSale { player_id } if *player_id == plan.outgoing_id))
        .collect();
    assert_eq!(asks.len(), 1, "one request, however many days pass");
    assert_eq!(asks[0].reason_key, "delegation.reason.listForExchange");
    assert!(
        listed_spares(&g).is_empty(),
        "nothing is listed without a yes"
    );
    assert!(plan.asked && !plan.listed_by_assistant);
}

/// Given that request,
/// When the manager approves it,
/// Then the spare is listed on the manager's authority and the plan carries on to the purchase.
#[test]
fn approving_the_request_lists_the_spare_and_the_plan_goes_on() {
    let mut g = full_list();
    approval(&mut g);
    days(&mut g, 6);
    let (proposal, outgoing) = {
        let plan = plan_of(&g).expect("a plan");
        let p = g
            .delegation
            .proposals
            .iter()
            .find(|p| matches!(&p.action, ProposalAction::ListForSale { .. }))
            .expect("the request");
        (p.id.clone(), plan.outgoing_id.clone())
    };

    resolve_proposal(&mut g, &proposal, true).expect("approved");
    days(&mut g, 3);

    assert!(listed_spares(&g).contains(&outgoing));
    assert!(plan_of(&g).is_some(), "the plan waits for a buyer");
    assert!(!went_for(&g, "star"));
}

/// Given that request,
/// When the manager declines it,
/// Then the plan ends without a trace on the squad: nobody listed, the target set aside so the
///      same plan is not made tomorrow, and no second request.
#[test]
fn declining_the_request_ends_the_plan_without_penalty_or_a_second_request() {
    let mut g = full_list();
    approval(&mut g);
    days(&mut g, 6);
    let proposal = g
        .delegation
        .proposals
        .iter()
        .find(|p| matches!(&p.action, ProposalAction::ListForSale { .. }))
        .expect("the request")
        .id
        .clone();

    resolve_proposal(&mut g, &proposal, false).expect("declined");
    days(&mut g, 20);

    assert!(plan_of(&g).is_none());
    assert!(listed_spares(&g).is_empty());
    assert!(
        g.delegation
            .recruitment
            .is_shelved("star", &super::delegation::stamp(&g))
    );
    assert_eq!(
        g.delegation
            .proposals
            .iter()
            .filter(|p| p.reason_key == "delegation.reason.listForExchange")
            .count(),
        0,
        "no second request"
    );
    assert_eq!(logged(&g, "delegation.log.exchangePlanned"), 1);
}

/// Given a full list and nobody clearly better anywhere,
/// When an ambitious assistant visits for weeks,
/// Then he does nothing: no plan, no listing, no request.
#[test]
fn a_full_roster_with_no_better_target_does_nothing() {
    let mut g = full_list();
    total(&mut g);
    for p in g.players.iter_mut().filter(|p| p.id == "star") {
        p.ovr = 76;
        p.potential = 76;
        p.market_value = 8_000_000;
    }

    days(&mut g, 30);

    assert!(plan_of(&g).is_none());
    assert_eq!(exchange_listings(&g), 0);
    assert!(g.delegation.proposals.is_empty());
}

/// Given every forward of the club is one the manager has protected,
/// When the assistant visits,
/// Then there is no expendable player: nothing is listed, nothing is asked, and the manager can
///      read why.
#[test]
fn with_nobody_expendable_nothing_is_listed_and_the_blocker_is_named() {
    let mut g = full_list();
    total(&mut g);
    let forwards: Vec<String> = g
        .players
        .iter()
        .filter(|p| {
            p.team_id.as_deref() == Some("team1") && p.natural_position == Position::Striker
        })
        .map(|p| p.id.clone())
        .collect();
    for id in &forwards {
        g.delegation.set_protected(id, true);
    }

    days(&mut g, 14);

    assert!(plan_of(&g).is_none());
    assert_eq!(exchange_listings(&g), 0);
    assert!(g.delegation.proposals.is_empty());
    let last = g
        .delegation
        .recruitment
        .last_search
        .as_ref()
        .expect("a search");
    assert_eq!(last.exchange_blocker, "noExpendable");
}

/// Given the transfer window is closed,
/// When the assistant visits,
/// Then no plan is made and the blocker says the window is shut.
#[test]
fn a_closed_window_makes_no_plan() {
    let mut g = full_list();
    total(&mut g);
    g.season_context.transfer_window.status = TransferWindowStatus::Closed;
    g.season_context.transfer_window.days_remaining = None;

    days(&mut g, 14);

    assert!(plan_of(&g).is_none());
    assert_eq!(exchange_listings(&g), 0);
}

/// Given the money for one signing is far under the player's price,
/// When the assistant visits,
/// Then the financial guards still bind him: no plan for a player the club cannot afford.
#[test]
fn a_target_the_club_cannot_afford_is_not_planned_for() {
    let mut g = full_list();
    total(&mut g);
    g.teams[0].transfer_budget = 500_000;

    days(&mut g, 14);

    assert!(plan_of(&g).is_none());
    assert_eq!(exchange_listings(&g), 0);
}

/// Given a plan that has listed its spare and a strict seller (nobody pays his price),
/// When the plan's days run out,
/// Then it is given up: the assistant's own listing is taken back, the target set aside, the
///      squad unchanged, and the reason is in the history.
#[test]
fn with_no_buyer_the_plan_lapses_and_takes_its_listing_back() {
    let mut g = full_list();
    total(&mut g);
    g.delegation.negotiation.selling = SellingStance::VeryFirm;
    days(&mut g, 10);
    let outgoing = plan_of(&g).expect("a plan").outgoing_id.clone();
    let squad_before = senior_count(&g);

    // The window stays open for the whole wait: the plan, not the calendar, is what ends.
    g.season_context.transfer_window.days_remaining = Some(120);
    days(&mut g, 50);

    assert!(plan_of(&g).is_none(), "the plan lapsed");
    assert!(
        !g.players
            .iter()
            .find(|p| p.id == outgoing)
            .unwrap()
            .transfer_listed
    );
    assert_eq!(senior_count(&g), squad_before, "no one left, no one came");
    assert!(!went_for(&g, "star"));
    assert_eq!(logged(&g, "delegation.log.exchangeCancelled.expired"), 1);
}

/// Given a plan under way,
/// When the target is injured, or the manager changes the stance or protects the spare,
/// Then the plan is given up each time, the assistant's listing is taken back, and the squad is
///      not left weaker for it.
#[test]
fn a_changed_situation_cancels_the_plan_safely() {
    let cases: [(&str, fn(&mut Game, &str)); 3] = [
        ("injury", |g, _| {
            g.players
                .iter_mut()
                .find(|p| p.id == "star")
                .unwrap()
                .injury = Some(domain::player::Injury {
                name: "Hamstring".to_string(),
                days_remaining: 40,
            });
        }),
        ("stance", |g, _| buying(g, BuyingStance::Balanced)),
        ("protected", |g, outgoing| {
            g.delegation.set_protected(outgoing, true)
        }),
    ];
    for (name, change) in cases {
        let mut g = full_list();
        total(&mut g);
        g.delegation.negotiation.selling = SellingStance::VeryFirm;
        days(&mut g, 10);
        let outgoing = plan_of(&g)
            .unwrap_or_else(|| panic!("{name}: a plan"))
            .outgoing_id
            .clone();
        change(&mut g, &outgoing);

        days(&mut g, 4);

        assert!(plan_of(&g).is_none(), "{name}: the plan is given up");
        assert!(
            !g.players
                .iter()
                .find(|p| p.id == outgoing)
                .unwrap()
                .transfer_listed,
            "{name}: the listing is taken back"
        );
        assert_eq!(senior_count(&g), 30, "{name}: the squad is as it was");
    }
}

/// Given a plan under way,
/// When the career is saved and reloaded in the middle of it,
/// Then the reloaded game carries on to the same end as the one that was not interrupted.
#[test]
fn a_reload_in_the_middle_of_the_plan_changes_nothing() {
    let mut g = full_list();
    total(&mut g);
    days(&mut g, 10);
    assert!(plan_of(&g).is_some());
    let outgoing = plan_of(&g).unwrap().outgoing_id.clone();
    let price = fair(&g, &outgoing);
    offer_for(&mut g, &outgoing, "bid", price);

    let mut reloaded = g.clone();
    reloaded.delegation =
        serde_json::from_str(&serde_json::to_string(&g.delegation).unwrap()).unwrap();
    days(&mut g, 25);
    days(&mut reloaded, 25);

    assert_eq!(
        serde_json::to_string(&g.delegation).unwrap(),
        serde_json::to_string(&reloaded.delegation).unwrap()
    );
    assert_eq!(went_for(&g, "star"), went_for(&reloaded, "star"));
    assert!(went_for(&g, "star"));
}

/// Given the same full list,
/// When the buying stance is Balanced or Economical,
/// Then there is no plan at all: only ambition looks beyond needs, so the two stances are
///      untouched by the exchange.
#[test]
fn balanced_and_economical_make_no_plan_on_a_full_list() {
    for stance in [BuyingStance::Balanced, BuyingStance::Economical] {
        let mut g = full_list();
        total(&mut g);
        buying(&mut g, stance);

        days(&mut g, 30);

        assert!(plan_of(&g).is_none(), "{stance:?}");
        assert_eq!(exchange_listings(&g), 0, "{stance:?}");
        assert!(!went_for(&g, "star"), "{stance:?}");
    }
}

/// Given the exchange's gain is measured on the squad that remains,
/// When the only candidate to go is a starter,
/// Then he is never chosen: a player the side misses is no one to make room with.
#[test]
fn a_starter_is_never_the_player_who_makes_room() {
    let mut g = full_list();
    total(&mut g);
    // Only the starting strikers (76) and the spares (60) are forwards; protect the spares so
    // the only forwards left to move are first-team players.
    for id in SPARES {
        g.delegation.set_protected(id, true);
    }
    let _ = TransferOfferStatus::Pending;

    days(&mut g, 14);

    if let Some(plan) = plan_of(&g) {
        let outgoing = g.players.iter().find(|p| p.id == plan.outgoing_id).unwrap();
        assert!(
            !g.teams[0].starting_xi_ids.contains(&outgoing.id),
            "a starter was chosen to go: {plan:?}"
        );
    }
}

/// Given a plan that has listed its spare, under a selling stance that does not list spares
///       of its own accord (the weekly review would take such a listing back as surplus),
/// When weeks pass with nobody buying him,
/// Then he is listed for the exchange once: the review does not take the listing off and the plan
///      does not put it on again every week.
#[test]
fn the_weekly_listing_review_does_not_undo_the_exchanges_listing() {
    let mut g = full_list();
    total(&mut g);
    g.delegation.negotiation.selling = SellingStance::VeryFirm;

    days(&mut g, 30);

    let plan = plan_of(&g).expect("the plan stands");
    assert!(
        g.players
            .iter()
            .find(|p| p.id == plan.outgoing_id)
            .unwrap()
            .transfer_listed
    );
    assert_eq!(logged(&g, "delegation.log.listedForExchange"), 1);
}

/// Given a squad whose manager asked for thirty (so the group is at its planned size and the
///       offers duty would "keep him until replaced"), a plan that has listed its spare, and a
///       fair offer for him,
/// When the days are played,
/// Then he is sold: the plan is the replacement the offers duty waits for, and the better player
///      is then approached.
#[test]
fn the_spare_of_a_plan_is_sold_even_where_his_group_is_at_its_planned_size() {
    let mut g = full_list();
    total(&mut g);
    g.delegation.negotiation.preferred_squad_size = 30;
    days(&mut g, 12);
    let outgoing = plan_of(&g).expect("a plan").outgoing_id.clone();
    let price = fair(&g, &outgoing);
    offer_for(&mut g, &outgoing, "bid", price);

    days(&mut g, 30);

    let spare = g.players.iter().find(|p| p.id == outgoing).unwrap();
    assert_ne!(spare.team_id.as_deref(), Some("team1"), "he was sold");
    assert!(went_for(&g, "star"), "{:?}", g.delegation.recruitment);
    assert_eq!(logged(&g, "delegation.log.offerKeptUntilReplaced"), 0);
}
