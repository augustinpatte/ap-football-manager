//! Calibration of the ranges a scouting report actually *shows* (ANALYTICS26 §A3).
//!
//! `scouting_calibration.rs` evaluates isolated normal draws. This file evaluates the function the
//! game runs, `scouting_observation::ranges_of`, over generated players: the ability range, the
//! ceiling range, their coherence, the disagreement flags, readings of a player who is developing,
//! scouts of different skill, and the error structure the model assumes.
//!
//! # Frozen criteria
//!
//! Written before any run of this file on the final namespace. A criterion is never relaxed after
//! a run. If the model fails one, it goes back to development, the final namespace is *discarded*
//! and a new one is chosen (and the trial recorded in the report), so no namespace is ever read
//! twice. The development namespace is `a3-dev`; the final one is named in
//! [`FINAL_NAMESPACE`], generated once with `openssl rand -hex 6` before this file could read it.
//!
//! | #  | Claim | Criterion |
//! |----|-------|-----------|
//! | D1 | The shown ability range is an 80 % statement | coverage in [0.75, 0.90] for 1 report, 3 reports of one scout, 3 scouts, each judging band 40/60/80, latent 30/60/85 |
//! | D2 | The shown ceiling range is honest too | coverage of the latent ceiling in [0.72, 0.90] for judging 40/60/80, age 18/22/27, ceiling gap 0/5/15 above ability (the 0.03 lower slack is the declared cost of the coherence clamp) |
//! | D3 | The two ranges are coherent | in every sample: ceiling.low >= ability.low, ceiling.high >= ceiling.low, and ceiling mid + 1 >= ability mid |
//! | D4 | Disagreement is not cried | with two independent scouts and no real disagreement, each flag is raised in [0.02, 0.09] of players |
//! | D5 | A contested ceiling is never shown as consensus | two scouts agreeing on ability and set 8 ceiling-sigma apart on ceiling: the ceiling flag is raised in >= 0.995 of players (theoretical power 0.9998), and `any_disagreement` in >= 0.995 |
//! | D6 | A developing player's *current* ability is covered | latent ability growing 0, 3 or 6 points a year, three reports 120 days apart (one scout, three scouts): coverage of the latest latent in [0.72, 0.90]. 10 points a year is reported, not judged |
//! | D7 | Scouts of different skill combine honestly | judging 30, 60 and 90 on one player: coverage in [0.75, 0.90] |
//! | D8 | The ends of the scale hold | latent ability 1-4 and 96-99: coverage in [0.70, 0.95], every range on 1..=99 and ordered |
//! | D9 | The error structure is the one the model claims | correlation of two scouts' errors on one player, and of one scout's errors across players, within 0.03 of 0; of one scout's two reports on one player within [0.44, 0.56] |
//! | D10| More independent scouts narrow the range | mean width with 3 scouts < mean width with 1 |
//! | D11| A shown range is never a point | ability and ceiling ranges are at least 2 points wide in every sample, unless the low end is 98 or more |
//!
//! Academy assessment is evaluated apart, in `academy_assessment::tests` (it is a different reader
//! with a different error), against its own frozen table.

use chrono::{Duration, NaiveDate};
use ofm_core::scouting_observation::{
    DisplayedRanges, Observation, ranges_of, read, sigma_ability, sigma_potential,
};

/// The namespace the held-out evaluation reads; chosen once, recorded in the report, never reused
/// after a failed run (see the header).
const FINAL_NAMESPACE: &str = "a3-final-cf84f51d2975";
const DEV_NAMESPACE: &str = "a3-dev";

fn day(offset: i64) -> String {
    (NaiveDate::from_ymd_opt(2026, 8, 1).unwrap() + Duration::days(offset))
        .format("%Y-%m-%d")
        .to_string()
}

/// One scout's reading of one player on a day; `quantity` keys are the game's own (`ovr`, `pot`).
fn observe(
    key: &str,
    scout: &str,
    player: &str,
    (judging_a, judging_p, age): (u8, u8, i32),
    (latent_a, latent_p): (u8, u8),
    offset: i64,
) -> Observation {
    let sigma_a = sigma_ability(judging_a);
    let sigma_p = sigma_potential(judging_p, age);
    Observation {
        scout_id: scout.into(),
        scouted_on: day(offset),
        ability: read(latent_a, sigma_a, scout, player, "ovr", key) as f32,
        ability_sigma: sigma_a as f32,
        potential: sigma_p.map(|s| read(latent_p, s, scout, player, "pot", key) as f32),
        potential_sigma: sigma_p.map(|s| s as f32),
    }
}

