//! Borrowing for a hole nothing else fills: when a group is badly short and no transfer or free
//! agent is realistic, the assistant asks for a player his club has listed for loan.
//!
//! One loan at a visit, through `transfers::make_loan_offer`, at the wage share the market would
//! suggest, and only after the same authorisation as any signing.

use domain::delegation::{Duty, ProposalAction, ShelveReason};
use domain::player::Player;

use super::delegation::{books_of, date, log, param, stamp};
use super::delegation_plan::{GROUP_NAMES, SquadPlan};
use super::delegation_policy::{Authorization, Spend, authorize_in_books};
use super::delegation_recruitment::{Eye, SHELVE_PROPOSED_DAYS, after};
use super::delegation_search::{Want, is_eligible, perceived};
use super::delegation_stance::Urgency;
use crate::game::Game;
use crate::squad_floor::group_index;
use crate::transfers::{
    LoanOfferDecision, default_loan_end_date, incoming_loan_interest_score, loan_wage_share,
    make_loan_offer, suggested_loan_wage_contribution_pct,
};

/// Owners asked in one visit before the assistant leaves it.
const OWNERS_ASKED: usize = 8;
const SHELVE_REFUSED_DAYS: u64 = 45;

/// A loan the assistant could ask for.
struct Ask {
    player_id: String,
    name: String,
    end_date: String,
    wage_contribution_pct: u8,
    weekly_wage: u32,
}

fn asks(game: &Game, team_id: &str, eye: Eye<'_>, plan: &SquadPlan, want: &Want) -> Vec<Ask> {
    let today = stamp(game);
    let bar = f32::from(plan.depth_bar(want.group));
    let room = books_of(game, team_id).wage_room;
    let mut found: Vec<(f32, &Player)> = game
        .players
        .iter()
        .filter(|p| p.loan_listed && p.team_id.is_some())
        .filter(|p| group_index(&p.natural_position) == want.group)
        .filter(|p| is_eligible(game, p, team_id, &today))
        .map(|p| (perceived(game, eye, p).0, p))
        .filter(|(level, _)| *level >= bar)
        .collect();
    found.sort_by(|a, b| b.0.total_cmp(&a.0).then_with(|| a.1.id.cmp(&b.1.id)));
    found
        .into_iter()
        .filter_map(|(_, player)| {
            let end_date = default_loan_end_date(date(game), player)?;
            let score = incoming_loan_interest_score(player);
            let pct = suggested_loan_wage_contribution_pct(score, player);
            let wage = loan_wage_share(player, pct);
            (wage <= room).then(|| Ask {
                player_id: player.id.clone(),
                name: player.match_name.clone(),
                end_date,
                wage_contribution_pct: pct,
                weekly_wage: u32::try_from(wage).unwrap_or(u32::MAX),
            })
        })
        .take(OWNERS_ASKED)
        .collect()
}

fn shelve(game: &mut Game, player_id: &str, days: u64, reason: ShelveReason) {
    let until = after(game, days);
    game.delegation
        .recruitment
        .shelve(player_id, &until, reason);
}

/// Borrows, or proposes borrowing, a player for the most urgent want. Whether anything was done.
pub(super) fn borrow(
    game: &mut Game,
    team_id: &str,
    eye: Eye<'_>,
    plan: &SquadPlan,
    wants: &[Want],
) -> bool {
    if !crate::transfers::transfer_window_is_open(game) {
        return false;
    }
    let Some(want) = wants.iter().find(|want| want.urgency == Urgency::Urgent) else {
        return false;
    };
    for ask in asks(game, team_id, eye, plan, want) {
        let spend = Spend::Transfer {
            fee: 0,
            weekly_wage: ask.weekly_wage,
            years: 1,
        };
        let authorization = authorize_in_books(
            &game.delegation,
            Duty::PlayerRecruitment,
            spend,
            &books_of(game, team_id),
            ask.weekly_wage,
        );
        match authorization {
            Authorization::NotDelegated => return false,
            Authorization::NeedsApproval(_) => {
                propose(game, &ask, want);
                return true;
            }
            Authorization::Auto => {
                if agree(
                    game,
                    &ask.player_id,
                    &ask.end_date,
                    ask.wage_contribution_pct,
                )
                .is_ok()
                {
                    record_loan(game, &ask, want);
                    return true;
                }
                shelve(
                    game,
                    &ask.player_id,
                    SHELVE_REFUSED_DAYS,
                    ShelveReason::ClubRefused,
                );
            }
        }
    }
    false
}

fn agree(game: &mut Game, player_id: &str, end_date: &str, pct: u8) -> Result<(), String> {
    let outcome = make_loan_offer(game, player_id, end_date, pct, None)?;
    if outcome.decision == LoanOfferDecision::Accepted {
        Ok(())
    } else {
        Err("be.error.delegation.loanRefused".to_string())
    }
}

fn record_loan(game: &mut Game, ask: &Ask, want: &Want) {
    let today = stamp(game);
    game.delegation
        .recruitment
        .record_approach(&ask.player_id, &today);
    shelve(game, &ask.player_id, 365, ShelveReason::Done);
    log(
        game,
        Duty::PlayerRecruitment,
        "delegation.log.loanAgreed",
        vec![
            param("player", &ask.name),
            param("position", GROUP_NAMES[want.group]),
            param("date", &ask.end_date),
            param("wage", ask.weekly_wage),
        ],
    );
}

fn propose(game: &mut Game, ask: &Ask, want: &Want) {
    let today = stamp(game);
    game.delegation.propose(
        Duty::PlayerRecruitment,
        &today,
        ProposalAction::LoanPlayer {
            player_id: ask.player_id.clone(),
            wage_contribution_pct: ask.wage_contribution_pct,
            end_date: ask.end_date.clone(),
        },
        "delegation.proposal.loanPlayer",
        vec![
            param("player", &ask.name),
            param("position", GROUP_NAMES[want.group]),
            param("date", &ask.end_date),
            param("wage", ask.weekly_wage),
        ],
        "delegation.reason.recruitDepth",
    );
    game.delegation
        .recruitment
        .record_approach(&ask.player_id, &today);
    shelve(
        game,
        &ask.player_id,
        SHELVE_PROPOSED_DAYS,
        ShelveReason::ProposalLapsed,
    );
}

/// The manager approved a loan: it is asked for, and the owner and the player still have their say.
pub(super) fn borrow_approved(
    game: &mut Game,
    player_id: &str,
    end_date: &str,
    pct: u8,
) -> Result<(), String> {
    agree(game, player_id, end_date, pct)
}
