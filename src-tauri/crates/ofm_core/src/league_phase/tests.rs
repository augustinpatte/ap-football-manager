//! Whole-edition tests: a synthetic 36-club competition played from the draw to the champion.

use super::*;
use chrono::TimeZone;
use domain::league::{CompetitionScope, CompetitionType, MatchResult};
use domain::league_phase::{KnockoutStage, KnockoutTie, TieDecision};

pub(crate) fn clubs() -> Vec<String> {
    (0..36).map(|i| format!("club-{i:02}")).collect()
}

/// 36 clubs over 18 associations (two each), strongest first.
pub(crate) fn field(salt: u64) -> Field {
    let seeding = clubs();
    let associations = seeding
        .iter()
        .enumerate()
        .map(|(i, club)| (club.clone(), format!("assoc-{}", i % 18)))
        .collect();
    Field {
        seeding,
        associations,
        coefficients: BTreeMap::new(),
        salt,
    }
}

pub(crate) fn competition(rules: LeaguePhaseRules) -> League {
    let mut league = League::new("cl".into(), "Champions".into(), 2026, &[]);
    league.kind = CompetitionType::ContinentalClub;
    league.scope = CompetitionScope::Continental;
    league.rules.format = CompetitionFormat::LeaguePhaseAndKnockout;
    league.rules.league_phase = Some(rules);
    league
}

fn start() -> DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 8, 1, 0, 0, 0).unwrap()
}

pub(crate) fn drawn(rules: LeaguePhaseRules, salt: u64) -> League {
    let mut league = competition(rules);
    regenerate_for_season(&mut league, &field(salt), 2026, start())
        .expect("a feasible field draws");
    league
}

/// A deterministic scoreline from the fixture's id.
fn scoreline(id: &str) -> (u8, u8) {
    let hash = id
        .bytes()
        .fold(7u32, |h, b| h.wrapping_mul(31).wrapping_add(u32::from(b)));
    ((hash % 4) as u8, ((hash / 7) % 3) as u8)
}

/// Plays one fixture as the result writers do: records the result, then settles. Level knockout
/// ties that need a decision get a shootout (the away side wins it on odd ids).
pub(crate) fn play(league: &mut League, index: usize, score: Option<(u8, u8)>) {
    let id = league.fixtures[index].id.clone();
    let (home_goals, away_goals) = score.unwrap_or_else(|| scoreline(&id));
    let level =
        knockout_leg(league, &id).is_some_and(|leg| leg.level_after(home_goals, away_goals));
    let shootout = level.then_some(if id.len().is_multiple_of(2) {
        (5, 4)
    } else {
        (4, 5)
    });
    let fixture = &mut league.fixtures[index];
    fixture.status = FixtureStatus::Completed;
    fixture.result = Some(MatchResult {
        home_goals,
        away_goals,
        home_penalties: shootout.map(|(home, _)| home),
        away_penalties: shootout.map(|(_, away)| away),
        ..Default::default()
    });
    settle(league);
}

/// Plays every fixture the competition has, round after round, until none is left.
pub(crate) fn play_everything(league: &mut League) {
    for _ in 0..400 {
        let Some(index) = league
            .fixtures
            .iter()
            .position(|fixture| fixture.status == FixtureStatus::Scheduled)
        else {
            return;
        };
        play(league, index, None);
    }
    panic!("the competition never ran out of fixtures");
}

fn state(league: &League) -> &LeaguePhaseState {
    league
        .league_phase
        .as_ref()
        .expect("a league-phase competition has state")
}

/// Given a feasible field
/// When each shipped profile is built
/// Then it has the regulation fixture count, 18 matches a matchday, stable unique ids, and
///      every club plays exactly its eight (or six) matches, half at home.
#[test]
fn a_built_edition_has_the_regulation_fixtures() {
    for (rules, fixtures, per_club) in [
        (profiles::champions_league_2026(), 144, 8),
        (profiles::europa_league_2026(), 144, 8),
        (profiles::conference_league_2026(), 108, 6),
    ] {
        let league = drawn(rules, 5);

        assert_eq!(league.fixtures.len(), fixtures);
        assert_eq!(state(&league).stage, CompetitionStage::LeaguePhaseScheduled);
        let mut ids: Vec<&str> = league.fixtures.iter().map(|f| f.id.as_str()).collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), fixtures, "ids are unique");
        for matchday in 1..=per_club as u32 {
            let count = league
                .fixtures
                .iter()
                .filter(|f| f.matchday == matchday)
                .count();
            assert_eq!(count, 18, "matchday {matchday}");
        }
        for club in clubs() {
            let home = league
                .fixtures
                .iter()
                .filter(|f| f.home_team_id == club)
                .count();
            let away = league
                .fixtures
                .iter()
                .filter(|f| f.away_team_id == club)
                .count();
            assert_eq!((home, away), (per_club / 2, per_club / 2), "{club}");
        }
    }
}

