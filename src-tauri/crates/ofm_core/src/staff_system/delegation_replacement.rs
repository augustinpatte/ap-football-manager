//! The exchange: a clearly better player bought in place of one who leaves.
//!
//! An ambitious buyer looks for a better player even where the squad has no need. Whether he may
//! then *buy* him is a different question: with the senior list full (or the squad at its
//! comfortable size) a signing needs a place, and a place only comes from a departure. This module
//! turns the first into the second without inventing a way to move players:
//!
//! 1. **Assess.** The best realistic target is found as for any upgrade. The player who would make
//!    room for him is an own senior of the same group whom the side hardly misses
//!    ([`SaleCase::surplus`](crate::squad_intelligence::impact::SaleCase)), is not protected, is
//!    not holding up the squad floor, and whose exchange for the target still clears the
//!    ambitious floor *on the squad that would remain*.
//! 2. **Make room.** The outgoing player is listed through the listing duty's own authority: under
//!    Total authority the assistant lists him, otherwise the manager is asked, once. A held
//!    return place of a fringe loanee is given up in the same way by the existing room-making.
//!    A club's offer is then judged by the selling stance exactly as for any listed player; there
//!    is no swap and no proceeds are assumed.
//! 3. **Buy.** Only once he has gone is the target approached, by the ordinary recruitment
//!    pipeline, with all its price, consent, budget and approval rules.
//!
//! **SWITCHED OFF in the game (`EXCHANGE_ENABLED`).** The matched careers of GAMEPLAY28.1 (Burnley,
//! seeds 101-112, 420 days, a protocol written before the results) made 11 completed exchanges.
//! The eleven's true rating did not change in any of them, the best eighteen fell by 0.025 on
//! average (two of eleven raised it) and the horizon figures leaned the wrong way (eleven -0.14,
//! best eighteen -0.18, neither interval inside its margin). The model values a swap the matches do
//! not show. The machinery below is tested and kept, and the game does not use it: no plan is made,
//! no player is listed for it, and a plan saved by an earlier build is given up. To turn it back on,
//! the model's read of an exchange has to agree with true ratings on a protocol like
//! `docs/validation/gameplay28-1-delegation-protocol.md`.
//!
//! The plan is saved with the career. Every visit it is checked again, and given up, with the
//! assistant's own listing taken back, on an injury, a protected or needed outgoing player, a
//! changed stance, an expired window, a cash shortfall, a refusal of the manager or the days
//! running out. A given-up target is set aside, so the same plan is not made again the next day.

use domain::delegation::{
    ACTIVE_APPROACH_CAPACITY, DecisionOutcome, Duty, ProposalAction, ReplacementPlan,
    ReplacementStage, SearchSummary, ShelveReason,
};
use domain::negotiation_policy::BuyingStance;
use domain::player::{Player, SquadRole};

use super::delegation::{books_of, date, log, param, record, stamp};
use super::delegation_internal::{self as internal, name_of};
use super::delegation_listing as listing;
use super::delegation_plan::SquadPlan;
use super::delegation_policy::{Authorization, authorize_sale};
use super::delegation_recruitment::after;
use super::delegation_search::{
    self as search, AMBITION_MIN_GAIN, Eye, Target, Want, perceived, read_squad,
};
use super::delegation_stance::Urgency;
use crate::game::Game;
use crate::squad_floor::group_index;
use crate::squad_intelligence::ClubSquad;
use crate::squad_intelligence::impact::{MIN_GAIN, Marginal};

/// Whether the exchange runs in the game. Off: see the module documentation for the evidence.
pub(super) const EXCHANGE_ENABLED: bool = false;

/// The unit tests exercise the machinery; the game does not run it.
fn exchange_enabled() -> bool {
    EXCHANGE_ENABLED || cfg!(test)
}

/// The reason a proposal carries when it was made for an exchange: nothing else uses it.
pub(super) const LIST_FOR_EXCHANGE_REASON: &str = "delegation.reason.listForExchange";

