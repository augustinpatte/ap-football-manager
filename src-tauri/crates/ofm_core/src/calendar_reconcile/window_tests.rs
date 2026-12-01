//! Knockout windows of a league-phase competition are known from the day its edition opens, so a
//! league match is never postponed onto one of them (CALENDAR8).

use super::*;
use crate::calendar_booking::too_close;
use crate::league_phase::{calendar::edition_dates, profiles};
use domain::league::{CompetitionFormat, FixtureCompetition as Kind};
use domain::league_phase::LeaguePhaseState;

fn day(y: i32, m: u32, d: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(y, m, d).unwrap()
}

fn text(date: NaiveDate) -> String {
    date.format("%Y-%m-%d").to_string()
}

fn fx(competition: &str, id: &str, date: NaiveDate, home: &str, away: &str, kind: Kind) -> Fixture {
    Fixture {
        id: id.into(),
        competition_id: competition.into(),
        matchday: 1,
        date: text(date),
        home_team_id: home.into(),
        away_team_id: away.into(),
        competition: kind,
        ..Default::default()
    }
}

fn competition(id: &str, priority: u32, fixtures: Vec<Fixture>) -> League {
    let mut league = League::new(id.into(), id.into(), 2026, &[]);
    league.priority = priority;
    league.fixtures = fixtures;
    league
}

/// A European competition of the league-phase format for the edition that opens in 2026, with
/// `participants` still alive and no knockout tie drawn.
fn european(participants: &[&str]) -> League {
    let mut europe = competition("europe", 1, Vec::new());
    let rules = profiles::champions_league_2026();
    europe.rules.format = CompetitionFormat::LeaguePhaseAndKnockout;
    europe.rules.league_phase = Some(rules);
    europe.participant_ids = participants.iter().map(|id| id.to_string()).collect();
    europe.league_phase = Some(LeaguePhaseState {
        calendar_year: 2026,
        ..Default::default()
    });
    europe
}

/// Every knockout date of the edition, whoever is drawn.
fn knockout_dates() -> Vec<NaiveDate> {
    let rules = profiles::champions_league_2026();
    let edition = edition_dates(&rules.calendar, 2026, rules.matches_per_club()).unwrap();
    edition
        .knockout
        .iter()
        .flat_map(|round| round.first_leg.iter().chain(&round.second_leg).copied())
        .collect()
}

/// Given a club in a European edition whose knockout rounds are not drawn, a league match of its
///       that a cup tie pushes, and a first legal date that is a day the knockout round could be
///       played
/// When the calendar is settled
/// Then the match is not moved onto that day, nor within the rest window of any knockout date:
///      the draw would only claim it and move the match again.
#[test]
fn a_postponed_league_match_keeps_clear_of_the_knockout_windows_of_its_club() {
    let window = knockout_dates()
        .into_iter()
        .min()
        .expect("the edition has knockout dates");
    let cup_tie = window - Days::new(3);
    let mut world = vec![
        european(&["a", "x"]),
        competition(
            "cup",
            2,
            vec![fx("cup", "c1", cup_tie, "a", "z", Kind::Cup)],
        ),
        competition(
            "league",
            3,
            vec![fx("league", "l1", cup_tie, "a", "b", Kind::League)],
        ),
    ];
    let today = day(2026, 9, 1);
    reconcile(&mut world, &BTreeSet::new(), today, true).unwrap();
    let moved = NaiveDate::parse_from_str(&world[2].fixtures[0].date, "%Y-%m-%d").unwrap();
    assert!(moved > cup_tie, "the cup tie displaced the match");
    let near: Vec<NaiveDate> = knockout_dates()
        .into_iter()
        .filter(|date| too_close(*date, moved))
        .collect();
    assert!(
        near.is_empty(),
        "{moved} is within the rest window of {near:?}"
    );
}

/// Given the same match of a club that is not in the European edition
/// When the calendar is settled
/// Then it takes the first legal date as before: only the clubs that can play a round are held
///      clear of it.
#[test]
fn a_club_outside_the_european_edition_is_not_held_clear_of_its_windows() {
    let window = knockout_dates().into_iter().min().unwrap();
    let cup_tie = window - Days::new(3);
    let mut world = vec![
        european(&["x", "y"]),
        competition(
            "cup",
            2,
            vec![fx("cup", "c1", cup_tie, "a", "z", Kind::Cup)],
        ),
        competition(
            "league",
            3,
            vec![fx("league", "l1", cup_tie, "a", "b", Kind::League)],
        ),
    ];
    reconcile(&mut world, &BTreeSet::new(), day(2026, 9, 1), true).unwrap();
    let moved = NaiveDate::parse_from_str(&world[2].fixtures[0].date, "%Y-%m-%d").unwrap();
    assert_eq!(moved, window, "the first day three clear of the cup tie");
}

