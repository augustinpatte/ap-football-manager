//! IMMERSION25 D: how the scouting observation model reads the real revision-11 population.
//!
//! `scouting_calibration_study <dev|holdout>` loads the world named by `APFM_WORLD_JSON` (the
//! world only, no career), takes every player's true rating, ceiling and age as the latent values,
//! has simulated scouts of each judging band read them through the same code the game runs
//! (`scouting_observation::{read, ranges_of}`), and prints `D|...` lines: coverage with its
//! 95 % interval, mean and median absolute error, signed bias, mean width, tail misses, by judging
//! band, age band, rating band, number of looks, and for the world's biggest clubs and nations.
//!
//! The acceptance criteria are those frozen in `ofm_core/tests/scouting_calibration.rs`; this
//! study applies them to the real population and does not choose any threshold. `dev` and
//! `holdout` differ only in the seed prefix.

use std::collections::BTreeMap;

use ofm_core::scouting_observation::{
    DisplayedRanges, Observation, ranges_of, read, sigma_ability, sigma_potential,
};
use season_harness::fm24::{build_fm24_world, world_path_from_env};

#[derive(Default)]
struct Tally {
    n: u64,
    covered: u64,
    sum_err: f64,
    errors: Vec<f32>,
    width: f64,
    tail: u64,
}

impl Tally {
    fn add(
        &mut self,
        truth: u8,
        range: ofm_core::scouting_dossier::Range,
        centre: f64,
        sigma: f64,
    ) {
        self.n += 1;
        self.covered += u64::from(range.contains(truth));
        let err = centre - f64::from(truth);
        self.sum_err += err;
        self.errors.push(err.abs() as f32);
        self.width += f64::from(range.width());
        self.tail += u64::from(err.abs() > 2.0 * sigma);
    }

    fn line(&self, label: &str) -> String {
        let n = self.n.max(1) as f64;
        let p = self.covered as f64 / n;
        let se = (p * (1.0 - p) / n).sqrt();
        let mut sorted = self.errors.clone();
        sorted.sort_by(|a, b| a.total_cmp(b));
        let median = sorted.get(sorted.len() / 2).copied().unwrap_or(0.0);
        let mae = sorted.iter().map(|e| f64::from(*e)).sum::<f64>() / n;
        format!(
            "D|{label}|n={}|coverage={:.3} (95% ±{:.3})|bias={:+.2}|mae={:.2}|median_abs={:.2}|width={:.1}|tail2sigma={:.3}",
            self.n,
            p,
            1.96 * se,
            self.sum_err / n,
            mae,
            median,
            self.width / n,
            self.tail as f64 / n
        )
    }
}

fn age_band(age: i32) -> &'static str {
    match age {
        ..=19 => "age<=19",
        20..=23 => "age20-23",
        24..=29 => "age24-29",
        _ => "age30+",
    }
}

fn rating_band(ovr: u8) -> &'static str {
    match ovr {
        ..=45 => "ovr<=45",
        46..=60 => "ovr46-60",
        61..=75 => "ovr61-75",
        76..=90 => "ovr76-90",
        _ => "ovr91+",
    }
}

