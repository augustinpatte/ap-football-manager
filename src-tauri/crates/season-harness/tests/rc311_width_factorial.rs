//! RC31.1 lane B: is pitch width a dominated option in the five-zone engine, and why?
//!
//! RC31 read +0.083 points a match for Narrow and -0.054 for Wide against a Normal side of equal
//! players. That is one opponent at one strength. This study is the factorial the brief asks for:
//! width (Narrow, Normal, Wide) crossed with the opposition's style and with relative strength,
//! seeds paired across the three widths, home and away alternating.
//!
//! Frozen before any run (the thresholds are not tuned against the holdout):
//!
//! * Neutral identity: Normal against Normal at equal strength is the baseline of every row, and the
//!   engine must give the same result for the same seed whether or not the setting is written
//!   explicitly (checked by the Normal row being its own baseline, and by `identity` below).
//! * A sound dial has context-dependent value. A width is *dominated* when its points effect against
//!   Normal has the same sign, and a 95 % interval excluding zero, in every one of the nine
//!   (opposition x strength) cells of one seed set.
//! * Practical effect: 0.05 points a match (about 1.7 points over a 34-match season).
//! * Unavailable measurements are printed as `n/a`, not zero: the five-zone engine has no wide-player
//!   input (a flank is resolved with a "Forward" and a "Defender" snapshot), so "good or poor wide
//!   players" cannot be varied and no wide-progression event exists.
//!
//! `RC311_MATCHES=2000 RC311_SEED=1 cargo test --release -p season-harness --test rc311_width_factorial -- --ignored --nocapture`
//! The iteration seed set is 1, the untouched holdout is 2.

use domain::team::{DefensiveShape, PitchWidth, PlayStyle, TacticsPhaseSettings};
use engine::{EventType, Side};
use ofm_core::game::Game;
use season_harness::env;
use season_harness::match_study::{make_uniform, mean_se, play_fixture, set_formation, two_clubs};

#[derive(Clone, Copy)]
struct Counted {
    points: f64,
    goals_for: f64,
    goals_against: f64,
    shots: f64,
    possession: f64,
    crosses: f64,
}

#[derive(Clone, Copy, PartialEq)]
enum Opposition {
    Neutral,
    Compact,
    Flank,
}

impl Opposition {
    fn name(self) -> &'static str {
        match self {
            Self::Neutral => "neutral",
            Self::Compact => "compact",
            Self::Flank => "wide-attack",
        }
    }
    fn apply(self, game: &mut Game, reference: &str) {
        let Some(team) = game.teams.iter_mut().find(|t| t.id == reference) else {
            return;
        };
        team.play_style = PlayStyle::Balanced;
        team.tactics_phase = TacticsPhaseSettings::default();
        match self {
            Self::Neutral => {}
            Self::Compact => team.tactics_phase.defensive_shape = DefensiveShape::Compact,
            Self::Flank => team.tactics_phase.width = PitchWidth::Wide,
        }
    }
}

fn set_width(game: &mut Game, subject: &str, width: PitchWidth) {
    if let Some(team) = game.teams.iter_mut().find(|t| t.id == subject) {
        team.play_style = PlayStyle::Balanced;
        team.tactics_phase = TacticsPhaseSettings::default();
        team.tactics_phase.width = width;
    }
}

fn play(game: &mut Game, subject: &str, reference: &str, matches: u64, seed: u64) -> Vec<Counted> {
    (0..matches)
        .map(|n| {
            game.seed = seed.wrapping_mul(100_000).wrapping_add(n);
            let subject_home = n.is_multiple_of(2);
            let (home, away) = if subject_home {
                (subject, reference)
            } else {
                (reference, subject)
            };
            let fixture = play_fixture(game, home, away).expect("plays");
            let r = &fixture.report;
            let (mine, theirs, my_side, share) = if subject_home {
                (&r.home_stats, &r.away_stats, Side::Home, r.home_possession)
            } else {
                (
                    &r.away_stats,
                    &r.home_stats,
                    Side::Away,
                    100.0 - r.home_possession,
                )
            };
            let points = match mine.goals.cmp(&theirs.goals) {
                std::cmp::Ordering::Greater => 3.0,
                std::cmp::Ordering::Equal => 1.0,
                std::cmp::Ordering::Less => 0.0,
            };
            let crosses = r
                .events
                .iter()
                .filter(|e| e.event_type == EventType::Cross && e.side == my_side)
                .count() as f64;
            Counted {
                points,
                goals_for: f64::from(mine.goals),
                goals_against: f64::from(theirs.goals),
                shots: f64::from(mine.shots),
                possession: share,
                crosses,
            }
        })
        .collect()
}

