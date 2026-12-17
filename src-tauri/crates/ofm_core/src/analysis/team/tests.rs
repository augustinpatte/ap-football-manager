//! Scenario tests for the team analysis: what a team's recorded lines say, and what they do not.

use domain::league::FixtureCompetition;
use domain::stats::TeamMatchStatsRecord;

use super::*;
use crate::analysis::cohort::{Benchmark, NoStanding};
use crate::analysis::{CompetitionIndex, CompetitionScope, Venue};

/// A line of `team` against `opponent`. `measured` gives it engine detail (shots 10, 5 on target,
/// 50 % possession, 100 passes of 80 completed); without it the detail is zero, as a lightweight
/// match writes it.
struct Line {
    team: &'static str,
    opponent: &'static str,
    season: u32,
    day: u32,
    home: bool,
    score: (u8, u8),
    kind: FixtureCompetition,
    measured: bool,
    /// The competition the line names; by default one per kind.
    competition_id: Option<&'static str>,
}

impl Line {
    fn new(team: &'static str, day: u32, score: (u8, u8)) -> Self {
        Self {
            team,
            opponent: "other",
            season: 2026,
            day,
            home: true,
            score,
            kind: FixtureCompetition::League,
            measured: true,
            competition_id: None,
        }
    }
    fn of(mut self, competition_id: &'static str) -> Self {
        self.competition_id = Some(competition_id);
        self
    }
    fn away(mut self) -> Self {
        self.home = false;
        self
    }
    fn cup(mut self) -> Self {
        self.kind = FixtureCompetition::Cup;
        self
    }
    fn lightweight(mut self) -> Self {
        self.measured = false;
        self
    }
    fn season(mut self, season: u32) -> Self {
        self.season = season;
        self
    }
    fn kind(mut self, kind: FixtureCompetition) -> Self {
        self.kind = kind;
        self
    }
    fn record(self) -> TeamMatchStatsRecord {
        let (home_team_id, away_team_id) = if self.home {
            (self.team, self.opponent)
        } else {
            (self.opponent, self.team)
        };
        let detail = |on: u16| if self.measured { on } else { 0 };
        let by_kind = match self.kind {
            FixtureCompetition::League => "L1",
            FixtureCompetition::Cup => "C1",
            _ => "",
        };
        TeamMatchStatsRecord {
            coverage: Default::default(),
            fixture_id: format!("{}-{}-{}", self.team, self.season, self.day),
            season: self.season,
            matchday: self.day,
            date: format!("{}-09-{:02}", self.season, self.day),
            competition: self.kind,
            competition_id: self.competition_id.unwrap_or(by_kind).into(),
            team_id: self.team.into(),
            opponent_team_id: self.opponent.into(),
            home_team_id: home_team_id.into(),
            away_team_id: away_team_id.into(),
            goals_for: self.score.0,
            goals_against: self.score.1,
            possession_pct: if self.measured { 50 } else { 0 },
            shots: detail(10),
            shots_on_target: detail(5),
            passes_completed: detail(80),
            passes_attempted: detail(100),
            tackles_won: detail(12),
            interceptions: detail(6),
            fouls_committed: detail(9),
            yellow_cards: 0,
            red_cards: 0,
        }
    }
}

fn records(lines: Vec<Line>) -> Vec<TeamMatchStatsRecord> {
    lines.into_iter().map(Line::record).collect()
}

/// The analysis as the command asks for it, with nothing to resolve: the lines name their own
/// competitions.
fn analyse(all: &[TeamMatchStatsRecord], query: &AnalysisQuery) -> Option<TeamAnalysis> {
    super::analyse(all, &CompetitionIndex::default(), query)
}

fn query(team: &str) -> AnalysisQuery {
    AnalysisQuery {
        team_id: team.into(),
        competition: CompetitionScope::League,
        ..AnalysisQuery::default()
    }
}

