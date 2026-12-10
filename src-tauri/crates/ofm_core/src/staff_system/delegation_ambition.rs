//! Ambitious buying as a sporting strategy, not only a bigger price: scenario tests.
//!
//! The owner paired Ambitious buying with a firm selling stance and saw nothing happen. These
//! scenarios pin down what the pairing is supposed to mean: an ambitious assistant looks for a
//! genuinely better player even where the squad has no need, and a balanced one, who buys for
//! needs, may rationally wait. Neither is made to sign anybody for the sake of it.

use super::assistant::tests::{game, staff_member};
use super::delegation::run_after_day;
use crate::game::Game;
use chrono::Duration;
use domain::delegation::{DelegationLimits, Duty, ProposalAction};
use domain::negotiation_policy::{BuyingStance, SellingStance};
use domain::player::{Player, Position, SquadRole};
use domain::season::TransferWindowStatus;

fn member(id: &str, team: &str, position: Position, ovr: u8, value: u64) -> Player {
    let mut player = crate::world::test_fixtures::player_at(id, team, "2030-06-30");
    player.position = position.clone();
    player.natural_position = position;
    player.ovr = ovr;
    player.potential = ovr;
    player.market_value = value;
    player.stage_wage(8_000);
    player.condition = 90;
    player
}

/// "team1" is a balanced elite squad of 25 whose first eleven is level at 76 (so nobody in it is
/// "below the standard of the rest" and the squad has no need of its own), with a bench at 68.
/// "team2" holds a 90-rated forward, one a reader of the market would call a genuine star, priced
/// well inside what "team1" can pay, and some ordinary players.
fn elite_club_with_a_star_for_sale() -> Game {
    let mut g = game(Some(80), 40);
    g.players.clear();
    let mut add = |team: &str, prefix: &str, position: Position, ovrs: &[u8], value: u64| {
        for (i, ovr) in ovrs.iter().enumerate() {
            g.players.push(member(
                &format!("{prefix}{i}"),
                team,
                position.clone(),
                *ovr,
                value,
            ));
        }
    };
    add("team1", "k", Position::Goalkeeper, &[76, 68, 66], 8_000_000);
    add(
        "team1",
        "d",
        Position::Defender,
        &[76, 76, 76, 76, 68, 68, 68, 68],
        8_000_000,
    );
    add(
        "team1",
        "m",
        Position::Midfielder,
        &[76, 76, 76, 76, 68, 68, 68, 68],
        8_000_000,
    );
    add(
        "team1",
        "f",
        Position::Forward,
        &[76, 76, 68, 68, 68, 68],
        8_000_000,
    );
    add("team2", "ok", Position::Goalkeeper, &[60, 58], 400_000);
    add("team2", "od", Position::Defender, &[60; 6], 400_000);
    add("team2", "om", Position::Midfielder, &[60; 6], 400_000);
    add("team2", "of", Position::Forward, &[60; 3], 400_000);
    g.players.push(member(
        "star",
        "team2",
        Position::Forward,
        90,
        9_000_000,
    ));
    g.season_context.transfer_window.status = TransferWindowStatus::Open;
    g.season_context.transfer_window.days_remaining = Some(30);
    for team in &mut g.teams {
        team.finance = 400_000_000;
        team.transfer_budget = 200_000_000;
        team.wage_budget = 400_000_000;
    }
    let xi: Vec<String> = g
        .players
        .iter()
        .filter(|p| p.team_id.as_deref() == Some("team1") && p.ovr == 76)
        .take(11)
        .map(|p| p.id.clone())
        .collect();
    g.teams[0].starting_xi_ids = xi;
    g.delegation.set(Duty::PlayerRecruitment, true, false);
    g.delegation.limits = DelegationLimits {
        max_transfer_fee: 100_000_000,
        max_commitment: 200_000_000,
        ..DelegationLimits::default()
    };
    let _ = staff_member;
    g
}

