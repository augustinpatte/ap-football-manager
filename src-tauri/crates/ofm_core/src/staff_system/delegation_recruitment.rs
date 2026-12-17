//! Delegated recruitment: the assistant signs players for the squad's needs.
//!
//! There is no second transfer engine here. The assistant picks a target the squad wants, and then
//! does what the manager does — a bid through `transfers::make_transfer_bid_with_terms`, a talk
//! with a free agent through `contracts::submit_free_agent_offer`, a loan through
//! `transfers::make_loan_offer` — so the selling club's valuation, the counter-offers, the
//! cool-down after a break-off, the board's wage policy, the squad floor and the **player's own
//! consent** all apply to him exactly as they would to the manager.
//!
//! What the assistant adds is a plan and restraint:
//!
//! * **He acts on a want.** The squad plan ([`super::delegation_plan`]) says which groups are
//!   under the size the manager asked for, and Squad Intelligence which places of the side are
//!   weak. Before he buys a body he looks at his own: players left off the list, and the academy
//!   ([`super::delegation_internal`]).
//! * **Every bid goes through [`authorize_in_books`] first**, at the fee and wage that bid commits
//!   to. With the duty set to act alone, he bids if the step is within the manager's ceilings, or,
//!   under Total authority, within what the club can carry; otherwise the bid becomes a proposal
//!   and nothing is spent. A ceiling of zero (the default) means every signing is a proposal.
//! * **He keeps checking the want.** If the squad changed since he chose him (the manager signed
//!   someone, a player was lost) and the player is no longer wanted, he stops.
//! * **One round per visit.** A negotiation is carried over several visits, three days apart, as the
//!   manager would carry it over several days. Where the negotiation stands is the
//!   [`ActiveApproach`] kept in the delegation state, so a reload carries on.
//! * **He does not repeat himself.** A target who was refused, whose club would not sell, whom the
//!   manager declined or who was left unanswered is set aside for weeks. One new approach per
//!   visit, two open at once and three a month; twice that while a group is badly short.
//! * **He sells nobody.** Nothing in this module lists, offers or releases a player.

use chrono::Days;
use domain::delegation::{
    ACTIVE_APPROACH_CAPACITY, ActiveApproach, DecisionOutcome, Duty, ProposalAction, SearchSummary,
    ShelveReason,
};
use domain::player::Player;
#[cfg(test)]
use domain::player::Position;
use domain::transfer_terms::TransferTerms;

use super::delegation::{books_of, date, log, param, record, stamp};
use super::delegation_free_agents as free_agents;
use super::delegation_internal as internal;
use super::delegation_loans as loans;
use super::delegation_plan::{GROUP_NAMES, SquadPlan};
use super::delegation_policy::{Authorization, Reason, Spend, authorize_in_books};
use super::delegation_replacement as replacement;
pub(super) use super::delegation_search::Eye;
use super::delegation_search::{self as search, Target, Want, read_squad};
use super::delegation_stance::{Urgency, buy_terms};
use crate::game::Game;
use crate::player_knowledge::player_knowledge;
use crate::squad_floor::group_index;
use crate::squad_intelligence::impact::MIN_GAIN;
use crate::squad_intelligence::perception::blur_points;
use crate::transfers::{
    TransferNegotiationDecision, TransferNegotiationOutcome, judge_in_game,
    make_transfer_bid_with_terms,
};

/// New approaches in any thirty days, and while a group is badly short.
const APPROACHES_PER_MONTH: usize = 3;
const URGENT_APPROACHES_PER_MONTH: usize = 6;
const PACING_WINDOW_DAYS: u64 = 30;
/// Days a negotiation may stay open before the assistant drops it.
const ACTIVE_LIFETIME_DAYS: u64 = 45;
/// How often the history says again that nothing can be done.
const REPORT_EVERY_DAYS: u64 = 30;

// How long a target stays aside, by why.
const SHELVE_CLUB_REFUSED_DAYS: u64 = 60;
const SHELVE_PLAYER_REFUSED_DAYS: u64 = 90;
const SHELVE_NOT_POSSIBLE_DAYS: u64 = 30;
const SHELVE_DECLINED_DAYS: u64 = 90;
/// A proposal lives [`super::delegation::PROPOSAL_LIFETIME_DAYS`] days; the target stays aside a
/// fortnight longer, so a proposal that lapsed is not made again the morning after.
pub(super) const SHELVE_PROPOSED_DAYS: u64 = 35;
const SHELVE_DONE_DAYS: u64 = 365;

pub(super) fn after(game: &Game, days: u64) -> String {
    date(game)
        .checked_add_days(Days::new(days))
        .unwrap_or_else(|| date(game))
        .format("%Y-%m-%d")
        .to_string()
}

fn after_back(game: &Game, days: u64) -> String {
    date(game)
        .checked_sub_days(Days::new(days))
        .unwrap_or_else(|| date(game))
        .format("%Y-%m-%d")
        .to_string()
}

