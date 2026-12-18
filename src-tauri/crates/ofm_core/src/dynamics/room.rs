//! The manager's dressing room, as the facts show it: mood, cohesion and how much evidence backs
//! them, standing, partnerships, arrivals, grievances and what happened lately. Only ever the
//! manager's own club; no other club's state is read out of this module.

use chrono::NaiveDate;
use domain::dynamics::{Band, ConcernReply, ConcernResponse, DynamicsEvent};
use domain::player::{Player, PlayerIssueCategory, SERIOUS_GRIEVANCE_SEVERITY};
use serde::Serialize;

use super::familiarity::{
    SETTLED_FROM, appearances_for, arrival_at, is_unsettled, tracked_since, welcomed_since_arrival,
};
use super::influence::{Factor, Standing, Tier, hierarchy};
use super::match_day::side_cohesion;
use super::mindset::{MORALE_CALM_HIGH, MORALE_CALM_LOW, morale_part};
use super::seniors;
use crate::game::Game;

/// Matches recorded for the club below which the dressing room is read on partial evidence.
pub const ENOUGH_EVIDENCE: u16 = 5;
/// Starters who must be settled for the eleven to read as settled.
const SETTLED_STARTERS: usize = 8;
/// Partnerships shown.
const PARTNERSHIPS_SHOWN: usize = 6;
/// Starts together before two players are shown as a partnership.
const PARTNERSHIP_FROM: u16 = 3;

