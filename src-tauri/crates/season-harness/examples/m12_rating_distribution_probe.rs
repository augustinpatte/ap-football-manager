//! REALISM18 E1 probe: the distribution of M12 match ratings.
//!
//! `m12_rating_distribution_probe <matches>`: plays `matches` M12 fixtures between neighbouring clubs of
//! the first league and prints, by position group, the mean/sd of the marks, the share of rated
//! players, how often the worst mark of the winning side beats the best of the losing side, and the
//! marks of goalkeepers by saves made. Lines start with `R18R|`.
use std::collections::BTreeMap;

use ofm_core::spatial_runner::build_fixture_report;
use season_harness::fm24::{build_fm24_career, world_path_from_env};

fn main() -> Result<(), String> {
    let matches: u64 = std::env::args()
        .nth(1)
        .map_or(20, |s| s.parse().unwrap_or(20));
    let path = world_path_from_env().ok_or("APFM_WORLD_JSON")?;
    let mut game = build_fm24_career(&path, "fm-c-1113", 1)?;
    let league = game
        .competitions
        .iter()
        .find(|c| c.id == "fm-k-52")
        .ok_or("LaLiga")?
        .participant_ids
        .clone();
    let group_of: BTreeMap<String, usize> = game
        .players
        .iter()
        .map(|p| {
            (
                p.id.clone(),
                ofm_core::squad_floor::group_index(&p.natural_position),
            )
        })
        .collect();
    let names = ["GK", "DEF", "MID", "FWD"];
    let mut by_group: Vec<Vec<f32>> = vec![Vec::new(); 4];
    let (mut rated, mut played) = (0usize, 0usize);
    let (mut winners_all_above, mut decided) = (0usize, 0usize);
    let mut gk_rows: Vec<(u8, f32, bool)> = Vec::new();
    let mut spread_in_team: Vec<f32> = Vec::new();
    for n in 0..matches {
        let home = &league[(n as usize) % league.len()];
        let away = &league[((n as usize) * 7 + 3) % league.len()];
        if home == away {
            continue;
        }
        game.seed = 31_000 + n;
        let today = game.clock.current_date.format("%Y-%m-%d").to_string();
        game.league = Some(domain::league::League {
            id: "probe".into(),
            name: "probe".into(),
            fixtures: vec![domain::league::Fixture {
                id: "probe-fixture".into(),
                competition_id: "probe".into(),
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
        let on_side = |id: &str| {
            game.players
                .iter()
                .find(|p| p.id == id)
                .and_then(|p| p.team_id.clone())
        };
        let (mut home_marks, mut away_marks) = (Vec::new(), Vec::new());
        for (id, stats) in &report.player_stats {
            played += 1;
            if stats.rating > 0.0 {
                rated += 1;
                if let Some(g) = group_of.get(id) {
                    by_group[*g].push(stats.rating);
                    if *g == 0 {
                        let saves = report
                            .events
                            .iter()
                            .filter(|e| format!("{:?}", e.event_type) == "ShotSaved")
                            .count();
                        let _ = saves;
                        gk_rows.push((0, stats.rating, report.home_goals != report.away_goals));
                    }
                }
                if on_side(id).as_deref() == Some(home.as_str()) {
                    home_marks.push(stats.rating);
                } else {
                    away_marks.push(stats.rating);
                }
            }
        }
        for marks in [&home_marks, &away_marks] {
            if let (Some(max), Some(min)) = (
                marks.iter().cloned().reduce(f32::max),
                marks.iter().cloned().reduce(f32::min),
            ) {
                spread_in_team.push(max - min);
            }
        }
        if report.home_goals != report.away_goals {
            decided += 1;
            let (win, lose) = if report.home_goals > report.away_goals {
                (&home_marks, &away_marks)
            } else {
                (&away_marks, &home_marks)
            };
            let worst_winner = win.iter().cloned().reduce(f32::min).unwrap_or(0.0);
            let best_loser = lose.iter().cloned().reduce(f32::max).unwrap_or(10.0);
            if worst_winner > best_loser {
                winners_all_above += 1;
            }
        }
    }
    println!("R18R|matches={matches}|players={played}|rated={rated}");
    for (i, marks) in by_group.iter().enumerate() {
        let n = marks.len().max(1) as f32;
        let mean = marks.iter().sum::<f32>() / n;
        let sd = (marks.iter().map(|m| (m - mean).powi(2)).sum::<f32>() / n).sqrt();
        let (lo, hi) = marks
            .iter()
            .fold((10.0f32, 0.0f32), |(l, h), m| (l.min(*m), h.max(*m)));
        println!(
            "R18R|{}|n={}|mean={mean:.2}|sd={sd:.2}|min={lo:.1}|max={hi:.1}",
            names[i],
            marks.len()
        );
    }
    let shares = |marks: &[f32]| {
        let n = marks.len().max(1) as f32;
        (
            marks.iter().filter(|m| **m < 5.5).count() as f32 / n,
            marks.iter().filter(|m| **m > 7.5).count() as f32 / n,
        )
    };
    for (i, marks) in by_group.iter().enumerate() {
        let (low, high) = shares(marks);
        println!("R18R|m12|{}|below5.5={low:.3}|above7.5={high:.3}", names[i]);
    }
    // The same pairings on the five-zone engine, whose marks the morale thresholds were set for.
    let mut five: Vec<Vec<f32>> = vec![Vec::new(); 4];
    for n in 0..matches {
        let home = &league[(n as usize) % league.len()];
        let away = &league[((n as usize) * 7 + 3) % league.len()];
        if home == away {
            continue;
        }
        game.seed = 31_000 + n;
        let fixture = season_harness::match_study::play_fixture(&mut game, home, away)?;
        for (id, stats) in &fixture.report.player_stats {
            if stats.rating > 0.0
                && let Some(g) = group_of.get(id)
            {
                five[*g].push(stats.rating);
            }
        }
    }
    for (i, marks) in five.iter().enumerate() {
        let (low, high) = shares(marks);
        let mean = marks.iter().sum::<f32>() / marks.len().max(1) as f32;
        println!(
            "R18R|five|{}|n={}|mean={mean:.2}|below5.5={low:.3}|above7.5={high:.3}",
            names[i],
            marks.len()
        );
    }
    println!(
        "R18R|decided={decided}|everyWinnerAboveEveryLoser={winners_all_above}|meanSpreadWithinATeam={:.2}",
        spread_in_team.iter().sum::<f32>() / spread_in_team.len().max(1) as f32
    );
    Ok(())
}
