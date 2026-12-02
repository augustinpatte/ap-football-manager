//! BALANCE11 A5: does the order competitions are listed in change on the first SQLite reload of an
//! FM24 career, is it user-visible, and does it change the simulation?
//!
//! `reload_order_probe <fm24 club id> <seed> <days> <scratch dir>`
//!
//! It builds the career, saves it to a real SQLite file and loads that file, then plays `days` days on
//! the in-memory original and on the reloaded copy and compares them as sets (content) and as lists
//! (order). A difference in content after the days means the order the game lists its competitions in
//! changes what it simulates.

use std::collections::HashSet;

use db::save_manager::SaveManager;
use domain::stats::StatsState;
use ofm_core::game::Game;
use season_harness::driver::{RunOptions, SeasonObserver, play_day};
use season_harness::fingerprint::{fingerprint, first_difference};
use season_harness::fm24::{build_fm24_career, world_path_from_env};

struct Quiet;
impl SeasonObserver for Quiet {}

fn order(game: &Game) -> Vec<String> {
    game.competitions.iter().map(|c| c.id.clone()).collect()
}

/// The user's competition as the frontend derived it BEFORE the league-first fix (the first listed
/// competition the club takes part in, `old rule`) and as the backend's own rule picks it (the domestic
/// league, `Game::user_competition`).
fn user_views(game: &Game) -> (Option<String>, Option<String>) {
    let team = game.manager.team_id.clone().unwrap_or_default();
    let frontend = game
        .competitions
        .iter()
        .find(|c| c.participant_ids.contains(&team))
        .map(|c| c.id.clone());
    let backend = game.user_competition().map(|c| c.id.clone());
    (frontend, backend)
}

fn canonical(text: &str) -> String {
    let mut lines: Vec<&str> = text.lines().filter(|l| !l.starts_with("top_up ")).collect();
    lines.sort_unstable();
    lines.join("\n")
}

fn play(game: &mut Game, days: u32) {
    let options = RunOptions::seasons(1);
    for day in 1..=days {
        play_day(game, options, 1, day, &mut Quiet).expect("a day plays");
    }
}

fn main() {
    let mut args = std::env::args().skip(1);
    let club = args.next().expect("club id");
    let seed: u64 = args.next().expect("seed").parse().expect("number");
    let days: u32 = args.next().expect("days").parse().expect("number");
    let dir = std::path::PathBuf::from(args.next().expect("scratch dir"));
    let path = world_path_from_env().expect("APFM_WORLD_JSON");
    let mut original = build_fm24_career(&path, &club, seed).expect("career");
    let _ = std::fs::remove_dir_all(&dir);
    let mut saves = SaveManager::init(&dir).expect("save folder");
    let id = saves
        .create_save_with_stats(&original, &StatsState::default(), "probe")
        .expect("save");
    let mut reloaded = SaveManager::init(&dir)
        .expect("reopen")
        .load_game(&id)
        .expect("load");

    let (before, after) = (order(&original), order(&reloaded));
    println!(
        "competitions={} order_changed={}",
        before.len(),
        before != after
    );
    println!("in-memory order: {}", before.join(" "));
    println!("reloaded  order: {}", after.join(" "));
    println!(
        "user views in-memory (frontend, backend): {:?}",
        user_views(&original)
    );
    println!(
        "user views reloaded  (frontend, backend): {:?}",
        user_views(&reloaded)
    );
    println!(
        "same set of competitions: {}",
        before.iter().collect::<HashSet<_>>() == after.iter().collect::<HashSet<_>>()
    );

    // Three copies of the same opening: A the in-memory original, B the SQLite reload, C the original with
    // its competitions merely re-listed in the reloaded order (nothing else changed), D a serde round trip.
    let mut reordered = original.clone();
    let rank: std::collections::HashMap<&String, usize> =
        after.iter().enumerate().map(|(i, id)| (id, i)).collect();
    reordered
        .competitions
        .sort_by_key(|c| rank.get(&c.id).copied().unwrap_or(usize::MAX));
    let mut serde_copy = season_harness::calendar::reloaded(&original);

    play(&mut original, days);
    play(&mut reloaded, days);
    play(&mut reordered, days);
    play(&mut serde_copy, days);
    let a = canonical(&fingerprint(&original));
    for (name, other) in [
        ("B sqlite reload", &reloaded),
        ("C only re-listed", &reordered),
        ("D serde round trip", &serde_copy),
    ] {
        let b = canonical(&fingerprint(other));
        let left: HashSet<&str> = a.lines().collect();
        let right: HashSet<&str> = b.lines().collect();
        let only_a: Vec<&&str> = left.difference(&right).collect();
        let only_b: Vec<&&str> = right.difference(&left).collect();
        let mut kinds: std::collections::BTreeMap<String, usize> = Default::default();
        for line in only_a.iter().chain(only_b.iter()) {
            *kinds
                .entry(line.split_whitespace().next().unwrap_or("").to_string())
                .or_default() += 1;
        }
        println!(
            "after {days} days, original vs {name}: identical={} differing_lines={} by_kind={kinds:?}",
            a == b,
            only_a.len() + only_b.len()
        );
    }
    let _ = first_difference;
}