/// The rhythm of the duty: use what the club already has, carry on the open negotiations, then
/// look for whoever else the squad wants.
pub(super) fn player_recruitment(game: &mut Game, team_id: &str, eye: Eye<'_>) {
    let today = stamp(game);
    game.delegation.recruitment.forget_expired(&today);
    drop_forgotten_negotiations(game);
    internal::arrange(game, team_id, eye);
    let open: Vec<ActiveApproach> = game.delegation.recruitment.active.clone();
    for approach in open {
        step(game, team_id, eye, approach);
    }
    // An exchange under way goes first: it either waits for its place or yields the target.
    if let Some(target) = replacement::tend(game, team_id, eye) {
        approach(game, team_id, eye, target);
        return;
    }
    look_for_players(game, team_id, eye);
}

/// How hard the assistant may press this visit.
struct Pace {
    per_month: usize,
    open: usize,
    per_visit: usize,
}

fn pace(wants: &[Want]) -> Pace {
    if wants.iter().any(|want| want.urgency == Urgency::Urgent) {
        Pace {
            per_month: URGENT_APPROACHES_PER_MONTH,
            open: ACTIVE_APPROACH_CAPACITY,
            per_visit: 2,
        }
    } else {
        Pace {
            per_month: APPROACHES_PER_MONTH,
            open: ACTIVE_APPROACH_CAPACITY - 1,
            per_visit: 1,
        }
    }
}

fn look_for_players(game: &mut Game, team_id: &str, eye: Eye<'_>) {
    let since = after_back(game, PACING_WINDOW_DAYS);
    let previous = game.delegation.recruitment.last_search.clone();
    for visit in 0.. {
        let Some(squad) = read_squad(game, team_id, eye) else {
            return;
        };
        let plan = SquadPlan::of(game, team_id);
        let wants = search::all_wants(game, team_id, &squad, &plan);
        if wants.is_empty() {
            return;
        }
        let pace = pace(&wants);
        let memory = &game.delegation.recruitment;
        if visit >= pace.per_visit
            || memory.active.len() >= pace.open
            || memory.approaches_since(&since) >= pace.per_month
        {
            return;
        }
        let mut tally = SearchSummary {
            date: stamp(game),
            reported: previous.as_ref().and_then(|p| p.reported.clone()),
            ..SearchSummary::default()
        };
        // A better player the squad has no place for is bought only in exchange: assessed apart,
        // not signed as a body on top of a full list.
        let (exchange_wants, wants): (Vec<Want>, Vec<Want>) =
            wants.into_iter().partition(|want| want.exchange);
        if wants.is_empty() {
            if replacement::assessed_recently(game) {
                return;
            }
            replacement::assess(
                game,
                team_id,
                eye,
                (&squad, &plan),
                &exchange_wants,
                &mut tally,
            );
            if tally.exchange_blocker == "noExpendable" {
                report(
                    game,
                    &mut tally,
                    "delegation.log.exchangeNoExpendable",
                    Vec::new(),
                );
            }
            game.delegation.recruitment.last_search = Some(tally);
            return;
        }
        if crate::transfers::signing_place_refusal(game, team_id, "").is_some() {
            // A squad with a need of its own has no place to give it: say so.
            report(
                game,
                &mut tally,
                "delegation.log.recruitNoPlace",
                Vec::new(),
            );
            game.delegation.recruitment.last_search = Some(tally);
            return;
        }
        let found = search::choose_target(game, team_id, eye, &squad, &plan, &wants, &mut tally);
        let Some((target, _)) = found else {
            if !loans::borrow(game, team_id, eye, &plan, &wants) {
                if crate::transfers::transfer_window_is_open(game) {
                    let params = nothing_found_params(&wants, &tally);
                    report(
                        game,
                        &mut tally,
                        "delegation.log.recruitNothingFound",
                        params,
                    );
                }
                game.delegation.recruitment.last_search = Some(tally);
            }
            return;
        };
        game.delegation.recruitment.last_search = Some(tally);
        approach(game, team_id, eye, target);
    }
}

fn nothing_found_params(wants: &[Want], tally: &SearchSummary) -> Vec<(String, String)> {
    vec![
        param(
            "position",
            wants.first().map_or("", |want| GROUP_NAMES[want.group]),
        ),
        param("weighed", tally.weighed),
        param("overpriced", tally.overpriced),
        param("unaffordable", tally.unaffordable + tally.not_worth_it),
        param("unwilling", tally.unwilling),
        param("notPossible", tally.not_possible),
    ]
}

/// Says in the history why nobody is being signed, at most once a month.
fn report(game: &mut Game, tally: &mut SearchSummary, key: &str, params: Vec<(String, String)>) {
    let since = after_back(game, REPORT_EVERY_DAYS);
    if tally.reported.as_ref().is_some_and(|day| *day > since) {
        return;
    }
    tally.reported = Some(stamp(game));
    record(
        game,
        Duty::PlayerRecruitment,
        key,
        params,
        DecisionOutcome::LeftToManager,
    );
}

fn approach(game: &mut Game, team_id: &str, eye: Eye<'_>, target: Target) {
    let today = stamp(game);
    let approach = ActiveApproach {
        player_id: target.player_id.clone(),
        started: today.clone(),
        need: target.need.clone(),
        max_fee: target.max_fee,
        next_fee: target.opening_fee,
        wage: 0,
        years: 0,
        rounds: 0,
        role: target.role.clone(),
        gain: target.gain_points,
        reason: target.reason.to_string(),
    };
    game.delegation.recruitment.active.push(approach.clone());
    game.delegation
        .recruitment
        .record_approach(&target.player_id, &today);
    step(game, team_id, eye, approach);
}