/// Given a win, a draw and a loss in the league and a cup win
/// When the league is analysed, and then every competitive match
/// Then points come from the three league matches only (a cup result is not a point), and the cup
///   is in the record and the goals but not in the points per league match.
#[test]
fn points_are_a_league_figure_and_a_cup_result_is_not_one() {
    let all = records(vec![
        Line::new("a", 1, (2, 0)),
        Line::new("a", 2, (1, 1)),
        Line::new("a", 3, (0, 3)),
        Line::new("a", 4, (4, 0)).cup(),
    ]);
    let league = analyse(&all, &query("a")).unwrap().summary;
    assert_eq!((league.played, league.league_points), (3, 4));
    assert_eq!(league.points_per_league_match, Some(1.33));
    let everything = analyse(
        &all,
        &AnalysisQuery {
            competition: CompetitionScope::Competitive,
            ..query("a")
        },
    )
    .unwrap()
    .summary;
    assert_eq!((everything.played, everything.wins), (4, 2));
    assert_eq!((everything.league_played, everything.league_points), (3, 4));
    assert_eq!(everything.goals_for, 7);
    assert_eq!(everything.clean_sheets, 2);
}

/// Given friendlies and a preseason tournament among the lines
/// Then the competitive scope leaves them out.
#[test]
fn friendlies_are_not_competitive() {
    let all = records(vec![
        Line::new("a", 1, (1, 0)),
        Line::new("a", 2, (9, 0)).kind(FixtureCompetition::Friendly),
        Line::new("a", 3, (9, 0)).kind(FixtureCompetition::PreseasonTournament),
    ]);
    let summary = analyse(
        &all,
        &AnalysisQuery {
            competition: CompetitionScope::Competitive,
            ..query("a")
        },
    )
    .unwrap()
    .summary;
    assert_eq!((summary.played, summary.goals_for), (1, 1));
}

/// Given three measured matches and two lightweight ones (detail zero)
/// Then the measured figures are over the three measured matches, not diluted by the two; the
///   lightweight matches still count as played and for goals; and a match row carries no shots for
///   them rather than a zero.
#[test]
fn an_unmeasured_match_is_not_a_measured_zero() {
    let all = records(vec![
        Line::new("a", 1, (1, 0)),
        Line::new("a", 2, (1, 0)),
        Line::new("a", 3, (1, 0)),
        Line::new("a", 4, (1, 0)).lightweight(),
        Line::new("a", 5, (1, 0)).lightweight(),
    ]);
    let analysis = analyse(&all, &query("a")).unwrap();
    let detail = &analysis.summary.detail;
    assert_eq!((analysis.summary.played, detail.measured_matches), (5, 3));
    assert_eq!(detail.shots_per_match, Some(10.0));
    assert_eq!(detail.possession, Some(50.0));
    assert_eq!(detail.pass_accuracy, Some(80.0));
    let newest = &analysis.matches[0];
    assert!(!newest.measured && newest.shots.is_none() && newest.possession.is_none());
    assert!(analysis.matches[4].shots == Some(10));
}

/// Given a team none of whose matches were measured
/// Then every rate over detail is absent, not zero.
#[test]
fn with_nothing_measured_the_detail_is_absent() {
    let all = records(vec![
        Line::new("a", 1, (1, 0)).lightweight(),
        Line::new("a", 2, (0, 0)).lightweight(),
    ]);
    let detail = analyse(&all, &query("a")).unwrap().summary.detail;
    assert_eq!(detail.measured_matches, 0);
    assert!(detail.shots_per_match.is_none() && detail.conversion.is_none());
    assert!(detail.possession.is_none() && detail.pass_accuracy.is_none());
}

/// Given goals scored in matches that were measured and in one that was not
/// Then conversion is goals of the measured matches over their shots: the numerator and the
///   denominator cover the same matches.
#[test]
fn conversion_uses_matching_denominators() {
    let all = records(vec![
        Line::new("a", 1, (2, 0)),
        Line::new("a", 2, (0, 0)),
        Line::new("a", 3, (7, 0)).lightweight(),
    ]);
    let detail = analyse(&all, &query("a")).unwrap().summary.detail;
    // 2 goals over 20 shots in two measured matches; the seven goals of the lightweight one do not
    // count against shots nobody counted.
    assert_eq!(detail.conversion, Some(0.1));
    assert_eq!(detail.accuracy, Some(0.5));
}

