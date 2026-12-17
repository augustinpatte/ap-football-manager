//! Why the assistant is, or is not, recruiting: the one reading the screens show.
//!
//! It is the recruiter's own plan and the registration projection, put in words the manager can act
//! on. Groups, counts, money and dates only: nothing about a player the club has not scouted. The
//! history stays where it is, in the delegation log.

use domain::delegation::{Duty, ProposalAction, SearchSummary};
use domain::negotiation_policy::{BuyingStance, SellingStance};
use serde::Serialize;

use super::delegation::{assistant_of, books_of};
use super::delegation_plan::{GROUP_NAMES, SquadPlan};
use super::delegation_search::{Eye, all_wants, read_squad, upgrade_scan, wants};
use super::delegation_stance::Urgency;
use crate::game::Game;

/// One group of the squad against what the manager asked for.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GroupStatus {
    pub group: String,
    /// Players the club will have, counting agreed arrivals and departures.
    pub have: usize,
    pub want: usize,
    pub urgent: bool,
}

/// Something the assistant is looking for.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PriorityStatus {
    pub group: String,
    /// `urgent`, `depth` or `quality`.
    pub kind: String,
}

/// A negotiation in hand.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TalkStatus {
    pub player_id: String,
    pub player_name: String,
    pub group: String,
}

/// Why nobody new is being approached.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Blocker {
    NotDelegated,
    NoAssistant,
    /// Free agents and the club's own players only.
    WindowClosed,
    NoPlace,
    NoTransferMoney,
    NoWageRoom,
}

/// An exchange the assistant is working through: the better player he wants to buy and the player
/// who has to leave first. Names and stages only.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExchangeStatus {
    pub target_name: String,
    pub outgoing_name: String,
    /// `makingRoom` or `buying`.
    pub stage: String,
    /// What the plan waits for: `awaitingApproval` (the manager's yes), `needsManager` (the
    /// assistant may not list a player and the manager has to), `waitingForBuyer`, or empty.
    pub waiting_for: String,
    pub expires: String,
    pub gain: i32,
}

/// What the recruitment duty is doing right now, in the order the manager can act on it. One of
/// these is always true, so the screen never has to say nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum RecruitmentPhase {
    /// The duty is not delegated or nobody is in post to run it.
    NotDelegated,
    /// A signing, loan, registration or place the manager has to answer.
    AwaitingApproval,
    /// A negotiation is open.
    Negotiating,
    /// A deal is agreed and waits for the player's registration.
    Registration,
    /// The window is shut: free agents and the club's own players only.
    WindowClosed,
    /// Somebody is wanted and the senior list has no place.
    WaitingForPlace,
    /// The squad has no need and the buyer is not looking beyond it.
    Healthy,
    /// An ambitious buyer looked for a better player and nobody who would make the side clearly
    /// better can be had.
    NoBetterPlayer,
    /// Somebody is wanted and what the club can read is out of reach (price, consent, wage).
    NoSuitableCandidate,
    /// Looking: nothing has been weighed yet this window.
    Searching,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RecruitmentStatus {
    /// The manager's buying and selling instructions, as the staff is using them.
    pub buying: BuyingStance,
    pub selling: SellingStance,
    pub phase: RecruitmentPhase,
    /// Signings, loans, registrations and places waiting for the manager's answer.
    pub approvals_waiting: usize,
    /// Offers for his players waiting for the manager's answer.
    pub offers_waiting: usize,
    pub delegated: bool,
    pub asks_first: bool,
    pub preferred_size: usize,
    /// Players the club will have, counting agreed arrivals and departures.
    pub planned_size: usize,
    pub usable_places: usize,
    pub transfer_money: i64,
    pub wage_room: i64,
    pub groups: Vec<GroupStatus>,
    pub priorities: Vec<PriorityStatus>,
    pub talks: Vec<TalkStatus>,
    pub blockers: Vec<Blocker>,
    pub window_opens_on: Option<String>,
    pub last_search: Option<SearchSummary>,
    /// The exchange in hand, when a better player waits on a departure.
    pub exchange: Option<ExchangeStatus>,
}

