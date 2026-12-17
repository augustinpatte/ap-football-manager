//! Before the assistant buys a body, he looks at his own: a player the club owns and has left off
//! its list, a youngster in the academy who is good enough, a registered player a better
//! unregistered one should replace, and, when the list is full of promises, a return place held
//! for a loanee who would not make the squad.
//!
//! None of this moves a player between clubs or spends money. Registering and promoting follow the
//! duty's own "ask me"; giving up a return place and swapping two registrations are decisions about
//! the manager's players, so the assistant makes them alone only with Total authority and proposes
//! them otherwise. Anything the manager declined, or changed by hand, is left alone.

use domain::delegation::{DecisionOutcome, Duty, ProposalAction, ShelveReason};
use domain::player::{Player, SquadRole};

use super::delegation::{books_of, date, log, param, record, stamp};
use super::delegation_plan::SquadPlan;
use super::delegation_policy::{Authorization, authorize_sale};
use super::delegation_recruitment::{Eye, SHELVE_PROPOSED_DAYS, after};
use super::delegation_search::{proposed_by_group, read_squad, wants};
use crate::game::Game;
use crate::squad_floor::group_index;

/// Steps taken in one visit.
const STEPS_PER_VISIT: usize = 3;
/// An own player this far under the bar for a body is still better than no body: the club knows
/// him exactly.
const OWN_PLAYER_ALLOWANCE: u8 = 3;
const SHELVE_DECLINED_DAYS: u64 = 120;
/// A loanee this many rating points or more under the middle of the club's core would be a fringe
/// player on his return.
const FRINGE_POINTS: i32 = 4;
/// A loanee due back within this many days is about to need his place.
const RETURNING_SOON_DAYS: i64 = 60;

#[derive(Debug, Clone, PartialEq, Eq)]
enum Step {
    Register(String),
    Promote(String),
    Exchange { into: String, out: String },
    ReleasePlace(String),
}

fn available_to_the_assistant(game: &Game, player_id: &str) -> bool {
    !game
        .delegation
        .recruitment
        .is_shelved(player_id, &stamp(game))
        && !game.delegation.proposals.iter().any(|proposal| {
            matches!(&proposal.action,
                ProposalAction::RegisterPlayer { player_id: id }
                | ProposalAction::ReleaseReturnPlace { player_id: id }
                | ProposalAction::PromoteYouth { player_id: id } if id == player_id)
        })
}

/// The club's best own player of `group` in `role`, good enough to fill a hole.
fn best_own<'a>(
    game: &'a Game,
    team_id: &str,
    role: SquadRole,
    group: usize,
    bar: u8,
) -> Option<&'a Player> {
    game.players
        .iter()
        .filter(|p| {
            p.team_id.as_deref() == Some(team_id)
                && p.squad_role == role
                && !p.retired
                && p.active_loan.is_none()
                && p.injury.is_none()
                && group_index(&p.natural_position) == group
                && p.ovr >= bar
                && !crate::transfers::player_has_pending_registration(p)
                && !p.transfer_listed
                && available_to_the_assistant(game, &p.id)
        })
        .max_by(|a, b| {
            a.ovr
                .cmp(&b.ovr)
                .then_with(|| a.potential.cmp(&b.potential))
                .then_with(|| b.id.cmp(&a.id))
        })
}

fn fill_from_own(game: &Game, team_id: &str, plan: &SquadPlan) -> Option<Step> {
    let asked = proposed_by_group(game);
    for group in plan.short_groups() {
        if plan.deficit(group) <= asked[group] {
            continue;
        }
        let senior_bar = plan.depth_bar(group).saturating_sub(OWN_PLAYER_ALLOWANCE);
        if let Some(player) = best_own(game, team_id, SquadRole::Unregistered, group, senior_bar) {
            return Some(Step::Register(player.id.clone()));
        }
        if game.delegation.is_delegated(Duty::Youth)
            // A youngster fills a gap only if he is good enough for it: no allowance, since
            // a place taken by a boy is a place the recruiter cannot use.
            && let Some(player) =
                best_own(game, team_id, SquadRole::Youth, group, plan.depth_bar(group))
        {
            return Some(Step::Promote(player.id.clone()));
        }
    }
    None
}

