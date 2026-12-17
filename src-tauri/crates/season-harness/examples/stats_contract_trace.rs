//! The measurement contract, traced fixture by fixture through the real recording path.
//!
//! ```text
//! cargo run --release -p season-harness --example stats_contract_trace -- [fixtures-per-engine]
//! ```
//!
//! For each fixture of each engine (stable seeds, the gate world) it plays the match, records it
//! through `turn::apply_match_report_measured` exactly as the game does, saves the stats to a real
//! save file and loads them back, and prints one line per side: the engine's raw counters, the
//! per-player sums, the recorded team line, what survived the save, and what the analysis reads
//! from it (measured? tackles counted? pass definition). Nothing is estimated: a figure the engine
//! does not count prints as `-`.

use domain::stats::{MatchCoverage, StatsState, TeamMatchStatsRecord};
use engine::MatchReport;
use ofm_core::live_match_manager::{self, MatchMode};
use ofm_core::spatial_runner;
use season_harness::worlds::WorldSpec;

struct Side {
    raw_passes: (u16, u16),
    players_passes: (u32, u32),
    raw_tackles: u16,
    players_tackles: u32,
    raw_interceptions: u16,
    raw_fouls: u16,
    dismissals_raw: u8,
    dismissals_timeline: usize,
}

fn side_of(report: &MatchReport, home: bool, ids: &[String]) -> Side {
    let stats = if home {
        &report.home_stats
    } else {
        &report.away_stats
    };
    let players = || ids.iter().filter_map(|id| report.player_stats.get(id));
    let sent_off: std::collections::BTreeSet<_> = report
        .events
        .iter()
        .filter(|e| {
            matches!(
                e.event_type,
                engine::EventType::RedCard | engine::EventType::SecondYellow
            ) && (e.side == engine::Side::Home) == home
        })
        .map(|e| e.player_id.clone())
        .collect();
    Side {
        raw_passes: (
            stats.passes_completed,
            stats.passes_completed + stats.passes_intercepted,
        ),
        players_passes: (
            players().map(|p| u32::from(p.passes_completed)).sum(),
            players().map(|p| u32::from(p.passes_attempted)).sum(),
        ),
        raw_tackles: stats.tackles,
        players_tackles: players().map(|p| u32::from(p.tackles_won)).sum(),
        raw_interceptions: stats.interceptions,
        raw_fouls: stats.fouls,
        dismissals_raw: stats.red_cards,
        dismissals_timeline: sent_off.len(),
    }
}

fn squad(game: &ofm_core::game::Game, team: &str) -> Vec<String> {
    game.players
        .iter()
        .filter(|p| p.team_id.as_deref() == Some(team))
        .map(|p| p.id.clone())
        .collect()
}