/// Given home and away matches
/// When the venue is cut to away
/// Then the summary and the list are the away matches, and the home/away split still shows both.
#[test]
fn the_venue_cut_and_the_split_agree() {
    let all = records(vec![
        Line::new("a", 1, (3, 0)),
        Line::new("a", 2, (0, 1)).away(),
        Line::new("a", 3, (1, 1)).away(),
    ]);
    let away = analyse(
        &all,
        &AnalysisQuery {
            venue: Venue::Away,
            ..query("a")
        },
    )
    .unwrap();
    assert_eq!(away.summary.played, 2);
    assert!(away.matches.iter().all(|m| !m.home));
    assert_eq!((away.home.played, away.away.played), (1, 2));
    assert_eq!(away.home.goals_for, 3);
}

/// Given six matches in the order they were played, the lines stored out of order
/// Then the list is newest first by date and the trend starts only once it has a full window,
///   with points only where every match of the window was a league one.
#[test]
fn the_trend_needs_a_full_window_of_comparable_matches() {
    let mut all = records(vec![
        Line::new("a", 1, (1, 0)),
        Line::new("a", 2, (1, 0)),
        Line::new("a", 3, (1, 0)),
        Line::new("a", 4, (1, 0)),
        Line::new("a", 5, (1, 0)),
        Line::new("a", 6, (0, 0)).cup(),
    ]);
    all.reverse();
    let analysis = analyse(
        &all,
        &AnalysisQuery {
            competition: CompetitionScope::Competitive,
            ..query("a")
        },
    )
    .unwrap();
    assert_eq!(analysis.matches[0].date, "2026-09-06");
    assert_eq!(analysis.trend.len(), 2);
    assert_eq!(analysis.trend[0].points, Some(3.0));
    assert_eq!(
        analysis.trend[1].points, None,
        "the window holds a cup match"
    );
    let short = analyse(&all[..4], &query("a")).unwrap();
    assert!(short.trend.is_empty());
}

/// Given matches on the same date and matchday
/// Then the order is by fixture id, so the answer never depends on how the lines were stored.
#[test]
fn ties_are_broken_by_fixture_not_by_storage_order() {
    let mut first = Line::new("a", 1, (1, 0)).record();
    first.fixture_id = "z".into();
    let mut second = Line::new("a", 1, (2, 0)).record();
    second.fixture_id = "b".into();
    let forward = analyse(&[first.clone(), second.clone()], &query("a")).unwrap();
    let backward = analyse(&[second, first], &query("a")).unwrap();
    assert_eq!(forward.matches, backward.matches);
    assert_eq!(forward.matches[0].fixture_id, "z");
}

/// Given three clubs with enough matches and one with too few
/// Then the standing ranks the three, the club with too few is not in it, a tie shares a rank, and
///   the cohort is named by its size.
#[test]
fn the_standing_compares_clubs_with_enough_matches() {
    let mut lines = Vec::new();
    for day in 1..=5 {
        lines.push(Line::new("a", day, (2, 1)));
        lines.push(Line::new("b", day, (3, 0)));
        lines.push(Line::new("c", day, (2, 1)));
    }
    lines.push(Line::new("d", 1, (9, 0)));
    let standing = analyse(&records(lines), &query("a"))
        .unwrap()
        .standing
        .unwrap();
    let scored = standing
        .ranks
        .iter()
        .find(|r| r.metric == "goalsForPerMatch")
        .unwrap();
    assert_eq!((scored.rank, scored.of), (2, 3));
    let conceded = standing
        .ranks
        .iter()
        .find(|r| r.metric == "goalsAgainstPerMatch")
        .unwrap();
    assert_eq!(
        (conceded.rank, conceded.of),
        (2, 3),
        "b concedes least; a and c tie behind"
    );
    assert_eq!(standing.min_matches, MIN_RANKED_MATCHES);
}