/// Whether a free place would be used by the recruiter: the window is open and a group is under
/// its target, or there is money to spend and the side has a weakness he would buy for. A promise
/// made to a loanee is not given up while nobody can be bought for the place.
fn a_place_is_wanted(game: &Game, team_id: &str, eye: Eye<'_>, plan: &SquadPlan) -> bool {
    if !crate::transfers::transfer_window_is_open(game) {
        return false;
    }
    !plan.short_groups().is_empty()
        || books_of(game, team_id).transfer_cash > 0
            && read_squad(game, team_id, eye)
                .is_some_and(|squad| !wants(game, team_id, &squad, plan).is_empty())
}

/// The loanee whose held return place the club can best do without when it wants one: one who is
/// not coming back soon and who, even counting what a young player is likely to add, would be a
/// fringe player of this squad on his return. The least useful first.
fn place_to_release(game: &Game, team_id: &str, eye: Eye<'_>, plan: &SquadPlan) -> Option<Step> {
    if !a_place_is_wanted(game, team_id, eye, plan) {
        return None;
    }
    fringe_place(game, team_id, plan)
}

/// Gives up one fringe loanee's held return place for an upgrade the club has found, or proposes
/// it where the manager has to say yes. The same lawful step as for a hole in the squad; only the
/// reason for wanting the place differs.
pub(super) fn make_room(game: &mut Game, team_id: &str, plan: &SquadPlan) -> bool {
    if !crate::transfers::transfer_window_is_open(game) {
        return false;
    }
    // One give-up asked of the manager at a time: approving several would free more places than
    // one upgrade needs.
    if game
        .delegation
        .proposals
        .iter()
        .any(|p| matches!(p.action, ProposalAction::ReleaseReturnPlace { .. }))
    {
        return true;
    }
    match fringe_place(game, team_id, plan) {
        Some(step) => {
            take(game, team_id, step);
            true
        }
        None => false,
    }
}

/// The loanee whose held return place the club can best do without, if there is one.
pub(super) fn fringe_place_id(game: &Game, team_id: &str, plan: &SquadPlan) -> Option<String> {
    match fringe_place(game, team_id, plan)? {
        Step::ReleasePlace(id) => Some(id),
        _ => None,
    }
}

fn fringe_place(game: &Game, team_id: &str, plan: &SquadPlan) -> Option<Step> {
    let today = date(game);
    let fringe_under = i32::from(plan.core_middle()) - FRINGE_POINTS;
    game.players
        .iter()
        .filter(|p| crate::transfers::holds_return_place(p, team_id))
        .filter(|p| p.team_id.as_deref() != Some(team_id))
        .filter(|p| !returns_soon(p, today))
        .filter(|p| !game.delegation.is_protected(&p.id) && available_to_the_assistant(game, &p.id))
        .map(|p| (crate::registration_review::usefulness(p, today), p))
        .filter(|(usefulness, _)| *usefulness < fringe_under)
        .min_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.id.cmp(&b.1.id)))
        .map(|(_, p)| Step::ReleasePlace(p.id.clone()))
}

fn returns_soon(player: &Player, today: chrono::NaiveDate) -> bool {
    player.active_loan.as_ref().is_some_and(|loan| {
        chrono::NaiveDate::parse_from_str(&loan.end_date, "%Y-%m-%d")
            .is_ok_and(|end| (end - today).num_days() <= RETURNING_SOON_DAYS)
    })
}

/// A registered player a clearly better unregistered one should replace, by the same measure the
/// AI clubs review their lists with.
fn exchange(game: &Game, team_id: &str) -> Option<Step> {
    let today = date(game);
    game.players
        .iter()
        .enumerate()
        .filter(|(_, p)| {
            p.team_id.as_deref() == Some(team_id)
                && p.squad_role == SquadRole::Unregistered
                && !p.retired
                && p.active_loan.is_none()
                && !p.transfer_listed
                && !crate::transfers::player_has_pending_registration(p)
                && available_to_the_assistant(game, &p.id)
        })
        .find_map(|(index, player)| {
            let out = crate::registration_review::exchange_for(game, team_id, index, today)?;
            let out = &game.players[out];
            (!game.delegation.is_protected(&out.id) && available_to_the_assistant(game, &out.id))
                .then(|| Step::Exchange {
                    into: player.id.clone(),
                    out: out.id.clone(),
                })
        })
}

fn next_step(game: &Game, team_id: &str, eye: Eye<'_>) -> Option<Step> {
    let plan = SquadPlan::of(game, team_id);
    if crate::transfers::signing_place_refusal(game, team_id, "").is_none() {
        return fill_from_own(game, team_id, &plan);
    }
    may_swap(game)
        .then(|| exchange(game, team_id))
        .flatten()
        .or_else(|| place_to_release(game, team_id, eye, &plan))
}

