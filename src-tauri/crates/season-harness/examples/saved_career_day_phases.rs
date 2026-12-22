//! Where an ordinary day of a saved career goes: the day itself, the copy for the screen, its
//! encoding and the automatic save. `saved_career_day_phases <saves dir> <save id> <days> [ui.json]`
//! writes to the save: give it a disposable copy.
use std::time::Instant;

use ofm_core::game::Game;

fn median(values: &mut [f64]) -> (f64, f64) {
    values.sort_by(f64::total_cmp);
    (values[values.len() / 2], values[values.len() * 95 / 100])
}

fn main() {
    let mut args = std::env::args().skip(1);
    let dir = std::path::PathBuf::from(args.next().expect("saves dir"));
    let id = args.next().expect("save id");
    let days: usize = args.next().expect("days").parse().expect("number");
    let mut manager = db::save_manager::SaveManager::init(&dir).expect("save manager");
    manager.load_saves().expect("list");
    let start = Instant::now();
    let mut game: Game = manager.load_game(&id).expect("load");
    println!("load {:.0} ms", start.elapsed().as_secs_f64() * 1000.0);
    let names = ["process_day", "ui_clone", "encode", "save"];
    let mut phases: [Vec<f64>; 4] = Default::default();
    let mut bytes = Vec::new();
    for _ in 0..days {
        let mut clock = Instant::now();
        let mut lap = |phase: usize| {
            phases[phase].push(clock.elapsed().as_secs_f64() * 1000.0);
            clock = Instant::now();
        };
        ofm_core::turn::process_day_with_capture(&mut game, &mut |_| {});
        lap(0);
        let copy = game.ui_clone();
        lap(1);
        bytes = serde_json::to_vec(&copy).expect("encodes");
        lap(2);
        manager.save_game(&game, &id).expect("saves");
        lap(3);
    }
    for (name, values) in names.iter().zip(phases.iter_mut()) {
        let (middle, high) = median(values);
        println!("{name:12} median {middle:7.1} ms   p95 {high:7.1} ms");
    }
    println!("{} days, screen copy {} bytes", days, bytes.len());
    let value: serde_json::Value = serde_json::from_slice(&bytes).expect("an object");
    let mut parts: Vec<(usize, &String)> = value
        .as_object()
        .expect("an object")
        .iter()
        .map(|(key, part)| (part.to_string().len(), key))
        .collect();
    parts.sort_unstable_by(|a, b| b.cmp(a));
    for (size, key) in parts.iter().take(12) {
        println!("  {:>9} {key}", size);
    }
    if let Some(out) = args.next() {
        std::fs::write(out, &bytes).expect("written");
    }
}
