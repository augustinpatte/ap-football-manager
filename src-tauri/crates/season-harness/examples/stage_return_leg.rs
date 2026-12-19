//! Stages a real career file the day before the manager's club plays a knockout RETURN leg whose
//! first leg had goals, so the deciding match can be played natively in the packaged app.
//!
//! ```text
//! cargo run --release -p season-harness --example stage_return_leg -- <saves dir> [seed] [max days]
//! ```
//!
//! The world is the generated three-competition European one (no FM24 data, no owner data). The
//! career is played forward by the game's own day loop until the condition holds, then written
//! with the same save writer the app uses, so the packaged app opens it like any other career.
//! Nothing is written when the club never reaches such a tie within the limit.

use chrono::Days;
use domain::league::FixtureStatus;
use domain::stats::StatsState;
use ofm_core::game::Game;
use ofm_core::league_phase::knockout_leg;
use season_harness::driver::{RunOptions, SeasonObserver, play_day};
use season_harness::europe::europe_world;

struct Quiet;
impl SeasonObserver for Quiet {}

/// The club's return leg dated tomorrow, with the first leg's goals, if there is one.
fn tomorrows_return_leg(game: &Game) -> Option<(String, String, (u8, u8))> {
    let club = game.manager.team_id.as_deref()?;
    let tomorrow = (game.clock.current_date.date_naive() + Days::new(1))
        .format("%Y-%m-%d")
        .to_string();
    for competition in &game.competitions {
        for fixture in &competition.fixtures {
            let mine = fixture.home_team_id == club || fixture.away_team_id == club;
            if !mine || fixture.status != FixtureStatus::Scheduled || fixture.date != tomorrow {
                continue;
            }
            let leg = knockout_leg(competition, &fixture.id)?;
            let goals = leg.first_leg_goals?;
            let is_return = competition
                .league_phase
                .as_ref()
                .and_then(|state| state.tie_of_fixture(&fixture.id))
                .is_some_and(|tie| tie.fixture_ids.len() == 2 && tie.fixture_ids[1] == fixture.id);
            if is_return && leg.allows_extra_time && goals.0 + goals.1 > 0 {
                return Some((competition.id.clone(), fixture.id.clone(), goals));
            }
        }
    }
    None
}

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().collect();
    let dir = args.get(1).ok_or("usage: <saves dir> [seed] [max days]")?;
    let seed: u64 = args.get(2).and_then(|v| v.parse().ok()).unwrap_or(1);
    let max_days: u32 = args.get(3).and_then(|v| v.parse().ok()).unwrap_or(330);
    let mut game = europe_world(seed)?;
    let options = RunOptions::seasons(1);
    for day in 1..=max_days {
        if let Some((competition, fixture, first_leg)) = tomorrows_return_leg(&game) {
            let mut saves = db::save_manager::SaveManager::init(std::path::Path::new(dir))?;
            let id =
                saves.create_save_with_stats(&game, &StatsState::default(), "RC30 return leg")?;
            println!(
                "staged: seed {seed}, day {day}, {} on {}, competition {competition}, return leg {fixture}, \
                 first leg (this leg's home, away) {first_leg:?}, save {id}",
                game.manager.team_id.as_deref().unwrap_or("?"),
                game.clock.current_date.date_naive()
            );
            return Ok(());
        }
        play_day(&mut game, options, 1, day, &mut Quiet).map_err(|e| e.to_string())?;
    }
    Err(format!(
        "seed {seed}: no return leg with first-leg goals within {max_days} days; nothing written"
    ))
}
