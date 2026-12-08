//! DATA17: matched careers, to show that recorded careers change nothing the game simulates.
//!
//! `recorded_history_matched_careers <club_id> <seed> <days>` builds a career of the world named by `APFM_WORLD_JSON` the
//! way the app does (twelve years of generated history, every competition in scope), plays `days`
//! days, rolling a completed season over, and prints a hash of the world's facts every thirty days
//! and after each rollover. Uses only entry points the previous build also has, so the same file
//! builds against both.

use ofm_core::career::{CareerScope, begin_career};
use ofm_core::clock::GameClock;
use ofm_core::end_of_season::is_season_complete;
use ofm_core::game::Game;
use ofm_core::generator::{ReputationBasis, load_world_from_path};
use ofm_core::world::build::{PastHistory, build_game_from_imported_world};
use ofm_core::world::start_date_for_year;
use season_harness::driver::{RunOptions, SeasonObserver, play_day, roll_season_over};
use season_harness::fingerprint::{fingerprint, fingerprint_hash};
use season_harness::fm24::{FM24_START_YEAR, scenario_manager, world_path_from_env};

struct Quiet;
impl SeasonObserver for Quiet {}

fn hash(game: &Game) -> String {
    format!("{:016x}", fingerprint_hash(&fingerprint(game)))
}

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [club, seed, days] = args.as_slice() else {
        return Err("usage: recorded_history_matched_careers <club_id> <seed> <days>".into());
    };
    let seed: u64 = seed.parse().map_err(|_| "seed".to_string())?;
    let days: u32 = days.parse().map_err(|_| "days".to_string())?;
    let path = world_path_from_env().ok_or("APFM_WORLD_JSON is not a file")?;
    let mut world = load_world_from_path(&path)?;
    world.generation_seed = Some(seed);
    let clock = GameClock::new(start_date_for_year(FM24_START_YEAR)?);
    let (mut game, stats) = build_game_from_imported_world(
        clock,
        scenario_manager(),
        PastHistory {
            start_year: FM24_START_YEAR,
            // REALISM18: `R18_HISTORY_DEPTH=0` plays the same career with no generated past, to show
            // whether the invented history changes anything the game simulates.
            depth_years: std::env::var("R18_HISTORY_DEPTH")
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(12),
        },
        world,
        ReputationBasis::Authored(&Default::default()),
    );
    let scope = CareerScope {
        regions: None,
        competitions: Some(game.competitions.iter().map(|c| c.id.clone()).collect()),
    };
    begin_career(&mut game, club, scope, stats)?;
    println!("FP|start|{}", hash(&game));
    let options = RunOptions::seasons(2);
    let (mut season, mut day) = (FM24_START_YEAR as u32, 0);
    for played in 1..=days {
        day += 1;
        play_day(&mut game, options, season, day, &mut Quiet).map_err(|e| e.to_string())?;
        if is_season_complete(&game) {
            roll_season_over(&mut game, options, season, &mut Quiet).map_err(|e| e.to_string())?;
            season += 1;
            day = 0;
            println!("FP|rollover|{season}|{}", hash(&game));
        }
        if played % 30 == 0 || played == days {
            println!(
                "FP|day{played}|{}|{}|players={}|retired={}",
                game.clock.current_date.date_naive(),
                hash(&game),
                game.players.len(),
                game.retired_players.len(),
            );
        }
    }
    Ok(())
}