fn exchange_of(game: &Game) -> Option<ExchangeStatus> {
    let plan = game.delegation.recruitment.replacement.as_ref()?;
    let name = |id: &str| {
        game.players
            .iter()
            .find(|p| p.id == id)
            .map_or_else(|| id.to_string(), |p| p.match_name.clone())
    };
    Some(ExchangeStatus {
        target_name: name(&plan.target_id),
        outgoing_name: name(&plan.outgoing_id),
        stage: match plan.stage {
            domain::delegation::ReplacementStage::MakingRoom => "makingRoom",
            domain::delegation::ReplacementStage::Buying => "buying",
        }
        .to_string(),
        waiting_for: super::delegation_replacement::waiting_for(game, plan).to_string(),
        expires: plan.expires.clone(),
        gain: plan.gain,
    })
}

fn priorities(game: &Game, team_id: &str, plan: &SquadPlan) -> Vec<PriorityStatus> {
    let Some((assistant, rating)) = assistant_of(game, team_id) else {
        return Vec::new();
    };
    let eye = Eye {
        id: &assistant,
        rating,
    };
    let Some(squad) = read_squad(game, team_id, eye) else {
        return Vec::new();
    };
    all_wants(game, team_id, &squad, plan)
        .into_iter()
        .map(|want| PriorityStatus {
            group: GROUP_NAMES[want.group].to_string(),
            kind: match (want.urgency, want.scan) {
                (Urgency::Urgent, _) => "urgent",
                (Urgency::Depth, _) => "depth",
                (Urgency::Quality, false) => "quality",
                (Urgency::Quality, true) => "upgrade",
            }
            .to_string(),
        })
        .collect()
}

fn talks(game: &Game) -> Vec<TalkStatus> {
    game.delegation
        .recruitment
        .active
        .iter()
        .map(|approach| TalkStatus {
            player_id: approach.player_id.clone(),
            player_name: game
                .players
                .iter()
                .find(|p| p.id == approach.player_id)
                .map_or_else(|| approach.player_id.clone(), |p| p.match_name.clone()),
            group: approach.need.clone(),
        })
        .collect()
}

fn approvals_waiting(game: &Game) -> usize {
    game.delegation
        .proposals
        .iter()
        .filter(|p| {
            matches!(
                p.action,
                ProposalAction::SignPlayer { .. }
                    | ProposalAction::LoanPlayer { .. }
                    | ProposalAction::RegisterPlayer { .. }
                    | ProposalAction::PromoteYouth { .. }
                    | ProposalAction::ReleaseReturnPlace { .. }
            ) || p.reason_key == "delegation.reason.listForExchange"
        })
        .count()
}

fn offers_waiting(game: &Game) -> usize {
    game.delegation
        .proposals
        .iter()
        .filter(|p| p.duty == Duty::Offers)
        .count()
}

/// Which of the phases is true now. The order is the order of what the manager can do about it.
fn phase_of(game: &Game, team_id: &str, status: &PhaseInputs) -> RecruitmentPhase {
    if !status.delegated || status.no_assistant {
        return RecruitmentPhase::NotDelegated;
    }
    if status.approvals > 0 {
        return RecruitmentPhase::AwaitingApproval;
    }
    if status.talks > 0 {
        return RecruitmentPhase::Negotiating;
    }
    let arrivals_agreed = game.players.iter().any(|player| {
        player.team_id.as_deref() != Some(team_id)
            && crate::transfers::pending_places_reserved_by(player, team_id) > 0
    });
    if arrivals_agreed {
        return RecruitmentPhase::Registration;
    }
    let searched = status.last_search.as_ref();
    let waiting_for_place = status.usable_places == 0
        && (status.needs > 0
            || searched.is_some_and(|s| s.upgrade_waits_for_place)
            || game.delegation.recruitment.replacement.is_some());
    if !status.window_open && (status.needs > 0 || status.scan > 0) {
        return RecruitmentPhase::WindowClosed;
    }
    if waiting_for_place {
        return RecruitmentPhase::WaitingForPlace;
    }
    if status.needs == 0 && status.scan == 0 {
        return RecruitmentPhase::Healthy;
    }
    let weighed = searched.is_some_and(|s| s.weighed > 0);
    let none_better = searched.is_some_and(|s| s.no_better_player > 0);
    match (status.needs, weighed, none_better) {
        (0, false, true) | (0, true, true) => RecruitmentPhase::NoBetterPlayer,
        (_, true, _) => RecruitmentPhase::NoSuitableCandidate,
        _ => RecruitmentPhase::Searching,
    }
}