#[derive(Default)]
struct Tally {
    n: usize,
    covered_ability: usize,
    covered_potential: usize,
    incoherent: usize,
    pointlike: usize,
    on_scale_and_ordered: usize,
    width_sum: f64,
    ability_flag: usize,
    potential_flag: usize,
    any_flag: usize,
}

impl Tally {
    fn add(&mut self, shown: &DisplayedRanges, latent_a: u8, latent_p: u8) {
        self.n += 1;
        let a = shown.ability;
        self.covered_ability += usize::from(a.low <= latent_a && latent_a <= a.high);
        let narrow = |r: ofm_core::scouting_dossier::Range| r.high - r.low < 2 && r.low < 98;
        self.pointlike += usize::from(narrow(a) || shown.potential.is_some_and(narrow));
        self.width_sum += f64::from(a.high - a.low);
        if let Some(p) = shown.potential {
            self.covered_potential += usize::from(p.low <= latent_p && latent_p <= p.high);
            if !(p.low >= a.low && p.high >= p.low && p.mid() + 1 >= a.mid()) {
                self.incoherent += 1;
            }
        }
        let ordered = |r: ofm_core::scouting_dossier::Range| {
            (1..=99).contains(&r.low) && (1..=99).contains(&r.high) && r.low <= r.high
        };
        if ordered(a) && shown.potential.is_none_or(ordered) {
            self.on_scale_and_ordered += 1;
        }
        self.ability_flag += usize::from(shown.ability_disagree);
        self.potential_flag += usize::from(shown.potential_disagree);
        self.any_flag += usize::from(shown.any_disagreement());
    }
    fn share(&self, count: usize) -> f64 {
        count as f64 / self.n.max(1) as f64
    }
}

fn judge(failures: &mut Vec<String>, label: &str, value: f64, low: f64, high: f64) {
    if !(low..=high).contains(&value) {
        failures.push(format!("{label}: {value:.4} outside [{low}, {high}]"));
    }
}

fn check_all(prefix: &str, n: usize) -> Vec<String> {
    let mut failures = Vec::new();
    d1_ability_coverage(prefix, n, &mut failures);
    d2_d3_ceiling(prefix, n, &mut failures);
    d4_d5_disagreement(prefix, n, &mut failures);
    d6_developing(prefix, n, &mut failures);
    d7_heterogeneous(prefix, n, &mut failures);
    d8_ends(prefix, n, &mut failures);
    d9_d10_structure(prefix, n, &mut failures);
    failures
}

/// `reports` readings by `scouts` scouts, all of judging `j`.
fn plain(
    prefix: &str,
    tag: &str,
    i: usize,
    j: u8,
    age: i32,
    latent: (u8, u8),
    looks: (usize, usize),
) -> Vec<Observation> {
    let player = format!("{prefix}-{tag}-p{i}");
    (0..looks.1)
        .map(|r| {
            let scout = format!("{prefix}-{tag}-s{i}-{}", r % looks.0);
            let key = format!("{prefix}/{tag}/{i}/{r}");
            observe(&key, &scout, &player, (j, j, age), latent, 0)
        })
        .collect()
}

fn d1_ability_coverage(prefix: &str, n: usize, failures: &mut Vec<String>) {
    for j in [40u8, 60, 80] {
        for latent in [30u8, 60, 85] {
            for (scouts, reports, name) in [
                (1, 1, "1 report"),
                (1, 3, "3 reports, 1 scout"),
                (3, 3, "3 scouts"),
            ] {
                let mut t = Tally::default();
                for i in 0..n {
                    let tag = format!("d1-{j}-{latent}-{scouts}x{reports}");
                    let readings =
                        plain(prefix, &tag, i, j, 25, (latent, latent), (scouts, reports));
                    t.add(&ranges_of(&readings).unwrap(), latent, latent);
                }
                judge(
                    failures,
                    &format!("D1 J{j} latent {latent} {name}"),
                    t.share(t.covered_ability),
                    0.75,
                    0.90,
                );
            }
        }
    }
}