fn effect(a: &[Counted], b: &[Counted], read: fn(&Counted) -> f64) -> (f64, f64) {
    let diffs: Vec<f64> = a.iter().zip(b).map(|(x, y)| read(x) - read(y)).collect();
    mean_se(&diffs)
}

#[test]
#[ignore = "RC31.1 measurement study"]
fn width_against_opposition_and_strength() {
    let matches = env::first("RC311_MATCHES", "2000");
    let seed = env::first("RC311_SEED", "1");
    let mut game = env::world("RC311_WORLD", seed)
        .build()
        .expect("world builds");
    let (subject, reference) = two_clubs(&game);
    set_formation(&mut game, &subject, "4-4-2");
    set_formation(&mut game, &reference, "4-4-2");

    println!(
        "RC311_HEADER seed {seed} matches/cell {matches}; columns: effect of the width against Normal, same seeds, home and away alternating (mean +- se)"
    );
    let mut verdicts: Vec<(PitchWidth, Vec<(f64, f64)>)> =
        vec![(PitchWidth::Narrow, vec![]), (PitchWidth::Wide, vec![])];
    for delta in [0i16, 6, -6] {
        for opposition in [Opposition::Neutral, Opposition::Compact, Opposition::Flank] {
            make_uniform(&mut game, &reference, 70);
            make_uniform(&mut game, &subject, (70 + delta) as u8);
            opposition.apply(&mut game, &reference);
            let mut by_width = Vec::new();
            for width in [PitchWidth::Normal, PitchWidth::Narrow, PitchWidth::Wide] {
                set_width(&mut game, &subject, width.clone());
                by_width.push((width, play(&mut game, &subject, &reference, matches, seed)));
            }
            let normal = &by_width[0].1;
            let mean = |rows: &[Counted], read: fn(&Counted) -> f64| {
                rows.iter().map(read).sum::<f64>() / rows.len() as f64
            };
            println!(
                "RC311_BASE strength {:+} opposition {:<11} Normal: pts {:.3} gf {:.3} ga {:.3} shots {:.2} poss {:.1} crosses {:.2}",
                delta,
                opposition.name(),
                mean(normal, |r| r.points),
                mean(normal, |r| r.goals_for),
                mean(normal, |r| r.goals_against),
                mean(normal, |r| r.shots),
                mean(normal, |r| r.possession),
                mean(normal, |r| r.crosses),
            );
            for (width, rows) in &by_width[1..] {
                let (pts, pts_se) = effect(rows, normal, |r| r.points);
                let (gf, _) = effect(rows, normal, |r| r.goals_for);
                let (ga, _) = effect(rows, normal, |r| r.goals_against);
                let (sh, _) = effect(rows, normal, |r| r.shots);
                let (po, _) = effect(rows, normal, |r| r.possession);
                let (cr, _) = effect(rows, normal, |r| r.crosses);
                println!(
                    "RC311_ROW strength {:+} opposition {:<11} {:<6}: pts {:+.3}+-{:.3} gf {:+.3} ga {:+.3} shots {:+.2} poss {:+.2} crosses {:+.2} | wide-progression n/a (no wide-player input)",
                    delta,
                    opposition.name(),
                    format!("{width:?}"),
                    pts,
                    pts_se,
                    gf,
                    ga,
                    sh,
                    po,
                    cr,
                );
                if let Some((_, cells)) = verdicts.iter_mut().find(|(w, _)| w == width) {
                    cells.push((pts, pts_se));
                }
            }
        }
    }
    for (width, cells) in verdicts {
        let always_better = cells.iter().all(|(p, se)| *p - 1.96 * se > 0.0);
        let always_worse = cells.iter().all(|(p, se)| *p + 1.96 * se < 0.0);
        let practical = cells.iter().filter(|(p, _)| p.abs() >= 0.05).count();
        println!(
            "RC311_VERDICT {width:?}: dominant better in all 9 cells {always_better}, dominated in all 9 cells {always_worse}, cells with |effect| >= 0.05 pts: {practical}/9"
        );
    }
}