fn main() -> Result<(), String> {
    let wanted: usize = std::env::args()
        .nth(1)
        .and_then(|a| a.parse().ok())
        .unwrap_or(20);
    let mut totals = [(0usize, 0usize, 0usize, 0usize); 2];
    for (engine_index, (label, coverage)) in [
        ("classic", MatchCoverage::CLASSIC),
        ("m12", MatchCoverage::SPATIAL),
    ]
    .into_iter()
    .enumerate()
    {
        let mut done = 0usize;
        let mut sides: Vec<(String, Side, TeamMatchStatsRecord)> = Vec::new();
        let mut recorded = StatsState::default();
        'worlds: for seed in 1u64.. {
            let game = WorldSpec::gate(seed).build()?;
            let fixtures = game.league.as_ref().ok_or("no league")?.fixtures.len();
            for index in 0..fixtures.min(10) {
                if done == wanted {
                    break 'worlds;
                }
                let (home_id, away_id, fixture_id) = {
                    let fixture = &game.league.as_ref().ok_or("no league")?.fixtures[index];
                    (
                        fixture.home_team_id.clone(),
                        fixture.away_team_id.clone(),
                        fixture.id.clone(),
                    )
                };
                let report = if label == "classic" {
                    let mut session = live_match_manager::create_live_match(
                        &game,
                        index,
                        MatchMode::Instant,
                        false,
                    )?;
                    session.user_side = None;
                    session.run_to_completion();
                    session.match_state.into_report()
                } else {
                    spatial_runner::build_fixture_report(&game, index).map_err(|e| e.to_string())?
                };
                let mut played = game.clone();
                let mut captured = StatsState::default();
                ofm_core::turn::apply_match_report_measured(
                    &mut played,
                    index,
                    (&home_id, &away_id),
                    &report,
                    coverage,
                    &mut |capture| captured.append(capture),
                );
                let (home_ids, away_ids) = (squad(&game, &home_id), squad(&game, &away_id));
                for line in &captured.team_matches {
                    let home = line.team_id == home_id;
                    let ids = if home { &home_ids } else { &away_ids };
                    sides.push((
                        format!("{label}:{fixture_id}"),
                        side_of(&report, home, ids),
                        line.clone(),
                    ));
                }
                recorded.append(captured);
                done += 1;
            }
        }

        // Through a real save file and back.
        let dir = tempfile::tempdir().map_err(|e| e.to_string())?;
        let mut manager = db::save_manager::SaveManager::init(dir.path())?;
        let game = WorldSpec::gate(1).build()?;
        let id = manager.create_save_with_stats(&game, &recorded, "trace")?;
        let reloaded = db::save_manager::SaveManager::init(dir.path())?.load_stats_state(&id)?;

        println!("== {label}: {done} fixtures, {} sides ==", sides.len());
        println!(
            "fixture | raw passes (done/att) | player sums | line passes | tackles raw/players/line/counted | int | fouls | red raw/timeline/line | coverage | reloaded"
        );
        let (mut passes_ok, mut tackles_ok, mut cov_ok, mut reds_ok) = (0, 0, 0, 0);
        for (name, raw, line) in &sides {
            let again = reloaded
                .team_matches
                .iter()
                .find(|l| l.fixture_id == line.fixture_id && l.team_id == line.team_id);
            let counted = if line.counts_tackles() {
                line.tackles_won.to_string()
            } else {
                "-".to_string()
            };
            println!(
                "{name} | {}/{} | {}/{} | {}/{} | {}/{}/{}/{} | {}/{} | {}/{} | {}/{}/{} | {:?} | {}",
                raw.raw_passes.0,
                raw.raw_passes.1,
                raw.players_passes.0,
                raw.players_passes.1,
                line.passes_completed,
                line.passes_attempted,
                raw.raw_tackles,
                raw.players_tackles,
                line.tackles_won,
                counted,
                raw.raw_interceptions,
                line.interceptions,
                raw.raw_fouls,
                line.fouls_committed,
                raw.dismissals_raw,
                raw.dismissals_timeline,
                line.red_cards,
                line.coverage.pass_family(),
                again.is_some_and(|l| l == line),
            );
            passes_ok += usize::from(
                raw.raw_passes.1 == u16::try_from(raw.players_passes.1).unwrap_or(u16::MAX)
                    && line.passes_attempted == raw.raw_passes.1,
            );
            tackles_ok += usize::from(
                u32::from(raw.raw_tackles) == raw.players_tackles
                    && line.tackles_won == raw.raw_tackles,
            );
            cov_ok += usize::from(again.is_some_and(|l| l == line));
            reds_ok += usize::from(usize::from(line.red_cards) == raw.dismissals_timeline);
        }
        let n = sides.len();
        println!(
            "{label} reconciliation over {n} sides: team passes = player sums = line {passes_ok}/{n}; tackles team = players = line {tackles_ok}/{n}; line survives save/reload unchanged {cov_ok}/{n}; recorded dismissals = timeline {reds_ok}/{n}"
        );
        totals[engine_index] = (passes_ok, tackles_ok, cov_ok, reds_ok);
    }
    println!(
        "totals (passes, tackles, reload, dismissals): classic {:?} m12 {:?}",
        totals[0], totals[1]
    );
    Ok(())
}