/// Uses what the club already has, a few steps at a time.
pub(super) fn arrange(game: &mut Game, team_id: &str, eye: Eye<'_>) {
    for _ in 0..STEPS_PER_VISIT {
        let Some(step) = next_step(game, team_id, eye) else {
            return;
        };
        if !take(game, team_id, step) {
            return;
        }
    }
}

pub(super) fn name_of(game: &Game, player_id: &str) -> String {
    game.players
        .iter()
        .find(|p| p.id == player_id)
        .map_or_else(|| player_id.to_string(), |p| p.match_name.clone())
}

fn propose(game: &mut Game, duty: Duty, action: ProposalAction, player_id: &str, key: &str) {
    let today = stamp(game);
    let mut params = vec![param("player", name_of(game, player_id))];
    if let Some(loan) = game
        .players
        .iter()
        .find(|p| p.id == player_id)
        .and_then(|p| p.active_loan.as_ref())
    {
        params.push(param("date", &loan.end_date));
    }
    game.delegation.propose(
        duty,
        &today,
        action,
        &format!("delegation.proposal.{key}"),
        params,
        &format!("delegation.reason.{key}"),
    );
    let until = after(game, SHELVE_PROPOSED_DAYS);
    game.delegation
        .recruitment
        .shelve(player_id, &until, ShelveReason::ProposalLapsed);
}

/// Does, or proposes, one step. Whether another may follow.
fn take(game: &mut Game, team_id: &str, step: Step) -> bool {
    match step {
        Step::Register(id) => {
            if game.delegation.needs_confirmation(Duty::PlayerRecruitment) {
                let action = ProposalAction::RegisterPlayer {
                    player_id: id.clone(),
                };
                propose(game, Duty::PlayerRecruitment, action, &id, "registerPlayer");
                return true;
            }
            register(game, team_id, &id).is_ok_and(|()| {
                let params = vec![param("player", name_of(game, &id))];
                log(
                    game,
                    Duty::PlayerRecruitment,
                    "delegation.log.registered",
                    params,
                );
                true
            })
        }
        Step::Promote(id) => {
            if game.delegation.needs_confirmation(Duty::Youth) {
                let action = ProposalAction::PromoteYouth {
                    player_id: id.clone(),
                };
                propose(game, Duty::Youth, action, &id, "promoteForGap");
                return true;
            }
            register(game, team_id, &id).is_ok_and(|()| {
                let params = vec![param("player", name_of(game, &id))];
                log(game, Duty::Youth, "delegation.log.promotedForGap", params);
                true
            })
        }
        Step::Exchange { into, out } => {
            // A swap is only the assistant's own to make; there is no proposal of two moves.
            if authorize_sale(&game.delegation, Duty::PlayerRecruitment) != Authorization::Auto {
                return false;
            }
            swap(game, team_id, &into, &out);
            let params = vec![
                param("player", name_of(game, &into)),
                param("replaced", name_of(game, &out)),
            ];
            log(
                game,
                Duty::PlayerRecruitment,
                "delegation.log.listExchanged",
                params,
            );
            true
        }
        Step::ReleasePlace(id) => match authorize_sale(&game.delegation, Duty::PlayerRecruitment) {
            Authorization::Auto => release(game, team_id, &id).is_ok(),
            Authorization::NeedsApproval(_) => {
                let action = ProposalAction::ReleaseReturnPlace {
                    player_id: id.clone(),
                };
                propose(game, Duty::PlayerRecruitment, action, &id, "releasePlace");
                false
            }
            Authorization::NotDelegated => false,
        },
    }
}

/// Puts an own player on the senior list, through the same place gate as the manager.
fn register(game: &mut Game, team_id: &str, player_id: &str) -> Result<(), String> {
    if let Some(refusal) = crate::transfers::signing_place_refusal(game, team_id, "") {
        return Err(refusal);
    }
    let player = game
        .players
        .iter_mut()
        .find(|p| p.id == player_id && p.team_id.as_deref() == Some(team_id))
        .ok_or("be.error.playerNotInSquad")?;
    player.squad_role = SquadRole::Senior;
    Ok(())
}

fn swap(game: &mut Game, team_id: &str, into: &str, out: &str) {
    for (id, role) in [(out, SquadRole::Unregistered), (into, SquadRole::Senior)] {
        if let Some(player) = game.players.iter_mut().find(|p| p.id == id) {
            player.squad_role = role;
        }
    }
    if let Some(team) = game.teams.iter_mut().find(|t| t.id == team_id) {
        team.remove_player_references(out);
    }
}