/// Given the same field and salt
/// When an edition is built twice
/// Then the fixtures, dates and state are identical.
#[test]
fn building_an_edition_is_deterministic() {
    let first = drawn(profiles::champions_league_2026(), 9);
    let again = drawn(profiles::champions_league_2026(), 9);
    let other = drawn(profiles::champions_league_2026(), 10);

    assert_eq!(
        serde_json::to_string(&first).unwrap(),
        serde_json::to_string(&again).unwrap()
    );
    assert_ne!(
        serde_json::to_string(&first.fixtures).unwrap(),
        serde_json::to_string(&other.fixtures).unwrap()
    );
}

/// Given a league phase that is not fully played
/// When results arrive one at a time
/// Then the edition is in progress, no outcome exists and no knockout tie is drawn, however
///      many results have arrived, until the very last one.
#[test]
fn the_league_phase_is_not_complete_while_a_fixture_is_open() {
    let mut league = drawn(profiles::champions_league_2026(), 3);
    let total = league.fixtures.len();

    for index in 0..total - 1 {
        play(&mut league, index, None);
    }

    assert_eq!(
        state(&league).stage,
        CompetitionStage::LeaguePhaseInProgress
    );
    assert!(state(&league).outcome.is_none());
    assert!(state(&league).ties.is_empty());

    play(&mut league, total - 1, None);

    assert_eq!(state(&league).stage, CompetitionStage::KnockoutPlayoffs);
    let outcome = state(&league).outcome.clone().expect("the table is final");
    assert_eq!(
        (
            outcome.direct.len(),
            outcome.playoff.len(),
            outcome.eliminated.len()
        ),
        (8, 16, 12)
    );
}

/// Given a finished league phase
/// When the competition is settled again and again
/// Then nothing changes: the play-offs are created exactly once.
#[test]
fn settling_twice_creates_nothing_twice() {
    let mut league = drawn(profiles::champions_league_2026(), 4);
    for index in 0..league.fixtures.len() {
        play(&mut league, index, None);
    }
    let once = serde_json::to_string(&league).unwrap();

    settle(&mut league);
    settle(&mut league);

    assert_eq!(serde_json::to_string(&league).unwrap(), once);
    assert_eq!(state(&league).ties.len(), 8);
    assert_eq!(league.fixtures.len(), 144 + 16);
    assert_eq!(league.knockout_rounds.len(), 1);
}

/// Given an edition played to the end
/// When it finishes
/// Then every round has its tie count (8, 8, 4, 2, 1), a champion exists, it is the final's
///      winner, every qualifier came through exactly one route, and the edition is finished.
#[test]
fn a_full_edition_reaches_one_champion() {
    for (rules, salt) in [
        (profiles::champions_league_2026(), 1),
        (profiles::europa_league_2026(), 2),
        (profiles::conference_league_2026(), 3),
    ] {
        let mut league = drawn(rules, salt);

        play_everything(&mut league);

        let state = state(&league);
        assert_eq!(state.stage, CompetitionStage::Completed);
        let counts: Vec<usize> = KnockoutStage::ALL
            .iter()
            .map(|s| state.ties_of(*s).count())
            .collect();
        assert_eq!(counts, vec![8, 8, 4, 2, 1]);
        let the_final = state.ties_of(KnockoutStage::Final).next().unwrap();
        assert_eq!(state.champion_id.as_deref(), the_final.winner_id());
        assert!(edition_is_completed(&league));
        let outcome = state.outcome.as_ref().unwrap();
        let mut routes: Vec<&String> = outcome
            .direct
            .iter()
            .chain(&outcome.playoff)
            .chain(&outcome.eliminated)
            .collect();
        routes.sort();
        routes.dedup();
        assert_eq!(routes.len(), 36, "no club takes two routes");
        assert_eq!(league.knockout_rounds.len(), 5);
        assert!(league.knockout_rounds.iter().all(|round| round.completed));
        // 144 (or 108) league matches, 16 + 16 + 8 + 4 + 1 knockout matches.
        let expected = if rules_of(&league).unwrap().pot_count == 4 {
            144
        } else {
            108
        } + 45;
        assert_eq!(league.fixtures.len(), expected);
    }
}

