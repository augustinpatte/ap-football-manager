//! REALISM18 E1 probe: what an M12-played match records, per event type and per player.
//!
//! `m12_event_record_probe <seeds>`: plays the first two non-user clubs of the first league with M12
//! `seeds` times and prints event-type counts and how many players have non-zero passes/tackles.
use std::collections::BTreeMap;

use ofm_core::spatial_runner::build_fixture_report;
use season_harness::fm24::{build_fm24_career, world_path_from_env};
use season_harness::match_study::two_clubs;

fn main() -> Result<(), String> {
    let seeds: u64 = std::env::args()
        .nth(1)
        .map_or(3, |s| s.parse().unwrap_or(3));
    let path = world_path_from_env().ok_or("APFM_WORLD_JSON")?;
    let mut game = build_fm24_career(&path, "fm-c-1113", 1)?;
    let (a, b) = two_clubs(&game);
    for seed in 0..seeds {
        game.seed = 7_000 + seed;
        let today = game.clock.current_date.format("%Y-%m-%d").to_string();
        game.league = Some(domain::league::League {
            id: "probe".into(),
            name: "probe".into(),
            fixtures: vec![domain::league::Fixture {
                id: "probe-fixture".into(),
                competition_id: "probe".into(),
                matchday: 1,
                date: today,
                home_team_id: a.clone(),
                away_team_id: b.clone(),
                status: domain::league::FixtureStatus::Scheduled,
                ..domain::league::Fixture::default()
            }],
            ..domain::league::League::default()
        });
        let report = build_fixture_report(&game, 0).map_err(|e| format!("{e:?}"))?;
        let mut counts = BTreeMap::<String, usize>::new();
        for e in &report.events {
            *counts.entry(format!("{:?}", e.event_type)).or_default() += 1;
        }
        let with = |f: fn(&engine::PlayerMatchStats) -> bool| {
            report.player_stats.values().filter(|s| f(s)).count()
        };
        println!(
            "R18E|seed={seed}|score={}-{}|events={counts:?}|players={}|withPasses={}|withTackles={}|withInterceptions={}|withShots={}|withSoT={}|withRating={}|possession={:.1}|teamPasses={}|teamTackles={}|teamInterceptions={}|teamShotsOnTarget={}",
            report.home_goals,
            report.away_goals,
            report.player_stats.len(),
            with(|s| s.passes_attempted > 0),
            with(|s| s.tackles_won > 0),
            with(|s| s.interceptions > 0),
            with(|s| s.shots > 0),
            with(|s| s.shots_on_target > 0),
            with(|s| s.rating > 0.0),
            report.home_possession,
            report.home_stats.passes_completed,
            report.home_stats.tackles,
            report.home_stats.interceptions,
            report.home_stats.shots_on_target,
        );
    }
    Ok(())
}