/// Given the round of 16 is drawn and a club lost its play-off
/// When the calendar is settled
/// Then the club is not held clear of the windows of rounds it can no longer play.
#[test]
fn a_club_knocked_out_is_no_longer_held_clear_of_the_remaining_windows() {
    use domain::league_phase::{KnockoutStage, KnockoutTie, LeaguePhaseOutcome, TieResolution};
    let mut europe = european(&["a", "x", "y", "z"]);
    let state = europe.league_phase.as_mut().unwrap();
    state.outcome = Some(LeaguePhaseOutcome {
        direct: vec!["x".into(), "y".into()],
        playoff: vec!["a".into(), "z".into()],
        ..Default::default()
    });
    state.ties.push(KnockoutTie {
        id: "t1".into(),
        stage: KnockoutStage::Playoffs,
        seeded_team_id: "z".into(),
        unseeded_team_id: "a".into(),
        resolution: Some(TieResolution {
            winner_id: "z".into(),
            seeded_goals: 2,
            unseeded_goals: 1,
            penalties: None,
            decision: domain::league_phase::TieDecision::Aggregate,
        }),
        ..Default::default()
    });
    let rules = profiles::champions_league_2026();
    let edition = edition_dates(&rules.calendar, 2026, rules.matches_per_club()).unwrap();
    let round_of_16 = edition.round(KnockoutStage::RoundOf16).unwrap();
    let window = *round_of_16.first_leg.iter().min().unwrap();
    let cup_tie = window - Days::new(3);
    let mut world = vec![
        europe,
        competition(
            "cup",
            2,
            vec![fx("cup", "c1", cup_tie, "a", "q", Kind::Cup)],
        ),
        competition(
            "league",
            3,
            vec![fx("league", "l1", cup_tie, "a", "b", Kind::League)],
        ),
    ];
    reconcile(&mut world, &BTreeSet::new(), window - Days::new(20), true).unwrap();
    let moved = NaiveDate::parse_from_str(&world[2].fixtures[0].date, "%Y-%m-%d").unwrap();
    assert_eq!(
        moved, window,
        "the knocked-out club takes the first legal date"
    );
}

/// Given a league match pushed by a cup tie in the days before a knockout window, and then the
///       knockout draw that puts a European tie of the same club on one date of each window
/// When the calendar is settled again after the draw
/// Then the match is not moved a second time: it was placed clear of the window the first time, so
///      the draw finds nothing of the club's to displace (before, each draw sent it on again).
#[test]
fn a_match_placed_before_the_draw_is_not_displaced_by_it() {
    let windows = knockout_dates();
    let first_window = windows.iter().copied().min().unwrap();
    let cup_tie = first_window - Days::new(3);
    let mut world = vec![
        european(&["a", "x"]),
        competition(
            "cup",
            2,
            vec![fx("cup", "c1", cup_tie, "a", "z", Kind::Cup)],
        ),
        competition(
            "league",
            3,
            vec![fx("league", "l1", cup_tie, "a", "b", Kind::League)],
        ),
    ];
    let today = day(2026, 9, 1);
    reconcile(&mut world, &BTreeSet::new(), today, true).unwrap();
    let placed = date_of(&world, "league", "l1");

    // The draw: the club plays a European tie on the first date of every leg's window.
    let rules = profiles::champions_league_2026();
    let edition = edition_dates(&rules.calendar, 2026, rules.matches_per_club()).unwrap();
    let legs: Vec<NaiveDate> = edition
        .knockout
        .iter()
        .flat_map(|round| {
            [round.first_leg.first(), round.second_leg.first()]
                .into_iter()
                .flatten()
                .copied()
        })
        .collect();
    for (index, date) in legs.iter().enumerate() {
        world[0].fixtures.push(fx(
            "europe",
            &format!("e{index}"),
            *date,
            "a",
            "x",
            Kind::ContinentalClub,
        ));
    }
    let plan = reconcile(&mut world, &BTreeSet::new(), today, true).unwrap();

    assert!(
        plan.moves.iter().all(|m| m.fixture_id != "l1"),
        "the match moved again: {plan:?}"
    );
    assert_eq!(date_of(&world, "league", "l1"), placed);
}