/// A play-off tie of a freshly built knockout, by slot.
fn playoff(league: &League, slot: u8) -> KnockoutTie {
    state(league)
        .ties_of(KnockoutStage::Playoffs)
        .find(|tie| tie.slot == slot)
        .unwrap()
        .clone()
}

fn fixture_index(league: &League, id: &str) -> usize {
    league
        .fixtures
        .iter()
        .position(|fixture| fixture.id == id)
        .unwrap()
}

fn at_the_playoffs(salt: u64) -> League {
    let mut league = drawn(profiles::champions_league_2026(), salt);
    for index in 0..league.fixtures.len() {
        play(&mut league, index, None);
    }
    league
}

/// Given a tie level on aggregate where the side with fewer away goals was ahead on the old rule
/// When the second leg's shootout is recorded
/// Then the shootout decides, not away goals, and the winner is justified by the recorded tie.
#[test]
fn level_on_aggregate_goes_to_penalties_without_an_away_goals_rule() {
    let mut league = at_the_playoffs(6);
    let tie = playoff(&league, 0);
    let (first, second) = (
        fixture_index(&league, &tie.fixture_ids[0]),
        fixture_index(&league, &tie.fixture_ids[1]),
    );

    // First leg: the unseeded host wins 2-1. Second leg: the seeded host wins 1-0. 2-2 overall;
    // the seeded side scored one away goal and the unseeded none, so away goals would pick it.
    play(&mut league, first, Some((2, 1)));
    assert!(
        playoff(&league, 0).resolution.is_none(),
        "one leg decides nothing"
    );
    // The shootout goes to the *unseeded* side, the one an away-goals rule would eliminate.
    let fixture = &mut league.fixtures[second];
    fixture.status = FixtureStatus::Completed;
    fixture.result = Some(MatchResult {
        home_goals: 1,
        away_goals: 0,
        home_penalties: Some(3),
        away_penalties: Some(5),
        ..Default::default()
    });
    settle(&mut league);

    let resolution = playoff(&league, 0)
        .resolution
        .expect("a shootout decided it");
    assert_eq!((resolution.seeded_goals, resolution.unseeded_goals), (2, 2));
    assert_eq!(resolution.decision, TieDecision::Penalties);
    assert_eq!(resolution.penalties, Some((3, 5)));
    assert_eq!(
        resolution.winner_id, tie.unseeded_team_id,
        "the shootout, not away goals, decides"
    );
}

/// Given a second leg that ends level on aggregate with no shootout recorded
/// When the tie is settled
/// Then it stays unresolved: nothing defaults to the home side, and the round does not advance.
#[test]
fn a_level_tie_without_a_shootout_is_never_resolved_by_default() {
    let mut league = at_the_playoffs(7);
    let tie = playoff(&league, 1);
    let first = fixture_index(&league, &tie.fixture_ids[0]);
    let second = fixture_index(&league, &tie.fixture_ids[1]);
    play(&mut league, first, Some((1, 1)));
    // The result writer recorded a level second leg and forgot the shootout.
    let fixture = &mut league.fixtures[second];
    fixture.status = FixtureStatus::Completed;
    fixture.result = Some(MatchResult::default());
    settle(&mut league);

    assert!(playoff(&league, 1).resolution.is_none());
    assert_eq!(state(&league).stage, CompetitionStage::KnockoutPlayoffs);
    assert!(
        state(&league)
            .ties_of(KnockoutStage::RoundOf16)
            .next()
            .is_none()
    );
}