/// Given the same seed
/// When a side's width is left at its default and when it is set to Normal explicitly
/// Then the match is the same: Normal is the neutral setting and adds nothing to the stream.
#[test]
#[ignore = "RC31.1 measurement study"]
fn explicit_normal_width_is_identical_to_the_default() {
    let seed = env::first("RC311_SEED", "1");
    let mut game = env::world("RC311_WORLD", seed)
        .build()
        .expect("world builds");
    let (subject, reference) = two_clubs(&game);
    make_uniform(&mut game, &reference, 70);
    make_uniform(&mut game, &subject, 70);
    let default_run = play(&mut game, &subject, &reference, 200, seed);
    set_width(&mut game, &subject, PitchWidth::Normal);
    let explicit_run = play(&mut game, &subject, &reference, 200, seed);
    for (a, b) in default_run.iter().zip(&explicit_run) {
        assert_eq!(
            (a.points, a.goals_for, a.goals_against, a.shots, a.crosses),
            (b.points, b.goals_for, b.goals_against, b.shots, b.crosses)
        );
    }
}

fn set_aerial(game: &mut Game, club: &str, aerial: u8) {
    for player in game
        .players
        .iter_mut()
        .filter(|p| p.team_id.as_deref() == Some(club))
    {
        player.attributes.aerial = aerial;
    }
}

/// Two contrasting football scenarios, otherwise equal sides: the subject wins the air (its
/// forwards 80, the opposition's defenders 60) or loses it (the reverse).
///
/// Structural expectation, frozen before the run: a cross is a bet on the aerial duel, so Wide must
/// do better, against Normal, where the subject wins the air than where it loses it, by more than
/// the noise; and a width that were simply ignored or one-way would show the same effect in both.
#[test]
#[ignore = "RC31.1 measurement study"]
fn width_is_a_bet_on_the_air() {
    let matches = env::first("RC311_MATCHES", "2000");
    let seed = env::first("RC311_SEED", "1");
    let mut game = env::world("RC311_WORLD", seed)
        .build()
        .expect("world builds");
    let (subject, reference) = two_clubs(&game);
    set_formation(&mut game, &subject, "4-4-2");
    set_formation(&mut game, &reference, "4-4-2");
    let mut effects = Vec::new();
    for (name, mine, theirs) in [("wins the air", 80u8, 60u8), ("loses the air", 60, 80)] {
        make_uniform(&mut game, &reference, 70);
        make_uniform(&mut game, &subject, 70);
        set_aerial(&mut game, &subject, mine);
        set_aerial(&mut game, &reference, theirs);
        Opposition::Neutral.apply(&mut game, &reference);
        let mut by_width = Vec::new();
        for width in [PitchWidth::Normal, PitchWidth::Narrow, PitchWidth::Wide] {
            set_width(&mut game, &subject, width.clone());
            by_width.push((width, play(&mut game, &subject, &reference, matches, seed)));
        }
        for (width, rows) in &by_width[1..] {
            let (pts, se) = effect(rows, &by_width[0].1, |r| r.points);
            let (gf, _) = effect(rows, &by_width[0].1, |r| r.goals_for);
            let (cr, _) = effect(rows, &by_width[0].1, |r| r.crosses);
            println!(
                "RC311_AIR subject {name:<13} {:<6}: pts {pts:+.3}+-{se:.3} gf {gf:+.3} crosses {cr:+.2}",
                format!("{width:?}")
            );
            if *width == PitchWidth::Wide {
                effects.push((pts, se));
            }
        }
    }
    let (win, lose) = (effects[0], effects[1]);
    let gap = win.0 - lose.0;
    let gap_se = (win.1.powi(2) + lose.1.powi(2)).sqrt();
    println!(
        "RC311_AIR_GAP Wide effect when the subject wins the air minus when it loses it: {gap:+.3} +- {gap_se:.3} ({:.1} se)",
        gap / gap_se
    );
}