fn d2_d3_ceiling(prefix: &str, n: usize, failures: &mut Vec<String>) {
    for j in [40u8, 60, 80] {
        for age in [18, 22, 27] {
            for gap in [0u8, 5, 15] {
                let (a, p) = (60u8, 60 + gap);
                let mut t = Tally::default();
                for i in 0..n {
                    let tag = format!("d2-{j}-{age}-{gap}");
                    let readings = plain(prefix, &tag, i, j, age, (a, p), (1, 1));
                    t.add(&ranges_of(&readings).unwrap(), a, p);
                }
                judge(
                    failures,
                    &format!("D2 J{j} age {age} gap {gap}"),
                    t.share(t.covered_potential),
                    0.72,
                    0.90,
                );
                judge(
                    failures,
                    &format!("D3 J{j} age {age} gap {gap}: incoherent share"),
                    t.share(t.incoherent),
                    0.0,
                    0.0,
                );
                judge(
                    failures,
                    &format!("D11 J{j} age {age} gap {gap}: point-like share"),
                    t.share(t.pointlike),
                    0.0,
                    0.0,
                );
            }
        }
    }
}

fn d4_d5_disagreement(prefix: &str, n: usize, failures: &mut Vec<String>) {
    let mut honest = Tally::default();
    let mut contested = Tally::default();
    for i in 0..n {
        let readings = plain(prefix, "d4", i, 60, 25, (60, 70), (2, 2));
        honest.add(&ranges_of(&readings).unwrap(), 60, 70);
        // Two scouts who agree on ability and whose ceilings are set eight ceiling-sigma apart by
        // construction (the scouts' own noise is added to that shift, so a 5-sigma shift would give
        // only about 94 % theoretical power; this was found in the first development run).
        let player = format!("{prefix}-d5-p{i}");
        let sigma_p = sigma_potential(60, 25).unwrap();
        let mut pair = Vec::new();
        for (k, shift) in [(0usize, -4.0), (1, 4.0)] {
            let scout = format!("{prefix}-d5-s{i}-{k}");
            let key = format!("{prefix}/d5/{i}/{k}");
            let mut o = observe(&key, &scout, &player, (60, 60, 25), (60, 70), 0);
            o.potential = o
                .potential
                .map(|v| (f64::from(v) + shift * sigma_p).clamp(1.0, 99.0) as f32);
            pair.push(o);
        }
        contested.add(&ranges_of(&pair).unwrap(), 60, 70);
    }
    judge(
        failures,
        "D4 ability flag false-positive rate",
        honest.share(honest.ability_flag),
        0.02,
        0.09,
    );
    judge(
        failures,
        "D4 ceiling flag false-positive rate",
        honest.share(honest.potential_flag),
        0.02,
        0.09,
    );
    judge(
        failures,
        "D5 contested ceiling flagged",
        contested.share(contested.potential_flag),
        0.995,
        1.0,
    );
    judge(
        failures,
        "D5 contested ceiling never shown as consensus",
        contested.share(contested.any_flag),
        0.995,
        1.0,
    );
}

fn d6_developing(prefix: &str, n: usize, failures: &mut Vec<String>) {
    for (growth, judged) in [(0.0, true), (3.0, true), (6.0, true), (10.0, false)] {
        for (scouts, name) in [(1usize, "one scout"), (3, "three scouts")] {
            let mut t = Tally::default();
            let mut latest = 0u8;
            for i in 0..n {
                let player = format!("{prefix}-d6-{growth}-{scouts}-p{i}");
                let readings: Vec<Observation> = (0..3)
                    .map(|r| {
                        let offset = 120 * r as i64;
                        let latent = (50.0 + growth * offset as f64 / 365.0).round() as u8;
                        latest = latent;
                        let scout = format!("{prefix}-d6-s{i}-{}", r % scouts);
                        let key = format!("{prefix}/d6/{growth}/{scouts}/{i}/{r}");
                        observe(
                            &key,
                            &scout,
                            &player,
                            (60, 60, 20),
                            (latent, latent),
                            offset,
                        )
                    })
                    .collect();
                t.add(&ranges_of(&readings).unwrap(), latest, latest);
            }
            let coverage = t.share(t.covered_ability);
            if judged {
                judge(
                    failures,
                    &format!("D6 growth {growth}/yr {name}"),
                    coverage,
                    0.72,
                    0.90,
                );
            } else {
                println!(
                    "D6 (reported, not judged) growth {growth}/yr {name}: coverage {coverage:.4}"
                );
            }
        }
    }
}