/// Given a tie won in extra time of the second leg
/// When it is resolved
/// Then the decision is recorded as extra time, with the aggregate.
#[test]
fn extra_time_in_the_second_leg_is_recorded() {
    let mut league = at_the_playoffs(8);
    let tie = playoff(&league, 2);
    let first = fixture_index(&league, &tie.fixture_ids[0]);
    let second = fixture_index(&league, &tie.fixture_ids[1]);
    play(&mut league, first, Some((0, 0)));
    // 1-0 to the seeded host after 120 minutes.
    let report = domain::league::CompactMatchReport {
        total_minutes: 120,
        extra_time_played: Some(true),
        home_stats: domain::league::CompactTeamMatchStats {
            possession_pct: 50,
            shots: 0,
            shots_on_target: 0,
            fouls: 0,
            corners: 0,
            yellow_cards: 0,
            red_cards: 0,
        },
        away_stats: domain::league::CompactTeamMatchStats {
            possession_pct: 50,
            shots: 0,
            shots_on_target: 0,
            fouls: 0,
            corners: 0,
            yellow_cards: 0,
            red_cards: 0,
        },
        events: Vec::new(),
        player_ratings: Default::default(),
    };
    let fixture = &mut league.fixtures[second];
    fixture.status = FixtureStatus::Completed;
    fixture.result = Some(MatchResult {
        home_goals: 1,
        report: Some(report),
        ..Default::default()
    });
    settle(&mut league);

    let resolution = playoff(&league, 2).resolution.unwrap();
    assert_eq!(resolution.decision, TieDecision::ExtraTime);
    assert_eq!(resolution.winner_id, tie.seeded_team_id);
}

/// How a second leg won 1-0 by the seeded host is recorded when its report says `extra_time_played`
/// and has a clock of `total_minutes`.
fn decision_of_second_leg(total_minutes: u8, extra_time_played: Option<bool>) -> TieDecision {
    let mut league = at_the_playoffs(8);
    let tie = playoff(&league, 2);
    let first = fixture_index(&league, &tie.fixture_ids[0]);
    let second = fixture_index(&league, &tie.fixture_ids[1]);
    play(&mut league, first, Some((0, 0)));
    let side = domain::league::CompactTeamMatchStats {
        possession_pct: 50,
        shots: 0,
        shots_on_target: 0,
        fouls: 0,
        corners: 0,
        yellow_cards: 0,
        red_cards: 0,
    };
    let fixture = &mut league.fixtures[second];
    fixture.status = FixtureStatus::Completed;
    fixture.result = Some(MatchResult {
        home_goals: 1,
        report: Some(domain::league::CompactMatchReport {
            total_minutes,
            extra_time_played,
            home_stats: side.clone(),
            away_stats: side,
            events: Vec::new(),
            player_ratings: Default::default(),
        }),
        ..Default::default()
    });
    settle(&mut league);
    playoff(&league, 2).resolution.unwrap().decision
}

/// Given a second leg won in 97 minutes of regulation (long stoppage time) whose report says no
///       extra time was played
/// When the tie is resolved
/// Then it is decided on aggregate: 97 minutes on the clock is not extra time.
#[test]
fn long_stoppage_time_is_not_extra_time() {
    assert_eq!(
        decision_of_second_leg(97, Some(false)),
        TieDecision::Aggregate
    );
}

/// Given a second leg whose report says extra time was played
/// When the tie is resolved
/// Then the recorded flag decides, whatever the clock shows.
#[test]
fn a_recorded_extra_time_is_extra_time() {
    assert_eq!(
        decision_of_second_leg(121, Some(true)),
        TieDecision::ExtraTime
    );
}

/// Given a second leg saved before reports said whether extra time was played
/// When the tie is resolved
/// Then only a clock no regulation match can reach (120 or more) reads as extra time, and a
///      shorter one is not claimed to be.
#[test]
fn a_legacy_report_claims_extra_time_only_when_the_clock_proves_it() {
    assert_eq!(decision_of_second_leg(124, None), TieDecision::ExtraTime);
    assert_eq!(decision_of_second_leg(97, None), TieDecision::Aggregate);
}