/// Days a plan may wait for the outgoing player to go, and, once he has, for the target to be
/// approached.
const PLAN_LIFETIME_DAYS: u64 = 45;
const BUYING_LIFETIME_DAYS: u64 = 30;
/// A target given up on is not planned for again for this long.
const SET_ASIDE_DAYS: u64 = 60;
/// Days between two assessments that found nothing to do.
const ASSESS_EVERY_DAYS: i64 = 7;
/// Two exchanges that add this little apart add the same.
const SAME_GAIN: f32 = 0.01;
/// Own players weighed as the outgoing one, least missed first.
const OUTGOING_CANDIDATES: usize = 6;

/// Whether an exchange is worth making: it clears the ambitious floor over the model's horizon,
/// **and** the incoming player starts and improves the side this season. A forecast alone (a
/// younger player who will be better) is not enough to give up a player who is as good today:
/// the matched careers showed exchanges the horizon valued at +6 that left the eleven's true
/// rating unchanged and the best eighteen lower.
pub(super) fn is_worth_making(exchange: &Marginal) -> bool {
    exchange.gain >= AMBITION_MIN_GAIN
        && exchange.now_gain >= MIN_GAIN
        && exchange.starts_at.is_some()
}

fn blocked(tally: &mut SearchSummary, blocker: &str) {
    tally.exchange_blocker = blocker.to_string();
}

fn player<'a>(game: &'a Game, player_id: &str) -> Option<&'a Player> {
    game.players.iter().find(|p| p.id == player_id)
}

/// Whether the club still holds him: owned and at the club, or his return place held for him.
fn is_at_the_club(game: &Game, team_id: &str, player_id: &str) -> bool {
    player(game, player_id).is_some_and(|p| {
        p.team_id.as_deref() == Some(team_id) || crate::transfers::holds_return_place(p, team_id)
    })
}

/// Why the plan no longer stands, as the last part of a log key. `None` while it does.
fn why_invalid(game: &Game, team_id: &str, plan: &ReplacementPlan) -> Option<&'static str> {
    if game.delegation.negotiation.buying != BuyingStance::Ambitious {
        return Some("stance");
    }
    if !crate::transfers::transfer_window_is_open(game) {
        return Some("windowClosed");
    }
    if stamp(game) > plan.expires {
        return Some("expired");
    }
    let Some(target) = player(game, &plan.target_id) else {
        return Some("targetGone");
    };
    if target.retired
        || target.team_id.as_deref() == Some(team_id)
        || target.active_loan.is_some()
        || game
            .delegation
            .recruitment
            .is_shelved(&target.id, &stamp(game))
    {
        return Some("targetGone");
    }
    if target.injury.is_some() {
        return Some("targetInjured");
    }
    if target.team_id.is_some()
        && i64::try_from(target.market_value)
            .is_ok_and(|value| value > books_of(game, team_id).transfer_cash)
    {
        return Some("unaffordable");
    }
    if plan.stage == ReplacementStage::MakingRoom {
        return why_outgoing_is_kept(game, team_id, plan);
    }
    None
}

fn named_in_the_eleven(game: &Game, team_id: &str, player_id: &str) -> bool {
    game.teams
        .iter()
        .find(|team| team.id == team_id)
        .is_some_and(|team| team.starting_xi_ids.iter().any(|id| id == player_id))
}

/// The outgoing player may no longer be let go.
fn why_outgoing_is_kept(
    game: &Game,
    team_id: &str,
    plan: &ReplacementPlan,
) -> Option<&'static str> {
    let outgoing = player(game, &plan.outgoing_id)?;
    if game.delegation.is_protected(&outgoing.id) {
        return Some("outgoingProtected");
    }
    let on_loan_place = outgoing.team_id.as_deref() != Some(team_id);
    if on_loan_place {
        return None;
    }
    // A player the manager has named in his eleven is not the assistant's to move.
    if named_in_the_eleven(game, team_id, &outgoing.id) {
        return Some("outgoingStarter");
    }
    if outgoing
        .injury
        .as_ref()
        .is_some_and(|injury| injury.days_remaining > 0)
        && !outgoing.transfer_listed
    {
        // An injured player sells badly and the plan would wait on him for nothing.
        return Some("outgoingInjured");
    }
    if crate::squad_floor::departure_would_leave_short(game, &outgoing.id).is_some() {
        return Some("squadFloor");
    }
    None
}