/// Given a club whose matches were mostly lightweight
/// Then it is not ranked on a figure over detail (too few measured), but still on goals.
#[test]
fn a_club_is_ranked_on_detail_only_with_enough_measured_matches() {
    let mut lines = Vec::new();
    for day in 1..=5 {
        lines.push(Line::new("a", day, (1, 0)).lightweight());
        lines.push(Line::new("b", day, (1, 0)));
    }
    let standing = analyse(&records(lines), &query("a"))
        .unwrap()
        .standing
        .unwrap();
    let metrics: Vec<&str> = standing.ranks.iter().map(|r| r.metric.as_str()).collect();
    assert!(metrics.contains(&"goalsForPerMatch"));
    assert!(!metrics.contains(&"shotsPerMatch") && !metrics.contains(&"possession"));
}

/// Given questions whose clubs' figures are not comparable
/// Then no standing is given and the reason is named: a mixed scope, a partial window, a venue cut,
///   too few matches.
#[test]
fn no_standing_is_claimed_where_the_comparison_is_not_fair() {
    let mut lines = Vec::new();
    for day in 1..=5 {
        lines.push(Line::new("a", day, (1, 0)));
        lines.push(Line::new("b", day, (1, 0)));
    }
    let all = records(lines);
    let ask = |q: AnalysisQuery| analyse(&all, &q).unwrap().no_standing;
    assert_eq!(
        ask(AnalysisQuery {
            competition: CompetitionScope::Competitive,
            ..query("a")
        }),
        Some(NoStanding::ScopeMixed)
    );
    assert_eq!(
        ask(AnalysisQuery {
            last: Some(3),
            ..query("a")
        }),
        Some(NoStanding::WindowIsPartial)
    );
    assert_eq!(
        ask(AnalysisQuery {
            venue: Venue::Home,
            ..query("a")
        }),
        Some(NoStanding::VenueSplit)
    );
    assert_eq!(
        ask(AnalysisQuery {
            competition: CompetitionScope::Cup,
            ..query("a")
        }),
        Some(NoStanding::TooFewMatches)
    );
    assert_eq!(ask(query("a")), None);
}

/// Given lines of two seasons
/// Then the default is the latest, an earlier one can be asked for, and the seasons are listed
///   newest first; a team with no line has no analysis.
#[test]
fn seasons_default_to_the_latest_and_the_others_are_listed() {
    let all = records(vec![
        Line::new("a", 1, (1, 0)).season(2025),
        Line::new("a", 1, (0, 2)).season(2026),
    ]);
    let latest = analyse(&all, &query("a")).unwrap();
    assert_eq!((latest.season, latest.summary.goals_for), (2026, 0));
    assert_eq!(latest.seasons_available, [2026, 2025]);
    let earlier = analyse(
        &all,
        &AnalysisQuery {
            season: Some(2025),
            ..query("a")
        },
    )
    .unwrap();
    assert_eq!(earlier.summary.goals_for, 1);
    assert!(analyse(&all, &query("nobody")).is_none());
}

/// Given the latest N matches asked for
/// Then the summary is over those N only.
#[test]
fn a_latest_n_window_cuts_the_summary() {
    let all = records(vec![
        Line::new("a", 1, (5, 0)),
        Line::new("a", 2, (0, 0)),
        Line::new("a", 3, (0, 0)),
    ]);
    let summary = analyse(
        &all,
        &AnalysisQuery {
            last: Some(2),
            ..query("a")
        },
    )
    .unwrap()
    .summary;
    assert_eq!((summary.played, summary.goals_for), (2, 0));
}