/// Given a tie whose first leg is played
/// When the engine is asked what each leg allows
/// Then the first leg never goes to extra time, the second does with the first leg's score
///      carried to it, and a league-phase match is not a knockout leg at all.
#[test]
fn each_leg_tells_the_engine_what_it_allows() {
    let mut league = at_the_playoffs(2);
    let tie = playoff(&league, 0);
    let first = fixture_index(&league, &tie.fixture_ids[0]);
    play(&mut league, first, Some((3, 1)));

    let first_leg = knockout_leg(&league, &tie.fixture_ids[0]).unwrap();
    let second_leg = knockout_leg(&league, &tie.fixture_ids[1]).unwrap();

    assert!(!first_leg.allows_extra_time);
    // The second leg's home side is the first leg's away side: it scored 1, the other 3.
    assert_eq!(second_leg.first_leg_goals, Some((1, 3)));
    assert!(second_leg.allows_extra_time);
    assert!(second_leg.level_after(2, 0), "0-0... 1+2 = 3+0");
    assert!(!second_leg.level_after(1, 0));
    assert!(knockout_leg(&league, &league.fixtures[0].id).is_none());
}

/// Given an edition whose round of 16 exists but whose persisted stage was rolled back
/// When it is settled again
/// Then no second round of 16 is drawn, and the stage moves forward again.
#[test]
fn a_stale_stage_cannot_draw_a_round_twice() {
    let mut league = at_the_playoffs(31);
    while state(&league).stage == CompetitionStage::KnockoutPlayoffs {
        let index = league
            .fixtures
            .iter()
            .position(|f| f.status == FixtureStatus::Scheduled)
            .unwrap();
        play(&mut league, index, None);
    }
    assert_eq!(state(&league).stage, CompetitionStage::RoundOf16);
    let fixtures = league.fixtures.len();
    league.league_phase.as_mut().unwrap().stage = CompetitionStage::KnockoutPlayoffs;

    settle(&mut league);

    assert_eq!(state(&league).ties_of(KnockoutStage::RoundOf16).count(), 8);
    assert_eq!(league.fixtures.len(), fixtures);
    assert_eq!(league.knockout_rounds.len(), 2);
    assert_eq!(state(&league).stage, CompetitionStage::RoundOf16);
}

/// Given an unfeasible field
/// When the edition is built
/// Then it is an error with a key, the competition holds no fixtures and no false calendar.
#[test]
fn a_failed_draw_is_an_error_not_a_calendar() {
    let mut league = competition(profiles::champions_league_2026());
    let mut bad = field(1);
    for (i, club) in bad.seeding.iter().enumerate() {
        bad.associations
            .insert(club.clone(), format!("assoc-{}", i % 3));
    }

    let error = regenerate_for_season(&mut league, &bad, 2026, start()).unwrap_err();

    assert_eq!(error.key, "be.error.leaguePhase.draw.infeasible");
    assert!(league.fixtures.is_empty());
    assert_eq!(state(&league).stage, CompetitionStage::Created);
    assert_eq!(
        state(&league).draw_error.as_deref(),
        Some(error.key.as_str())
    );
    // Never started, so renewable: the daily renewal retries the draw instead of leaving the
    // competition dead for the career. Renewable is not completed: a refused draw never counts as a
    // competition that was played.
    assert!(edition_is_renewable(&league));
    assert!(!edition_is_completed(&league));
}

/// Given a draw that was refused and is retried by the daily renewal
/// When it is refused again, and then the field is made feasible
/// Then each refusal is counted, each retry draws from its own stream, and the edition that finally
///      draws starts with a clean count: a seeded search that was exhausted once is exhausted again
///      from the same stream, so a retry from it could never succeed (the Champions League of a
///      whole season was never drawn that way).
#[test]
fn a_refused_draw_is_retried_from_a_new_stream_each_time() {
    let mut league = competition(profiles::champions_league_2026());
    let mut bad = field(1);
    for (i, club) in bad.seeding.iter().enumerate() {
        bad.associations
            .insert(club.clone(), format!("assoc-{}", i % 3));
    }

    for expected in 1..=3_u32 {
        regenerate_for_season(&mut league, &bad, 2026, start()).unwrap_err();
        assert_eq!(state(&league).draw_attempts, expected);
    }

    regenerate_for_season(&mut league, &field(1), 2026, start()).expect("a feasible field draws");
    assert_eq!(state(&league).draw_attempts, 0);
    assert!(state(&league).draw_error.is_none());
}

