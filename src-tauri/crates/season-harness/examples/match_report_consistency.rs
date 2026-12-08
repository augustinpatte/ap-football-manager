//! REALISM18 E2: does a match report agree with itself?
//!
//! `match_report_consistency <five_matches> <m12_matches>`: plays AI-versus-AI LaLiga fixtures through
//! each engine and, for every report, compares team statistics with the event timeline and the
//! player statistics (goals, assists, shots, shots on target, fouls, cards, possession). Lines start
//! with `R18C|`; a count of mismatches per measure and engine is printed at the end.
use std::collections::BTreeMap;

use engine::{EventType, MatchReport, Side};
use ofm_core::spatial_runner::build_fixture_report;
use season_harness::fm24::{build_fm24_career, world_path_from_env};
use season_harness::match_study::play_fixture;

fn count(report: &MatchReport, side: Side, kinds: &[EventType]) -> usize {
    report
        .events
        .iter()
        .filter(|e| e.side == side && kinds.contains(&e.event_type))
        .count()
}

fn audit(report: &MatchReport, bad: &mut BTreeMap<&'static str, usize>, m12: bool) {
    let goals = [EventType::Goal, EventType::PenaltyGoal];
    for (side, goals_reported, stats) in [
        (Side::Home, report.home_goals, &report.home_stats),
        (Side::Away, report.away_goals, &report.away_stats),
    ] {
        let events = count(report, side, &goals);
        if events != usize::from(goals_reported) {
            *bad.entry("goal events != score").or_default() += 1;
        }
        // M12's timeline names a goal twice (a `ShotOnTarget` for the shot, then the goal); the
        // five-zone engine names it once, as the goal.
        let goal_kinds: &[EventType] = if m12 { &[] } else { &goals };
        let on_target = count(
            report,
            side,
            &[EventType::ShotOnTarget, EventType::ShotSaved],
        ) + count(report, side, goal_kinds);
        // A missed penalty is a shot in the report's own accounting (`engine::report` counts a
        // `PenaltyMiss` as one team and one player shot, never on target), so it is a shot event here.
        let shots = count(
            report,
            side,
            &[
                EventType::ShotOnTarget,
                EventType::ShotSaved,
                EventType::ShotOffTarget,
                EventType::ShotBlocked,
                EventType::PenaltyMiss,
            ],
        ) + count(report, side, goal_kinds);
        if usize::from(stats.shots) != shots {
            *bad.entry("team shots != shot events").or_default() += 1;
        }
        if usize::from(stats.shots_on_target) != on_target {
            *bad.entry("team shots on target != on-target events")
                .or_default() += 1;
        }
        if usize::from(stats.fouls) != count(report, side, &[EventType::Foul]) {
            *bad.entry("team fouls != foul events").or_default() += 1;
        }
        let yellows = count(
            report,
            side,
            &[EventType::YellowCard, EventType::SecondYellow],
        );
        if usize::from(stats.yellow_cards) != yellows {
            *bad.entry("team yellows != card events").or_default() += 1;
        }
        let reds = count(report, side, &[EventType::RedCard])
            + if m12 {
                count(report, side, &[EventType::SecondYellow])
            } else {
                0
            };
        if usize::from(stats.red_cards) != reds {
            *bad.entry("team reds != card events").or_default() += 1;
        }
    }
    let scored: usize = report
        .player_stats
        .values()
        .map(|s| usize::from(s.goals))
        .sum();
    let own_goals = report
        .events
        .iter()
        .filter(|e| matches!(e.detail, Some(engine::EventDetail::OwnGoal { .. })))
        .count();
    if scored + own_goals != usize::from(report.home_goals) + usize::from(report.away_goals) {
        *bad.entry("player goals + own goals != total goals")
            .or_default() += 1;
    }
    let assists: usize = report
        .player_stats
        .values()
        .map(|s| usize::from(s.assists))
        .sum();
    if assists > scored {
        *bad.entry("assists > goals").or_default() += 1;
    }
    let shots: usize = report
        .player_stats
        .values()
        .map(|s| usize::from(s.shots))
        .sum();
    if shots != usize::from(report.home_stats.shots) + usize::from(report.away_stats.shots) {
        *bad.entry("player shots != team shots").or_default() += 1;
    }
    let sot: usize = report
        .player_stats
        .values()
        .map(|s| usize::from(s.shots_on_target))
        .sum();
    if sot
        != usize::from(report.home_stats.shots_on_target)
            + usize::from(report.away_stats.shots_on_target)
    {
        *bad.entry("player shots on target != team shots on target")
            .or_default() += 1;
    }
    if !(0.0..=100.0).contains(&report.home_possession) {
        *bad.entry("possession out of range").or_default() += 1;
    }
}

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let five: u64 = args.first().map_or(100, |s| s.parse().unwrap_or(100));
    let m12: u64 = args.get(1).map_or(20, |s| s.parse().unwrap_or(20));
    let path = world_path_from_env().ok_or("APFM_WORLD_JSON")?;
    let mut game = build_fm24_career(&path, "fm-c-1113", 1)?;
    let league: Vec<String> = game
        .competitions
        .iter()
        .find(|c| c.id == "fm-k-52")
        .ok_or("LaLiga")?
        .participant_ids
        .iter()
        .filter(|id| id.as_str() != "fm-c-1113")
        .cloned()
        .collect();
    let mut bad_five = BTreeMap::new();
    for n in 0..five {
        game.seed = 91_000 + n;
        let home = &league[(n as usize) % league.len()];
        let away = &league[((n as usize) * 5 + 2) % league.len()];
        if home == away {
            continue;
        }
        let fixture = play_fixture(&mut game, home, away)?;
        audit(&fixture.report, &mut bad_five, false);
    }
    let mut bad_m12 = BTreeMap::new();
    for n in 0..m12 {
        game.seed = 92_000 + n;
        let home = &league[(n as usize + 3) % league.len()];
        let away = &league[((n as usize) * 7 + 1) % league.len()];
        if home == away {
            continue;
        }
        let today = game.clock.current_date.format("%Y-%m-%d").to_string();
        game.league = Some(domain::league::League {
            id: "c".into(),
            name: "c".into(),
            fixtures: vec![domain::league::Fixture {
                id: "cf".into(),
                competition_id: "c".into(),
                matchday: 1,
                date: today,
                home_team_id: home.clone(),
                away_team_id: away.clone(),
                status: domain::league::FixtureStatus::Scheduled,
                ..domain::league::Fixture::default()
            }],
            ..domain::league::League::default()
        });
        let report = build_fixture_report(&game, 0).map_err(|e| format!("{e:?}"))?;
        audit(&report, &mut bad_m12, true);
    }
    println!("R18C|five-zone|matches={five}|mismatches={bad_five:?}");
    println!("R18C|m12|matches={m12}|mismatches={bad_m12:?}");
    Ok(())
}