/// Budget, stated before it was measured: over 250 000 lines (about five seasons of a populated
/// world) one analysis takes under 25 ms at the median and 50 ms at the 95th percentile, and its
/// answer serialized is under 40 KB, because the list and the trend are bounded and nothing else
/// grows with the history. Run on request, in release:
/// `cargo test --release -p ofm_core --lib team_analysis::tests::budget -- --ignored --nocapture`.
#[test]
#[ignore = "measures time and payload; run on request"]
fn budget_one_analysis_over_five_seasons_of_a_populated_world() {
    let clubs = 510u32;
    let mut all = Vec::new();
    for season in 2022..=2026u32 {
        for day in 1..=99u32 {
            for club in 0..clubs {
                let team: &'static str = Box::leak(format!("club{club}").into_boxed_str());
                let mut line =
                    Line::new(team, day, ((club % 4) as u8, (day % 3) as u8)).season(season);
                if (club + day) % 7 == 0 {
                    line = line.lightweight();
                }
                if day % 10 == 0 {
                    line = line.cup();
                }
                all.push(line.record());
            }
        }
    }
    all.reverse();
    assert!(all.len() >= 250_000);
    let q = AnalysisQuery {
        team_id: "club7".into(),
        season: Some(2026),
        competition: CompetitionScope::League,
        ..AnalysisQuery::default()
    };
    let mut millis: Vec<f64> = (0..21)
        .map(|_| {
            let start = std::time::Instant::now();
            let answer = analyse(&all, &q).unwrap();
            std::hint::black_box(&answer);
            start.elapsed().as_secs_f64() * 1000.0
        })
        .collect();
    millis.sort_by(f64::total_cmp);
    let (median, p95) = (millis[10], millis[19]);
    let bytes = serde_json::to_string(&analyse(&all, &q).unwrap())
        .unwrap()
        .len();
    println!(
        "lines {} | median {median:.2} ms | p95 {p95:.2} ms | payload {bytes} bytes",
        all.len()
    );
    assert!(median < 25.0 && p95 < 50.0, "median {median} p95 {p95}");
    assert!(bytes < 40_000, "{bytes} bytes");
}

// ---------------------------------------------------------------------------
// Competition identity: who is compared with whom
// ---------------------------------------------------------------------------

/// Five matches of each club: "a" and "b" in L1, scoring little; "x" and "y" in another league,
/// L2, scoring a lot.
fn two_leagues() -> Vec<Line> {
    let mut lines = Vec::new();
    for day in 1..=5 {
        lines.push(Line::new("a", day, (2, 0)));
        lines.push(Line::new("b", day, (1, 1)));
        lines.push(Line::new("x", day, (6, 0)).of("L2"));
        lines.push(Line::new("y", day, (5, 1)).of("L2"));
    }
    lines
}

fn rank_of(analysis: &TeamAnalysis, metric: &str) -> (u32, u32) {
    let rank = analysis
        .standing
        .as_ref()
        .expect("a standing")
        .ranks
        .iter()
        .find(|r| r.metric == metric)
        .expect("the figure");
    (rank.rank, rank.of)
}

/// Given two leagues of different countries whose clubs score very differently
/// When a club of the first is analysed
/// Then it is ranked and listed among its own division only; the other league's clubs are in no
///   rank, table or scatter.
#[test]
fn an_unrelated_league_does_not_enter_the_standing() {
    let analysis = analyse(&records(two_leagues()), &query("a")).unwrap();
    assert_eq!(rank_of(&analysis, "goalsForPerMatch"), (1, 2));
    assert_eq!(rank_of(&analysis, "pointsPerLeagueMatch"), (1, 2));
    let standing = analysis.standing.unwrap();
    let clubs: Vec<&str> = standing.clubs.iter().map(|c| c.team_id.as_str()).collect();
    assert_eq!(clubs, ["a", "b"]);
    assert_eq!(standing.cohort.competition_id.as_deref(), Some("L1"));
    assert!(!standing.cohort.worldwide);
}

/// Given the same two leagues
/// When the worldwide benchmark is asked for
/// Then it is a separate, labelled answer: every league club is ranked, and no table of hundreds of
///   clubs is sent.
#[test]
fn the_worldwide_benchmark_is_asked_for_and_says_so() {
    let analysis = analyse(
        &records(two_leagues()),
        &AnalysisQuery {
            benchmark: Benchmark::Worldwide,
            ..query("a")
        },
    )
    .unwrap();
    assert_eq!(rank_of(&analysis, "goalsForPerMatch"), (3, 4));
    let standing = analysis.standing.unwrap();
    assert!(standing.cohort.worldwide && standing.cohort.competition_id.is_none());
    assert!(standing.clubs.is_empty());
}