fn d7_heterogeneous(prefix: &str, n: usize, failures: &mut Vec<String>) {
    let mut t = Tally::default();
    for i in 0..n {
        let player = format!("{prefix}-d7-p{i}");
        let readings: Vec<Observation> = [30u8, 60, 90]
            .iter()
            .enumerate()
            .map(|(k, j)| {
                let scout = format!("{prefix}-d7-s{i}-{k}");
                let key = format!("{prefix}/d7/{i}/{k}");
                observe(&key, &scout, &player, (*j, *j, 25), (62, 62), 0)
            })
            .collect();
        t.add(&ranges_of(&readings).unwrap(), 62, 62);
    }
    judge(
        failures,
        "D7 mixed judging",
        t.share(t.covered_ability),
        0.75,
        0.90,
    );
}

fn d8_ends(prefix: &str, n: usize, failures: &mut Vec<String>) {
    for latent in [1u8, 2, 3, 4, 96, 97, 98, 99] {
        let mut t = Tally::default();
        for i in 0..n {
            let readings = plain(
                prefix,
                &format!("d8-{latent}"),
                i,
                60,
                25,
                (latent, latent),
                (1, 1),
            );
            t.add(&ranges_of(&readings).unwrap(), latent, latent);
        }
        judge(
            failures,
            &format!("D8 latent {latent} coverage"),
            t.share(t.covered_ability),
            0.70,
            0.95,
        );
        judge(
            failures,
            &format!("D8 latent {latent} on scale and ordered"),
            t.share(t.on_scale_and_ordered),
            1.0,
            1.0,
        );
    }
}

fn correlation(pairs: &[(f64, f64)]) -> f64 {
    let n = pairs.len() as f64;
    let (mx, my) = (
        pairs.iter().map(|p| p.0).sum::<f64>() / n,
        pairs.iter().map(|p| p.1).sum::<f64>() / n,
    );
    let (mut sxy, mut sxx, mut syy) = (0.0, 0.0, 0.0);
    for (x, y) in pairs {
        sxy += (x - mx) * (y - my);
        sxx += (x - mx).powi(2);
        syy += (y - my).powi(2);
    }
    sxy / (sxx * syy).sqrt()
}

fn d9_d10_structure(prefix: &str, n: usize, failures: &mut Vec<String>) {
    let (mut two_scouts, mut across_players, mut same_scout) = (Vec::new(), Vec::new(), Vec::new());
    let sigma = sigma_ability(60);
    let err =
        |scout: &str, player: &str, key: &str| read(60, sigma, scout, player, "ovr", key) - 60.0;
    let mut previous = 0.0;
    for i in 0..n {
        let player = format!("{prefix}-d9-p{i}");
        let a = err(
            &format!("{prefix}-d9-A{i}"),
            &player,
            &format!("{prefix}/d9/a/{i}"),
        );
        let b = err(
            &format!("{prefix}-d9-B{i}"),
            &player,
            &format!("{prefix}/d9/b/{i}"),
        );
        two_scouts.push((a, b));
        // One fixed scout across players, so any structure in his errors across players shows.
        let fixed = err(
            &format!("{prefix}-d9-fixed"),
            &player,
            &format!("{prefix}/d9/f/{i}"),
        );
        across_players.push((previous, fixed));
        previous = fixed;
        let first = err(
            &format!("{prefix}-d9-C{i}"),
            &player,
            &format!("{prefix}/d9/c1/{i}"),
        );
        let second = err(
            &format!("{prefix}-d9-C{i}"),
            &player,
            &format!("{prefix}/d9/c2/{i}"),
        );
        same_scout.push((first, second));
    }
    judge(
        failures,
        "D9 two scouts, one player",
        correlation(&two_scouts),
        -0.03,
        0.03,
    );
    judge(
        failures,
        "D9 one scout across players",
        correlation(&across_players),
        -0.03,
        0.03,
    );
    judge(
        failures,
        "D9 one scout, two reports",
        correlation(&same_scout),
        0.44,
        0.56,
    );
    let (mut one, mut three) = (Tally::default(), Tally::default());
    for i in 0..n {
        let r1 = plain(prefix, "d10a", i, 60, 25, (60, 60), (1, 1));
        let r3 = plain(prefix, "d10b", i, 60, 25, (60, 60), (3, 3));
        one.add(&ranges_of(&r1).unwrap(), 60, 60);
        three.add(&ranges_of(&r3).unwrap(), 60, 60);
    }
    let (w1, w3) = (
        one.width_sum / one.n as f64,
        three.width_sum / three.n as f64,
    );
    if w3 >= w1 {
        failures.push(format!(
            "D10 width with 3 scouts {w3:.2} is not below 1 scout {w1:.2}"
        ));
    }
}

