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

/// One player's rows over the given sides, read through the real aggregation.
fn rows(
    teams: &[TeamMatchStatsRecord],
    players: &[PlayerMatchStatsRecord],
) -> Vec<super::players::PlayerRow> {
    let game = crate::test_support::empty_game();
    let coverage = Coverage::of(teams, players, 2026);
    super::players::rows_of(&game, players.iter(), &coverage)
}

fn passing(fixture: &str, completed: u8, attempted: u8) -> PlayerMatchStatsRecord {
    let mut line = player(fixture, attempted);
    line.passes_completed = completed;
    line
}

/// Given a player who played one classic match (24 of 26 passes in the chain log) and one managed
///       match (200 of 255 passes),
/// When his row is read,
/// Then no pooled pass total or accuracy is given for him: each definition is shown with its own
///      minutes, counts and rate, and neither number is the other's denominator.
#[test]
fn a_player_in_both_engines_has_each_definition_but_no_pooled_passing() {
    let teams = [
        line("chain", MatchCoverage::CLASSIC),
        line("spatial", MatchCoverage::SPATIAL),
    ];
    let players = [passing("chain", 24, 26), {
        let mut managed = passing("spatial", 200, 255);
        managed.passes_completed = 200;
        managed
    }];
    let row = &rows(&teams, &players)[0];
    assert_eq!(row.passes_completed, None);
    assert_eq!(row.passes_attempted, None);
    assert_eq!(row.pass_accuracy, None);
    assert_eq!(row.pass_family, None);
    let split: Vec<(&str, u32, u32, u32)> = row
        .pass_split
        .iter()
        .map(|s| (s.family.as_str(), s.minutes, s.completed, s.attempted))
        .collect();
    assert_eq!(split, [("chain", 90, 24, 26), ("spatial", 90, 200, 255)]);
    assert_eq!(row.pass_split[0].accuracy.map(|a| a.round()), Some(92.0));
}

/// Given the same two matches with the engine tags swapped,
/// Then the figures follow the tags, not the order or the size of the numbers: a producer that
///      mislabelled its matches would show here (the negative control of the split).
#[test]
fn swapping_the_engine_tags_swaps_the_definitions_the_figures_are_filed_under() {
    let teams = [
        line("a", MatchCoverage::SPATIAL),
        line("b", MatchCoverage::CLASSIC),
    ];
    let players = [passing("a", 24, 26), passing("b", 200, 255)];
    let row = &rows(&teams, &players)[0];
    let figure = |family: &str| {
        row.pass_split
            .iter()
            .find(|s| s.family == family)
            .map(|s| s.attempted)
    };
    assert_eq!(figure("spatial"), Some(26));
    assert_eq!(figure("chain"), Some(255));
}

/// Given a player whose matches were all of one definition,
/// Then his figures are given as before, with the definition named.
#[test]
fn a_player_of_one_definition_keeps_his_pooled_figures_and_names_it() {
    let teams = [
        line("a", MatchCoverage::SPATIAL),
        line("b", MatchCoverage::SPATIAL),
    ];
    let players = [passing("a", 40, 50), passing("b", 30, 50)];
    let row = &rows(&teams, &players)[0];
    assert_eq!(row.passes_completed, Some(70));
    assert_eq!(row.passes_attempted, Some(100));
    assert_eq!(row.pass_accuracy, Some(70.0));
    assert_eq!(row.pass_family.as_deref(), Some("spatial"));
    assert_eq!(row.pass_split.len(), 1);
}

/// Given a managed match and an old match from before provenance, both with player passes,
/// Then the old line's passes are filed as `unknown` and are not added to the managed ones.
#[test]
fn an_old_lines_passes_are_unknown_and_never_joined_to_a_known_definition() {
    let teams = [
        line("new", MatchCoverage::SPATIAL),
        line("old", MatchCoverage::default()),
    ];
    let players = [passing("new", 40, 50), passing("old", 20, 25)];
    let row = &rows(&teams, &players)[0];
    assert_eq!(row.pass_accuracy, None);
    let families: Vec<&str> = row.pass_split.iter().map(|s| s.family.as_str()).collect();
    assert_eq!(families, ["spatial", "unknown"]);
}