fn buying(g: &mut Game, stance: BuyingStance) {
    g.delegation.negotiation.buying = stance;
}

/// Weeks of visits, each three days apart, registering whatever was agreed.
fn weeks(g: &mut Game, visits: usize) {
    for _ in 0..visits {
        run_after_day(g);
        g.clock.current_date += Duration::days(3);
        for _ in 0..3 {
            crate::transfers::process_pending_transfer_registrations(g);
        }
    }
}

fn went_for(g: &Game, player_id: &str) -> bool {
    g.delegation
        .recruitment
        .approaches
        .iter()
        .any(|a| a.player_id == player_id)
        || g.delegation.proposals.iter().any(|p| {
            matches!(&p.action, ProposalAction::SignPlayer { player_id: id, .. } if id == player_id)
        })
        || g.players
            .iter()
            .any(|p| p.id == player_id && p.team_id.as_deref() == Some("team1"))
}

/// Given a well-stocked elite squad with no need of its own and an affordable, clearly superior
/// forward at another club
/// When an ambitious assistant visits over a few weeks
/// Then he goes for the forward.
#[test]
fn an_ambitious_assistant_goes_for_a_clearly_better_player_in_a_squad_without_a_need() {
    let mut g = elite_club_with_a_star_for_sale();
    buying(&mut g, BuyingStance::Ambitious);

    weeks(&mut g, 6);

    assert!(went_for(&g, "star"), "{:?}", g.delegation.recruitment);
}

/// Given the same squad and the same star
/// When a balanced assistant, who buys for needs, visits
/// Then he waits: the squad has no hole and no weak slot, so nobody is bought.
#[test]
fn a_balanced_assistant_may_rationally_wait_in_the_same_squad() {
    let mut g = elite_club_with_a_star_for_sale();
    buying(&mut g, BuyingStance::Balanced);

    weeks(&mut g, 6);

    assert!(!went_for(&g, "star"), "{:?}", g.delegation.recruitment);
}

/// Given the same squad and an economical assistant
/// Then he waits too: ambition is the only stance that looks beyond needs.
#[test]
fn an_economical_assistant_waits_as_well() {
    let mut g = elite_club_with_a_star_for_sale();
    buying(&mut g, BuyingStance::Economical);

    weeks(&mut g, 6);

    assert!(!went_for(&g, "star"));
}

/// Given an elite squad and nobody better anywhere on the market
/// When an ambitious assistant visits for weeks
/// Then he signs nobody: a benefit has to be there, and no signing is made to meet a quota.
#[test]
fn ambition_buys_nobody_when_no_one_is_clearly_better() {
    let mut g = elite_club_with_a_star_for_sale();
    // The star is no better than the club's own forwards.
    for p in g.players.iter_mut().filter(|p| p.id == "star") {
        p.ovr = 76;
        p.potential = 76;
        p.market_value = 8_000_000;
    }
    buying(&mut g, BuyingStance::Ambitious);

    weeks(&mut g, 8);

    assert!(g.delegation.recruitment.approaches.is_empty());
    assert!(g.delegation.proposals.is_empty());
}

/// Given a player who is better, but only by a margin that is ordinary variation
/// When an ambitious assistant visits
/// Then he leaves him: a marginal upgrade is churn, and ambition does not pay for it.
#[test]
fn ambition_does_not_chase_a_marginal_upgrade() {
    let mut g = elite_club_with_a_star_for_sale();
    for p in g.players.iter_mut().filter(|p| p.id == "star") {
        p.ovr = 77;
        p.potential = 77;
    }
    buying(&mut g, BuyingStance::Ambitious);

    weeks(&mut g, 8);

    assert!(!went_for(&g, "star"));
}