fn main() {
    let prefix = std::env::args().nth(1).unwrap_or_else(|| "dev".into());
    assert!(
        !prefix.is_empty(),
        "a seed prefix: dev, holdout or any other name"
    );
    let path = world_path_from_env().expect("APFM_WORLD_JSON names the world file");
    let (game, _) = build_fm24_world(&path, 1).expect("the world builds");
    let today = game.clock.current_date.date_naive();
    println!("D|world|players={}|prefix={prefix}", game.players.len());

    let mut tallies: BTreeMap<String, Tally> = BTreeMap::new();
    let mut potential_tallies: BTreeMap<String, Tally> = BTreeMap::new();
    let mut over = [0u64; 2];
    for (index, player) in game.players.iter().enumerate() {
        let age = domain::age::age_on_or_unknown(today, &player.date_of_birth);
        let club = player.team_id.clone().unwrap_or_default();
        let nation = player.nationality.clone();
        let ceiling = player.potential.max(player.ovr);
        for (band, judging) in [("J40", 40u8), ("J60", 60), ("J80", 80)] {
            for (looks, scouts) in [
                ("1look", 1usize),
                ("3looks-1scout", 1),
                ("3looks-3scouts", 3),
            ] {
                let reports = if looks == "1look" { 1 } else { 3 };
                let key = format!("{prefix}/{index}/{band}/{looks}");
                let readings: Vec<Observation> = (0..reports)
                    .map(|r| {
                        let scout = format!("{prefix}-scout-{band}-{index}-{}", r % scouts);
                        let report_key = format!("{key}/{r}");
                        let sigma_a = sigma_ability(judging);
                        let sigma_p = sigma_potential(judging, age);
                        Observation {
                            scout_id: scout.clone(),
                            scouted_on: "2026-08-01".into(),
                            ability: read(
                                player.ovr,
                                sigma_a,
                                &scout,
                                &player.id,
                                "ovr",
                                &report_key,
                            ) as f32,
                            ability_sigma: sigma_a as f32,
                            potential: sigma_p.map(|s| {
                                read(ceiling, s, &scout, &player.id, "pot", &report_key) as f32
                            }),
                            potential_sigma: sigma_p.map(|s| s as f32),
                        }
                    })
                    .collect();
                let Some(DisplayedRanges {
                    ability, potential, ..
                }) = ranges_of(&readings)
                else {
                    continue;
                };
                let combined_sigma = |q: fn(&Observation) -> Option<(f64, f64)>| {
                    let triples: Vec<(&str, f64, f64)> = readings
                        .iter()
                        .filter_map(|o| q(o).map(|(v, s)| (o.scout_id.as_str(), v, s)))
                        .collect();
                    ofm_core::scouting_observation::combine(&triples)
                };
                let a =
                    combined_sigma(|o| Some((f64::from(o.ability), f64::from(o.ability_sigma))));
                let Some(a) = a else { continue };
                let note = |map: &mut BTreeMap<String, Tally>,
                            label: String,
                            truth: u8,
                            range,
                            c: f64,
                            s: f64| {
                    map.entry(label).or_default().add(truth, range, c, s);
                };
                for label in [
                    format!("ability|{band}|{looks}"),
                    format!("ability|{band}|{looks}|{}", age_band(age)),
                    format!("ability|{band}|{looks}|{}", rating_band(player.ovr)),
                ] {
                    note(&mut tallies, label, player.ovr, ability, a.centre, a.sigma);
                }
                if band == "J60" && looks == "1look" && std::env::var_os("D_DUMP").is_some() {
                    println!(
                        "Z|{index}|{nation}|{}|{:.3}",
                        player.ovr,
                        (a.centre - f64::from(player.ovr)) / a.sigma
                    );
                }
                if band == "J60" && looks == "1look" && std::env::var_os("D_BLOCKS").is_some() {
                    note(
                        &mut tallies,
                        format!("ability|J60|1look|block={:04}", index / 200),
                        player.ovr,
                        ability,
                        a.centre,
                        a.sigma,
                    );
                }
                if band == "J60" && looks == "1look" {
                    over[0] += u64::from(a.centre > f64::from(player.ovr));
                    over[1] += u64::from(a.centre < f64::from(player.ovr));
                    for group in [format!("club={club}"), format!("nation={nation}")] {
                        note(
                            &mut tallies,
                            format!("ability|J60|1look|{group}"),
                            player.ovr,
                            ability,
                            a.centre,
                            a.sigma,
                        );
                    }
                }
                if let (Some(range), Some(p)) = (
                    potential,
                    combined_sigma(|o| {
                        Some((f64::from(o.potential?), f64::from(o.potential_sigma?)))
                    }),
                ) {
                    for label in [
                        format!("potential|{band}|{looks}"),
                        format!("potential|{band}|{looks}|{}", age_band(age)),
                    ] {
                        note(
                            &mut potential_tallies,
                            label,
                            ceiling,
                            range,
                            p.centre,
                            p.sigma,
                        );
                    }
                }
            }
        }
    }
    for (label, tally) in tallies.iter().chain(potential_tallies.iter()) {
        // Club and nation groups are summarised below, not listed one by one.
        if label.contains("|club=") || label.contains("|nation=") || label.contains("|block=") {
            continue;
        }
        println!("{}", tally.line(label));
    }
    for kind in ["club=", "nation=", "block="] {
        let groups: Vec<(&String, &Tally)> = tallies
            .iter()
            .filter(|(label, t)| label.contains(&format!("|{kind}")) && t.n >= 200)
            .collect();
        for (label, tally) in &groups {
            println!("{}", tally.line(&format!("group|{label}")));
        }
        let coverages: Vec<f64> = groups
            .iter()
            .map(|(_, t)| t.covered as f64 / t.n as f64)
            .collect();
        if coverages.is_empty() {
            continue;
        }
        let (low, high) = coverages
            .iter()
            .fold((1.0f64, 0.0f64), |(l, h), c| (l.min(*c), h.max(*c)));
        println!(
            "D|{}groups|count={}|coverage_min={low:.3}|coverage_max={high:.3}",
            kind.trim_end_matches('='),
            groups.len()
        );
    }
    let total = tallies.get("ability|J60|1look").map_or(1, |t| t.n) as f64;
    println!(
        "D|direction|J60|1look|over={:.3}|under={:.3}",
        over[0] as f64 / total,
        over[1] as f64 / total
    );
}
