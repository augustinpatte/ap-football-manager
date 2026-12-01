//! A domestic cup's rounds that are not drawn yet are held clear on the dates the draw will give
//! them (CALENDAR8's open limitation: the English cup ladders, GAMEPLAY9 A4).
//!
//! The prediction used to date a round at the previous round's last day plus the cup's gap. The draw
//! dates it at the later of that and the cup's authored date for a round of that size
//! (`FA Cup` round of 16 on 20 February, `EFL Cup` quarter-finals on 15 December, ...), so on a
//! cup with authored dates the dates held clear were weeks before the dates the draw claimed. A league
//! match moved onto the first clear date could be the very day the round was then drawn on, and moved
//! again: a ladder.

use super::shadows::predicted_rounds;
use super::*;
use chrono::TimeZone;
use domain::competition_rules::{DrawMode, MonthDay};
use domain::league::{CompetitionFormat, CompetitionType, FixtureCompetition as Kind, MatchResult};

fn day(y: i32, m: u32, d: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(y, m, d).unwrap()
}

fn text(date: NaiveDate) -> String {
    date.format("%Y-%m-%d").to_string()
}

/// The EFL Cup's authored dates, counted back from the final.
fn efl_cup_dates() -> Vec<MonthDay> {
    [(2, 28), (1, 26), (12, 15), (10, 27), (9, 22), (8, 25)]
        .into_iter()
        .map(|(month, day)| MonthDay { month, day })
        .collect()
}

/// A sixteen-club cup on the EFL Cup's calendar whose round of sixteen is drawn for 12 August.
fn efl_style_cup() -> League {
    let clubs: Vec<String> = (1..=16).map(|n| format!("c{n:02}")).collect();
    let mut cup = League::new("efl".into(), "EFL Cup".into(), 2026, &clubs);
    cup.kind = CompetitionType::Cup;
    cup.priority = 2;
    cup.rules.format = CompetitionFormat::Knockout;
    cup.rules.cup.draw = DrawMode::Random;
    cup.rules.cup.draw_salt = 11;
    cup.rules.cup.round_dates = efl_cup_dates();
    cup.rules.knockout_round_gap_days = 7;
    cup.rules.knockout_matches_per_day = 64;
    cup.season_start_month = 8;
    cup.standings.clear();
    let start = chrono::Utc.with_ymd_and_hms(2026, 8, 12, 0, 0, 0).unwrap();
    crate::schedule::seed_knockout_round(&mut cup, &clubs, start, Kind::Cup);
    cup
}

fn settled_dates(cup: &League) -> HashMap<(&str, &str), NaiveDate> {
    cup.fixtures
        .iter()
        .map(|fixture| {
            (
                (cup.id.as_str(), fixture.id.as_str()),
                NaiveDate::parse_from_str(&fixture.date, "%Y-%m-%d").unwrap(),
            )
        })
        .collect()
}

fn play_the_round(cup: &mut League) {
    for fixture in cup
        .fixtures
        .iter_mut()
        .filter(|fixture| fixture.status == FixtureStatus::Scheduled)
    {
        fixture.status = FixtureStatus::Completed;
        fixture.result = Some(MatchResult {
            home_goals: 1,
            ..Default::default()
        });
    }
    crate::schedule::advance_knockout_competition_round(cup);
}

fn latest_round_first_date(cup: &League) -> NaiveDate {
    let round = cup.knockout_rounds.last().unwrap();
    cup.fixtures
        .iter()
        .filter(|fixture| round.fixture_ids.contains(&fixture.id))
        .filter_map(|fixture| NaiveDate::parse_from_str(&fixture.date, "%Y-%m-%d").ok())
        .min()
        .unwrap()
}

/// Given a cup with authored round dates, its first round drawn
/// When the sweep predicts the rounds still to be drawn, and then each round is played and the next
///      one is really drawn
/// Then every predicted round starts on the day the draw gives it: one rule, not two.
#[test]
fn the_predicted_rounds_start_where_the_draw_puts_them() {
    let mut cup = efl_style_cup();
    let none = BTreeSet::new();
    let predicted = predicted_rounds(&cup, &settled_dates(&cup), &none, &none);
    assert_eq!(predicted.len(), 3, "quarter-finals, semi-finals, final");

    let mut drawn = Vec::new();
    for _ in 0..3 {
        play_the_round(&mut cup);
        drawn.push(latest_round_first_date(&cup));
    }

    assert_eq!(
        predicted
            .iter()
            .map(|round| round.first)
            .collect::<Vec<_>>(),
        drawn,
        "the prediction and the draw disagree"
    );
    assert_eq!(
        drawn,
        vec![day(2026, 12, 15), day(2027, 1, 26), day(2027, 2, 28)]
    );
}

/// Given the same cup, a club of it with a league match a blackout pushes, and the first legal date
///       being the very day the quarter-finals will be drawn on
/// When the calendar is settled, the round of sixteen is played, the quarter-finals are drawn and
///      the calendar is settled again
/// Then the league match was held off that day the first time and is not moved a second time: the
///      ladder the prediction used to cause.
#[test]
fn a_league_match_is_not_moved_onto_the_day_the_next_round_will_be_drawn_on() {
    let cup = efl_style_cup();
    // A blackout until 14 December: the match, authored on the 5th, would take the 15th.
    let blackout: BTreeSet<NaiveDate> = (1..=14).map(|d| day(2026, 12, d)).collect();
    let league_match = Fixture {
        id: "l1".into(),
        competition_id: "league".into(),
        matchday: 1,
        date: text(day(2026, 12, 5)),
        home_team_id: "c01".into(),
        away_team_id: "zz".into(),
        competition: Kind::League,
        ..Default::default()
    };
    let mut league = League::new("league".into(), "League".into(), 2026, &[]);
    league.priority = 3;
    league.fixtures = vec![league_match];
    let mut world = vec![cup, league];
    let today = day(2026, 11, 20);

    reconcile(&mut world, &blackout, today, true).unwrap();
    let first_move = NaiveDate::parse_from_str(&world[1].fixtures[0].date, "%Y-%m-%d").unwrap();
    assert_ne!(
        first_move,
        day(2026, 12, 15),
        "the day the round will be drawn on"
    );

    play_the_round(&mut world[0]);
    let drawn_on = latest_round_first_date(&world[0]);
    assert_eq!(drawn_on, day(2026, 12, 15));
    // The quarter-finals must involve c01, or the assertion below would say nothing.
    assert!(
        world[0]
            .knockout_rounds
            .last()
            .unwrap()
            .fixture_ids
            .iter()
            .any(|id| {
                world[0]
                    .fixtures
                    .iter()
                    .any(|f| &f.id == id && (f.home_team_id == "c01" || f.away_team_id == "c01"))
            })
            || world[0]
                .knockout_rounds
                .last()
                .unwrap()
                .bye_team_ids
                .iter()
                .any(|c| c == "c01"),
        "c01 was knocked out: the fixture proves nothing"
    );
    let plan = plan(&world, &blackout, today).unwrap();
    let moved_again = plan
        .moves
        .iter()
        .any(|moved| moved.fixture_id == "l1" && moved.competition_id == "league");
    assert!(
        !moved_again,
        "the league match was moved onto the round's day and then moved again: {:?}",
        plan.moves
    );
}