/// What [`phase_of`] reads, gathered once.
struct PhaseInputs {
    delegated: bool,
    no_assistant: bool,
    approvals: usize,
    talks: usize,
    window_open: bool,
    usable_places: usize,
    needs: usize,
    scan: usize,
    last_search: Option<SearchSummary>,
}

/// The recruitment status of the manager's club; `None` when he has no club.
pub fn recruitment_status(game: &Game) -> Option<RecruitmentStatus> {
    let team_id = game.manager.team_id.as_deref()?;
    let team = game.teams.iter().find(|t| t.id == team_id)?;
    let plan = SquadPlan::of(game, team_id);
    let books = books_of(game, team_id);
    let places = crate::senior_places::senior_places(game, team_id);
    let delegated = game.delegation.is_delegated(Duty::PlayerRecruitment);
    let window_open = crate::transfers::transfer_window_is_open(game);
    let blockers = [
        (!delegated, Blocker::NotDelegated),
        (
            delegated && assistant_of(game, team_id).is_none(),
            Blocker::NoAssistant,
        ),
        (!window_open, Blocker::WindowClosed),
        (places.usable == 0, Blocker::NoPlace),
        (books.transfer_cash <= 0, Blocker::NoTransferMoney),
        (
            team.wage_budget > 0 && books.wage_room <= 0,
            Blocker::NoWageRoom,
        ),
    ]
    .into_iter()
    .filter_map(|(applies, blocker)| applies.then_some(blocker))
    .collect();
    let assistant = assistant_of(game, team_id);
    let (needs, scan) = assistant
        .as_ref()
        .and_then(|(id, rating)| {
            let eye = Eye {
                id: id.as_str(),
                rating: *rating,
            };
            let squad = read_squad(game, team_id, eye)?;
            let needs = wants(game, team_id, &squad, &plan);
            let scan = upgrade_scan(game, team_id, &plan, &needs).len();
            Some((needs.len(), scan))
        })
        .unwrap_or((0, 0));
    let inputs = PhaseInputs {
        delegated,
        no_assistant: assistant.is_none(),
        approvals: approvals_waiting(game),
        talks: game.delegation.recruitment.active.len(),
        window_open,
        usable_places: places.usable,
        needs,
        scan,
        last_search: game.delegation.recruitment.last_search.clone(),
    };
    Some(RecruitmentStatus {
        buying: game.delegation.negotiation.buying,
        selling: game.delegation.negotiation.selling,
        phase: phase_of(game, team_id, &inputs),
        approvals_waiting: inputs.approvals,
        offers_waiting: offers_waiting(game),
        delegated,
        asks_first: game.delegation.needs_confirmation(Duty::PlayerRecruitment),
        preferred_size: plan.preferred,
        planned_size: plan.total(),
        usable_places: places.usable,
        transfer_money: books.transfer_cash,
        wage_room: books.wage_room,
        groups: (0..4)
            .map(|group| GroupStatus {
                group: GROUP_NAMES[group].to_string(),
                have: plan.count(group),
                want: plan.targets[group],
                urgent: plan.is_urgent(group),
            })
            .collect(),
        priorities: priorities(game, team_id, &plan),
        talks: talks(game),
        blockers,
        window_opens_on: (!window_open)
            .then(|| game.season_context.transfer_window.opens_on.clone())
            .flatten(),
        last_search: game.delegation.recruitment.last_search.clone(),
        exchange: exchange_of(game),
    })
}