/// Given a player who made no pass in a match whose engine recorded players' passes, and the same
///       match in which the engine recorded none,
/// Then the first is a measured zero (his definition is present with no attempts and no rate) and
///      the second leaves no passing at all: unmeasured is not zero.
#[test]
fn a_measured_zero_is_told_from_an_unmeasured_match() {
    let measured = [line("m", MatchCoverage::SPATIAL)];
    let none_made = [passing("m", 0, 0)];
    let row = &rows(&measured, &none_made)[0];
    assert_eq!(row.pass_family.as_deref(), Some("spatial"));
    assert_eq!((row.passes_attempted, row.pass_accuracy), (Some(0), None));

    let mut unrecorded = line("u", MatchCoverage::SPATIAL);
    unrecorded.coverage =
        MatchCoverage::from_bits(MatchCoverage::SPATIAL.bits() & !MatchCoverage::PLAYER_PASSES);
    let row = &rows(&[unrecorded], &[passing("u", 0, 0)])[0];
    assert_eq!(row.passes_attempted, None);
    assert!(row.pass_split.is_empty());
}

// --- the career line: the same join, over every line still kept ---------------------------------

fn career(
    teams: &[TeamMatchStatsRecord],
    players: &[PlayerMatchStatsRecord],
) -> Vec<super::players::PassFigures> {
    let stats = domain::stats::StatsState::with_lines(players.to_vec(), teams.to_vec());
    super::players::career_pass_figures(&stats, "p")
}

fn figures(split: &[super::players::PassFigures]) -> Vec<(&str, u32, u32, u32)> {
    split
        .iter()
        .map(|s| (s.family.as_str(), s.minutes, s.completed, s.attempted))
        .collect()
}

/// Given a career of one classic match and one managed match (in different seasons),
/// When the career's passes are read,
/// Then each definition has its own minutes, counts and rate, and nothing is added across them.
#[test]
fn a_career_in_both_engines_is_split_by_definition_and_never_pooled() {
    let mut managed_team = line("spatial", MatchCoverage::SPATIAL);
    managed_team.season = 2027;
    let mut managed = passing("spatial", 200, 255);
    managed.season = 2027;
    let teams = [line("chain", MatchCoverage::CLASSIC), managed_team];
    let split = career(&teams, &[passing("chain", 24, 26), managed]);

    assert_eq!(
        figures(&split),
        [("chain", 90, 24, 26), ("spatial", 90, 200, 255)]
    );
    assert_eq!(split[0].accuracy.map(|a| a.round()), Some(92.0));
}

/// Given the same two matches with their engine tags swapped,
/// Then the figures follow the tags, not the order or the size of the numbers.
#[test]
fn a_careers_figures_follow_the_tags_not_the_order() {
    let teams = [
        line("a", MatchCoverage::SPATIAL),
        line("b", MatchCoverage::CLASSIC),
    ];
    let split = career(&teams, &[passing("a", 24, 26), passing("b", 200, 255)]);
    assert_eq!(
        figures(&split),
        [("chain", 90, 200, 255), ("spatial", 90, 24, 26)]
    );
}

/// Given a match from before provenance beside a managed one,
/// Then the old match is `unknown` and is never joined to a known definition.
#[test]
fn an_old_match_in_a_career_is_unknown_not_relabelled() {
    let teams = [
        line("new", MatchCoverage::SPATIAL),
        line("old", MatchCoverage::default()),
    ];
    let split = career(&teams, &[passing("new", 40, 50), passing("old", 20, 25)]);
    assert_eq!(
        figures(&split),
        [("spatial", 90, 40, 50), ("unknown", 90, 20, 25)]
    );
}

/// Given a player who made no pass in a match whose engine recorded passes, and one in which it
///       recorded none,
/// Then the first is a measured zero (its definition is present with no attempts and no rate) and
///      the second adds nothing: unmeasured is not zero.
#[test]
fn a_careers_measured_zero_is_not_an_unmeasured_match() {
    let split = career(&[line("m", MatchCoverage::SPATIAL)], &[passing("m", 0, 0)]);
    assert_eq!(figures(&split), [("spatial", 90, 0, 0)]);
    assert_eq!(split[0].accuracy, None);

    let mut unrecorded = line("u", MatchCoverage::SPATIAL);
    unrecorded.coverage =
        MatchCoverage::from_bits(MatchCoverage::SPATIAL.bits() & !MatchCoverage::PLAYER_PASSES);
    assert!(career(&[unrecorded], &[passing("u", 0, 0)]).is_empty());
}