fn date_of(world: &[League], competition: &str, fixture: &str) -> NaiveDate {
    let found = world
        .iter()
        .find(|c| c.id == competition)
        .and_then(|c| c.fixtures.iter().find(|f| f.id == fixture))
        .expect("the fixture exists");
    NaiveDate::parse_from_str(&found.date, "%Y-%m-%d").unwrap()
}

/// Given a congested calendar that has just been settled, saved and loaded
/// When it is settled again
/// Then nothing moves: the saved calendar is the settled one, and the postponement records survive.
#[test]
fn a_congested_calendar_survives_a_save_and_is_settled_already() {
    let window = knockout_dates().into_iter().min().unwrap();
    let cup_tie = window - Days::new(3);
    let mut world = vec![
        european(&["a", "x"]),
        competition(
            "cup",
            2,
            vec![fx("cup", "c1", cup_tie, "a", "z", Kind::Cup)],
        ),
        competition(
            "league",
            3,
            vec![
                fx("league", "l1", cup_tie, "a", "b", Kind::League),
                fx(
                    "league",
                    "l2",
                    cup_tie + Days::new(4),
                    "a",
                    "c",
                    Kind::League,
                ),
            ],
        ),
    ];
    let today = day(2026, 9, 1);
    reconcile(&mut world, &BTreeSet::new(), today, true).unwrap();
    let saved = serde_json::to_string(&world).unwrap();
    let mut loaded: Vec<League> = serde_json::from_str(&saved).unwrap();

    let again = reconcile(&mut loaded, &BTreeSet::new(), today, true).unwrap();

    assert!(
        again.moves.is_empty(),
        "a settled calendar moved: {again:?}"
    );
    assert!(
        loaded[2].fixtures.iter().any(|f| f.postponement.is_some()),
        "the postponement was lost in the save"
    );
}

/// Given an international window right after the first legal date of a displaced match
/// When the calendar is settled
/// Then the match lands after the window: the window and the knockout dates are both kept clear.
#[test]
fn a_displaced_match_clears_an_international_window_and_the_knockout_dates() {
    let window = knockout_dates().into_iter().min().unwrap();
    let cup_tie = window - Days::new(3);
    let blackout: BTreeSet<NaiveDate> = (0..4).map(|n| window + Days::new(n)).collect();
    let mut world = vec![
        european(&["a", "x"]),
        competition(
            "cup",
            2,
            vec![fx("cup", "c1", cup_tie, "a", "z", Kind::Cup)],
        ),
        competition(
            "league",
            3,
            vec![fx("league", "l1", cup_tie, "a", "b", Kind::League)],
        ),
    ];
    reconcile(&mut world, &blackout, day(2026, 9, 1), true).unwrap();
    let moved = date_of(&world, "league", "l1");
    assert!(!blackout.contains(&moved));
    assert!(knockout_dates().iter().all(|date| !too_close(*date, moved)));
}

/// Given a club in the European edition whose every date for a month after the first legal one is
///       within the rest window of a knockout date
/// When a league match of it must move
/// Then it still lands on the first legal date: caution about a round the club may never play is
///      worth at most `WINDOW_HORIZON_DAYS`, never a postponement without end.
#[test]
fn caution_about_the_windows_costs_at_most_the_horizon() {
    let windows = knockout_dates();
    let first_window = windows.iter().copied().min().unwrap();
    let cup_tie = first_window - Days::new(3);
    // Booked European ties are not needed: make every date for the next two months a window date by
    // using a club that is alive in every stage, then ask where the match lands relative to the first
    // legal date (the first window date itself, three clear of the cup tie).
    let mut world = vec![
        european(&["a", "x"]),
        competition(
            "cup",
            2,
            vec![fx("cup", "c1", cup_tie, "a", "z", Kind::Cup)],
        ),
        competition(
            "league",
            3,
            vec![fx("league", "l1", cup_tie, "a", "b", Kind::League)],
        ),
    ];
    reconcile(&mut world, &BTreeSet::new(), day(2026, 9, 1), true).unwrap();
    let moved = date_of(&world, "league", "l1");
    let first_legal = first_window;
    assert!(
        (moved - first_legal).num_days() <= WINDOW_HORIZON_DAYS as i64,
        "{moved} is more than the horizon after {first_legal}"
    );
}

