//! What a team line's provenance changes: a measured zero is told from an unavailable figure by
//! what the engine that wrote the line counts, not by the value, and pass counts of different
//! definitions are never pooled.

use domain::league::FixtureCompetition;
use domain::stats::{MatchCoverage, PlayerMatchStatsRecord, TeamMatchStatsRecord};

use super::players::Coverage;
use super::summary::summarise;
use super::{is_measured, match_review};

fn line(fixture: &str, coverage: MatchCoverage) -> TeamMatchStatsRecord {
    TeamMatchStatsRecord {
        fixture_id: fixture.to_string(),
        season: 2026,
        matchday: 1,
        date: "2026-09-01".to_string(),
        competition: FixtureCompetition::League,
        competition_id: "league".to_string(),
        team_id: "club".to_string(),
        opponent_team_id: "other".to_string(),
        home_team_id: "club".to_string(),
        away_team_id: "other".to_string(),
        goals_for: 1,
        goals_against: 0,
        possession_pct: 50,
        shots: 10,
        shots_on_target: 4,
        passes_completed: 20,
        passes_attempted: 25,
        tackles_won: 0,
        interceptions: 5,
        fouls_committed: 8,
        yellow_cards: 1,
        red_cards: 0,
        coverage,
    }
}

fn player(fixture: &str, attempted: u8) -> PlayerMatchStatsRecord {
    PlayerMatchStatsRecord {
        fixture_id: fixture.to_string(),
        season: 2026,
        matchday: 1,
        date: "2026-09-01".to_string(),
        competition: FixtureCompetition::League,
        competition_id: "league".to_string(),
        player_id: "p".to_string(),
        team_id: "club".to_string(),
        opponent_team_id: "other".to_string(),
        home_team_id: "club".to_string(),
        away_team_id: "other".to_string(),
        home_goals: 1,
        away_goals: 0,
        minutes_played: 90,
        goals: 0,
        assists: 0,
        shots: 0,
        shots_on_target: 0,
        passes_completed: attempted.saturating_sub(2),
        passes_attempted: attempted,
        tackles_won: 0,
        interceptions: 0,
        fouls_committed: 0,
        yellow_cards: 0,
        red_cards: 0,
        rating: 6.5,
    }
}

/// Given a classic-engine side that made no tackle in a match, and a line from before provenance
///       with the same figures,
/// When tackles are summarised,
/// Then the classic side is a measured zero (tackles per match 0) and the old line is not counted.
#[test]
fn a_classic_side_with_no_tackle_is_a_measured_zero_and_an_old_line_is_not() {
    let classic = line("a", MatchCoverage::CLASSIC);
    let old = line("b", MatchCoverage::default());
    assert!(classic.counts_tackles());
    assert!(!old.counts_tackles());
    assert_eq!(summarise(&[&classic]).detail.tackles_per_match, Some(0.0));
    assert_eq!(summarise(&[&old]).detail.tackles_per_match, None);
}

/// Given a managed-engine line, which has no tackle event,
/// When tackles are summarised, even over a line that happens to hold a non-zero figure,
/// Then they are unavailable: provenance outranks the value.
#[test]
fn the_managed_engines_tackles_are_unavailable_whatever_the_value() {
    let mut spatial = line("a", MatchCoverage::SPATIAL);
    assert!(!spatial.counts_tackles());
    spatial.tackles_won = 3;
    assert!(!spatial.counts_tackles());
    assert_eq!(summarise(&[&spatial]).detail.tackles_per_match, None);
    assert!(is_measured(&spatial));
}

/// Given a managed-engine line whose shots, passes and the rest are all zero (a match the engine
///       measured and in which nothing happened),
/// Then it is still measured: only a line with no provenance is read by its values.
#[test]
fn a_recorded_line_of_zeros_is_measured_and_an_unrecorded_one_is_not() {
    let mut recorded = line("a", MatchCoverage::SPATIAL);
    let mut unrecorded = line("b", MatchCoverage::default());
    for l in [&mut recorded, &mut unrecorded] {
        l.shots = 0;
        l.shots_on_target = 0;
        l.passes_completed = 0;
        l.passes_attempted = 0;
        l.interceptions = 0;
        l.fouls_committed = 0;
    }
    assert!(is_measured(&recorded));
    assert!(!is_measured(&unrecorded));
}

/// Given one classic and one managed line,
/// When their passes are summarised together,
/// Then there is no pooled accuracy, and each definition keeps its own count and rate; given
///      lines of one definition, the accuracy is given.
#[test]
fn pass_counts_of_two_definitions_are_never_pooled() {
    let mut chain = line("a", MatchCoverage::CLASSIC);
    chain.passes_completed = 24;
    chain.passes_attempted = 26;
    let mut spatial = line("b", MatchCoverage::SPATIAL);
    spatial.passes_completed = 200;
    spatial.passes_attempted = 327;

    let mixed = summarise(&[&chain, &spatial]).detail;
    assert_eq!(mixed.pass_accuracy, None);
    let families: Vec<&str> = mixed.pass_split.iter().map(|s| s.family.as_str()).collect();
    assert_eq!(families, ["chain", "spatial"]);
    assert_eq!(mixed.pass_split[0].per_match, Some(26.0));
    assert_eq!(mixed.pass_split[1].per_match, Some(327.0));

    let alone = summarise(&[&chain]).detail;
    assert_eq!(alone.pass_accuracy.map(|a| a.round()), Some(92.0));
    assert_eq!(alone.pass_split.len(), 1);
}

/// Given a match review of a classic and of a managed match,
/// Then each side's passes name the definition they follow.
#[test]
fn a_match_review_says_how_the_passes_were_counted() {
    let chain = line("a", MatchCoverage::CLASSIC);
    let spatial = line("b", MatchCoverage::SPATIAL);
    let old = line("c", MatchCoverage::default());
    let family = |l: &TeamMatchStatsRecord| match_review::pass_definition_of(l);
    assert_eq!(family(&chain).as_deref(), Some("chain"));
    assert_eq!(family(&spatial).as_deref(), Some("spatial"));
    assert_eq!(family(&old), None);
}

/// Given a managed side whose line says its engine recorded each player's passes and one whose
///       line says it did not (older players' lines hold none),
/// When the players' pass coverage is read,
/// Then the first counts as passing and the second does not, even if a stray figure sits in a
///      player line; a line with no provenance is read by the player lines as before.
#[test]
fn a_players_passes_count_where_the_engine_recorded_them() {
    let recorded = line("a", MatchCoverage::SPATIAL);
    let mut unrecorded_passes = line("b", MatchCoverage::SPATIAL);
    unrecorded_passes.coverage =
        MatchCoverage::from_bits(MatchCoverage::SPATIAL.bits() & !MatchCoverage::PLAYER_PASSES);
    let legacy = line("c", MatchCoverage::default());
    let teams = [recorded, unrecorded_passes, legacy];
    let players = [player("a", 40), player("b", 12), player("c", 30)];

    let coverage = Coverage::of(&teams, &players, 2026);

    assert!(coverage.is_passing("a", "club"));
    assert!(!coverage.is_passing("b", "club"));
    assert!(coverage.is_passing("c", "club"));
}
