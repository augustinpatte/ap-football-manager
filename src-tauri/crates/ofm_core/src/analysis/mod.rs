//! What the recorded match lines say: a team, its players, its opponents. Read-only and pure: it
//! adds no statistic and writes nothing.
//!
//! **What is and is not measured.** Every match writes a team line, but only a match a match engine
//! played measures shots, passes, tackles, interceptions and fouls: the dormant world's lightweight
//! report carries goals, cards and ninety minutes only, and its line holds zeros for the rest. A zero
//! there is *not measured*, not a measured zero (see [`is_measured`]).

pub mod cohort;
pub mod comparison;
pub(crate) mod fixtures;
pub mod identity;
pub mod insight;
pub mod match_review;
pub mod players;
pub mod preview;
pub mod summary;
pub mod team;

use std::cmp::Ordering;

use domain::league::FixtureCompetition;
use domain::stats::TeamMatchStatsRecord;
use serde::{Deserialize, Serialize};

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
            Self::Competitive => !matches!(
                kind,
                FixtureCompetition::Friendly
                    | FixtureCompetition::FriendlyCup
                    | FixtureCompetition::PreseasonTournament
            ),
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

/// Whether a match engine measured the line's detail: any of its detail counters is non-zero (the
/// rule `PlayerSeasonStats::backfill_detail_minutes` already uses for player seasons).
pub(crate) fn is_measured(line: &TeamMatchStatsRecord) -> bool {
    line.shots > 0
        || line.shots_on_target > 0
        || line.passes_attempted > 0
        || line.tackles_won > 0
        || line.interceptions > 0
        || line.fouls_committed > 0
}

pub(crate) fn rounded(value: f64) -> f32 {
    ((value * 100.0).round() / 100.0) as f32
}

pub(crate) fn ratio(numerator: u32, denominator: u32) -> Option<f32> {
    (denominator > 0).then(|| rounded(f64::from(numerator) / f64::from(denominator)))
}
