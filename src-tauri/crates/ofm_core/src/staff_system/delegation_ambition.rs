#![cfg(test)]
//! Ambitious buying as a sporting strategy, not only a bigger price: scenario tests.
//!
//! The owner paired Ambitious buying with a firm selling stance and saw nothing happen. These
//! scenarios pin down what the pairing is supposed to mean: an ambitious assistant looks for a
//! genuinely better player even where the squad has no need, and a balanced one, who buys for
//! needs, may rationally wait. Neither is made to sign anybody for the sake of it.

use super::assistant::tests::game;
use super::delegation::run_after_day;
use crate::game::Game;
use chrono::Duration;
use domain::delegation::{DelegationLimits, Duty, ProposalAction};
use domain::negotiation_policy::{BuyingStance, SellingStance};
use domain::player::{Player, Position, SquadRole};
use domain::season::TransferWindowStatus;

pub(super) fn member(id: &str, team: &str, position: Position, ovr: u8, value: u64) -> Player {
    let mut player = crate::world::test_fixtures::player_at(id, team, "2030-06-30");
    player.position = position.clone();
    player.natural_position = position;
    player.ovr = ovr;
    player.potential = ovr;
    player.market_value = value;
    player.stage_wage(8_000);
    player.condition = 90;
    // Two-footed, so that no side of the pitch carries a positional penalty into the squad's needs.
    player.footedness = domain::player::Footedness::Both;
    player
}

/// "team1" is a balanced elite squad of 25 whose first eleven is level at 76 (so nobody in it is
/// "below the standard of the rest" and the squad has no need of its own), with a bench as good.
/// "team2" holds a 90-rated forward, one a reader of the market would call a genuine star, priced
/// well inside what "team1" can pay, and some ordinary players.
pub(super) fn elite_club_with_a_star_for_sale() -> Game {
    use Position::{
        CenterBack, CentralMidfielder, Goalkeeper, LeftBack, LeftMidfielder, RightBack,
        RightMidfielder, Striker,
    };
    let mut g = game(Some(80), 40);
    g.players.clear();
    let mut add = |team: &str, prefix: &str, squad: &[(Position, u8)], value: u64| {
        for (i, (position, ovr)) in squad.iter().enumerate() {
            g.players.push(member(
                &format!("{prefix}{i}"),
                team,
                position.clone(),
                *ovr,
                value,
            ));
        }
    };
    // The first eleven of a 4-4-2, each in his own place and level at 76, then a bench as good, so that nobody is missed when a starter is out.
    add(
        "team1",
        "a",
        &[
            (Goalkeeper, 76),
            (RightBack, 76),
            (CenterBack, 76),
            (CenterBack, 76),
            (LeftBack, 76),
            (RightMidfielder, 76),
            (CentralMidfielder, 76),
            (CentralMidfielder, 76),
            (LeftMidfielder, 76),
            (Striker, 76),
            (Striker, 76),
        ],
        8_000_000,
    );
    add(
        "team1",
        "b",
        &[
            (Goalkeeper, 70),
            (Goalkeeper, 66),
            (RightBack, 76),
            (CenterBack, 76),
            (CenterBack, 76),
            (LeftBack, 76),
            (RightMidfielder, 76),
            (CentralMidfielder, 76),
            (CentralMidfielder, 76),
            (LeftMidfielder, 76),
            (Striker, 76),
            (Striker, 76),
            (Striker, 76),
            (Striker, 76),
        ],
        3_000_000,
    );
    add(
        "team2",
        "ok",
        &[(Goalkeeper, 60), (Goalkeeper, 58)],
        400_000,
    );
    add(
        "team2",
        "od",
        &[
            (CenterBack, 60),
            (RightBack, 60),
            (LeftBack, 60),
            (CenterBack, 60),
        ],
        400_000,
    );
    add(
        "team2",
        "om",
        &[
            (CentralMidfielder, 60),
            (RightMidfielder, 60),
            (LeftMidfielder, 60),
        ],
        400_000,
    );
    add(
        "team2",
        "of",
        &[(Striker, 60), (Striker, 60), (Striker, 60)],
        400_000,
    );
    g.players
        .push(member("star", "team2", Striker, 90, 9_000_000));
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
        .filter(|p| p.team_id.as_deref() == Some("team1") && p.id.starts_with('a'))
        .map(|p| p.id.clone())
        .collect();
    g.teams[0].starting_xi_ids = xi;
    g.delegation.set(Duty::PlayerRecruitment, true, false);
    g.delegation.limits = DelegationLimits {
        max_transfer_fee: 100_000_000,
        max_commitment: 200_000_000,
        ..DelegationLimits::default()
    };
    g
}

