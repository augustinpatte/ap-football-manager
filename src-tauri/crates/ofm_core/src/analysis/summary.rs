//! A set of one club's match lines added up: results over every match, detail over the measured ones.

use domain::league::FixtureCompetition;
use domain::stats::{PassFamily, TeamMatchStatsRecord};
use serde::Serialize;

use super::{Outcome, is_measured, outcome_of, ratio};

/// Pass counts of one definition. The classic engine logs the passes that make up a chain of play
/// (about 26 a side); the managed engine counts every pass (a few hundred). They are different
/// quantities, so they are never added, averaged together or ranked against each other.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PassSplit {
    /// `chain`, `spatial` or `unknown` (a line from before provenance was recorded).
    pub family: String,
    pub matches: u32,
    pub completed: u32,
    pub attempted: u32,
    pub per_match: Option<f32>,
    pub accuracy: Option<f32>,
}

/// What the match engine measured, over the measured matches only.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Detail {
    /// Matches of the set whose detail was measured; every figure below is over these.
    pub measured_matches: u32,
    pub shots: u32,
    pub shots_on_target: u32,
    /// Goals scored in the measured matches, the numerator of `conversion`.
    pub goals_in_measured: u32,
    pub passes_completed: u32,
    pub passes_attempted: u32,
    /// The pass counts by definition, one entry per family present. `pass_accuracy` below is given
    /// only when there is one, and the split is the figure when there are two.
    pub pass_split: Vec<PassSplit>,
    pub tackles_won: u32,
    /// Measured matches whose engine counted tackles (the managed 2D engine counts none).
    pub tackle_matches: u32,
    pub interceptions: u32,
    pub shots_per_match: Option<f32>,
    /// Goals scored per measured match, the companion of `shots_per_match`.
    pub goals_per_measured_match: Option<f32>,
    /// Goals per shot.
    pub conversion: Option<f32>,
    /// Shots on target per shot.
    pub accuracy: Option<f32>,
    /// Average possession, in percent.
    pub possession: Option<f32>,
    pub pass_accuracy: Option<f32>,
    pub tackles_per_match: Option<f32>,
    pub interceptions_per_match: Option<f32>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Summary {
    pub played: u32,
    pub wins: u32,
    pub draws: u32,
    pub losses: u32,
    pub goals_for: u32,
    pub goals_against: u32,
    pub clean_sheets: u32,
    pub goals_for_per_match: Option<f32>,
    pub goals_against_per_match: Option<f32>,
    /// Domestic league matches among them, and the points they earned: a cup result is not a point.
    pub league_played: u32,
    pub league_points: u32,
    pub points_per_league_match: Option<f32>,
    pub detail: Detail,
}

pub(crate) fn is_league(line: &TeamMatchStatsRecord) -> bool {
    matches!(line.competition, FixtureCompetition::League)
}

pub(crate) fn points_of(outcome: Outcome) -> u32 {
    match outcome {
        Outcome::Win => 3,
        Outcome::Draw => 1,
        Outcome::Loss => 0,
    }
}

pub(crate) fn summarise(lines: &[&TeamMatchStatsRecord]) -> Summary {
    let mut s = Summary {
        played: lines.len() as u32,
        ..Summary::default()
    };
    let mut possession_total = 0u32;
    for line in lines {
        let outcome = outcome_of(line);
        match outcome {
            Outcome::Win => s.wins += 1,
            Outcome::Draw => s.draws += 1,
            Outcome::Loss => s.losses += 1,
        }
        s.goals_for += u32::from(line.goals_for);
        s.goals_against += u32::from(line.goals_against);
        s.clean_sheets += u32::from(line.goals_against == 0);
        if is_league(line) {
            s.league_played += 1;
            s.league_points += points_of(outcome);
        }
        if is_measured(line) {
            let d = &mut s.detail;
            d.measured_matches += 1;
            d.shots += u32::from(line.shots);
            d.shots_on_target += u32::from(line.shots_on_target);
            d.goals_in_measured += u32::from(line.goals_for);
            if line.counts_passes() {
                d.passes_completed += u32::from(line.passes_completed);
                d.passes_attempted += u32::from(line.passes_attempted);
                let family = match line.coverage.pass_family() {
                    PassFamily::Chain => "chain",
                    PassFamily::Spatial => "spatial",
                    PassFamily::Unknown => "unknown",
                };
                let slot = match d.pass_split.iter().position(|split| split.family == family) {
                    Some(index) => index,
                    None => {
                        d.pass_split.push(PassSplit {
                            family: family.to_string(),
                            ..PassSplit::default()
                        });
                        d.pass_split.len() - 1
                    }
                };
                let split = &mut d.pass_split[slot];
                split.matches += 1;
                split.completed += u32::from(line.passes_completed);
                split.attempted += u32::from(line.passes_attempted);
            }
            d.tackles_won += u32::from(line.tackles_won);
            d.tackle_matches += u32::from(line.counts_tackles());
            d.interceptions += u32::from(line.interceptions);
            possession_total += u32::from(line.possession_pct);
        }
    }
    s.goals_for_per_match = ratio(s.goals_for, s.played);
    s.goals_against_per_match = ratio(s.goals_against, s.played);
    s.points_per_league_match = ratio(s.league_points, s.league_played);
    let d = &mut s.detail;
    d.shots_per_match = ratio(d.shots, d.measured_matches);
    d.goals_per_measured_match = ratio(d.goals_in_measured, d.measured_matches);
    d.conversion = ratio(d.goals_in_measured, d.shots);
    d.accuracy = ratio(d.shots_on_target, d.shots);
    d.possession = ratio(possession_total, d.measured_matches);
    for split in &mut d.pass_split {
        split.per_match = ratio(split.attempted, split.matches);
        split.accuracy = ratio(split.completed * 100, split.attempted);
    }
    d.pass_split.sort_by(|a, b| a.family.cmp(&b.family));
    // Pooled only where every counted line follows one definition of a pass.
    d.pass_accuracy = match d.pass_split.as_slice() {
        [only] => only.accuracy,
        _ => None,
    };
    d.tackles_per_match = ratio(d.tackles_won, d.tackle_matches);
    d.interceptions_per_match = ratio(d.interceptions, d.measured_matches);
    s
}
