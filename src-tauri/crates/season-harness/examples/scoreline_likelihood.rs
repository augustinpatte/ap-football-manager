//! REALISM18 A1: how likely is one particular scoreline between two real squads?
//!
//! `scoreline_likelihood <home_id> <away_id> <matches> <five|m12>`: plays the two clubs' day-one squads
//! against each other `matches` times (one `game.seed` each) and prints the distribution of the
//! home goals, the away goals and the margin. Lines start with `R18P|`.
use std::collections::BTreeMap;

use season_harness::fm24::{build_fm24_career, world_path_from_env};
use season_harness::match_study::{Football, play};

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (home, away) = (
        args.first().ok_or("home")?.clone(),
        args.get(1).ok_or("away")?.clone(),
    );
    let n: u64 = args.get(2).ok_or("n")?.parse().map_err(|_| "n")?;
    let football = match args.get(3).map(String::as_str) {
        Some("m12") => Football::M12,
        _ => Football::FiveZone,
    };
    let path = world_path_from_env().ok_or("APFM_WORLD_JSON")?;
    let mut game = build_fm24_career(&path, "fm-c-1113", 1)?;
    let (mut hg, mut ag) = (BTreeMap::<u32, u32>::new(), BTreeMap::<u32, u32>::new());
    let mut margin = BTreeMap::<i32, u32>::new();
    let (mut pts, mut wins, mut draws) = (0.0, 0u32, 0u32);
    for i in 0..n {
        game.seed = 123_456 + i;
        let (h, a) = play(&mut game, football, &home, &away)?;
        *hg.entry(h.goals_for as u32).or_default() += 1;
        *ag.entry(a.goals_for as u32).or_default() += 1;
        *margin
            .entry((h.goals_for - a.goals_for) as i32)
            .or_default() += 1;
        pts += h.points;
        wins += u32::from(h.points == 3.0);
        draws += u32::from(h.points == 1.0);
    }
    let nf = n as f64;
    let at_least =
        |m: &BTreeMap<u32, u32>, k: u32| m.range(k..).map(|(_, c)| *c).sum::<u32>() as f64 / nf;
    println!(
        "R18P|{home}-{away}|{football:?}|n={n}|homePts={:.2}|W={:.3}|D={:.3}|homeGoals>=4:{:.3}|>=6:{:.4}|>=8:{:.4}|awayGoals>=1:{:.3}|margin>=7:{:.4}|margin>=5:{:.3}",
        pts / nf,
        f64::from(wins) / nf,
        f64::from(draws) / nf,
        at_least(&hg, 4),
        at_least(&hg, 6),
        at_least(&hg, 8),
        at_least(&ag, 1),
        margin.range(7..).map(|(_, c)| *c).sum::<u32>() as f64 / nf,
        margin.range(5..).map(|(_, c)| *c).sum::<u32>() as f64 / nf,
    );
    println!("R18P|homeGoals={hg:?}");
    println!("R18P|awayGoals={ag:?}");
    Ok(())
}