fn release(game: &mut Game, team_id: &str, player_id: &str) -> Result<(), String> {
    crate::senior_places::set_return_place(game, team_id, player_id, false)?;
    let (name, club, ends) = game
        .players
        .iter()
        .find(|p| p.id == player_id)
        .and_then(|p| {
            let loan = p.active_loan.as_ref()?;
            let club = loan
                .loan_team_name
                .clone()
                .unwrap_or_else(|| game.team_name_or_id(&loan.loan_team_id));
            Some((p.match_name.clone(), club, loan.end_date.clone()))
        })
        .unwrap_or_default();
    log(
        game,
        Duty::PlayerRecruitment,
        "delegation.log.returnPlaceReleased",
        vec![
            param("player", name),
            param("club", club),
            param("date", ends),
        ],
    );
    Ok(())
}

pub(super) fn register_approved(
    game: &mut Game,
    team_id: &str,
    player_id: &str,
) -> Result<(), String> {
    register(game, team_id, player_id)
}

pub(super) fn release_approved(
    game: &mut Game,
    team_id: &str,
    player_id: &str,
) -> Result<(), String> {
    release(game, team_id, player_id)
}

/// The manager said no: the assistant leaves the player's registration alone for months.
pub(super) fn on_declined(game: &mut Game, player_id: &str) {
    let until = after(game, SHELVE_DECLINED_DAYS);
    game.delegation
        .recruitment
        .shelve(player_id, &until, ShelveReason::ManagerDeclined);
    record(
        game,
        Duty::PlayerRecruitment,
        "delegation.log.registrationLeft",
        vec![param("player", name_of(game, player_id))],
        DecisionOutcome::LeftToManager,
    );
}

/// Whether the youth duty may promote this youngster: the manager has not moved or declined him,
/// and the plan has room: his group is under its target, or he is better than the weakest player
/// the club plans to have in it.
pub(super) fn may_promote(game: &Game, team_id: &str, player_id: Option<&str>) -> bool {
    let Some(player) = player_id
        .filter(|id| available_to_the_assistant(game, id))
        .and_then(|id| game.players.iter().find(|p| p.id == id))
    else {
        return false;
    };
    let plan = SquadPlan::of(game, team_id);
    let group = group_index(&player.natural_position);
    let short = plan.deficit(group) > proposed_by_group(game)[group] && plan.total_deficit() > 0;
    short
        || plan
            .weakest(group)
            .is_some_and(|weakest| player.ovr >= weakest.ovr.saturating_add(OWN_PLAYER_ALLOWANCE))
}

/// What the assistant makes of a player the club has left off its list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum OffTheList {
    /// Nobody has a use for him: he may be sold.
    Surplus,
    /// The assistant is about to register him.
    AboutToBeRegistered,
    /// The manager moved him or has a question open about him, or he would fill a gap that the
    /// assistant is in no position to register him into.
    TheManagers,
}

pub(super) fn standing_of(game: &Game, team_id: &str, player: &Player) -> OffTheList {
    if player.active_loan.is_some() {
        return OffTheList::Surplus;
    }
    if !available_to_the_assistant(game, &player.id) {
        return OffTheList::TheManagers;
    }
    let plan = SquadPlan::of(game, team_id);
    let group = group_index(&player.natural_position);
    let fills_a_gap = plan.deficit(group) > 0
        && player.ovr >= plan.depth_bar(group).saturating_sub(OWN_PLAYER_ALLOWANCE);
    let better_than_a_registered_one = game
        .players
        .iter()
        .position(|p| p.id == player.id)
        .and_then(|index| {
            crate::registration_review::exchange_for(game, team_id, index, date(game))
        })
        .is_some();
    if !fills_a_gap && !better_than_a_registered_one {
        return OffTheList::Surplus;
    }
    let can_act = game.delegation.is_delegated(Duty::PlayerRecruitment)
        && if crate::transfers::signing_place_refusal(game, team_id, "").is_none() {
            fills_a_gap
        } else {
            better_than_a_registered_one && may_swap(game)
        };
    if can_act {
        OffTheList::AboutToBeRegistered
    } else {
        OffTheList::TheManagers
    }
}

/// A swap of two registrations is the assistant's only with the authority a sale needs.
fn may_swap(game: &Game) -> bool {
    authorize_sale(&game.delegation, Duty::PlayerRecruitment) == Authorization::Auto
}
