//! Players side by side, each as far as the manager may read him.
//!
//! The rules are the profile's, not new ones: the rating through [`crate::rating_view`], the
//! scout's ranges from the dossier, attributes only for the club's own players and for a player a
//! scout's report gave them for, the academy's assessed ceiling only from the club's own readings.
//! A player's hidden ceiling is in no field. Recorded performance is public and shown for anyone.

use domain::player::Player;
use domain::stats::{PlayerMatchStatsRecord, TeamMatchStatsRecord};
use serde::Serialize;

use super::CompetitionScope;
use super::players::{PlayerRow, measured_sides, rows_of};
use crate::game::Game;
use crate::player_knowledge::{PlayerKnowledge, player_knowledge};
use crate::rating_view::{RatingView, ratings_view};
use crate::scouting_dossier::{Confidence, Range};

pub const PLAYERS_MAX: usize = 4;

/// What the manager's club knows of him.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Familiarity {
    Own,
    Known,
    Scouted,
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScoutedRanges {
    pub ability: Range,
    pub potential: Option<Range>,
    pub confidence: Confidence,
    pub scouted_on: String,
    pub reports: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum AttributeSource {
    /// The club's own player: as he is.
    Own,
    /// As a scout read him on the day.
    Scout,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownAttributes {
    /// By name, so no reader depends on an order.
    pub values: std::collections::BTreeMap<String, u8>,
    pub source: AttributeSource,
    pub scouted_on: Option<String>,
    /// The scout's reading predates the current season.
    pub out_of_date: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Reading {
    pub date: String,
    pub ovr: u8,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ComparedPlayer {
    pub player_id: String,
    pub name: String,
    pub retired: bool,
    pub age: Option<i32>,
    pub position: domain::player::Position,
    pub alternate_positions: Vec<domain::player::Position>,
    pub team_id: Option<String>,
    pub familiarity: Familiarity,
    /// Absent for a retired player.
    pub rating: Option<RatingView>,
    pub report: Option<ScoutedRanges>,
    pub attributes: Option<ShownAttributes>,
    /// The youth staff's band for his ceiling, from the club's latest reading of him.
    pub assessed_ceiling: Option<(u8, u8)>,
    pub market_value: Option<u64>,
    pub weekly_wage: Option<u32>,
    pub contract_end: Option<String>,
    pub injured: bool,
    /// The competitive matches recorded for him this season, at any club.
    pub season: Option<PlayerRow>,
    /// The club's own readings of him, from when he was its player.
    pub readings: Vec<Reading>,
}

fn familiarity_of(game: &Game, player: &Player) -> Familiarity {
    match player_knowledge(game, player) {
        PlayerKnowledge::Own => Familiarity::Own,
        PlayerKnowledge::Known => Familiarity::Known,
        PlayerKnowledge::Scouted { .. } => Familiarity::Scouted,
        PlayerKnowledge::Unknown => Familiarity::Unknown,
    }
}

fn named(attributes: &domain::player::PlayerAttributes) -> std::collections::BTreeMap<String, u8> {
    let values = domain::development_history::attribute_values(attributes);
    domain::development_history::ATTRIBUTE_ORDER
        .iter()
        .zip(values)
        .map(|(name, value)| (name.to_string(), value))
        .collect()
}

/// His attributes where his profile would show them.
fn attributes_of(game: &Game, player: &Player, known_as: Familiarity) -> Option<ShownAttributes> {
    if known_as == Familiarity::Own {
        return Some(ShownAttributes {
            values: named(&player.attributes),
            source: AttributeSource::Own,
            scouted_on: None,
            out_of_date: false,
        });
    }
    let report = crate::slices::scouted_report::query_scouted_report(game, &player.id)?;
    Some(ShownAttributes {
        values: named(&report.report.attributes),
        source: AttributeSource::Scout,
        scouted_on: Some(report.report.scouted_on.clone()),
        out_of_date: report.out_of_date,
    })
}

fn readings_of(game: &Game, player_id: &str) -> Vec<Reading> {
    game.development
        .of(player_id)
        .iter()
        .map(|s| Reading {
            date: s.date.clone(),
            ovr: s.ovr,
        })
        .collect()
}

fn active(game: &Game, player: &Player, season: Option<PlayerRow>) -> ComparedPlayer {
    let familiarity = familiarity_of(game, player);
    let report = game
        .scouting_dossier
        .report_on(&player.id)
        .map(|r| ScoutedRanges {
            ability: r.ability,
            potential: r.potential,
            confidence: r.confidence(),
            scouted_on: r.scouted_on.clone(),
            reports: r.reports,
        });
    let assessed_ceiling = (familiarity == Familiarity::Own)
        .then(|| {
            game.development
                .of(&player.id)
                .last()
                .and_then(|s| s.assessed_ceiling)
        })
        .flatten();
    ComparedPlayer {
        player_id: player.id.clone(),
        name: player.match_name.clone(),
        retired: false,
        age: age_of(game, &player.date_of_birth),
        position: player.natural_position.clone(),
        alternate_positions: player.alternate_positions.clone(),
        team_id: player.team_id.clone(),
        familiarity,
        rating: ratings_view(game, std::slice::from_ref(&player.id)).remove(&player.id),
        report,
        attributes: attributes_of(game, player, familiarity),
        assessed_ceiling,
        market_value: Some(player.market_value),
        weekly_wage: Some(player.wage()),
        contract_end: player.contract_end().map(str::to_string),
        injured: player.injury.is_some(),
        season,
        readings: readings_of(game, &player.id),
    }
}

fn age_of(game: &Game, date_of_birth: &str) -> Option<i32> {
    let age = domain::age::age_on_or_unknown(game.clock.current_date.date_naive(), date_of_birth);
    (age > 0).then_some(age)
}

/// The players asked for, in the order asked, the same id once and at most [`PLAYERS_MAX`]. An id
/// the game holds nothing for is left out.
pub fn compare(
    game: &Game,
    player_lines: &[PlayerMatchStatsRecord],
    team_lines: &[TeamMatchStatsRecord],
    player_ids: &[String],
) -> Vec<ComparedPlayer> {
    let season_start = game.season_context.season_start.clone().unwrap_or_default();
    let mut wanted: Vec<&String> = Vec::new();
    for id in player_ids {
        if !wanted.contains(&id) && wanted.len() < PLAYERS_MAX {
            wanted.push(id);
        }
    }
    let lines: Vec<&PlayerMatchStatsRecord> = player_lines
        .iter()
        .filter(|l| {
            l.date >= season_start
                && CompetitionScope::Competitive.admits(&l.competition)
                && wanted.iter().any(|id| **id == l.player_id)
        })
        .collect();
    let mut measured = std::collections::HashSet::new();
    for season in lines
        .iter()
        .map(|l| l.season)
        .collect::<std::collections::BTreeSet<_>>()
    {
        measured.extend(measured_sides(team_lines, season));
    }
    let mut rows = rows_of(game, lines.into_iter(), &measured);
    let mut row_of = |id: &str| {
        let at = rows.iter().position(|r| r.player_id == id)?;
        Some(rows.swap_remove(at))
    };
    wanted
        .into_iter()
        .filter_map(|id| {
            if let Some(player) = game.players.iter().find(|p| p.id == *id) {
                return Some(active(game, player, row_of(id)));
            }
            let retired = game.retired_players.iter().find(|p| p.id == *id)?;
            Some(ComparedPlayer {
                player_id: retired.id.clone(),
                name: retired.match_name.clone(),
                retired: true,
                age: age_of(game, &retired.date_of_birth),
                position: retired.natural_position.clone(),
                alternate_positions: retired.alternate_positions.clone(),
                team_id: None,
                familiarity: Familiarity::Unknown,
                rating: None,
                report: None,
                attributes: None,
                assessed_ceiling: None,
                market_value: None,
                weekly_wage: None,
                contract_end: None,
                injured: false,
                season: row_of(id),
                readings: readings_of(game, &retired.id),
            })
        })
        .collect()
}

#[cfg(test)]
mod tests;
