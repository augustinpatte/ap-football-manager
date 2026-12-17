//! What the recorded match lines say: a team, its players, its opponents. Read-only and pure: it
//! adds no statistic and writes nothing.
//!
//! **What is and is not recorded.** A match played by a match engine writes a line for each side
//! and each player; a match of the dormant world writes none, so its clubs have only the results
//! their fixtures keep. A line whose detail counters are all zero was not measured in detail, and its
//! zeros are *not measured*, never a measured zero (see [`is_measured`]).

pub mod cohort;
pub mod comparison;
#[cfg(test)]
mod coverage_tests;
pub(crate) mod fixtures;
pub mod identity;
pub mod insight;
pub mod match_review;
pub mod percentile;
pub mod players;
pub mod preview;
pub mod summary;
pub mod team;

use std::cmp::Ordering;
use std::collections::HashMap;

use domain::league::FixtureCompetition;
use domain::stats::TeamMatchStatsRecord;
use serde::{Deserialize, Serialize};

use crate::game::Game;

pub use identity::CompetitionIndex;

/// A kind of competition a question is about.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum CompetitionScope {
    /// Every match played for something: not friendlies, friendly cups or preseason tournaments.
    #[default]
    Competitive,
    League,
    Cup,
    /// Club competitions between nations.
    Continental,
}

impl CompetitionScope {
    pub fn admits(self, kind: &FixtureCompetition) -> bool {
        match self {
            Self::Competitive => kind.is_competitive(),
            Self::League => matches!(kind, FixtureCompetition::League),
            Self::Cup => matches!(kind, FixtureCompetition::Cup),
            Self::Continental => matches!(
                kind,
                FixtureCompetition::ContinentalClub | FixtureCompetition::InternationalClub
            ),
        }
    }

    /// The narrowest scope that holds a match of `kind`.
    pub fn of(kind: &FixtureCompetition) -> Self {
        [Self::League, Self::Cup, Self::Continental]
            .into_iter()
            .find(|scope| scope.admits(kind))
            .unwrap_or_default()
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Venue {
    #[default]
    Any,
    Home,
    Away,
}

impl Venue {
    pub fn admits(self, at_home: bool) -> bool {
        match self {
            Self::Any => true,
            Self::Home => at_home,
            Self::Away => !at_home,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Outcome {
    Win,
    Draw,
    Loss,
}

pub(crate) fn outcome_of(line: &TeamMatchStatsRecord) -> Outcome {
    match line.goals_for.cmp(&line.goals_against) {
        Ordering::Greater => Outcome::Win,
        Ordering::Equal => Outcome::Draw,
        Ordering::Less => Outcome::Loss,
    }
}

/// Whether a match engine measured the line's detail. A line that records its provenance says so
/// itself (an engine that measured shots and the rest wrote it, whatever the values). An older
/// line is read by the inference the game has always used: any detail counter is non-zero (the
/// rule `PlayerSeasonStats::backfill_detail_minutes` already uses for player seasons).
pub(crate) fn is_measured(line: &TeamMatchStatsRecord) -> bool {
    use domain::stats::MatchCoverage as C;
    if line.coverage.is_recorded() {
        return [C::SHOTS, C::PASSES, C::TACKLES, C::INTERCEPTIONS, C::FOULS]
            .into_iter()
            .any(|metric| line.coverage.measures(metric) == Some(true));
    }
    line.shots > 0
        || line.shots_on_target > 0
        || line.passes_attempted > 0
        || line.tackles_won > 0
        || line.interceptions > 0
        || line.fouls_committed > 0
}

/// The editions under way. A line belongs to "this season" when it is of the current edition of
/// its competition, whatever month that competition opens: an August league and a February one are
/// each in their own season. A line that names no live competition is placed by the day the
/// manager's season started.
pub(crate) struct CurrentEditions<'a> {
    seasons: HashMap<&'a str, u32>,
    start: &'a str,
}

impl<'a> CurrentEditions<'a> {
    pub(crate) fn of(game: &'a Game) -> Self {
        Self {
            seasons: game
                .competitions_in_play()
                .iter()
                .map(|c| (c.id.as_str(), c.season))
                .collect(),
            start: game
                .season_context
                .season_start
                .as_deref()
                .unwrap_or_default(),
        }
    }

    pub(crate) fn holds(&self, competition_id: &str, season: u32, date: &str) -> bool {
        match self.seasons.get(competition_id) {
            Some(current) => season == *current,
            None => date >= self.start,
        }
    }
}

pub(crate) fn rounded(value: f64) -> f32 {
    ((value * 100.0).round() / 100.0) as f32
}

pub(crate) fn ratio(numerator: u32, denominator: u32) -> Option<f32> {
    (denominator > 0).then(|| rounded(f64::from(numerator) / f64::from(denominator)))
}