/// A negotiation that has been open for weeks without an end (the window shut on it, a season went
/// by) is dropped rather than carried on stale: the player is set aside for a month.
fn drop_forgotten_negotiations(game: &mut Game) {
    let since = after_back(game, ACTIVE_LIFETIME_DAYS);
    let stale: Vec<String> = game
        .delegation
        .recruitment
        .active
        .iter()
        .filter(|approach| approach.started.as_str() < since.as_str())
        .map(|approach| approach.player_id.clone())
        .collect();
    let until = after(game, SHELVE_NOT_POSSIBLE_DAYS);
    for player_id in stale {
        game.delegation
            .recruitment
            .shelve(&player_id, &until, ShelveReason::NotPossible);
        game.delegation.recruitment.finish(&player_id);
    }
}

/// How much the squad still wants this player: for a hole in numbers while the group is under the
/// plan, otherwise only while he adds to the side. `None`: not any more.
pub(super) fn still_wanted(
    game: &Game,
    team_id: &str,
    eye: Eye<'_>,
    player: &Player,
) -> Option<Urgency> {
    let squad = read_squad(game, team_id, eye)?;
    let plan = SquadPlan::of(game, team_id);
    let group = group_index(&player.natural_position);
    if plan.deficit(group) > 0 {
        let (level, _) = search::perceived(game, eye, player);
        if plan.is_urgent(group) && level >= f32::from(plan.depth_bar(group)) {
            return Some(Urgency::Urgent);
        }
        if level >= f32::from(plan.depth_bar(group)) {
            return Some(Urgency::Depth);
        }
    }
    let blur = blur_points(
        eye.rating,
        eye.id,
        &player.id,
        &player_knowledge(game, player),
    );
    squad
        .signing(player, blur)
        .is_some_and(|marginal| marginal.gain >= MIN_GAIN)
        .then_some(Urgency::Quality)
}

/// What a bid at `fee` on these terms would commit the club to, for [`authorize`]. The wage is the
/// one he is to be paid (the one asked for, or the buyer's standard), the length likewise.
fn commitment_of(
    game: &Game,
    team_id: &str,
    player_id: &str,
    fee: u64,
    terms: &TransferTerms,
) -> Option<Spend> {
    let player = game.players.iter().find(|p| p.id == player_id)?;
    let judgement = judge_in_game(game, player, team_id, terms).ok()?;
    Some(Spend::Transfer {
        fee: i64::try_from(fee).ok()?,
        weekly_wage: judgement.terms.weekly_wage,
        years: u8::try_from(judgement.terms.contract_years).unwrap_or(u8::MAX),
    })
}

fn terms_of(approach: &ActiveApproach) -> TransferTerms {
    TransferTerms {
        player_weekly_wage: approach.wage,
        player_contract_years: approach.years,
        ..TransferTerms::default()
    }
}

/// One round of one negotiation.
fn step(game: &mut Game, team_id: &str, eye: Eye<'_>, mut approach: ActiveApproach) {
    let Some(player) = game
        .players
        .iter()
        .find(|p| p.id == approach.player_id)
        .cloned()
    else {
        game.delegation.recruitment.finish(&approach.player_id);
        return;
    };
    let name = player.match_name.clone();
    if player.team_id.as_deref() == Some(team_id) {
        finish_signed(game, &approach, &name, None);
        return;
    }
    if approach.reason == free_agents::REASON {
        free_agents::step(game, team_id, eye, approach, &player);
        return;
    }
    if crate::transfers::player_has_pending_registration(&player) {
        // An agreement waiting for the window, or a loan: nothing to do but wait.
        return;
    }
    if !crate::transfers::transfer_window_is_open(game) {
        return;
    }
    let Some(urgency) = still_wanted(game, team_id, eye, &player) else {
        stop_no_longer_needed(game, &approach, &name);
        return;
    };
    let gaps = SquadPlan::of(game, team_id).total_deficit();
    if approach.rounds >= buy_terms(game.delegation.negotiation.buying, urgency, gaps).max_rounds {
        give_up(game, &approach, &name, ShelveReason::ClubRefused);
        return;
    }
    let terms = terms_of(&approach);
    let Some(spend) = commitment_of(
        game,
        team_id,
        &approach.player_id,
        approach.next_fee,
        &terms,
    ) else {
        give_up(game, &approach, &name, ShelveReason::NotPossible);
        return;
    };
    // Past what he judges the player worth: the club asks more than the assistant would ever pay
    // on his own account, so the manager is asked instead.
    let beyond_judgement = approach.next_fee > approach.max_fee;
    let wage_increase = match spend {
        Spend::Transfer { weekly_wage, .. } => weekly_wage,
        Spend::StaffContract { .. } | Spend::PlayerContract { .. } => 0,
    };
    let authorization = authorize_in_books(
        &game.delegation,
        Duty::PlayerRecruitment,
        spend,
        &books_of(game, team_id),
        wage_increase,
    );
    match authorization {
        Authorization::NotDelegated => {
            game.delegation.recruitment.finish(&approach.player_id);
        }
        Authorization::NeedsApproval(reason) => {
            propose(game, &approach, &name, spend, reason, beyond_judgement);
        }
        Authorization::Auto if beyond_judgement => {
            propose(game, &approach, &name, spend, Reason::FeeAboveLimit, true);
        }
        Authorization::Auto => bid(game, &mut approach, &name),
    }
}