/// The outgoing player's exchange for the target still clears the ambitious floor, and he is
/// still someone the side hardly misses. Read on today's squad.
fn exchange_still_holds(
    game: &Game,
    team_id: &str,
    eye: Eye<'_>,
    plan: &ReplacementPlan,
) -> Option<&'static str> {
    if plan.stage != ReplacementStage::MakingRoom {
        return None;
    }
    let outgoing = player(game, &plan.outgoing_id)?;
    if outgoing.team_id.as_deref() != Some(team_id) {
        return None;
    }
    let (Some(squad), Some(target)) = (
        read_squad(game, team_id, eye),
        player(game, &plan.target_id),
    ) else {
        return Some("targetGone");
    };
    if !squad.sale(&plan.outgoing_id).surplus {
        return Some("outgoingNeeded");
    }
    let (_, blur) = perceived(game, eye, target);
    match squad.exchange(target, blur, &plan.outgoing_id) {
        Some(exchange) if is_worth_making(&exchange) => None,
        _ => Some("noLongerBetter"),
    }
}

/// The history line for a plan given up, by what ended it. Several causes share a line where the
/// manager's reading is the same ("the squad or your instructions changed").
fn cancelled_key(why: &str) -> &'static str {
    match why {
        "windowClosed" => "delegation.log.exchangeCancelled.windowClosed",
        "expired" => "delegation.log.exchangeCancelled.expired",
        "targetInjured" => "delegation.log.exchangeCancelled.targetInjured",
        "unaffordable" => "delegation.log.exchangeCancelled.unaffordable",
        "declined" => "delegation.log.exchangeCancelled.declined",
        "targetUnavailable" => "delegation.log.exchangeCancelled.unavailable",
        "switchedOff" => "delegation.log.exchangeCancelled.switchedOff",
        _ => "delegation.log.exchangeCancelled.changed",
    }
}

/// Gives the plan up: the assistant's own listing is taken back, a request still open to the
/// manager is withdrawn, the target is set aside and the manager can read why.
fn cancel(game: &mut Game, plan: &ReplacementPlan, why: &str) {
    game.delegation.recruitment.replacement = None;
    if plan.listed_by_assistant && game.delegation.sales.listed.contains(&plan.outgoing_id) {
        listing::delist(game, &plan.outgoing_id);
    }
    game.delegation.proposals.retain(|p| {
        !matches!(&p.action,
            ProposalAction::ListForSale { player_id } if *player_id == plan.outgoing_id
                && p.reason_key == LIST_FOR_EXCHANGE_REASON)
    });
    let until = after(game, SET_ASIDE_DAYS);
    game.delegation
        .recruitment
        .shelve(&plan.target_id, &until, ShelveReason::NotPossible);
    record(
        game,
        Duty::PlayerRecruitment,
        cancelled_key(why),
        vec![
            param("player", name_of(game, &plan.target_id)),
            param("outgoing", name_of(game, &plan.outgoing_id)),
        ],
        DecisionOutcome::LeftToManager,
    );
    if let Some(search) = game.delegation.recruitment.last_search.as_mut() {
        search.exchange_blocker = why.to_string();
    }
}

