//! Why the assistant is, or is not, recruiting: the one reading the screens show.
//!
//! It is the recruiter's own plan and the registration projection, put in words the manager can act
//! on. Groups, counts, money and dates only: nothing about a player the club has not scouted. The
//! history stays where it is, in the delegation log.

use domain::delegation::{Duty, SearchSummary};
use serde::Serialize;

use super::delegation::{assistant_of, books_of};
use super::delegation_plan::{GROUP_NAMES, SquadPlan};
use super::delegation_search::{Eye, read_squad, wants};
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

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RecruitmentStatus {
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
    wants(game, team_id, &squad, plan)
        .into_iter()
        .map(|want| PriorityStatus {
            group: GROUP_NAMES[want.group].to_string(),
            kind: match want.urgency {
                Urgency::Urgent => "urgent",
                Urgency::Depth => "depth",
                Urgency::Quality => "quality",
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
    Some(RecruitmentStatus {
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
    })
}