/// How a player's state of mind will bear on his next match, from morale and the side.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Outlook {
    Lifted,
    Steady,
    Flat,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Member {
    pub player_id: String,
    pub name: String,
    pub tier: Tier,
    pub factors: Vec<Factor>,
    pub morale: Band,
    pub outlook: Outlook,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PartnershipView {
    pub first_id: String,
    pub first_name: String,
    pub second_id: String,
    pub second_name: String,
    /// Starts together in the record (halved each summer, so recent ones weigh more).
    pub starts: u16,
    /// The first start together the record holds; absent where it was not dated.
    pub since: Option<String>,
    /// Whether each of the two is in the eleven the next match would field. An observation for
    /// the manager's own judgment, never an instruction to pick either.
    pub lineup: PartnershipLineup,
}

/// Where a recorded partnership stands in the eleven the next match would field.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum PartnershipLineup {
    BothInEleven,
    OneOutside,
    BothOutside,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Newcomer {
    pub player_id: String,
    pub name: String,
    pub arrived_on: Option<String>,
    pub appearances: u16,
    pub welcomed: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Concern {
    pub player_id: String,
    pub name: String,
    pub category: PlayerIssueCategory,
    pub serious: bool,
    /// A leader or an influential player: the concerns the manager can answer here.
    pub influential: bool,
    /// What the manager may say now, as the backend validates it: empty when he cannot (the
    /// player is not influential, the concern is not serious, or he has been answered lately).
    pub options: Vec<ConcernResponse>,
    /// Why there is nothing to choose from, when there is a serious concern and no option.
    pub answered_on: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DressingRoom {
    /// The career this room was read from: an answer chosen on this screen names it, so a delayed
    /// request cannot reach another career that holds players with the same ids.
    pub career_token: u64,
    pub club_id: String,
    pub matches_recorded: u16,
    pub partial_evidence: bool,
    pub mood: Band,
    pub cohesion: Band,
    pub unsettled_starters: u16,
    pub settled_starters: u16,
    pub members: Vec<Member>,
    pub partnerships: Vec<PartnershipView>,
    pub newcomers: Vec<Newcomer>,
    pub concerns: Vec<Concern>,
    /// The manager's answers to serious concerns, newest first.
    pub replies: Vec<ConcernReply>,
    pub events: Vec<DynamicsEvent>,
}

fn morale_band(morale: u8) -> Band {
    if morale < MORALE_CALM_LOW {
        Band::Low
    } else if morale > MORALE_CALM_HIGH {
        Band::High
    } else {
        Band::Middle
    }
}

/// The senior squad's mood, by its mean morale.
pub fn mood_of(game: &Game, club_id: &str) -> Band {
    let (sum, count) =
        seniors(game, club_id).fold((0u32, 0u32), |(s, c), p| (s + u32::from(p.morale), c + 1));
    if count == 0 {
        return Band::Middle;
    }
    match sum / count {
        0..50 => Band::Low,
        50..=75 => Band::Middle,
        _ => Band::High,
    }
}

/// The eleven the next match would field if nothing changed: the engine's own selection, so the
/// screen reads cohesion from the players the match would.
fn expected_eleven<'a>(game: &'a Game, club_id: &str) -> Vec<&'a Player> {
    let (side, _) = crate::turn::squad::build_team_with_bench(game, club_id);
    side.players
        .iter()
        .filter_map(|starter| game.players.iter().find(|p| p.id == starter.id))
        .collect()
}

/// The side's cohesion band, from its likely eleven: low while arrivals cost it, high once eight
/// of them have long played together.
pub fn cohesion_of(game: &Game, club_id: &str, on: NaiveDate) -> Band {
    let eleven = expected_eleven(game, club_id);
    let settled = eleven
        .iter()
        .filter(|p| appearances_for(p, club_id) >= SETTLED_FROM)
        .count();
    if side_cohesion(club_id, &eleven, on, tracked_since(game)) < 0.0 {
        Band::Low
    } else if settled >= SETTLED_STARTERS {
        Band::High
    } else {
        Band::Middle
    }
}

fn outlook(morale: u8, cohesion: f32) -> Outlook {
    let part = morale_part(morale) + cohesion;
    if part > 0.05 {
        Outlook::Lifted
    } else if part < -0.05 {
        Outlook::Flat
    } else {
        Outlook::Steady
    }
}

fn members(game: &Game, standings: Vec<Standing>, cohesion: f32) -> Vec<Member> {
    standings
        .into_iter()
        .filter_map(|s| {
            let player = game.players.iter().find(|p| p.id == s.player_id)?;
            Some(Member {
                player_id: s.player_id,
                name: player.match_name.clone(),
                tier: s.tier,
                factors: s.factors,
                morale: morale_band(player.morale),
                outlook: outlook(player.morale, cohesion),
            })
        })
        .collect()
}

fn partnerships(game: &Game, club_id: &str, eleven: &[&Player]) -> Vec<PartnershipView> {
    if game.dynamics.club_id != club_id {
        return Vec::new();
    }
    let name = |id: &str| {
        seniors(game, club_id)
            .find(|p| p.id == id)
            .map(|p| p.match_name.clone())
    };
    let mut pairs: Vec<PartnershipView> = game
        .dynamics
        .partnerships
        .iter()
        .filter(|p| p.starts >= PARTNERSHIP_FROM)
        .filter_map(|p| {
            let inside = |id: &str| eleven.iter().any(|player| player.id == id);
            let lineup = match (inside(&p.first), inside(&p.second)) {
                (true, true) => PartnershipLineup::BothInEleven,
                (false, false) => PartnershipLineup::BothOutside,
                _ => PartnershipLineup::OneOutside,
            };
            Some(PartnershipView {
                first_id: p.first.clone(),
                first_name: name(&p.first)?,
                second_id: p.second.clone(),
                second_name: name(&p.second)?,
                starts: p.starts,
                since: p.since.clone(),
                lineup,
            })
        })
        .collect();
    pairs.sort_by(|a, b| {
        b.starts
            .cmp(&a.starts)
            .then_with(|| a.first_id.cmp(&b.first_id))
            .then_with(|| a.second_id.cmp(&b.second_id))
    });
    pairs.truncate(PARTNERSHIPS_SHOWN);
    pairs
}

fn newcomers(game: &Game, club_id: &str, on: NaiveDate) -> Vec<Newcomer> {
    seniors(game, club_id)
        .filter(|p| is_unsettled(p, club_id, on, tracked_since(game)))
        .map(|p| Newcomer {
            player_id: p.id.clone(),
            name: p.match_name.clone(),
            arrived_on: arrival_at(p, club_id).map(|d| d.format("%Y-%m-%d").to_string()),
            appearances: appearances_for(p, club_id),
            welcomed: welcomed_since_arrival(p, club_id),
        })
        .collect()
}

fn concerns(game: &Game, club_id: &str, on: NaiveDate) -> Vec<Concern> {
    seniors(game, club_id)
        .filter_map(|p| {
            let issue = p.morale_core.unresolved_issue.as_ref()?;
            let serious = issue.severity >= SERIOUS_GRIEVANCE_SEVERITY;
            let options = super::actions::concern_options(game, &p.id);
            let influential = super::actions::is_influential(game, club_id, &p.id, on);
            // From the lock on this grievance, not the display history (which holds twenty).
            let answered_on = (game.dynamics.club_id == club_id)
                .then(|| game.dynamics.lock_on(&p.id, &issue.category))
                .flatten()
                .map(|lock| lock.answered_on.clone());
            Some(Concern {
                player_id: p.id.clone(),
                name: p.match_name.clone(),
                category: issue.category.clone(),
                serious,
                influential,
                options,
                answered_on,
            })
        })
        .collect()
}

/// The manager's dressing room; `None` without a club.
pub fn dressing_room(game: &Game) -> Option<DressingRoom> {
    let club = game.manager.team_id.as_deref()?;
    let on = game.clock.current_date.date_naive();
    let since = tracked_since(game);
    let eleven = expected_eleven(game, club);
    let cohesion_part = side_cohesion(club, &eleven, on, since);
    let matches_recorded = seniors(game, club)
        .map(|p| appearances_for(p, club))
        .max()
        .unwrap_or(0);
    let count = |test: &dyn Fn(&Player) -> bool| eleven.iter().filter(|p| test(p)).count() as u16;
    let mut events: Vec<DynamicsEvent> = if game.dynamics.club_id == club {
        game.dynamics.events.clone()
    } else {
        Vec::new()
    };
    events.reverse();
    Some(DressingRoom {
        career_token: game.career_token,
        club_id: club.to_string(),
        matches_recorded,
        partial_evidence: matches_recorded < ENOUGH_EVIDENCE,
        mood: mood_of(game, club),
        cohesion: cohesion_of(game, club, on),
        unsettled_starters: count(&|p| is_unsettled(p, club, on, since)),
        settled_starters: count(&|p| appearances_for(p, club) >= SETTLED_FROM),
        members: members(game, hierarchy(game, club, on), cohesion_part),
        partnerships: partnerships(game, club, &eleven),
        newcomers: newcomers(game, club, on),
        concerns: concerns(game, club, on),
        replies: if game.dynamics.club_id == club {
            game.dynamics
                .concern_replies
                .iter()
                .rev()
                .cloned()
                .collect()
        } else {
            Vec::new()
        },
        events,
    })
}

#[cfg(test)]
mod tests;
