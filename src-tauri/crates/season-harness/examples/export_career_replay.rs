//! GAMEPLAY28.1: a real M12 replay of a *career's* match, for the viewer's real-data suites
//! (`src/components/match/*.real.test.ts`). The fixed fixture's replay names its players
//! `home-*`/`away-*`; a career's players have arbitrary ids, which is what the viewer meets in play.
//!
//! ```text
//! cargo run --release -p season-harness --example export_career_replay -- <out.json> [seed] [days] [extra-time]
//! ```
//!
//! Plays the gate world's career for `days` days (default 30), takes the first scheduled
//! competitive match of the manager's club that the day loop has not yet reached, runs it through the
//! managed engine, and writes the replay to `<out.json>` and the two sides' player ids to
//! `<out.json>.sides.json` (the replay document does not say which roster entries are the home
//! side's; the game does). With `extra-time` it looks for a knockout tie instead.

use domain::league::{FixtureCompetition, FixtureStatus};
use ofm_core::game::Game;
use ofm_core::spatial_runner::build_selected_fixture_replay;
use season_harness::driver::{RunOptions, SeasonObserver, play_day};
use season_harness::worlds::WorldSpec;

struct Quiet;
impl SeasonObserver for Quiet {}

fn next_match(game: &Game, knockout: bool) -> Option<(usize, String, String, String)> {
    let club = game.manager.team_id.as_deref()?;
    for competition in &game.competitions {
        for (index, fixture) in competition.fixtures.iter().enumerate() {
            let mine = fixture.home_team_id == club || fixture.away_team_id == club;
            let wanted = if knockout {
                fixture.competition == FixtureCompetition::Cup
            } else {
                fixture.is_competitive()
            };
            if mine && wanted && fixture.status == FixtureStatus::Scheduled {
                return Some((
                    index,
                    competition.id.clone(),
                    fixture.id.clone(),
                    format!("{}|{}", fixture.home_team_id, fixture.away_team_id),
                ));
            }
        }
    }
    None
}

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().collect();
    let out = args
        .get(1)
        .ok_or("usage: <out.json> [seed] [days] [extra-time]")?;
    let seed: u64 = args.get(2).and_then(|v| v.parse().ok()).unwrap_or(7);
    let days: u32 = args.get(3).and_then(|v| v.parse().ok()).unwrap_or(30);
    let knockout = args.get(4).is_some_and(|v| v == "extra-time");
    let mut game = WorldSpec::gate(seed).build()?;
    let options = RunOptions::seasons(1);
    for day in 1..=days {
        play_day(&mut game, options, 1, day, &mut Quiet).map_err(|error| format!("{error}"))?;
    }
    let (index, competition, fixture, sides) =
        next_match(&game, knockout).ok_or("the manager's club has no such match left to play")?;
    let (home, away) = sides.split_once('|').ok_or("sides")?;
    let replay = build_selected_fixture_replay(&game, index, &competition, &fixture)
        .map_err(|error| format!("{error:?}"))?;
    std::fs::write(out, &replay.replay_json).map_err(|e| e.to_string())?;
    let ids = |team: &str| -> Vec<String> {
        game.players
            .iter()
            .filter(|p| p.team_id.as_deref() == Some(team))
            .map(|p| p.id.clone())
            .collect()
    };
    let sides = serde_json::json!({ "home": ids(home), "away": ids(away) });
    std::fs::write(format!("{out}.sides.json"), sides.to_string()).map_err(|e| e.to_string())?;
    eprintln!(
        "wrote {out} ({} bytes) for {home} v {away}",
        replay.replay_json.len()
    );
    Ok(())
}
