//! REALISM18 C2: how a quality difference becomes results, per engine.
//!
//! `quality_gap_results <five|m12> <scenario> <matches_per_cell> <base_rating> [gaps comma list]`
//!
//! Scenarios (the subject is stronger in the one thing named, the reference is not):
//!   ovr   every player of the subject is `base+gap`, every player of the reference `base`
//!   gk    only the subject's goalkeepers are `base+gap`; everyone else `base` on both sides
//!   cond  every player of the reference starts at condition `100-gap*2`, the subject at 100
//!   def|mid|fwd|mixed  only that group (mixed = midfield and attack) of the subject is `base+gap`
//!
//! The two clubs are the first two clubs of the world's first league that are not the user's, at
//! home and away alternately, one `game.seed` per match. Output lines start with `R18G|`.
//! Uncertainty is the standard error of the mean; shares carry a 95% Wilson interval.

use ofm_core::game::Game;
use season_harness::fm24::{build_fm24_career, world_path_from_env};
use season_harness::match_study::{Football, SideResult, make_uniform, play, two_clubs};

fn wilson(successes: usize, n: usize) -> (f64, f64) {
    let (p, n) = (successes as f64 / n.max(1) as f64, n as f64);
    let z = 1.96;
    let denom = 1.0 + z * z / n;
    let centre = (p + z * z / (2.0 * n)) / denom;
    let half = z * ((p * (1.0 - p) / n) + z * z / (4.0 * n * n)).sqrt() / denom;
    (centre - half, centre + half)
}

fn set_group(game: &mut Game, club: &str, wanted: &[usize], rating: u8) {
    for player in game
        .players
        .iter_mut()
        .filter(|p| p.team_id.as_deref() == Some(club))
    {
        if !wanted.contains(&ofm_core::squad_floor::group_index(
            &player.natural_position,
        )) {
            continue;
        }
        let a = &mut player.attributes;
        for attribute in [
            &mut a.pace,
            &mut a.stamina,
            &mut a.strength,
            &mut a.agility,
            &mut a.passing,
            &mut a.shooting,
            &mut a.tackling,
            &mut a.dribbling,
            &mut a.defending,
            &mut a.positioning,
            &mut a.vision,
            &mut a.decisions,
            &mut a.composure,
            &mut a.aggression,
            &mut a.teamwork,
            &mut a.leadership,
            &mut a.handling,
            &mut a.reflexes,
            &mut a.aerial,
        ] {
            *attribute = rating;
        }
        player.ovr = rating;
    }
}

fn setup(game: &mut Game, scenario: &str, subject: &str, reference: &str, base: u8, gap: u8) {
    make_uniform(game, subject, base);
    make_uniform(game, reference, base);
    match scenario {
        "ovr" => make_uniform(game, subject, base + gap),
        "gk" => set_group(game, subject, &[0], base + gap),
        "def" => set_group(game, subject, &[1], base + gap),
        "mid" => set_group(game, subject, &[2], base + gap),
        "fwd" => set_group(game, subject, &[3], base + gap),
        "cond" => {
            for p in game
                .players
                .iter_mut()
                .filter(|p| p.team_id.as_deref() == Some(reference))
            {
                p.condition = 100u8.saturating_sub(gap * 2);
            }
        }
        "mixed" => set_group(game, subject, &[2, 3], base + gap),
        other => panic!("unknown scenario {other}"),
    }
}

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let engine = args.first().ok_or("engine")?.as_str();
    let scenario = args.get(1).ok_or("scenario")?.as_str();
    let matches: u64 = args.get(2).ok_or("matches")?.parse().map_err(|_| "n")?;
    let base: u8 = args.get(3).ok_or("base")?.parse().map_err(|_| "base")?;
    let gaps: Vec<u8> = args
        .get(4)
        .map_or("0,5,10,15,20", String::as_str)
        .split(',')
        .map(|g| g.parse().expect("gap"))
        .collect();
    // Lets several processes play disjoint samples of the same cell.
    let seed_offset: u64 = std::env::var("R18_SEED_OFFSET")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(0);
    let football = match engine {
        "five" => Football::FiveZone,
        "m12" => Football::M12,
        other => return Err(format!("engine {other}")),
    };
    let path = world_path_from_env().ok_or("APFM_WORLD_JSON")?;
    let mut game = build_fm24_career(&path, "fm-c-1113", 1)?;
    let (subject, reference) = two_clubs(&game);

    for gap in gaps {
        setup(&mut game, scenario, &subject, &reference, base, gap);
        for venue in ["home", "away"] {
            let results: Vec<SideResult> = (0..matches)
                .map(|n| {
                    game.seed = 1_000_003u64.wrapping_mul(u64::from(gap) + 1) + n + seed_offset;
                    if venue == "home" {
                        play(&mut game, football, &subject, &reference)
                            .expect("plays")
                            .0
                    } else {
                        play(&mut game, football, &reference, &subject)
                            .expect("plays")
                            .1
                    }
                })
                .collect();
            let n = results.len();
            let wins = results.iter().filter(|r| r.points == 3.0).count();
            let draws = results.iter().filter(|r| r.points == 1.0).count();
            let losses = n - wins - draws;
            let clean = results.iter().filter(|r| r.goals_against == 0.0).count();
            let big_win = results
                .iter()
                .filter(|r| r.goals_for - r.goals_against >= 3.0)
                .count();
            let big_loss = results
                .iter()
                .filter(|r| r.goals_against - r.goals_for >= 3.0)
                .count();
            let margin4 = results
                .iter()
                .filter(|r| (r.goals_for - r.goals_against).abs() >= 4.0)
                .count();
            let nil_nil = results
                .iter()
                .filter(|r| r.goals_for == 0.0 && r.goals_against == 0.0)
                .count();
            let (pts, pts_se) = season_harness::match_study::mean_se(
                &results.iter().map(|r| r.points).collect::<Vec<_>>(),
            );
            let (gf, gf_se) = season_harness::match_study::mean_se(
                &results.iter().map(|r| r.goals_for).collect::<Vec<_>>(),
            );
            let (ga, ga_se) = season_harness::match_study::mean_se(
                &results.iter().map(|r| r.goals_against).collect::<Vec<_>>(),
            );
            let (wl, wh) = wilson(wins, n);
            let (ll, lh) = wilson(losses, n);
            let shots = results.iter().map(|r| r.shots).sum::<f64>() / n as f64;
            let sot = results.iter().map(|r| r.on_target).sum::<f64>() / n as f64;
            println!(
                "R18G|{engine}|{scenario}|base={base}|gap={gap}|{venue}|n={n}|W={:.3}[{wl:.3},{wh:.3}]|D={:.3}|L={:.3}[{ll:.3},{lh:.3}]|pts={pts:.3}±{pts_se:.3}|gf={gf:.3}±{gf_se:.3}|ga={ga:.3}±{ga_se:.3}|cleanSheets={:.3}|win3plus={:.3}|loss3plus={:.3}|shots={shots:.1}|sot={sot:.2}|margin4={:.4}|nilnil={:.4}",
                wins as f64 / n as f64,
                draws as f64 / n as f64,
                losses as f64 / n as f64,
                clean as f64 / n as f64,
                big_win as f64 / n as f64,
                big_loss as f64 / n as f64,
                margin4 as f64 / n as f64,
                nil_nil as f64 / n as f64,
            );
        }
    }
    Ok(())
}
