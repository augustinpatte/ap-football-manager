//! Who carries weight in a dressing room, from recorded facts: the armband, leadership and
//! teamwork, time at the club and matches played for it, and, a little, age. Standing is not the
//! squad role on the registration list, and a veteran who has just arrived does not outrank the
//! players who have been there.

use chrono::NaiveDate;
use domain::player::{Player, SquadRole};
use domain::team::Team;
use serde::Serialize;

use super::familiarity::{appearances_for, arrival_at, is_unsettled};
use crate::game::Game;

/// Standing from which a player can be a leader without the armband.
pub const LEADER_SCORE: f32 = 0.62;
/// Standing from which he is an influential player.
pub const INFLUENTIAL_SCORE: f32 = 0.50;
/// Leaders at most, the captain included.
pub const LEADERS_MOST: usize = 3;
/// Days of service that count in full.
const SERVICE_FULL: f32 = 1095.0;
/// Appearances for the club that count in full.
const APPEARANCES_FULL: f32 = 20.0;
const CAPTAIN_WEIGHT: f32 = 0.25;
const VICE_WEIGHT: f32 = 0.10;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Tier {
    Leader,
    Influential,
    Established,
    Newcomer,
}

/// The recorded facts behind a standing, shown to the manager instead of a number.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Factor {
    Captain,
    ViceCaptain,
    Leadership,
    Teamwork,
    LongService,
    Regular,
    Experienced,
    NewArrival,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Standing {
    pub player_id: String,
    pub tier: Tier,
    pub factors: Vec<Factor>,
    score: f32,
}

fn score_of(player: &Player, club_id: &str, on: NaiveDate, team: Option<&Team>) -> Standing {
    let roles = team.map(|t| &t.match_roles);
    let captain = roles.is_some_and(|r| r.captain.as_deref() == Some(&player.id));
    let vice = roles.is_some_and(|r| r.vice_captain.as_deref() == Some(&player.id));
    let leadership = f32::from(player.attributes.leadership) / 100.0;
    let teamwork = f32::from(player.attributes.teamwork) / 100.0;
    // Unknown tenure is neither long nor short.
    let service = arrival_at(player, club_id).map_or(0.5, |arrived| {
        ((on - arrived).num_days().max(0) as f32 / SERVICE_FULL).min(1.0)
    });
    let appearances = appearances_for(player, club_id);
    let played = (f32::from(appearances) / APPEARANCES_FULL).min(1.0);
    let age = domain::age::age_on(on, &player.date_of_birth).unwrap_or(25);
    let experience = ((age - 19).clamp(0, 12) as f32) / 12.0;
    let mut score =
        0.40 * leadership + 0.15 * teamwork + 0.20 * service + 0.15 * played + 0.10 * experience;
    let mut factors = Vec::new();
    if captain {
        score += CAPTAIN_WEIGHT;
        factors.push(Factor::Captain);
    } else if vice {
        score += VICE_WEIGHT;
        factors.push(Factor::ViceCaptain);
    }
    for (holds, factor) in [
        (player.attributes.leadership >= 70, Factor::Leadership),
        (player.attributes.teamwork >= 70, Factor::Teamwork),
        (service >= 0.66, Factor::LongService),
        (
            appearances >= super::familiarity::SETTLED_FROM,
            Factor::Regular,
        ),
        (age >= 30, Factor::Experienced),
        (is_unsettled(player, club_id, on), Factor::NewArrival),
    ] {
        if holds {
            factors.push(factor);
        }
    }
    Standing {
        player_id: player.id.clone(),
        tier: Tier::Established,
        factors,
        score,
    }
}

/// The senior squad of `club_id` in order of standing, with each player's tier.
pub fn hierarchy(game: &Game, club_id: &str, on: NaiveDate) -> Vec<Standing> {
    let team = game.teams.iter().find(|t| t.id == club_id);
    let mut standings: Vec<Standing> = game
        .players
        .iter()
        .filter(|p| p.team_id.as_deref() == Some(club_id) && p.squad_role == SquadRole::Senior)
        .map(|p| score_of(p, club_id, on, team))
        .collect();
    standings.sort_by(|a, b| {
        b.score
            .total_cmp(&a.score)
            .then_with(|| a.player_id.cmp(&b.player_id))
    });
    let captain = standings
        .iter()
        .any(|s| s.factors.contains(&Factor::Captain));
    let mut leaders = usize::from(captain);
    for standing in &mut standings {
        let new = standing.factors.contains(&Factor::NewArrival);
        standing.tier = if standing.factors.contains(&Factor::Captain) {
            Tier::Leader
        } else if !new && leaders < LEADERS_MOST && standing.score >= LEADER_SCORE {
            leaders += 1;
            Tier::Leader
        } else if new {
            Tier::Newcomer
        } else if standing.score >= INFLUENTIAL_SCORE {
            Tier::Influential
        } else {
            Tier::Established
        };
    }
    standings.sort_by(|a, b| a.tier.cmp(&b.tier));
    standings
}

/// The ids of the dressing room's leaders.
pub fn leaders(game: &Game, club_id: &str, on: NaiveDate) -> Vec<String> {
    hierarchy(game, club_id, on)
        .into_iter()
        .filter(|s| s.tier == Tier::Leader)
        .map(|s| s.player_id)
        .collect()
}

#[cfg(test)]
mod tests;