/// Given a club that played last season in another division than this one, with that division's
///   clubs of last season
/// Then last season is compared with the clubs that were in it then, not with today's neighbours.
#[test]
fn an_earlier_season_is_compared_with_its_own_members() {
    let mut lines = two_leagues();
    for day in 1..=5 {
        lines.push(Line::new("a", day, (1, 0)).season(2025).of("L2"));
        lines.push(Line::new("x", day, (3, 0)).season(2025).of("L2"));
        lines.push(Line::new("b", day, (9, 0)).season(2025));
    }
    let earlier = analyse(
        &records(lines),
        &AnalysisQuery {
            season: Some(2025),
            ..query("a")
        },
    )
    .unwrap();
    let standing = earlier.standing.unwrap();
    let clubs: Vec<&str> = standing.clubs.iter().map(|c| c.team_id.as_str()).collect();
    assert_eq!(clubs, ["a", "x"], "b was not in that division then");
}

/// Given lines that do not say their competition and no record of their fixtures
/// Then no competition rank is claimed, the answer says why and how many, and the worldwide figure
///   is still available.
#[test]
fn lines_with_no_recorded_competition_are_not_compared_as_one() {
    let lines: Vec<Line> = two_leagues().into_iter().map(|l| l.of("")).collect();
    let all = records(lines);
    let analysis = analyse(&all, &query("a")).unwrap();
    assert_eq!(analysis.no_standing, Some(NoStanding::CompetitionUnknown));
    assert_eq!(analysis.unidentified_matches, 5);
    assert!(analysis.competitions.is_empty());
    let world = analyse(
        &all,
        &AnalysisQuery {
            benchmark: Benchmark::Worldwide,
            ..query("a")
        },
    )
    .unwrap();
    assert_eq!(rank_of(&world, "goalsForPerMatch"), (3, 4));
}

/// Given two domestic cups in one season
/// Then the cup scope asks which one, both are listed, and choosing one restricts the figures and
///   the comparison to it.
#[test]
fn two_cups_are_two_competitions() {
    let mut lines = Vec::new();
    for day in 1..=5 {
        lines.push(Line::new("a", day, (1, 0)).cup());
        lines.push(Line::new("b", day, (2, 0)).cup());
        lines.push(Line::new("a", day + 10, (4, 0)).cup().of("C2"));
        lines.push(Line::new("z", day + 10, (0, 0)).cup().of("C2"));
    }
    let all = records(lines);
    let cups = AnalysisQuery {
        competition: CompetitionScope::Cup,
        ..query("a")
    };
    let both = analyse(&all, &cups).unwrap();
    assert_eq!(both.no_standing, Some(NoStanding::SeveralCompetitions));
    assert_eq!((both.summary.played, both.competitions.len()), (10, 2));
    let second = analyse(
        &all,
        &AnalysisQuery {
            competition_id: Some("C2".into()),
            ..cups
        },
    )
    .unwrap();
    assert_eq!((second.summary.played, second.summary.goals_for), (5, 20));
    assert_eq!(rank_of(&second, "goalsForPerMatch"), (1, 2));
}

/// Given a competition chosen by id while the scope still says every competitive match
/// Then the question is about that competition, and it has a standing.
#[test]
fn a_chosen_competition_is_comparable_whatever_the_scope_says() {
    let analysis = analyse(
        &records(two_leagues()),
        &AnalysisQuery {
            competition: CompetitionScope::Competitive,
            competition_id: Some("L1".into()),
            ..query("a")
        },
    )
    .unwrap();
    assert_eq!(rank_of(&analysis, "goalsForPerMatch"), (1, 2));
}

/// Given two measured matches, in one of which the engine counted no tackle at all
/// Then tackles per match are read over the other alone.
#[test]
fn a_match_without_counted_tackles_is_left_out_of_the_tackle_figure() {
    let mut all = records(vec![Line::new("a", 1, (1, 0)), Line::new("a", 2, (1, 0))]);
    all[1].tackles_won = 0;

    let summary = analyse(&all, &query("a")).expect("an analysis").summary;

    assert_eq!(summary.detail.measured_matches, 2);
    assert_eq!(summary.detail.tackles_per_match, Some(12.0));
}
