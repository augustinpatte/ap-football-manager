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
use domain::player::Position;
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
    let cash_before = g.teams.iter().find(|t| t.id == "team1").unwrap().finance;
    let price = fair(&g, &outgoing);
    offer_for(&mut g, &outgoing, "bid", price);

    days(&mut g, 30);

    let spare = g.players.iter().find(|p| p.id == outgoing).unwrap();
    assert_ne!(spare.team_id.as_deref(), Some("team1"), "he has gone");
    let finance = |g: &Game| g.teams.iter().find(|t| t.id == "team1").unwrap().finance;
    assert!(
        finance(&g) > cash_before,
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
    let last = g.delegation.recruitment.last_search.as_ref();
    assert_eq!(
        last.map(|l| l.exchange_blocker.as_str()),
        Some("windowClosed")
    );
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
    type Change = fn(&mut Game, &str);
    let cases: [(&str, Change); 3] = [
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

/// Given the manager's named eleven holds the club's first-choice forwards, and the spares are
///       protected, leaving the bench forwards as the only ones who could go,
/// When the assistant plans the exchange,
/// Then the player who makes room is a bench forward, never one of the named eleven.
#[test]
fn a_named_starter_is_never_the_player_who_makes_room() {
    let mut g = full_list();
    total(&mut g);
    for id in SPARES {
        g.delegation.set_protected(id, true);
    }

    days(&mut g, 14);

    let plan = plan_of(&g).expect("the bench forwards leave a candidate: a positive control");
    assert!(
        !g.teams
            .iter()
            .find(|t| t.id == "team1")
            .unwrap()
            .starting_xi_ids
            .contains(&plan.outgoing_id),
        "a starter was chosen to go: {plan:?}"
    );
    assert!(
        !SPARES.contains(&plan.outgoing_id.as_str()),
        "a protected spare was chosen"
    );
}

/// Given a plan under way,
/// When the transfer window shuts,
/// Then the plan is given up with its own reason and the assistant's listing is taken back.
#[test]
fn a_window_that_shuts_mid_plan_ends_it_and_says_why() {
    let mut g = full_list();
    total(&mut g);
    g.delegation.negotiation.selling = SellingStance::VeryFirm;
    days(&mut g, 10);
    let outgoing = plan_of(&g).expect("a plan").outgoing_id.clone();

    g.season_context.transfer_window.status = TransferWindowStatus::Closed;
    g.season_context.transfer_window.days_remaining = None;
    days(&mut g, 4);

    assert!(plan_of(&g).is_none());
    assert_eq!(
        logged(&g, "delegation.log.exchangeCancelled.windowClosed"),
        1
    );
    assert!(
        !g.players
            .iter()
            .find(|p| p.id == outgoing)
            .unwrap()
            .transfer_listed
    );
}

/// The best eighteen seniors' mean rating, in true ratings: what the side is worth in the matches
/// it plays, whatever the model forecast.
fn best_eighteen(g: &Game) -> f64 {
    let mut ovr: Vec<u32> = g
        .players
        .iter()
        .filter(|p| {
            p.team_id.as_deref() == Some("team1")
                && p.squad_role == domain::player::SquadRole::Senior
                && !p.retired
        })
        .map(|p| u32::from(p.ovr))
        .collect();
    ovr.sort_unstable_by(|a, b| b.cmp(a));
    ovr.truncate(18);
    f64::from(ovr.iter().sum::<u32>()) / ovr.len().max(1) as f64
}

/// Given a full list and a clearly better striker,
/// When the assistant makes his plan,
/// Then the exchange it chose raises the side's true best eighteen (his rating in place of the
///      outgoing player's), not only the model's forecast. The fixture's seller never completes
///      a purchase, so the registered transaction itself is measured in the matched careers.
#[test]
fn the_exchange_the_plan_chooses_raises_the_true_best_eighteen() {
    let mut g = full_list();
    total(&mut g);
    let before = best_eighteen(&g);
    days(&mut g, 12);
    let plan = plan_of(&g).expect("a plan").clone();
    let ovr = |id: &str| {
        g.players
            .iter()
            .find(|p| p.id == id)
            .map(|p| u32::from(p.ovr))
            .unwrap()
    };
    let mut seniors: Vec<(String, u32)> = g
        .players
        .iter()
        .filter(|p| {
            p.team_id.as_deref() == Some("team1")
                && p.squad_role == domain::player::SquadRole::Senior
                && p.id != plan.outgoing_id
        })
        .map(|p| (p.id.clone(), u32::from(p.ovr)))
        .collect();
    seniors.push((plan.target_id.clone(), ovr(&plan.target_id)));
    seniors.sort_by_key(|s| std::cmp::Reverse(s.1));
    seniors.truncate(18);
    let after = f64::from(seniors.iter().map(|s| s.1).sum::<u32>()) / seniors.len() as f64;
    assert!(
        after > before + 0.2,
        "the planned exchange does not improve the side: {before:.2} -> {after:.2}"
    );
}

/// Given the spare has gone and the better player is then bought by another club before the
///       assistant approaches him,
/// When the assistant next visits,
/// Then the plan is given up, the sold player is not brought back or replaced by force, nobody
///      else is listed in his place, the list is no smaller than the floor allows, and the same
///      target is not planned for again at once.
#[test]
fn a_target_lost_after_the_sale_ends_the_plan_without_resurrecting_anyone() {
    let mut g = full_list();
    total(&mut g);
    days(&mut g, 12);
    let outgoing = plan_of(&g).expect("a plan").outgoing_id.clone();
    let price = fair(&g, &outgoing);
    offer_for(&mut g, &outgoing, "bid", price);
    // Played day by day so the moment the spare goes is seen, and the star is taken in that very gap.
    for _ in 0..40 {
        days(&mut g, 1);
        let gone = g
            .players
            .iter()
            .find(|p| p.id == outgoing)
            .is_some_and(|p| p.team_id.as_deref() != Some("team1"));
        if gone {
            break;
        }
    }
    assert!(
        g.players
            .iter()
            .find(|p| p.id == outgoing)
            .is_some_and(|p| p.team_id.as_deref() != Some("team1")),
        "premise: the spare was sold"
    );
    let on_the_way = plan_of(&g).is_some();
    if let Some(star) = g.players.iter_mut().find(|p| p.id == "star") {
        star.team_id = Some("elsewhere".to_string());
    }
    let seniors = senior_count(&g);

    days(&mut g, 20);

    assert!(
        on_the_way,
        "premise: the plan was open when the target was lost"
    );
    assert!(plan_of(&g).is_none(), "the plan is over");
    assert_eq!(
        senior_count(&g),
        seniors,
        "nobody else was moved in his place"
    );
    assert_ne!(
        g.players
            .iter()
            .find(|p| p.id == outgoing)
            .unwrap()
            .team_id
            .as_deref(),
        Some("team1"),
        "the sold player is not resurrected"
    );
    assert_eq!(
        exchange_listings(&g),
        1,
        "no second listing for a lost target"
    );
    assert!(!went_for(&g, "star"));
}

/// Given a plan waiting for its spare to go, and a different, unrelated sale of another player
///       from the same list in the meantime,
/// When the days are played on,
/// Then the list never passes thirty, the better player is approached at most once, and nobody
///      protected or named in the eleven is sold.
#[test]
fn another_sale_while_the_exchange_waits_does_not_double_the_buying_or_sell_a_starter() {
    let mut g = full_list();
    total(&mut g);
    days(&mut g, 12);
    let outgoing = plan_of(&g).expect("a plan").outgoing_id.clone();
    let other = SPARES
        .iter()
        .find(|id| **id != outgoing)
        .expect("another spare")
        .to_string();
    let eleven: Vec<String> = g
        .teams
        .iter()
        .find(|t| t.id == "team1")
        .unwrap()
        .starting_xi_ids
        .clone();
    g.delegation.sales.listed.push(other.clone());
    if let Some(p) = g.players.iter_mut().find(|p| p.id == other) {
        p.transfer_listed = true;
    }
    let price = fair(&g, &other);
    offer_for(&mut g, &other, "bid", price);

    for _ in 0..45 {
        days(&mut g, 1);
        assert!(senior_count(&g) <= 30);
    }

    let approaches = g
        .delegation
        .log
        .iter()
        .filter(|e| e.title_key == "delegation.log.recruitScheduled")
        .count();
    assert!(
        approaches <= 1,
        "the better player was approached {approaches} times"
    );
    for id in &eleven {
        assert_eq!(
            g.players
                .iter()
                .find(|p| &p.id == id)
                .unwrap()
                .team_id
                .as_deref(),
            Some("team1"),
            "a named starter was sold"
        );
    }
}

/// Given the manager is asked to list the spare and never answers,
/// When the request has lapsed,
/// Then the plan is given up with its own history line, nobody is listed, no second request for
///      the same target is made, and the squad is unchanged.
#[test]
fn an_unanswered_request_lapses_without_a_second_request_or_a_listing() {
    let mut g = full_list();
    approval(&mut g);
    days(&mut g, 12);
    assert_eq!(exchange_listings(&g), 1, "one request was made");
    let seniors = senior_count(&g);

    g.season_context.transfer_window.days_remaining = Some(200);
    days(&mut g, 60);

    assert!(plan_of(&g).is_none(), "the plan ended");
    assert!(
        listed_spares(&g)
            .iter()
            .all(|id| !SPARES.contains(&id.as_str()))
    );
    assert_eq!(
        logged(&g, "delegation.log.exchangePlanned"),
        1,
        "no second plan for the same target"
    );
    assert_eq!(
        g.delegation
            .proposals
            .iter()
            .filter(|p| p.reason_key == "delegation.reason.listForExchange")
            .count(),
        0,
        "no request is left standing"
    );
    assert_eq!(senior_count(&g), seniors);
}

/// Given an exchange whose forecast is better but which adds nothing to the side today,
/// Then it is not worth making; one that starts and adds today is.
#[test]
fn a_forecast_alone_does_not_justify_an_exchange() {
    use super::delegation_search::AMBITION_MIN_GAIN;
    use crate::squad_intelligence::impact::{MIN_GAIN, Marginal, Reason};
    let marginal = |gain: f32, now_gain: f32, starts_at: Option<usize>| Marginal {
        gain,
        now_gain,
        starts_at,
        points: 0,
        reason: Reason::Starter,
    };
    let big = AMBITION_MIN_GAIN * 3.0;
    assert!(big >= MIN_GAIN);
    let worth = super::delegation_replacement::is_worth_making;
    assert!(!worth(&marginal(big, 0.0, Some(3))), "a forecast alone");
    assert!(!worth(&marginal(big, big, None)), "he would not start");
    assert!(
        !worth(&marginal(AMBITION_MIN_GAIN * 0.5, big, Some(3))),
        "below the horizon floor"
    );
    assert!(
        !worth(&marginal(big, MIN_GAIN * 0.99, Some(3))),
        "just short of adding today"
    );
    assert!(
        worth(&marginal(AMBITION_MIN_GAIN, MIN_GAIN, Some(3))),
        "exactly at both floors"
    );
}

/// The exchange is off in the game: the evidence (GAMEPLAY28.1) did not support it. This guards
/// against it being switched on again without a protocol.
#[test]
fn the_exchange_is_switched_off_in_the_game() {
    const { assert!(!super::delegation_replacement::EXCHANGE_ENABLED) };
}