/// Given the frozen criteria and the development namespace
/// When the displayed ranges are evaluated
/// Then every criterion holds.
#[test]
fn the_development_namespace_meets_every_displayed_range_criterion() {
    let failures = check_all(DEV_NAMESPACE, 4_000);
    assert!(failures.is_empty(), "{failures:#?}");
}

/// The held-out evaluation, once, on a namespace nothing has read, after the model is frozen. Run
/// on request: `cargo test -p ofm_core --test scouting_displayed_ranges -- --ignored final`.
#[test]
#[ignore = "held-out evaluation: run once per namespace, after the model is frozen"]
fn the_final_namespace_meets_every_displayed_range_criterion() {
    let failures = check_all(FINAL_NAMESPACE, 20_000);
    assert!(failures.is_empty(), "{failures:#?}");
}

/// Cell figures for the report: coverage, signed bias and absolute error of the range's middle,
/// mean width, and the share of readings flagged, per cell. It reads its own namespace (`a3-report`)
/// and judges nothing, so it never touches the development or the final one. Run on request:
/// `cargo test -p ofm_core --test scouting_displayed_ranges -- --ignored report --nocapture`.
#[test]
#[ignore = "prints the figures the report quotes; judges nothing"]
fn report_the_cells() {
    let n = 20_000usize;
    let prefix = "a3-report";
    println!("cell|n|coverage|bias|mae|width");
    let line = |label: String, t: &Tally, bias: f64, mae: f64| {
        println!(
            "{label}|{}|{:.4}|{bias:+.3}|{mae:.3}|{:.2}",
            t.n,
            t.share(t.covered_ability),
            t.width_sum / t.n as f64
        );
    };
    for j in [40u8, 60, 80] {
        for (scouts, reports, name) in [
            (1, 1, "1 report"),
            (1, 3, "3 reports 1 scout"),
            (3, 3, "3 scouts"),
        ] {
            let mut t = Tally::default();
            let (mut bias, mut mae) = (0.0, 0.0);
            for i in 0..n {
                let readings = plain(
                    prefix,
                    &format!("r-{j}-{scouts}x{reports}"),
                    i,
                    j,
                    25,
                    (60, 60),
                    (scouts, reports),
                );
                let shown = ranges_of(&readings).unwrap();
                let mid = f64::from(shown.ability.low + shown.ability.high) / 2.0;
                bias += mid - 60.0;
                mae += (mid - 60.0).abs();
                t.add(&shown, 60, 60);
            }
            line(
                format!("ability J{j} {name}"),
                &t,
                bias / n as f64,
                mae / n as f64,
            );
        }
    }
    for (age, gap) in [(18, 15), (22, 5), (27, 0)] {
        let mut t = Tally::default();
        let (mut bias, mut mae) = (0.0, 0.0);
        for i in 0..n {
            let readings = plain(
                prefix,
                &format!("rp-{age}-{gap}"),
                i,
                60,
                age,
                (60, 60 + gap),
                (1, 1),
            );
            let shown = ranges_of(&readings).unwrap();
            let p = shown.potential.unwrap();
            let mid = f64::from(p.low + p.high) / 2.0;
            bias += mid - f64::from(60 + gap);
            mae += (mid - f64::from(60 + gap)).abs();
            t.covered_ability = t.covered_potential;
            t.add(&shown, 60, 60 + gap);
        }
        let covered = t.covered_potential as f64 / n as f64;
        println!(
            "ceiling J60 age {age} gap {gap}|{n}|{covered:.4}|{:+.3}|{:.3}|{:.2}",
            bias / n as f64,
            mae / n as f64,
            t.width_sum / n as f64
        );
    }
}