pub(super) fn buying(g: &mut Game, stance: BuyingStance) {
    g.delegation.negotiation.buying = stance;
}

/// Weeks of visits, each three days apart, registering whatever was agreed.
pub(super) fn weeks(g: &mut Game, visits: usize) {
    for _ in 0..visits {
        run_after_day(g);
        g.clock.current_date += Duration::days(3);
        for _ in 0..3 {
            crate::transfers::process_pending_transfer_registrations(g);
        }
    }
}

pub(super) fn went_for(g: &Game, player_id: &str) -> bool {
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
        p.ovr = 78;
        p.potential = 78;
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

    assert!(g.delegation.proposals.iter().any(
        |p| matches!(&p.action, ProposalAction::SignPlayer { player_id, .. } if player_id == "star")
    ));
    assert!(
        !g.players
            .iter()
            .any(|p| p.id == "star" && p.team_id.as_deref() == Some("team1"))
    );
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
        let mut loanee = member(
            &format!("loan{i}"),
            "team2",
            Position::Midfielder,
            50,
            200_000,
        );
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
    g.delegation
        .apply_mode(domain::delegation::DelegationMode::Full);
    g.delegation.negotiation.selling = SellingStance::VeryFirm;
    g.delegation.negotiation.secure_replacements = true;
    buying(&mut g, BuyingStance::Ambitious);

    weeks(&mut g, 14);

    let places = crate::senior_places::senior_places(&g, "team1");
    assert!(
        places.registered + places.held.len() <= places.limit,
        "{places:?}"
    );
    assert!(
        g.players
            .iter()
            .any(|p| p.id == "star" && p.team_id.as_deref() == Some("team1")),
        "{:?}",
        g.delegation.recruitment
    );
}

// --- What the manager is told (the recruitment status) -------------------------------------------

use super::delegation_status::{RecruitmentPhase, recruitment_status};

fn phase(g: &Game) -> RecruitmentPhase {
    recruitment_status(g).expect("the manager has a club").phase
}

/// Given a squad that needs nothing and a balanced buyer
/// Then the status says the squad is healthy, not that something is stuck.
#[test]
fn a_squad_without_a_need_reads_as_healthy_for_a_balanced_buyer() {
    let mut g = elite_club_with_a_star_for_sale();
    buying(&mut g, BuyingStance::Balanced);
    weeks(&mut g, 2);

    assert_eq!(phase(&g), RecruitmentPhase::Healthy);
}

/// Given an ambitious buyer and nobody who would make the side clearly better
/// Then the status says the search found nobody better, which is not the same as a healthy squad.
#[test]
fn an_ambitious_search_that_finds_nobody_better_says_so() {
    let mut g = elite_club_with_a_star_for_sale();
    for p in g.players.iter_mut().filter(|p| p.id == "star") {
        p.ovr = 76;
        p.potential = 76;
    }
    buying(&mut g, BuyingStance::Ambitious);
    weeks(&mut g, 2);

    assert_eq!(phase(&g), RecruitmentPhase::NoBetterPlayer);
    let last = g
        .delegation
        .recruitment
        .last_search
        .clone()
        .expect("a search");
    assert!(
        last.looked_for_upgrades && last.no_better_player > 0,
        "{last:?}"
    );
}

/// Given a deal that waits for the manager's yes
/// Then the status says it is waiting for him, and counts it.
#[test]
fn a_signing_that_waits_for_the_manager_reads_as_awaiting_approval() {
    let mut g = elite_club_with_a_star_for_sale();
    g.delegation.limits.max_transfer_fee = 0;
    buying(&mut g, BuyingStance::Ambitious);
    weeks(&mut g, 4);

    let status = recruitment_status(&g).expect("a status");
    assert_eq!(status.phase, RecruitmentPhase::AwaitingApproval);
    assert_eq!(status.approvals_waiting, 1);
}

/// Given the stance the manager chose
/// Then the status shows the policy actually in force, so what he sees is what the staff uses.
#[test]
fn the_status_shows_the_policy_in_force() {
    let mut g = elite_club_with_a_star_for_sale();
    buying(&mut g, BuyingStance::Ambitious);
    g.delegation.negotiation.selling = SellingStance::Firm;

    let status = recruitment_status(&g).expect("a status");
    assert_eq!(status.buying, BuyingStance::Ambitious);
    assert_eq!(status.selling, SellingStance::Firm);
    assert!(
        status.priorities.iter().any(|p| p.kind == "upgrade"),
        "{:?}",
        status.priorities
    );
}