pub(super) fn propose(
    game: &mut Game,
    approach: &ActiveApproach,
    name: &str,
    spend: Spend,
    reason: Reason,
    beyond_judgement: bool,
) {
    let Spend::Transfer {
        fee,
        weekly_wage,
        years,
    } = spend
    else {
        return;
    };
    let today = stamp(game);
    let reason_key = match reason {
        // A talk carried on from an approval keeps no reading of the side to quote.
        Reason::ApprovalRequired if !beyond_judgement && approach.role.is_empty() => {
            "delegation.reason.termsAsked"
        }
        Reason::ApprovalRequired if !beyond_judgement => match approach.reason.as_str() {
            "depth" | "freeAgent" => "delegation.reason.recruitDepth",
            "succession" => "delegation.reason.recruitSuccession",
            _ => "delegation.reason.recruitStarter",
        },
        _ => "delegation.reason.recruitAboveLimit",
    };
    game.delegation.propose(
        Duty::PlayerRecruitment,
        &today,
        ProposalAction::SignPlayer {
            player_id: approach.player_id.clone(),
            fee: u64::try_from(fee).unwrap_or(0),
            wage: weekly_wage,
            years,
        },
        "delegation.proposal.signPlayer",
        vec![
            param("player", name),
            param("position", &approach.need),
            param("role", &approach.role),
            param("gain", approach.gain),
            param("fee", fee),
            param("wage", weekly_wage),
            param("years", years),
        ],
        reason_key,
    );
    let until = after(game, SHELVE_PROPOSED_DAYS);
    game.delegation
        .recruitment
        .shelve(&approach.player_id, &until, ShelveReason::ProposalLapsed);
    game.delegation.recruitment.finish(&approach.player_id);
}

fn bid(game: &mut Game, approach: &mut ActiveApproach, name: &str) {
    let result = make_transfer_bid_with_terms(
        game,
        &approach.player_id,
        approach.next_fee,
        terms_of(approach),
    );
    approach.rounds = approach.rounds.saturating_add(1);
    match result {
        Err(_) => give_up(game, approach, name, ShelveReason::NotPossible),
        Ok(outcome) => apply_outcome(game, approach, name, &outcome),
    }
}

fn apply_outcome(
    game: &mut Game,
    approach: &mut ActiveApproach,
    name: &str,
    outcome: &TransferNegotiationOutcome,
) {
    match outcome.decision {
        TransferNegotiationDecision::Accepted => {
            finish_signed(game, approach, name, outcome.registration_date.as_deref());
        }
        TransferNegotiationDecision::CounterOffer => {
            approach.next_fee = outcome.suggested_fee.unwrap_or(approach.next_fee);
            game.delegation.recruitment.replace(approach.clone());
        }
        TransferNegotiationDecision::Rejected if outcome.is_terminal => {
            give_up(game, approach, name, ShelveReason::ClubRefused);
        }
        // The assistant bids through the path that never stops to hear the player, so this is
        // not produced for him; read like a demand if it ever is.
        TransferNegotiationDecision::Rejected | TransferNegotiationDecision::PlayerTalks => {
            match &outcome.player_demand {
                // The clubs agree; the player wants other terms. They are put to the authorisation
                // like any other, on the next visit.
                Some(demand) => {
                    approach.wage = demand.weekly_wage;
                    approach.years = u8::try_from(demand.contract_years).unwrap_or(0);
                    game.delegation.recruitment.replace(approach.clone());
                }
                None => give_up(game, approach, name, ShelveReason::PlayerRefused),
            }
        }
    }
}

pub(super) fn finish_signed(
    game: &mut Game,
    approach: &ActiveApproach,
    name: &str,
    registers_on: Option<&str>,
) {
    let until = after(game, SHELVE_DONE_DAYS);
    game.delegation
        .recruitment
        .shelve(&approach.player_id, &until, ShelveReason::Done);
    game.delegation.recruitment.finish(&approach.player_id);
    let (key, mut params) = match registers_on {
        Some(day) => ("delegation.log.recruitScheduled", vec![param("date", day)]),
        None => ("delegation.log.recruitSigned", Vec::new()),
    };
    params.push(param("player", name));
    params.push(param("fee", approach.next_fee));
    params.push(param("position", &approach.need));
    params.push(param("role", &approach.role));
    params.push(param("gain", approach.gain));
    log(game, Duty::PlayerRecruitment, key, params);
}

