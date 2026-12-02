//! FINAL15 D1: where the time of creating an FM24 career goes, stage by stage, for one club.
//!
//! `career_start_profile <club id> [--seed N]`
//!
//! The application's `select_team` does what `season_harness::fm24` repeats: read the imported world
//! file (the application reads an installed database instead, which this does not time), make it ready
//! for a career, then take charge of the club (`begin_career`: squad normalisation, competitions,
//! continental draws, calendar). This times those stages and the JSON the screen is then sent. The
//! world file comes from `APFM_WORLD_JSON`. Measurement only; nothing is skipped or reduced.
use std::time::Instant;

use ofm_core::career::{CareerScope, begin_career};
use ofm_core::clock::GameClock;
use ofm_core::generator::{ReputationBasis, load_world_from_path};
use ofm_core::world::build::{PastHistory, build_game_from_imported_world};
use ofm_core::world::start_date_for_year;
use season_harness::fm24::{FM24_START_YEAR, scenario_manager, world_path_from_env};

fn main() {
    let mut args = std::env::args().skip(1);
    let club = args.next().expect("club id");
    let rest: Vec<String> = args.collect();
    let seed: u64 = rest
        .iter()
        .position(|a| a == "--seed")
        .and_then(|i| rest.get(i + 1))
        .and_then(|s| s.parse().ok())
        .unwrap_or(12);
    let path = world_path_from_env().expect("APFM_WORLD_JSON is not set");
    let mut stages: Vec<(&str, f64)> = Vec::new();
    let mut lap = Instant::now();
    let mut stage = |name: &'static str, lap: &mut Instant| {
        stages.push((name, lap.elapsed().as_secs_f64()));
        *lap = Instant::now();
    };

    let mut world = load_world_from_path(&path).expect("world loads");
    stage("read and parse the world file", &mut lap);
    world.generation_seed = Some(seed);
    let clock = GameClock::new(start_date_for_year(FM24_START_YEAR).expect("start date"));
    let history = PastHistory {
        start_year: FM24_START_YEAR,
        depth_years: 0,
    };
    let players = world.players.len();
    let (mut game, stats) = build_game_from_imported_world(
        clock,
        scenario_manager(),
        history,
        world,
        ReputationBasis::Authored(&Default::default()),
    );
    stage(
        "build the game from the world (conversion, registry)",
        &mut lap,
    );
    begin_career(&mut game, &club, CareerScope::default(), stats).expect("career begins");
    stage(
        "begin_career (squads, competitions, draws, calendar)",
        &mut lap,
    );
    let copy = game.ui_clone();
    stage("ui_clone", &mut lap);
    let bytes = serde_json::to_vec(&copy).expect("serialise").len();
    stage("JSON the screen is sent", &mut lap);

    let total: f64 = stages.iter().map(|s| s.1).sum();
    println!(
        "{club}: {players} world players, {} teams, {} competitions in play, payload {:.1} MB",
        game.teams.len(),
        game.competitions.len(),
        bytes as f64 / 1_048_576.0
    );
    for (name, seconds) in &stages {
        println!(
            "  {name:<58} {seconds:>7.2} s {:>5.1}%",
            seconds * 100.0 / total
        );
    }
    println!("  {:<58} {total:>7.2} s", "total");
}
