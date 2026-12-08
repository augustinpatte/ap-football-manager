//! FINAL15 D2: what the screen is sent after an ordinary day, field by field, and what each stage
//! of producing it costs.
//!
//! `ui_payload <club id> <days> <out dir> [--seed N]`
//!
//! The application's `advance_time_with_mode` returns `Game::ui_clone()` to the webview, which
//! replaces its whole copy of the game with it. This example plays `days` days of an FM24 career
//! (the world file is `APFM_WORLD_JSON`), then, for one more ordinary day, times the clone, the
//! JSON serialisation and the bytes, breaks the bytes down by field of the game and of a player,
//! and writes the JSON to `<out dir>/payload.json` so the webview's parse cost can be measured on
//! the real document (`scripts/post-match-audits/parse-cost.mjs`). Measurement only.
use std::time::Instant;

use ofm_core::turn::process_day_with_capture;
use season_harness::fm24::{build_fm24_career, world_path_from_env};
use serde_json::Value;

fn size_of(value: &Value) -> usize {
    serde_json::to_vec(value).map_or(0, |bytes| bytes.len())
}

fn breakdown(title: &str, value: &Value, take: usize) {
    let Value::Object(map) = value else { return };
    let mut rows: Vec<(String, usize)> = map.iter().map(|(k, v)| (k.clone(), size_of(v))).collect();
    rows.sort_by_key(|row| std::cmp::Reverse(row.1));
    let total: usize = rows.iter().map(|r| r.1).sum();
    println!("{title}: {:.2} MB", total as f64 / 1_048_576.0);
    for (key, bytes) in rows.iter().take(take) {
        println!(
            "  {key:<34} {:>9.2} MB {:>5.1}%",
            *bytes as f64 / 1_048_576.0,
            *bytes as f64 * 100.0 / total.max(1) as f64
        );
    }
}

fn main() {
    let mut args = std::env::args().skip(1);
    let club = args.next().expect("club id");
    let days: u32 = args.next().expect("days").parse().expect("number");
    let out = std::path::PathBuf::from(args.next().expect("output dir"));
    let rest: Vec<String> = args.collect();
    let seed: u64 = rest
        .iter()
        .position(|a| a == "--seed")
        .and_then(|i| rest.get(i + 1))
        .and_then(|s| s.parse().ok())
        .unwrap_or(12);
    std::fs::create_dir_all(&out).expect("output dir");
    let path = world_path_from_env().expect("APFM_WORLD_JSON is not set");
    let mut game = build_fm24_career(&path, &club, seed).expect("career builds");
    for _ in 0..days {
        process_day_with_capture(&mut game, &mut |_| {});
    }

    let started = Instant::now();
    let copy = game.ui_clone();
    let clone_ms = started.elapsed().as_secs_f64() * 1000.0;
    let started = Instant::now();
    let bytes = serde_json::to_vec(&copy).expect("serialise");
    let serialise_ms = started.elapsed().as_secs_f64() * 1000.0;
    println!(
        "day {} of the career: ui_clone {clone_ms:.0} ms, serde_json::to_vec {serialise_ms:.0} ms, {:.2} MB, {} players, {} teams, {} competitions",
        days + 1,
        bytes.len() as f64 / 1_048_576.0,
        copy.players.len(),
        copy.teams.len(),
        copy.competitions.len()
    );
    let value: Value = serde_json::from_slice(&bytes).expect("reparse");
    breakdown("Game", &value, 14);
    if let Some(players) = value.get("players").and_then(Value::as_array) {
        // The size of each key across every player.
        let mut by_key: std::collections::BTreeMap<String, usize> = Default::default();
        for player in players {
            if let Value::Object(map) = player {
                for (key, child) in map {
                    *by_key.entry(key.clone()).or_default() += size_of(child);
                }
            }
        }
        let mut rows: Vec<_> = by_key.into_iter().collect();
        rows.sort_by_key(|row| std::cmp::Reverse(row.1));
        let total: usize = rows.iter().map(|r| r.1).sum();
        println!(
            "players ({} entries): {:.2} MB, by key",
            players.len(),
            total as f64 / 1_048_576.0
        );
        for (key, bytes) in rows.iter().take(10) {
            println!(
                "  {key:<34} {:>9.2} MB {:>5.1}%",
                *bytes as f64 / 1_048_576.0,
                *bytes as f64 * 100.0 / total.max(1) as f64
            );
        }
        let in_clubs = players
            .iter()
            .filter(|p| p.get("team_id").is_some_and(|t| !t.is_null()))
            .count();
        println!(
            "  players with a club: {in_clubs}; without (free agents, the registry, retired): {}",
            players.len() - in_clubs
        );
    }
    std::fs::write(out.join("payload.json"), &bytes).expect("write payload");
}