/// Given the same field and seed
/// When it is drawn as the first try and as a retry
/// Then the first is the stream every draw has always used, and a retry is a different draw.
#[test]
fn a_retry_draws_differently_from_the_first_try() {
    let first = drawn(profiles::champions_league_2026(), 5);
    let mut retried = competition(profiles::champions_league_2026());
    // A refused first try, as the renewal leaves it.
    retried.league_phase = Some(LeaguePhaseState {
        draw_error: Some("be.error.leaguePhase.draw.searchExhausted".to_string()),
        draw_attempts: 1,
        ..Default::default()
    });
    regenerate_for_season(&mut retried, &field(5), 2026, start()).expect("a feasible field draws");

    let pairings = |league: &League| {
        league
            .fixtures
            .iter()
            .map(|f| (f.home_team_id.clone(), f.away_team_id.clone()))
            .collect::<std::collections::BTreeSet<_>>()
    };
    assert_ne!(pairings(&first), pairings(&retried));
}

/// Given a field of the wrong size, or a competition without rules
/// When the edition is built
/// Then each is refused with its own key.
#[test]
fn a_malformed_edition_is_refused() {
    let mut league = competition(profiles::champions_league_2026());
    let mut short = field(1);
    short.seeding.pop();
    assert_eq!(
        regenerate_for_season(&mut league, &short, 2026, start())
            .unwrap_err()
            .key,
        "be.error.leaguePhase.draw.fieldShape"
    );

    league.rules.league_phase = None;
    assert_eq!(
        regenerate_for_season(&mut league, &field(1), 2026, start())
            .unwrap_err()
            .key,
        "be.error.leaguePhase.rulesMissing"
    );
}

/// Given a saved competition mid-edition
/// When it is serialised, reloaded and played on
/// Then it finishes with the same champion as one never reloaded.
#[test]
fn an_edition_survives_a_save_and_reload_between_rounds() {
    let mut straight = drawn(profiles::champions_league_2026(), 12);
    play_everything(&mut straight);

    let mut reloaded = drawn(profiles::champions_league_2026(), 12);
    for _ in 0..400 {
        let Some(index) = reloaded
            .fixtures
            .iter()
            .position(|f| f.status == FixtureStatus::Scheduled)
        else {
            break;
        };
        play(&mut reloaded, index, None);
        // Save and reload after every single result.
        reloaded = serde_json::from_str(&serde_json::to_string(&reloaded).unwrap()).unwrap();
    }

    assert_eq!(
        serde_json::to_string(&reloaded).unwrap(),
        serde_json::to_string(&straight).unwrap()
    );
}

/// Given a competition of another format
/// When it is settled
/// Then nothing happens.
#[test]
fn other_formats_are_untouched() {
    let mut cup = League::new("cup".into(), "Cup".into(), 2026, &[]);
    cup.rules.format = CompetitionFormat::Knockout;
    let before = serde_json::to_string(&cup).unwrap();

    settle(&mut cup);

    assert_eq!(serde_json::to_string(&cup).unwrap(), before);
}

/// Given participants of three clubs with and without coefficients, and equal reputations
/// When the field is built with coefficients
/// Then a higher coefficient is seeded first, reputation then the id break ties, a club without a
///      coefficient comes after those that have one, and the coefficients are carried on the field
///      only for the clubs that have one.
#[test]
fn coefficients_seed_before_reputation_and_a_club_without_one_comes_last() {
    let team = |id: &str, reputation: u32| {
        let mut team = domain::team::Team::new(
            id.into(),
            id.into(),
            id.into(),
            "ENG".into(),
            "C".into(),
            "G".into(),
            1,
        );
        team.reputation = reputation;
        team.football_nation = "ENG".into();
        team
    };
    let teams = vec![
        team("a", 900),
        team("b", 500),
        team("c", 500),
        team("d", 100),
    ];
    let participants: Vec<String> = ["d", "c", "b", "a"].map(String::from).to_vec();
    let coefficients: BTreeMap<String, u32> = [
        ("d".to_string(), 9_000),
        ("b".to_string(), 4_000),
        ("c".to_string(), 4_000),
    ]
    .into();

    let field = field_from_teams_with(&teams, &participants, &coefficients, 1);

    // d has the highest coefficient; b and c tie on it and on reputation, so the id decides; a has
    // none and is last, whatever its reputation.
    assert_eq!(
        field.seeding,
        ["d", "b", "c", "a"].map(String::from).to_vec()
    );
    assert_eq!(field.coefficients.len(), 3);
    assert!(!field.coefficients.contains_key("a"));
    // With no coefficients the order is the reputation order, exactly as before.
    let plain = field_from_teams(&teams, &participants, 1);
    assert_eq!(
        plain.seeding,
        ["a", "b", "c", "d"].map(String::from).to_vec()
    );
    assert!(plain.coefficients.is_empty());
}