/// Takes out of the game everything an exchange left behind in a save written by a build that ran
/// it, when this one does not. Returns whether anything was removed.
///
/// `tend` can only do this from the recruitment duty, which does not run while that duty is
/// Manual, switched off or without an assistant, and meanwhile other duties read the plan: the
/// offers duty lets its outgoing player go, the listing duty keeps him on the list, the manager's
/// inbox still holds the assistant's request to list him. So it is done on every day and on every
/// load, whatever is delegated. Only what the exchange made is removed: its plan, the assistant's
/// own listing made for it, and proposals whose reason is the exchange's. A player the manager
/// listed, an ordinary proposal about the same player and an approach already open through the
/// normal pipeline (with its own price, consent and place rules) are other decisions and stay.
pub(super) fn retire_when_switched_off(game: &mut Game) -> bool {
    if exchange_enabled() {
        return false;
    }
    let proposals = game.delegation.proposals.len();
    game.delegation
        .proposals
        .retain(|proposal| proposal.reason_key != LIST_FOR_EXCHANGE_REASON);
    let withdrew_requests = game.delegation.proposals.len() != proposals;
    let Some(plan) = game.delegation.recruitment.replacement.take() else {
        return withdrew_requests;
    };
    if plan.listed_by_assistant && game.delegation.sales.listed.contains(&plan.outgoing_id) {
        listing::delist(game, &plan.outgoing_id);
    }
    // The target was not wrongly chosen as a player: it is not set aside, so the ordinary search
    // may still want him.
    record(
        game,
        Duty::PlayerRecruitment,
        cancelled_key("switchedOff"),
        vec![
            param("player", name_of(game, &plan.target_id)),
            param("outgoing", name_of(game, &plan.outgoing_id)),
        ],
        DecisionOutcome::LeftToManager,
    );
    true
}

/// Moves the plan along: makes the outgoing player's departure possible, or, once he has gone,
/// returns the target for the ordinary pipeline to approach. Called at the top of every visit.
pub(super) fn tend(game: &mut Game, team_id: &str, eye: Eye<'_>) -> Option<Target> {
    let mut plan = game.delegation.recruitment.replacement.clone()?;
    if !exchange_enabled() {
        // Normally already done before the day's duties ([`retire_when_switched_off`]); kept so
        // this entry point is safe on its own.
        retire_when_switched_off(game);
        return None;
    }
    if let Some(why) = why_invalid(game, team_id, &plan)
        .or_else(|| exchange_still_holds(game, team_id, eye, &plan))
    {
        cancel(game, &plan, why);
        return None;
    }
    if plan.stage == ReplacementStage::MakingRoom {
        if is_at_the_club(game, team_id, &plan.outgoing_id) {
            make_room(game, team_id, &mut plan);
            if game.delegation.recruitment.replacement.is_some() {
                game.delegation.recruitment.replacement = Some(plan);
            }
            return None;
        }
        // He has gone by the ordinary road: a club's offer judged by the selling stance, the
        // manager's own sale, or a place given up. The place is free; the days restart.
        plan.stage = ReplacementStage::Buying;
        plan.expires = after(game, BUYING_LIFETIME_DAYS);
        log(
            game,
            Duty::PlayerRecruitment,
            "delegation.log.exchangeRoomMade",
            vec![
                param("player", name_of(game, &plan.target_id)),
                param("outgoing", name_of(game, &plan.outgoing_id)),
            ],
        );
        game.delegation.recruitment.replacement = Some(plan.clone());
    }
    buy(game, team_id, eye, &plan)
}

/// The room-making step. Under Total authority the assistant lists the outgoing player (or gives
/// up the held place); otherwise the manager is asked once, and a refusal ends the plan.
fn make_room(game: &mut Game, team_id: &str, plan: &mut ReplacementPlan) {
    let Some(outgoing) = player(game, &plan.outgoing_id) else {
        return;
    };
    let on_loan_place = outgoing.team_id.as_deref() != Some(team_id);
    let listed = outgoing.transfer_listed;
    if plan.asked && !pending_request(game, plan) && (on_loan_place || !listed) {
        // Asked, and neither answered yes nor still waiting: the manager said no, or let it lapse.
        let snapshot = plan.clone();
        cancel(game, &snapshot, "declined");
        return;
    }
    if on_loan_place {
        if !plan.asked {
            let squad_plan = SquadPlan::of(game, team_id);
            // Only a release that was taken (or a request for this very place now waiting) counts
            // as asked: otherwise the next visit would read "no answer" as a refusal.
            let acted = internal::make_room(game, team_id, &squad_plan);
            plan.asked = acted
                && (pending_request(game, plan)
                    || !is_at_the_club(game, team_id, &plan.outgoing_id));
        }
        return;
    }
    if listed {
        return;
    }
    let incoming = name_of(game, &plan.target_id);
    match authorize_sale(&game.delegation, Duty::Offers) {
        Authorization::Auto => {
            listing::list_for_exchange(game, &plan.outgoing_id, &incoming);
            plan.listed_by_assistant = true;
        }
        Authorization::NeedsApproval(_) => {
            if listing::propose_exchange_listing(game, &plan.outgoing_id, &incoming)
                || pending_request(game, plan)
            {
                plan.asked = true;
            }
        }
        Authorization::NotDelegated => {}
    }
}