/// Given the star's price is beyond the money one signing may take
/// When an ambitious assistant visits
/// Then he does not overpay: the financial guards still bind him.
#[test]
fn ambition_does_not_overpay_for_a_star() {
    let mut g = elite_club_with_a_star_for_sale();
    for team in &mut g.teams {
        team.transfer_budget = 3_000_000;
        team.finance = 3_000_000;
    }
    buying(&mut g, BuyingStance::Ambitious);

    weeks(&mut g, 8);

    assert!(!went_for(&g, "star"));
}

/// Given the manager has not delegated recruitment
/// Then an ambitious setting alone does nothing.
#[test]
fn ambition_without_the_duty_does_nothing() {
    let mut g = elite_club_with_a_star_for_sale();
    g.delegation.set(Duty::PlayerRecruitment, false, false);
    buying(&mut g, BuyingStance::Ambitious);

    weeks(&mut g, 6);

    assert!(g.delegation.recruitment.approaches.is_empty());
    assert!(g.delegation.proposals.is_empty());
}

/// Given the window is shut
/// Then ambition waits for it: only free agents can be signed outside a window.
#[test]
fn ambition_waits_for_the_window() {
    let mut g = elite_club_with_a_star_for_sale();
    g.season_context.transfer_window.status = TransferWindowStatus::Closed;
    g.season_context.transfer_window.days_remaining = None;
    buying(&mut g, BuyingStance::Ambitious);

    weeks(&mut g, 6);

    assert!(!went_for(&g, "star"));
}

/// Given an assistant who asks first (the manager's ceiling is zero)
/// When ambition finds the star
/// Then the signing is a proposal for the manager to answer, not a deal done behind his back.
#[test]
fn an_ambitious_signing_still_waits_for_the_managers_approval_when_asked() {
    let mut g = elite_club_with_a_star_for_sale();
    g.delegation.limits.max_transfer_fee = 0;
    buying(&mut g, BuyingStance::Ambitious);

    weeks(&mut g, 6);

    assert!(g
        .delegation
        .proposals
        .iter()
        .any(|p| matches!(&p.action, ProposalAction::SignPlayer { player_id, .. } if player_id == "star")));
    assert!(!g
        .players
        .iter()
        .any(|p| p.id == "star" && p.team_id.as_deref() == Some("team1")));
}

/// Given a full list of thirty (twenty-five registered and five places held for fringe loanees)
/// and a star whose club will sell
/// When an ambitious assistant with Total authority visits, selling very firmly and with
/// replacements required first
/// Then he gives up a fringe loanee's place and signs the star: neither sale nor signing waits on
/// the other, and the club never exceeds thirty.
#[test]
fn a_full_list_does_not_deadlock_ambition_with_a_very_firm_seller() {
    let mut g = elite_club_with_a_star_for_sale();
    // Five fringe loanees whose return places are held.
    for i in 0..5 {
        let mut loanee = member(&format!("loan{i}"), "team2", Position::Midfielder, 50, 200_000);
        loanee.squad_role = SquadRole::Senior;
        loanee.active_loan = Some(
            serde_json::from_value(serde_json::json!({
                "parent_team_id": "team1",
                "loan_team_id": "team2",
                "start_date": "2026-07-01",
                "end_date": "2027-06-30",
                "wage_contribution_pct": 50,
                "return_place_held": true
            }))
            .expect("a loan"),
        );
        g.players.push(loanee);
    }
    g.delegation.apply_mode(domain::delegation::DelegationMode::Full);
    g.delegation.negotiation.selling = SellingStance::VeryFirm;
    g.delegation.negotiation.secure_replacements = true;
    buying(&mut g, BuyingStance::Ambitious);

    weeks(&mut g, 14);

    let places = crate::senior_places::senior_places(&g, "team1");
    assert!(places.registered + places.held.len() <= places.limit, "{places:?}");
    assert!(
        g.players
            .iter()
            .any(|p| p.id == "star" && p.team_id.as_deref() == Some("team1")),
        "{:?}",
        g.delegation.recruitment
    );
}