pub(super) fn give_up(
    game: &mut Game,
    approach: &ActiveApproach,
    name: &str,
    reason: ShelveReason,
) {
    let days = match reason {
        ShelveReason::PlayerRefused => SHELVE_PLAYER_REFUSED_DAYS,
        ShelveReason::NotPossible => SHELVE_NOT_POSSIBLE_DAYS,
        ShelveReason::ManagerDeclined => SHELVE_DECLINED_DAYS,
        ShelveReason::ClubRefused | ShelveReason::ProposalLapsed | ShelveReason::Done => {
            SHELVE_CLUB_REFUSED_DAYS
        }
    };
    let until = after(game, days);
    game.delegation
        .recruitment
        .shelve(&approach.player_id, &until, reason);
    game.delegation.recruitment.finish(&approach.player_id);
    record(
        game,
        Duty::PlayerRecruitment,
        match reason {
            ShelveReason::ClubRefused => "delegation.log.recruitClubRefused",
            ShelveReason::PlayerRefused => "delegation.log.recruitPlayerRefused",
            _ => "delegation.log.recruitNotPossible",
        },
        vec![param("player", name), param("position", &approach.need)],
        DecisionOutcome::LeftToManager,
    );
}

/// The squad changed and the player is no longer what it needs: the negotiation is dropped, the
/// player set aside, and the manager told why in the history.
pub(super) fn stop_no_longer_needed(game: &mut Game, approach: &ActiveApproach, name: &str) {
    let until = after(game, SHELVE_NOT_POSSIBLE_DAYS);
    game.delegation
        .recruitment
        .shelve(&approach.player_id, &until, ShelveReason::Done);
    game.delegation.recruitment.finish(&approach.player_id);
    record(
        game,
        Duty::PlayerRecruitment,
        "delegation.log.recruitNoLongerNeeded",
        vec![param("player", name), param("position", &approach.need)],
        DecisionOutcome::Executed,
    );
}

/// The manager said no to a signing: the assistant sets the player aside for a good while.
pub(super) fn on_declined(game: &mut Game, player_id: &str) {
    let until = after(game, SHELVE_DECLINED_DAYS);
    game.delegation
        .recruitment
        .shelve(player_id, &until, ShelveReason::ManagerDeclined);
}

/// The manager said yes to a signing: the bid is made at the fee, wage and length proposed, with
/// everyone's say intact. A club that asks for more, or a player who asks for other terms, leaves
/// the negotiation open for the assistant to carry on (and to put to the manager again if it
/// goes past what he approved).
pub(super) fn sign_approved(
    game: &mut Game,
    player_id: &str,
    fee: u64,
    wage: u32,
    years: u8,
) -> Result<(), String> {
    let player = game
        .players
        .iter()
        .find(|p| p.id == player_id)
        .cloned()
        .ok_or("be.error.playerNotFound")?;
    let name = player.match_name.clone();
    if player.team_id.is_none() {
        return free_agents::sign_approved(game, &player, wage, years);
    }
    let terms = TransferTerms {
        player_weekly_wage: wage,
        player_contract_years: years,
        ..TransferTerms::default()
    };
    let mut approach = ActiveApproach {
        player_id: player_id.to_string(),
        started: stamp(game),
        need: GROUP_NAMES[group_index(&player.natural_position)].to_string(),
        // What the manager approved is the ceiling: asked for more, the assistant asks again.
        max_fee: fee,
        next_fee: fee,
        wage,
        years,
        rounds: 0,
        role: String::new(),
        gain: 0,
        reason: String::new(),
    };
    let outcome = make_transfer_bid_with_terms(game, player_id, fee, terms)?;
    approach.rounds = 1;
    match outcome.decision {
        TransferNegotiationDecision::Accepted => {
            finish_signed(game, &approach, &name, outcome.registration_date.as_deref());
            Ok(())
        }
        TransferNegotiationDecision::CounterOffer => {
            approach.next_fee = outcome.suggested_fee.unwrap_or(fee);
            game.delegation.recruitment.replace(approach);
            Ok(())
        }
        TransferNegotiationDecision::Rejected if outcome.is_terminal => {
            Err("be.error.delegation.signingRefusedByClub".to_string())
        }
        TransferNegotiationDecision::Rejected | TransferNegotiationDecision::PlayerTalks => {
            match outcome.player_demand {
                Some(demand) => {
                    approach.wage = demand.weekly_wage;
                    approach.years = u8::try_from(demand.contract_years).unwrap_or(0);
                    game.delegation.recruitment.replace(approach);
                    Ok(())
                }
                None => Err("be.error.delegation.signingRefusedByPlayer".to_string()),
            }
        }
    }
    .inspect_err(|_| {
        let until = after(game, SHELVE_CLUB_REFUSED_DAYS);
        game.delegation
            .recruitment
            .shelve(player_id, &until, ShelveReason::ClubRefused);
    })
}

#[cfg(test)]
mod tests {
    use super::super::assistant::tests::{game, staff_member};
    use super::super::delegation::{resolve_proposal, run_after_day};
    use super::*;
    use chrono::Duration;
    use domain::delegation::{DelegationLimits, ProposalAction};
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