/// A request to the manager about the outgoing player is still waiting for an answer.
fn pending_request(game: &Game, plan: &ReplacementPlan) -> bool {
    game.delegation.proposals.iter().any(|p| {
        matches!(&p.action,
            ProposalAction::ListForSale { player_id }
            | ProposalAction::ReleaseReturnPlace { player_id } if *player_id == plan.outgoing_id)
    })
}

/// The place is free: the target, on the assistant's terms as they stand today.
fn buy(game: &mut Game, team_id: &str, eye: Eye<'_>, plan: &ReplacementPlan) -> Option<Target> {
    if game.delegation.recruitment.active.len() >= ACTIVE_APPROACH_CAPACITY {
        return None;
    }
    let squad = read_squad(game, team_id, eye)?;
    let squad_plan = SquadPlan::of(game, team_id);
    let want = Want {
        group: group_index(
            &player(game, &plan.target_id)
                .map(|p| p.natural_position.clone())
                .unwrap_or_default(),
        ),
        role: plan.role.clone(),
        urgency: Urgency::Quality,
        scan: true,
        exchange: false,
    };
    let mut tally = SearchSummary {
        date: stamp(game),
        looked_for_upgrades: true,
        ..SearchSummary::default()
    };
    let found = search::target_for(
        game,
        team_id,
        eye,
        (&squad, &squad_plan),
        &want,
        &plan.target_id,
        &mut tally,
    );
    match found {
        Some(target) => {
            // From here the ordinary negotiation owns him: its own memory carries it on.
            game.delegation.recruitment.replacement = None;
            Some(target)
        }
        None => {
            let snapshot = plan.clone();
            cancel(game, &snapshot, "targetUnavailable");
            None
        }
    }
}

/// The outgoing player for `target`: the own senior of his group the side least misses, whose
/// exchange clears the floor on the squad that would remain. A held return place of a fringe
/// loanee comes first, as the cheapest room there is.
fn choose_outgoing(
    game: &Game,
    team_id: &str,
    eye: Eye<'_>,
    squad: &ClubSquad,
    squad_plan: &SquadPlan,
    target: &Player,
) -> Option<(String, i32)> {
    let (_, blur) = perceived(game, eye, target);
    let group = group_index(&target.natural_position);
    let today = stamp(game);
    let gain_of = |outgoing: &str| -> Option<f32> {
        squad
            .exchange(target, blur, outgoing)
            .filter(is_worth_making)
            .map(|exchange| exchange.gain)
    };
    // A fringe loanee's held return place is the cheapest room there is: nobody is sold for it.
    // It helps only where the list is full of places, so it is looked at first only then.
    if crate::transfers::signing_place_refusal(game, team_id, "").is_some()
        && let Some(id) = internal::fringe_place_id(game, team_id, squad_plan)
        && let Some(marginal) = squad.signing(target, blur)
        && is_worth_making(&marginal)
    {
        return Some((
            id,
            (marginal.gain * crate::squad_intelligence::model::SLOTS as f32).round() as i32,
        ));
    }
    let mut own: Vec<(&Player, f32)> = game
        .players
        .iter()
        .filter(|p| {
            p.team_id.as_deref() == Some(team_id)
                && p.squad_role == SquadRole::Senior
                && !p.retired
                && p.active_loan.is_none()
                && group_index(&p.natural_position) == group
                && !game.delegation.is_protected(&p.id)
                && !named_in_the_eleven(game, team_id, &p.id)
                && !game.delegation.sales.is_shelved(&p.id, &today)
                && !crate::transfers::player_has_pending_registration(p)
                && crate::squad_floor::departure_would_leave_short(game, &p.id).is_none()
        })
        .map(|p| (p, squad.sale(&p.id)))
        .filter(|(_, case)| case.surplus)
        .map(|(p, case)| (p, case.loss))
        .collect();
    // The least missed first; among those the side does not miss at all, the weakest, so the
    // few weighed are the ones a club would let go rather than the first alphabetically.
    own.sort_by(|a, b| {
        a.1.total_cmp(&b.1)
            .then_with(|| a.0.ovr.cmp(&b.0.ovr))
            .then_with(|| a.0.id.cmp(&b.0.id))
    });
    // The most the exchange adds; between two that add the same (to within the model's own
    // noise) the one the side misses least, which the sort above already puts first.
    let mut best: Option<(String, f32)> = None;
    for (candidate, _) in own.into_iter().take(OUTGOING_CANDIDATES) {
        if let Some(gain) = gain_of(&candidate.id)
            && best
                .as_ref()
                .is_none_or(|(_, held)| gain > *held + SAME_GAIN)
        {
            best = Some((candidate.id.clone(), gain));
        }
    }
    if let Some((id, gain)) = best {
        return Some((
            id,
            (gain * crate::squad_intelligence::model::SLOTS as f32).round() as i32,
        ));
    }
    None
}

