//! The assistant's talks with free agents: the manager's own talk, carried over the days it takes.
//!
//! A free agent answers an offer a few days later and may ask for other terms. The assistant makes
//! the offer through `contracts::submit_free_agent_offer` and takes a counter through
//! `contracts::accept_free_agent_counter`, each after the same authorisation as a bid.

use domain::delegation::{ActiveApproach, Duty, ShelveReason};
use domain::free_agent_talk::{FreeAgentTalk, FreeAgentTalkStatus};
use domain::player::Player;

use super::delegation::{books_of, log, param};
use super::delegation_policy::{Authorization, Spend, authorize_in_books};
use super::delegation_recruitment::{self as recruiting, Eye};
use super::delegation_search::free_agent_interest;
use crate::contracts::{FreeAgentOfferDecision, OfferTerms};
use crate::game::Game;

/// How an approach to a free agent is marked in the recruitment memory.
pub(super) const REASON: &str = "freeAgent";

fn open_talk(player: &Player, team_id: &str) -> Option<FreeAgentTalk> {
    player
        .morale_core
        .free_agent_talks
        .iter()
        .find(|talk| talk.club_id == team_id && talk.is_open())
        .cloned()
}

/// The next move of one talk.
pub(super) fn step(
    game: &mut Game,
    team_id: &str,
    eye: Eye<'_>,
    approach: ActiveApproach,
    player: &Player,
) {
    let name = player.match_name.clone();
    if player.team_id.is_some() {
        recruiting::give_up(game, &approach, &name, ShelveReason::PlayerRefused);
        return;
    }
    if recruiting::still_wanted(game, team_id, eye, player).is_none() {
        // An offer still with him is taken back, so that he cannot accept it later.
        if open_talk(player, team_id).is_some() {
            let _ = crate::contracts::withdraw_free_agent_offer(game, &player.id);
        }
        recruiting::stop_no_longer_needed(game, &approach, &name);
        return;
    }
    match open_talk(player, team_id) {
        None if approach.rounds == 0 => offer(game, team_id, approach, player),
        None => recruiting::give_up(game, &approach, &name, ShelveReason::PlayerRefused),
        Some(talk) if talk.status == FreeAgentTalkStatus::CounterOffered => {
            answer(game, team_id, approach, &name, &talk);
        }
        Some(_) => {}
    }
}

fn authorized(game: &Game, team_id: &str, wage: u32, years: u8) -> (Spend, Authorization) {
    let spend = Spend::Transfer {
        fee: 0,
        weekly_wage: wage,
        years,
    };
    let authorization = authorize_in_books(
        &game.delegation,
        Duty::PlayerRecruitment,
        spend,
        &books_of(game, team_id),
        wage,
    );
    (spend, authorization)
}

fn offer(game: &mut Game, team_id: &str, mut approach: ActiveApproach, player: &Player) {
    let name = player.match_name.clone();
    let Some((_, terms)) = free_agent_interest(game, player) else {
        recruiting::give_up(game, &approach, &name, ShelveReason::NotPossible);
        return;
    };
    let years = u8::try_from(terms.contract_years).unwrap_or(u8::MAX);
    let (spend, authorization) = authorized(game, team_id, terms.weekly_wage, years);
    match authorization {
        Authorization::NotDelegated => game.delegation.recruitment.finish(&approach.player_id),
        Authorization::NeedsApproval(reason) => {
            recruiting::propose(game, &approach, &name, spend, reason, false);
        }
        Authorization::Auto => {
            match crate::contracts::submit_free_agent_offer(game, &player.id, terms) {
                Ok(outcome) if outcome.decision != FreeAgentOfferDecision::Rejected => {
                    approach.rounds = 1;
                    approach.wage = terms.weekly_wage;
                    approach.years = years;
                    game.delegation.recruitment.replace(approach);
                    log(
                        game,
                        Duty::PlayerRecruitment,
                        "delegation.log.freeAgentOffered",
                        vec![param("player", name), param("wage", terms.weekly_wage)],
                    );
                }
                Ok(_) => {
                    recruiting::give_up(game, &approach, &name, ShelveReason::PlayerRefused);
                }
                Err(_) => {
                    recruiting::give_up(game, &approach, &name, ShelveReason::NotPossible);
                }
            }
        }
    }
}

fn answer(
    game: &mut Game,
    team_id: &str,
    approach: ActiveApproach,
    name: &str,
    talk: &FreeAgentTalk,
) {
    let (Some(wage), Some(years)) = (talk.counter_wage, talk.counter_years) else {
        recruiting::give_up(game, &approach, name, ShelveReason::NotPossible);
        return;
    };
    let years = u8::try_from(years).unwrap_or(u8::MAX);
    let (spend, authorization) = authorized(game, team_id, wage, years);
    match authorization {
        Authorization::NotDelegated => game.delegation.recruitment.finish(&approach.player_id),
        Authorization::NeedsApproval(reason) => {
            recruiting::propose(game, &approach, name, spend, reason, false);
        }
        Authorization::Auto => {
            match crate::contracts::accept_free_agent_counter(game, &approach.player_id) {
                Ok(_) => recruiting::finish_signed(game, &approach, name, None),
                Err(_) => {
                    recruiting::give_up(game, &approach, name, ShelveReason::NotPossible);
                }
            }
        }
    }
}

/// The manager approved signing a free agent at this wage: a standing counter within it is taken,
/// otherwise the offer is made and the assistant carries the talk on.
pub(super) fn sign_approved(
    game: &mut Game,
    player: &Player,
    wage: u32,
    years: u8,
) -> Result<(), String> {
    let team_id = game
        .manager
        .team_id
        .clone()
        .ok_or("be.error.noTeamAssigned")?;
    let standing = open_talk(player, &team_id).filter(|talk| {
        talk.status == FreeAgentTalkStatus::CounterOffered
            && talk.counter_wage.is_some_and(|asked| asked <= wage)
    });
    if standing.is_some() {
        return crate::contracts::accept_free_agent_counter(game, &player.id).map(|_| ());
    }
    let terms = OfferTerms {
        weekly_wage: wage,
        contract_years: u32::from(years),
        signing_bonus: 0,
        promise_stepping_stone: false,
    };
    let outcome = crate::contracts::submit_free_agent_offer(game, &player.id, terms)?;
    if outcome.decision == FreeAgentOfferDecision::Rejected {
        return Err("be.error.delegation.signingRefusedByPlayer".to_string());
    }
    let group = crate::squad_floor::group_index(&player.natural_position);
    game.delegation.recruitment.replace(ActiveApproach {
        player_id: player.id.clone(),
        started: super::delegation::stamp(game),
        need: super::delegation_plan::GROUP_NAMES[group].to_string(),
        max_fee: 0,
        next_fee: 0,
        wage,
        years,
        rounds: 1,
        role: String::new(),
        gain: 0,
        reason: REASON.to_string(),
    });
    Ok(())
}