/// Given a ranking that puts five clubs of one association in the top pot (no draw exists for it)
/// When the edition is built
/// Then it is built, one trade across the pot boundary is recorded in the state, the seeding the
///      state keeps is the traded one, and the draw is verified: a refused field would have been a
///      competition that never starts.
#[test]
fn a_crowded_pot_is_traded_and_the_trade_is_recorded_in_the_edition() {
    let mut crowded = field(3);
    // The five strongest clubs all belong to one association, the others to distinct ones.
    for (index, club) in crowded.seeding.clone().iter().enumerate() {
        let association = if index < 5 {
            "crowded".to_string()
        } else {
            format!("other-{index}")
        };
        crowded.associations.insert(club.clone(), association);
    }
    let mut league = competition(profiles::champions_league_2026());
    let start = chrono::TimeZone::with_ymd_and_hms(&Utc, 2026, 8, 1, 0, 0, 0).unwrap();

    regenerate_for_season(&mut league, &crowded, 2026, start).expect("the crowded pot is repaired");

    let state = league.league_phase.as_ref().unwrap();
    assert_eq!(
        state.pot_adjustments.len(),
        1,
        "{:?}",
        state.pot_adjustments
    );
    let trade = &state.pot_adjustments[0];
    assert_eq!((trade.from_pot, trade.to_pot), (0, 1));
    let pot_of = |club: &str| {
        state
            .pots
            .iter()
            .position(|pot| pot.iter().any(|c| c == club))
    };
    assert_eq!(
        pot_of(&trade.moved_club_id),
        Some(1),
        "the crowded club moved down"
    );
    assert_eq!(
        pot_of(&trade.exchanged_club_id),
        Some(0),
        "the other club moved up"
    );
    assert_eq!(
        state.seeding.iter().position(|c| *c == trade.moved_club_id),
        Some(9)
    );
    assert_eq!(league.fixtures.len(), 144);
}

/// Given a scheduler that refuses the first two pairings a draw offers
/// When the edition's draw and schedule are built
/// Then a third, different pairing is drawn and scheduled instead of the edition being refused, and
///      the pairings are the same on every run.
#[test]
fn an_unschedulable_draw_is_replaced_by_another_valid_draw() {
    let rules = profiles::champions_league_2026();
    let seen = std::cell::RefCell::new(Vec::new());
    let build = || {
        seen.borrow_mut().clear();
        draw_and_schedule_with(&field(3), &rules, ("t", 0), |graph, clubs| {
            seen.borrow_mut().push(graph.edges.clone());
            if seen.borrow().len() < 3 {
                return Err(matchdays::ScheduleError::NoColouring {
                    matchdays: 8,
                    attempts: 1,
                });
            }
            matchdays::schedule(graph, clubs, rules.matches_per_club(), 3, "t")
        })
    };

    assert!(build().is_ok());
    let first_run = seen.borrow().clone();
    assert_eq!(first_run.len(), 3);
    assert!(
        first_run[0] != first_run[1] && first_run[1] != first_run[2],
        "three different draws"
    );
    assert!(build().is_ok());
    assert_eq!(*seen.borrow(), first_run, "the same pairings on every run");
}

/// Given a scheduler that refuses every pairing
/// When the edition's draw and schedule are built
/// Then it stops after the bounded number of variants and names the scheduling failure.
#[test]
fn a_schedule_that_never_works_is_refused_after_a_bounded_number_of_draws() {
    let rules = profiles::champions_league_2026();
    let tried = std::cell::Cell::new(0);
    let result = draw_and_schedule_with(&field(3), &rules, ("t", 0), |_, _| {
        tried.set(tried.get() + 1);
        Err(matchdays::ScheduleError::NoColouring {
            matchdays: 8,
            attempts: 1,
        })
    });

    assert_eq!(
        result.err(),
        Some("be.error.leaguePhase.schedule.noColouring")
    );
    assert_eq!(tried.get(), MAX_SCHEDULE_VARIANTS);
}