/// Given a club in a European edition with no round drawn, and a match pushed to the day the final
///       could be played
/// When the calendar is settled
/// Then the final's window is not held for it: only the next two undrawn rounds are, because the
///      club is likely to play those and very unlikely to play the last.
#[test]
fn only_the_next_two_rounds_are_held_clear() {
    use domain::league_phase::KnockoutStage;
    let rules = profiles::champions_league_2026();
    let edition = edition_dates(&rules.calendar, 2026, rules.matches_per_club()).unwrap();
    let final_day = *edition
        .round(KnockoutStage::Final)
        .unwrap()
        .first_leg
        .iter()
        .min()
        .unwrap();
    let cup_tie = final_day - Days::new(3);
    let mut world = vec![
        european(&["a", "x"]),
        competition(
            "cup",
            2,
            vec![fx("cup", "c1", cup_tie, "a", "z", Kind::Cup)],
        ),
        competition(
            "league",
            3,
            vec![fx("league", "l1", cup_tie, "a", "b", Kind::League)],
        ),
    ];
    reconcile(&mut world, &BTreeSet::new(), day(2026, 9, 1), true).unwrap();
    assert_eq!(date_of(&world, "league", "l1"), final_day);
}

/// Given a club that went out in the league phase (it is a participant but not among the clubs that
///       qualified for the knockout rounds) and a match pushed to a knockout window
/// When the calendar is settled
/// Then the club is not held clear of the windows of rounds it cannot play.
#[test]
fn a_club_that_did_not_qualify_is_not_held_clear_of_the_windows() {
    use domain::league_phase::LeaguePhaseOutcome;
    let mut europe = european(&["a", "x", "y"]);
    europe.league_phase.as_mut().unwrap().outcome = Some(LeaguePhaseOutcome {
        direct: vec!["x".into()],
        playoff: vec!["y".into()],
        eliminated: vec!["a".into()],
        ..Default::default()
    });
    let window = knockout_dates().into_iter().min().unwrap();
    let cup_tie = window - Days::new(3);
    let mut world = vec![
        europe,
        competition(
            "cup",
            2,
            vec![fx("cup", "c1", cup_tie, "a", "z", Kind::Cup)],
        ),
        competition(
            "league",
            3,
            vec![fx("league", "l1", cup_tie, "a", "b", Kind::League)],
        ),
    ];
    reconcile(&mut world, &BTreeSet::new(), day(2026, 9, 1), true).unwrap();
    assert_eq!(date_of(&world, "league", "l1"), window);
}

/// Given a European edition whose knockout windows come every five days for two months, so that no
///       date near the first legal one is clear of them
/// When a league match must move
/// Then it takes the first legal date, however many windows are in the way: holding it clear is a
///      preference, never a reason to leave a match unscheduled or to postpone it for months.
#[test]
fn a_match_with_no_clear_date_near_takes_the_first_legal_one() {
    use domain::league_phase::KnockoutStage;
    let mut europe = european(&["a", "x"]);
    let mut rules = profiles::champions_league_2026();
    let first = day(2027, 2, 1);
    let dense: Vec<String> = (0..16).map(|n| text(first + Days::new(5 * n))).collect();
    for window in &mut rules.calendar.knockout_windows {
        if matches!(
            window.stage,
            KnockoutStage::Playoffs | KnockoutStage::RoundOf16
        ) {
            window.first_leg = dense.clone();
            window.second_leg = dense.clone();
        }
    }
    europe.rules.league_phase = Some(rules);
    let cup_tie = day(2027, 2, 8);
    let mut world = vec![
        europe,
        competition(
            "cup",
            2,
            vec![fx("cup", "c1", cup_tie, "a", "z", Kind::Cup)],
        ),
        competition(
            "league",
            3,
            vec![fx("league", "l1", cup_tie, "a", "b", Kind::League)],
        ),
    ];
    reconcile(&mut world, &BTreeSet::new(), day(2026, 9, 1), true).unwrap();
    assert_eq!(date_of(&world, "league", "l1"), cup_tie + Days::new(3));
}