    /// "team1" is short of defenders (the five it has are far below the rest of the side);
    /// "team2" has a surplus of them, two of them good, and is a smaller club.
    fn game_needing_a_defender() -> Game {
        let mut g = game(Some(80), 40);
        g.players.clear();
        let add = |g: &mut Game,
                   team: &str,
                   prefix: &str,
                   position: Position,
                   ovrs: &[u8],
                   value: u64| {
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
        add(
            &mut g,
            "team1",
            "k",
            Position::Goalkeeper,
            &[68, 64],
            800_000,
        );
        add(
            &mut g,
            "team1",
            "d",
            Position::Defender,
            &[50, 49, 48, 47, 46],
            300_000,
        );
        add(
            &mut g,
            "team1",
            "m",
            Position::Midfielder,
            &[74, 72, 70, 69, 68, 66],
            1_500_000,
        );
        add(
            &mut g,
            "team1",
            "f",
            Position::Forward,
            &[72, 70, 66],
            1_500_000,
        );
        add(
            &mut g,
            "team2",
            "ok",
            Position::Goalkeeper,
            &[60, 58, 56],
            400_000,
        );
        add(
            &mut g,
            "team2",
            "od",
            Position::Defender,
            &[68, 66],
            2_000_000,
        );
        add(
            &mut g,
            "team2",
            "ox",
            Position::Defender,
            &[54, 53, 52, 51],
            900_000,
        );
        add(
            &mut g,
            "team2",
            "om",
            Position::Midfielder,
            &[60; 6],
            400_000,
        );
        add(&mut g, "team2", "of", Position::Forward, &[60; 4], 400_000);
        g.season_context.transfer_window.status = TransferWindowStatus::Open;
        g.season_context.transfer_window.days_remaining = Some(30);
        for team in &mut g.teams {
            team.finance = 40_000_000;
            team.transfer_budget = 20_000_000;
            team.wage_budget = 80_000_000;
        }
        g.teams[0].starting_xi_ids = (0..11)
            .filter_map(|i| g.players.get(i).map(|p| p.id.clone()))
            .collect();
        g
    }

    fn delegate(g: &mut Game, confirm: bool, fee_ceiling: i64) {
        g.delegation.set(Duty::PlayerRecruitment, true, confirm);
        g.delegation.limits = DelegationLimits {
            max_transfer_fee: fee_ceiling,
            max_commitment: 20_000_000,
            ..DelegationLimits::default()
        };
    }

    fn visit(g: &mut Game) {
        run_after_day(g);
    }

    fn days_later(g: &mut Game, days: i64) {
        g.clock.current_date += Duration::days(days);
    }

    fn defenders_signed(g: &Game) -> Vec<String> {
        g.players
            .iter()
            .filter(|p| p.team_id.as_deref() == Some("team1") && p.id.starts_with('o'))
            .filter(|p| p.position == Position::Defender)
            .map(|p| p.id.clone())
            .collect()
    }

    fn sign_proposals(g: &Game) -> Vec<(String, u64)> {
        g.delegation
            .proposals
            .iter()
            .filter_map(|p| match &p.action {
                ProposalAction::SignPlayer { player_id, fee, .. } => {
                    Some((player_id.clone(), *fee))
                }
                _ => None,
            })
            .collect()
    }

    /// Scenario 8. Given a squad short at the back and a fee ceiling the manager has set
    /// When the assistant visits over a few weeks
    /// Then he signs a defender through the ordinary negotiation, within the ceiling, and asks for nothing.
    #[test]
    fn the_assistant_signs_a_suitable_player_within_the_limits_he_was_given() {
        let mut g = game_needing_a_defender();
        delegate(&mut g, false, 5_000_000);
        let cash = g.teams[0].finance;

        for _ in 0..8 {
            visit(&mut g);
            days_later(&mut g, 3);
            // The turn registers agreed deals every day; a deal he agreed waits for its date.
            for _ in 0..3 {
                crate::transfers::process_pending_transfer_registrations(&mut g);
            }
        }

        // A defence of 46 to 50 needs two good defenders, and the club's two best targets are the
        // ones he signs: not the four lesser ones on the same list, not a third.
        let signed = defenders_signed(&g);
        assert_eq!(
            signed.len(),
            2,
            "the two good defenders, not a shopping spree: {signed:?}"
        );
        assert!(signed.contains(&"od0".to_string()) && signed.contains(&"od1".to_string()));
        assert!(g.teams[0].finance < cash, "he was paid for");
        // The ceiling is on each deal: every fee in the history is within it.
        let fees: Vec<u64> = g
            .delegation
            .log
            .iter()
            .filter(|e| e.duty == Duty::PlayerRecruitment)
            .filter_map(|e| e.params.iter().find(|(k, _)| k == "fee"))
            .filter_map(|(_, fee)| fee.parse().ok())
            .collect();
        assert!(
            fees.len() >= 2,
            "both defenders are in the history: {fees:?}"
        );
        assert!(
            fees.iter().all(|fee| *fee <= 5_000_000),
            "within the ceiling: {fees:?}"
        );
        assert!(
            g.delegation.proposals.is_empty(),
            "nothing needed the manager"
        );
        assert!(
            g.delegation
                .log
                .iter()
                .any(|e| e.title_key == "delegation.log.recruitScheduled"),
            "the log says the deal is scheduled for its registration date, not that he is signed"
        );
        assert!(
            g.delegation.recruitment.active.is_empty(),
            "the negotiation is closed"
        );
    }

    /// Scenario 9. Given a ceiling below the price of any player worth buying
    /// When the assistant visits
    /// Then he proposes the signing instead, and nothing is spent or moved.
    #[test]
    fn a_deal_above_his_limits_is_proposed_not_executed() {
        let mut g = game_needing_a_defender();
        delegate(&mut g, false, 100_000);
        let cash = g.teams[0].finance;

        for _ in 0..4 {
            visit(&mut g);
            days_later(&mut g, 3);
        }

        let proposals = sign_proposals(&g);
        assert!(!proposals.is_empty(), "the manager is asked");
        assert!(defenders_signed(&g).is_empty());
        assert_eq!(g.teams[0].finance, cash);
        assert!(
            g.players.iter().all(|p| p.transfer_offers.is_empty()),
            "no bid was made"
        );
    }

    /// The default ceiling is zero. A manager who has handed the duty over but set no ceiling
    /// is never charged: every signing is a proposal.
    #[test]
    fn with_the_default_ceiling_nothing_is_ever_executed() {
        let mut g = game_needing_a_defender();
        // The duty acts alone, but the manager has given the assistant no ceiling and no Total
        // authority.
        g.delegation.set(Duty::PlayerRecruitment, true, false);
        assert_eq!(g.delegation.limits.max_transfer_fee, 0);
        assert!(!g.delegation.limits.finance_bound);
        let cash = g.teams[0].finance;

        for _ in 0..10 {
            visit(&mut g);
            days_later(&mut g, 3);
        }

        assert!(defenders_signed(&g).is_empty());
        assert_eq!(g.teams[0].finance, cash);
        assert!(!sign_proposals(&g).is_empty());
    }

    /// When the duty asks to be consulted, even a cheap signing within every ceiling is a proposal.
    #[test]
    fn a_duty_that_asks_for_approval_proposes_even_within_the_ceiling() {
        let mut g = game_needing_a_defender();
        delegate(&mut g, true, 50_000_000);

        visit(&mut g);

        assert!(!sign_proposals(&g).is_empty());
        assert!(defenders_signed(&g).is_empty());
    }

    /// When the duty is not delegated the assistant does not touch the market at all.
    #[test]
    fn an_undelegated_duty_does_nothing() {
        let mut g = game_needing_a_defender();
        g.delegation.limits.max_transfer_fee = 50_000_000;

        for _ in 0..4 {
            visit(&mut g);
            days_later(&mut g, 3);
        }

        assert!(g.delegation.proposals.is_empty());
        assert!(g.players.iter().all(|p| p.transfer_offers.is_empty()));
        assert!(g.delegation.recruitment.approaches.is_empty());
    }

    /// Scenario 10. Given a proposal the manager turns down
    /// When the assistant keeps visiting for two months
    /// Then he never puts the same player to him again.
    #[test]
    fn a_declined_proposal_is_not_repeated() {
        let mut g = game_needing_a_defender();
        delegate(&mut g, true, 50_000_000);
        visit(&mut g);
        let (declined, _) = sign_proposals(&g).into_iter().next().expect("a proposal");
        let proposal_id = g.delegation.proposals[0].id.clone();

        resolve_proposal(&mut g, &proposal_id, false).unwrap();
        for _ in 0..20 {
            days_later(&mut g, 3);
            visit(&mut g);
        }

        assert!(
            sign_proposals(&g)
                .iter()
                .all(|(player, _)| *player != declined),
            "{declined} came back"
        );
        assert!(
            g.delegation.recruitment.is_shelved(&declined, &stamp(&g)) || {
                // Past the shelf the assistant may look again, but that is more than the two
                // months asked about: the window above is 60 days and the shelf is 90.
                false
            }
        );
    }

    /// Given an approved proposal
    /// When the manager says yes
    /// Then the bid goes through the ordinary negotiation: it may be signed, or left open for the
    ///      assistant to carry on, but the club is never charged more than was approved.
    #[test]
    fn an_approved_proposal_is_bid_through_the_normal_negotiation() {
        let mut g = game_needing_a_defender();
        delegate(&mut g, true, 50_000_000);
        visit(&mut g);
        let (player, fee) = sign_proposals(&g).into_iter().next().expect("a proposal");
        let proposal_id = g.delegation.proposals[0].id.clone();
        let cash = g.teams[0].finance;

        resolve_proposal(&mut g, &proposal_id, true).unwrap();

        let moved = g
            .players
            .iter()
            .find(|p| p.id == player)
            .is_some_and(|p| p.team_id.as_deref() == Some("team1"));
        let negotiating = g.delegation.recruitment.is_active(&player);
        assert!(moved || negotiating, "signed, or still being negotiated");
        assert!(cash - g.teams[0].finance <= i64::try_from(fee).unwrap());
        assert!(
            g.delegation
                .log
                .iter()
                .any(|e| e.outcome == DecisionOutcome::Approved)
        );
    }

    /// The assistant sells nobody and lists nobody, whatever the mode.
    #[test]
    fn the_assistant_never_sells_or_lists_a_player() {
        let mut g = game_needing_a_defender();
        delegate(&mut g, false, 50_000_000);
        let squad_before: Vec<(String, bool, bool)> = g
            .players
            .iter()
            .filter(|p| p.team_id.as_deref() == Some("team1"))
            .map(|p| (p.id.clone(), p.transfer_listed, p.loan_listed))
            .collect();

        for _ in 0..12 {
            visit(&mut g);
            days_later(&mut g, 3);
        }

        for (id, listed, loan_listed) in squad_before {
            let now = g.players.iter().find(|p| p.id == id).unwrap();
            assert_eq!(now.team_id.as_deref(), Some("team1"), "{id} was sold");
            assert_eq!(
                (now.transfer_listed, now.loan_listed),
                (listed, loan_listed)
            );
        }
    }

    /// Given a squad with no need
    /// When the assistant visits
    /// Then he does not shop.
    #[test]
    fn a_squad_without_a_need_buys_nobody() {
        let mut g = game_needing_a_defender();
        for p in g.players.iter_mut().filter(|p| p.id.starts_with('d')) {
            p.ovr = 72;
        }
        // And a squad of the size the manager asks for (three keepers, eight defenders, eight
        // midfielders and six forwards), deep enough that nobody is missed behind the eleven.
        for (id, position, ovr) in [
            ("k2", Position::Goalkeeper, 64),
            ("d5", Position::Defender, 70),
            ("d6", Position::Defender, 69),
            ("d7", Position::Defender, 68),
            ("m6", Position::Midfielder, 68),
            ("m7", Position::Midfielder, 66),
            ("f3", Position::Forward, 68),
            ("f4", Position::Forward, 66),
            ("f5", Position::Forward, 66),
        ] {
            g.players.push(member(id, "team1", position, ovr, 300_000));
        }
        delegate(&mut g, false, 50_000_000);

        for _ in 0..4 {
            visit(&mut g);
            days_later(&mut g, 3);
        }

        assert!(g.delegation.recruitment.approaches.is_empty());
        assert!(g.delegation.proposals.is_empty());
    }

    /// Without an assistant in post nothing runs, as for every other duty.
    #[test]
    fn nothing_is_recruited_without_an_assistant() {
        let mut g = game_needing_a_defender();
        g.staff
            .retain(|s| s.post() != domain::staff::StaffPost::AssistantManager);
        delegate(&mut g, false, 50_000_000);
        let _ = staff_member;

        visit(&mut g);

        assert!(g.delegation.recruitment.approaches.is_empty());
    }

    /// The memory is plain data: it survives a round trip through JSON with every field set.
    #[test]
    fn the_recruitment_memory_round_trips() {
        let mut g = game_needing_a_defender();
        delegate(&mut g, true, 50_000_000);
        visit(&mut g);
        g.delegation.recruitment.replace(ActiveApproach {
            player_id: "od0".into(),
            started: "2026-08-01".into(),
            need: "Defender".into(),
            max_fee: 3_000_000,
            next_fee: 2_200_000,
            wage: 9_500,
            years: 4,
            rounds: 2,
            role: "CenterBack".into(),
            gain: 12,
            reason: "depth".into(),
        });
        let json = serde_json::to_string(&g.delegation).unwrap();
        let back: domain::delegation::DelegationState = serde_json::from_str(&json).unwrap();
        assert_eq!(back, g.delegation);
        assert!(!back.recruitment.shelved.is_empty());
    }

    /// Given an assistant who is chasing a defender for a gap in the back four
    /// When the manager signs six good defenders himself (a back four and cover as good as the target),
    /// and the assistant's next visit comes
    /// Then he stops chasing, says why in the history, bids nothing, and does not shop for the same gap
    /// again: the manager's own signing changed the squad's needs and the assistant read them again.
    #[test]
    fn a_manual_signing_that_mends_the_need_ends_the_chase() {
        let mut g = game_needing_a_defender();
        g.delegation.set(Duty::PlayerRecruitment, true, false);
        g.delegation.limits.max_transfer_fee = 50_000_000;
        g.delegation.recruitment.replace(ActiveApproach {
            player_id: "od0".into(),
            started: stamp(&g),
            need: "Defender".into(),
            max_fee: 3_000_000,
            next_fee: 2_500_000,
            wage: 0,
            years: 0,
            rounds: 1,
            role: "CenterBack".into(),
            gain: 18,
            reason: "starter".into(),
        });
        // The manager signs six defenders for the club himself: a back four and two as good as the
        // man being chased on the bench.
        for (id, ovr) in [
            ("mine0", 74),
            ("mine1", 73),
            ("mine2", 72),
            ("mine3", 71),
            ("mine4", 70),
            ("mine5", 69),
        ] {
            g.players
                .push(member(id, "team1", Position::Defender, ovr, 1_000_000));
        }

        visit(&mut g);

        assert!(
            !g.delegation.recruitment.is_active("od0"),
            "the chase is over (the forwards the squad is also short of are another matter)"
        );
        assert!(
            g.delegation
                .log
                .iter()
                .any(|e| e.title_key == "delegation.log.recruitNoLongerNeeded"),
            "{:?}",
            g.delegation
                .log
                .iter()
                .map(|e| &e.title_key)
                .collect::<Vec<_>>()
        );
        let od0 = g.players.iter().find(|p| p.id == "od0").unwrap();
        assert!(od0.transfer_offers.is_empty(), "no bid was made");
        assert!(g.delegation.recruitment.is_shelved("od0", &stamp(&g)));
    }
}