/// Given a shut window
/// Then the status says it is waiting for the window, whatever the stance.
#[test]
fn a_shut_window_reads_as_window_closed_for_an_ambitious_buyer() {
    let mut g = elite_club_with_a_star_for_sale();
    g.season_context.transfer_window.status = TransferWindowStatus::Closed;
    g.season_context.transfer_window.days_remaining = None;
    buying(&mut g, BuyingStance::Ambitious);

    assert_eq!(phase(&g), RecruitmentPhase::WindowClosed);
}

// --- The places an ambitious buyer may and may not take -----------------------------------------

fn with_loanees(g: &mut Game, how_good: u8) {
    for i in 0..5 {
        let mut loanee = member(
            &format!("loan{i}"),
            "team2",
            Position::CentralMidfielder,
            how_good,
            200_000,
        );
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
}

fn held_places(g: &Game) -> usize {
    crate::senior_places::senior_places(g, "team1").held.len()
}

/// Given a full list whose held return places belong to players who would be first-team players
/// When an ambitious assistant with Total authority visits
/// Then no place is given up and the star is not signed: the squad is kept, and the status says
/// the better player is waiting for a place, which is an honest answer and not a deadlock.
#[test]
fn no_place_is_given_up_when_every_held_place_is_a_player_the_club_needs() {
    let mut g = elite_club_with_a_star_for_sale();
    with_loanees(&mut g, 80);
    g.delegation
        .apply_mode(domain::delegation::DelegationMode::Full);
    buying(&mut g, BuyingStance::Ambitious);

    weeks(&mut g, 14);

    assert_eq!(held_places(&g), 5, "no return place was given up");
    assert!(!went_for(&g, "star"));
    let status = recruitment_status(&g).expect("a status");
    assert_eq!(
        status.phase,
        RecruitmentPhase::WaitingForPlace,
        "{status:?}"
    );
}

/// Given the manager took a return place back by hand
/// When an ambitious assistant wants the room
/// Then that place is left alone: a manager's decision is not overridden.
#[test]
fn a_place_the_manager_took_back_is_not_given_up_for_an_upgrade() {
    let mut g = elite_club_with_a_star_for_sale();
    with_loanees(&mut g, 50);
    g.delegation
        .apply_mode(domain::delegation::DelegationMode::Full);
    for i in 0..5 {
        g.delegation.recruitment.shelve(
            &format!("loan{i}"),
            "2099-01-01",
            domain::delegation::ShelveReason::ManagerDeclined,
        );
    }
    buying(&mut g, BuyingStance::Ambitious);

    weeks(&mut g, 14);

    assert_eq!(held_places(&g), 5);
    assert!(!went_for(&g, "star"));
}

/// Given an assistant who asks before giving up a return place
/// When an ambitious upgrade needs the room
/// Then the give-up is a proposal and nothing is released behind the manager's back.
#[test]
fn giving_up_a_place_for_an_upgrade_is_asked_when_the_manager_asks_first() {
    let mut g = elite_club_with_a_star_for_sale();
    with_loanees(&mut g, 50);
    g.delegation
        .apply_mode(domain::delegation::DelegationMode::Approval);
    g.delegation.limits = DelegationLimits {
        max_transfer_fee: 100_000_000,
        max_commitment: 200_000_000,
        ..DelegationLimits::default()
    };
    buying(&mut g, BuyingStance::Ambitious);

    weeks(&mut g, 6);

    assert_eq!(held_places(&g), 5);
    assert!(
        g.delegation
            .proposals
            .iter()
            .any(|p| matches!(p.action, ProposalAction::ReleaseReturnPlace { .. }))
    );
    assert_eq!(phase(&g), RecruitmentPhase::AwaitingApproval);
}

/// Given a full list and a place that can be given up
/// When the assistant signs the star
/// Then the club is never over thirty, in registration or in commitments, on any day.
#[test]
fn the_list_is_never_over_thirty_on_the_way_to_an_upgrade() {
    let mut g = elite_club_with_a_star_for_sale();
    with_loanees(&mut g, 50);
    g.delegation
        .apply_mode(domain::delegation::DelegationMode::Full);
    buying(&mut g, BuyingStance::Ambitious);
    for _ in 0..20 {
        weeks(&mut g, 1);
        let places = crate::senior_places::senior_places(&g, "team1");
        assert!(
            places.registered + places.held.len() <= places.limit,
            "{places:?}"
        );
    }
    // And the way was not clear for want of trying: the upgrade was made, a place was given up.
    assert!(
        g.players
            .iter()
            .any(|p| p.id == "star" && p.team_id.as_deref() == Some("team1")),
        "{:?}",
        g.delegation.recruitment
    );
    assert!(held_places(&g) < 5);
}

/// Given an upgrade looked for beyond the squad's needs, and one looked for at a weak place
/// Then the first has to add twice what the second does: a marginal upgrade is churn.
#[test]
fn an_upgrade_beyond_needs_must_add_twice_the_ordinary_floor() {
    use super::delegation_search::{AMBITION_MIN_GAIN, Want, gain_floor};
    use super::delegation_stance::Urgency;
    let want = |scan| Want {
        group: 3,
        role: "Forward".into(),
        urgency: Urgency::Quality,
        scan,
        exchange: false,
    };
    assert_eq!(
        gain_floor(&want(false)),
        crate::squad_intelligence::impact::MIN_GAIN
    );
    assert_eq!(gain_floor(&want(true)), AMBITION_MIN_GAIN);
    const { assert!(AMBITION_MIN_GAIN >= 2.0 * crate::squad_intelligence::impact::MIN_GAIN) };
}

/// What the model says a forward of this rating adds to "team1"'s eleven, read by an assistant
/// who cannot misjudge him, so that no perception noise can move the answer.
fn gain_of_a_forward_rated(ovr: u8) -> f32 {
    use super::delegation_search::{Eye, read_squad};
    let mut g = elite_club_with_a_star_for_sale();
    for p in g.players.iter_mut().filter(|p| p.id == "star") {
        p.ovr = ovr;
        p.potential = ovr;
    }
    let eye = Eye {
        id: "assist",
        rating: 100.0,
    };
    let squad = read_squad(&g, "team1", eye).expect("the club has a squad");
    let star = g.players.iter().find(|p| p.id == "star").expect("star");
    squad.signing(star, 0.0).expect("a candidate").gain
}

/// Given a forward whose gain, read without any perception noise, is above the ordinary floor and
/// under the ambitious one (found in the model, not assumed)
/// When the candidate evaluation looks for him once for a weak place and once beyond the needs
/// Then the weak-place search takes him and the ambitious scan leaves him and counts him as "no
/// better player": the doubled floor decides, nothing else differs between the two searches.
#[test]
fn a_forward_between_the_two_floors_is_taken_for_a_weak_place_and_left_by_the_scan() {
    use super::delegation_plan::SquadPlan;
    use super::delegation_search::{AMBITION_MIN_GAIN, Eye, Want, choose_target, read_squad};
    use super::delegation_stance::Urgency;
    use crate::squad_intelligence::impact::MIN_GAIN;
    use domain::delegation::SearchSummary;

    // The weakest star that clears the ordinary floor: the nearest rating above it.
    let ovr = (77..=95)
        .find(|ovr| gain_of_a_forward_rated(*ovr) >= MIN_GAIN)
        .expect("some rating clears the ordinary floor");
    let gain = gain_of_a_forward_rated(ovr);
    assert!(
        (MIN_GAIN..AMBITION_MIN_GAIN).contains(&gain),
        "premise: a {ovr} forward adds {gain}, which is not between {MIN_GAIN} and {AMBITION_MIN_GAIN}"
    );

    let mut g = elite_club_with_a_star_for_sale();
    for p in g.players.iter_mut().filter(|p| p.id == "star") {
        p.ovr = ovr;
        p.potential = ovr;
    }
    buying(&mut g, BuyingStance::Ambitious);
    let eye = Eye {
        id: "assist",
        rating: 100.0,
    };
    let squad = read_squad(&g, "team1", eye).expect("squad");
    let plan = SquadPlan::of(&g, "team1");
    let search = |scan: bool| {
        let want = Want {
            group: 3,
            role: "Forward".into(),
            urgency: Urgency::Quality,
            scan,
            exchange: false,
        };
        let mut tally = SearchSummary::default();
        let found = choose_target(&g, "team1", eye, &squad, &plan, &[want], &mut tally);
        (found, tally)
    };

    let (for_a_weak_place, _) = search(false);
    let (beyond_needs, tally) = search(true);

    assert_eq!(
        for_a_weak_place
            .map(|(target, _)| target.player_id)
            .as_deref(),
        Some("star"),
        "the ordinary floor lets a forward of {gain} through"
    );
    assert!(
        beyond_needs.is_none(),
        "the ambitious floor must not let a forward of {gain} through"
    );
    assert!(
        tally.no_better_player > 0,
        "the scan reports that nobody was better enough"
    );
}