/// Given fields no pot adjustment or fallback is needed for (eighteen associations of two), under
///       each shipped format and six seeds
/// When the editions are built
/// Then every fixture list (ids, dates, sides, matchdays) is bit for bit the one the draw made before
///      the exact fallback and the pot layout existed: those hashes were taken from the code at
///      `53afc1c9`, so the fast path's output is provably unchanged where nothing else is needed.
#[test]
fn the_fast_path_builds_the_same_editions_it_built_before_the_fallback_existed() {
    let golden: [(&str, u64, &str); 18] = [
        ("cl", 1, "5bacbdfa-7080-4920-a3ca-c52b3ba648c7"),
        ("cl", 2, "e8721815-170e-42a4-9335-92b8bf5f42a8"),
        ("cl", 3, "3efbd6dc-d879-40be-8728-95f8083da56d"),
        ("cl", 5, "df3d438f-252c-44ed-bb4f-453de1db1935"),
        ("cl", 7, "692361c0-d3c0-4b9a-9bb8-7e9ad19c0454"),
        ("cl", 11, "7fe10b30-796e-4221-8303-c212c248853c"),
        ("el", 1, "f767747c-df49-4434-b3b6-d457c895ad80"),
        ("el", 2, "f86041d5-4a93-42f2-8f0a-bb6ae042963d"),
        ("el", 3, "1233c159-d3fc-4b41-8fca-7466e2255ff0"),
        ("el", 5, "3f62d06f-f163-4c9e-8b6d-8bb71d49694c"),
        ("el", 7, "b1fd5eb4-2ef3-48e4-97fe-ab7787f8d450"),
        ("el", 11, "a7b4c25a-2c06-4c28-9379-2f2f1f6d9e28"),
        ("ecl", 1, "75181b84-304b-4fb2-8349-d79431aff935"),
        ("ecl", 2, "52ab87ae-ae23-4d5a-8f4b-ced1b7c9256d"),
        ("ecl", 3, "942ab191-15fa-4362-a362-4fbb0343fb1c"),
        ("ecl", 5, "342654dc-65b9-4d73-9f8b-e9e348325c9d"),
        ("ecl", 7, "f08b58d9-bf96-448f-8f11-119d90d27979"),
        ("ecl", 11, "72d690d3-991d-4030-835b-995215b81d50"),
    ];
    for (name, salt, expected) in golden {
        let rules = match name {
            "cl" => profiles::champions_league_2026(),
            "el" => profiles::europa_league_2026(),
            _ => profiles::conference_league_2026(),
        };
        let league = drawn(rules, salt);
        let parts: Vec<String> = league
            .fixtures
            .iter()
            .map(|f| {
                format!(
                    "{}|{}|{}|{}|{}",
                    f.id, f.date, f.home_team_id, f.away_team_id, f.matchday
                )
            })
            .collect();
        let refs: Vec<&str> = parts.iter().map(String::as_str).collect();
        assert_eq!(
            crate::seed::derived_id(&refs),
            expected,
            "{name} seed {salt}: the fast path's edition changed"
        );
    }
}

/// Given an edition that is built correctly and then corrupted in the one moment before it is
///       verified (a fixture removed)
/// When the build finishes
/// Then the edition is refused with the translated "unverified" key, no fixtures are kept, the
///      stage is "not drawn" and no table or prize payment exists: an invalid calendar is never kept.
#[test]
fn an_edition_that_fails_its_final_check_is_refused_and_not_kept() {
    let mut league = competition(profiles::champions_league_2026());

    let error = build_edition_with(&mut league, &field(3), 2026, start(), |built| {
        built.fixtures.pop();
    })
    .expect_err("a corrupted edition must not be kept");

    assert_eq!(error.key, "be.error.leaguePhase.schedule.unverified");
    assert!(league.fixtures.is_empty());
    let state = league.league_phase.as_ref().unwrap();
    assert_eq!(state.stage, CompetitionStage::Created);
    assert_eq!(
        state.draw_error.as_deref(),
        Some("be.error.leaguePhase.schedule.unverified")
    );
    assert!(state.table.is_empty() && state.payments_posted.is_empty());
}

/// Given the same build with nothing corrupted
/// When the build finishes
/// Then the edition is kept (the hook alone does not refuse it).
#[test]
fn an_untouched_edition_passes_its_final_check() {
    let mut league = competition(profiles::champions_league_2026());

    build_edition_with(&mut league, &field(3), 2026, start(), |_| {}).expect("a valid edition");

    assert_eq!(league.fixtures.len(), 144);
}