/// Looks for an exchange when the only wants are for a better player the squad has no place for.
/// Makes the plan (and takes its first step) or says what stands in the way.
pub(super) fn assess(
    game: &mut Game,
    team_id: &str,
    eye: Eye<'_>,
    (squad, squad_plan): (&ClubSquad, &SquadPlan),
    wants: &[Want],
    tally: &mut SearchSummary,
) {
    if !exchange_enabled() {
        return;
    }
    if !crate::transfers::transfer_window_is_open(game) {
        blocked(tally, "windowClosed");
        return;
    }
    let Some((target, want)) =
        search::choose_target(game, team_id, eye, squad, squad_plan, wants, tally)
    else {
        return;
    };
    let Some(target_player) = player(game, &target.player_id) else {
        return;
    };
    let Some((outgoing, gain)) =
        choose_outgoing(game, team_id, eye, squad, squad_plan, target_player)
    else {
        blocked(tally, "noExpendable");
        return;
    };
    let today = stamp(game);
    let mut plan = ReplacementPlan {
        target_id: target.player_id.clone(),
        outgoing_id: outgoing,
        stage: ReplacementStage::MakingRoom,
        role: want.role.clone(),
        gain,
        started: today,
        expires: after(game, PLAN_LIFETIME_DAYS),
        listed_by_assistant: false,
        asked: false,
    };
    log(
        game,
        Duty::PlayerRecruitment,
        "delegation.log.exchangePlanned",
        vec![
            param("player", name_of(game, &plan.target_id)),
            param("outgoing", name_of(game, &plan.outgoing_id)),
            param("position", &plan.role),
            param("gain", plan.gain),
        ],
    );
    make_room(game, team_id, &mut plan);
    let waiting = waiting_for(game, &plan);
    game.delegation.recruitment.replacement = Some(plan);
    blocked(tally, waiting);
}

/// What a plan in the making-room stage is waiting for, as the manager is told.
pub(super) fn waiting_for(game: &Game, plan: &ReplacementPlan) -> &'static str {
    if plan.stage == ReplacementStage::Buying {
        return "";
    }
    if pending_request(game, plan) {
        "awaitingApproval"
    } else if !player(game, &plan.outgoing_id).is_some_and(|p| p.transfer_listed)
        && matches!(
            authorize_sale(&game.delegation, Duty::Offers),
            Authorization::NotDelegated
        )
    {
        "needsManager"
    } else {
        "waitingForBuyer"
    }
}

/// Whether an assessment that found nothing was made too recently to be made again.
pub(super) fn assessed_recently(game: &Game) -> bool {
    game.delegation
        .recruitment
        .last_search
        .as_ref()
        .is_some_and(|last| {
            !last.exchange_blocker.is_empty()
                && chrono::NaiveDate::parse_from_str(&last.date, "%Y-%m-%d")
                    .is_ok_and(|day| (date(game) - day).num_days() < ASSESS_EVERY_DAYS)
        })
}