/// Given a player who moved clubs between two matches of one definition,
/// Then both count under it: the join is by the club he played for in that match.
#[test]
fn a_transferred_players_matches_join_the_team_line_of_the_club_he_played_for() {
    let mut elsewhere_team = line("second", MatchCoverage::CLASSIC);
    elsewhere_team.team_id = "other-club".to_string();
    let mut elsewhere = passing("second", 18, 20);
    elsewhere.team_id = "other-club".to_string();
    let teams = [line("first", MatchCoverage::CLASSIC), elsewhere_team];
    let split = career(&teams, &[passing("first", 24, 26), elsewhere]);
    assert_eq!(figures(&split), [("chain", 180, 42, 46)]);
}

/// Given a player line whose team line is no longer kept (folded away),
/// Then its passes are in no definition: they are not guessed into one.
#[test]
fn a_line_whose_team_line_is_gone_is_in_no_definition() {
    let split = career(
        &[line("kept", MatchCoverage::CLASSIC)],
        &[passing("kept", 24, 26), passing("folded-away", 30, 40)],
    );
    assert_eq!(figures(&split), [("chain", 90, 24, 26)]);
}

/// Given another player's lines among the kept ones, Then they are not his.
#[test]
fn a_careers_passes_are_only_his_own() {
    let mut other = passing("a", 99, 100);
    other.player_id = "someone-else".to_string();
    let split = career(
        &[line("a", MatchCoverage::CLASSIC)],
        &[passing("a", 24, 26), other],
    );
    assert_eq!(figures(&split), [("chain", 90, 24, 26)]);
}

/// Given ten seasons, five classic then five managed, once with every line kept and once played out
///       season by season (which folds the oldest five into totals),
/// When the career's passes are read,
/// Then they are the same: the fold filed the old passes under their definitions before dropping
///      the lines, so folding changes nothing the career line shows.
#[test]
fn folding_old_seasons_changes_nothing_in_the_career_line() {
    let mut teams = Vec::new();
    let mut players = Vec::new();
    for season in 2030..2040u32 {
        let fixture = format!("f-{season}");
        let mut team = line(
            &fixture,
            if season < 2035 {
                MatchCoverage::CLASSIC
            } else {
                MatchCoverage::SPATIAL
            },
        );
        team.season = season;
        let mut mine = passing(&fixture, 20, 25);
        mine.season = season;
        teams.push(team);
        players.push(mine);
    }
    let mut played_out = domain::stats::StatsState::default();
    for (team, mine) in teams.iter().zip(&players) {
        played_out.append(domain::stats::StatsState::with_lines(
            vec![mine.clone()],
            vec![team.clone()],
        ));
    }
    assert_eq!(
        played_out.player_matches.len(),
        5,
        "the oldest five were folded"
    );
    let kept_all = domain::stats::StatsState::with_lines(players, teams);

    let folded = super::players::career_pass_figures(&played_out, "p");
    let kept = super::players::career_pass_figures(&kept_all, "p");

    assert_eq!(
        figures(&kept),
        [("chain", 450, 100, 125), ("spatial", 450, 100, 125)]
    );
    assert_eq!(figures(&folded), figures(&kept));
}

/// Given a folded history that holds all three definitions, each with its own numbers (a classic,
///       a managed and a provenance-less season),
/// Then the career's figures carry each one's own: nothing is dropped and nothing is swapped.
#[test]
fn a_folded_career_keeps_all_three_definitions_with_their_own_figures() {
    let mut stats = domain::stats::StatsState::default();
    let seasons = [
        (2030u32, MatchCoverage::CLASSIC, 11u8, 13u8),
        (2031, MatchCoverage::SPATIAL, 17, 19),
        (2032, MatchCoverage::default(), 23, 29),
    ];
    for (season, coverage, completed, attempted) in seasons {
        let fixture = format!("f-{season}");
        let mut team = line(&fixture, coverage);
        team.season = season;
        let mut mine = passing(&fixture, completed, attempted);
        mine.season = season;
        stats.append(domain::stats::StatsState::with_lines(
            vec![mine],
            vec![team],
        ));
    }
    for season in 2033..2040u32 {
        let fixture = format!("late-{season}");
        let mut team = line(&fixture, MatchCoverage::SPATIAL);
        team.season = season;
        let mut mine = passing(&fixture, 0, 0);
        mine.season = season;
        mine.player_id = "someone-else".to_string();
        stats.append(domain::stats::StatsState::with_lines(
            vec![mine],
            vec![team],
        ));
    }
    assert!(
        !stats.player_totals.is_empty(),
        "the old seasons were folded"
    );

    let split = super::players::career_pass_figures(&stats, "p");

    assert_eq!(
        figures(&split),
        [
            ("chain", 90, 11, 13),
            ("spatial", 90, 17, 19),
            ("unknown", 90, 23, 29)
        ]
    );
}
