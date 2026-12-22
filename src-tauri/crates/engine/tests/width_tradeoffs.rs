//! RC32 B: what pitch width is worth, in both five-zone paths (batch and live).
//!
//! Width chooses the *route* a side takes once it has beaten its man in the attacking third: round
//! the outside and a cross, or inside through the middle of the block. This file holds the fast
//! structural scenarios (run in the normal suite) and the frozen factorial study (`--ignored`).
//!
//! Criteria, frozen on the RC31.2 engine before any change was made to it:
//!
//! * Calibration (non-inferiority against the RC31.2 baseline, equal neutral sides rated 70): goals a
//!   match within 3 %, shots within 4 %, home advantage within 0.04 points, the points of a side six
//!   better or six worse within 0.05. The baseline numbers are in the RC32 report.
//! * A choice, not a dominated dial: Wide beats Normal by at least 0.05 points a match, 95 % interval
//!   above zero, for a side strong in the air and on the wing against a compact block; Narrow does so
//!   for a side strong through the middle against a stretched one. Read as the mean of the three
//!   strength cells (level, six better, six worse), on each path separately; the cells are printed.
//! * No universal dial: over the nine (shape x strength) cells of level-profile sides, neither Wide
//!   nor Narrow has the same sign in more than seven, and no width is best in more than two thirds of
//!   all 27 cells.
//! * Development seeds are set 1; set 2 is the holdout and is read once, after the rules are final.
//!
//! `WIDTH_MATCHES=20000 WIDTH_SEED=1 cargo test --release -p engine --test width_tradeoffs -- --ignored --nocapture`

use engine::{
    DefensiveShape, EventType, LiveMatchState, MatchConfig, MatchReport, PlayStyle, PlayerData,
    PlayerRole, Position, Side, TacticsConfig, TacticsPitchWidth, TeamData, simulate_with_rng,
};
use rand::SeedableRng;
use rand::rngs::StdRng;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Path {
    Batch,
    Live,
}

/// What a side is good at, at the same mean over the attributes the routes read.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Profile {
    Level,
    /// Delivers from the flank and wins the ball in the air; ordinary between the lines.
    WingAndAir,
    /// Plays through the middle; poor in the air and at delivering.
    Central,
}

fn player(id: String, position: Position, level: u8) -> PlayerData {
    PlayerData {
        name: id.clone(),
        id,
        position,
        ovr: level,
        condition: 100,
        fitness: 75,
        pace: level,
        stamina: level,
        strength: level,
        agility: level,
        passing: level,
        shooting: level,
        tackling: level,
        dribbling: level,
        defending: level,
        positioning: level,
        vision: level,
        decisions: level,
        composure: level,
        aggression: 50,
        teamwork: level,
        leadership: level,
        handling: level,
        reflexes: level,
        aerial: level,
        traits: vec![],
        role: PlayerRole::Standard,
        mindset: 0,
    }
}

/// A 4-3-3 rated `level` throughout, with its three forwards shaped by `profile`.
fn side(id: &str, level: u8, profile: Profile, tactics: TacticsConfig) -> TeamData {
    let groups = [
        (Position::Goalkeeper, 1),
        (Position::Defender, 4),
        (Position::Midfielder, 3),
        (Position::Forward, 3),
    ];
    let mut players = Vec::new();
    for (position, count) in groups {
        for n in 0..count {
            let mut p = player(format!("{id}-{position:?}-{n}"), position, level);
            if position == Position::Forward {
                match profile {
                    Profile::Level => {}
                    Profile::WingAndAir => {
                        p.aerial += 12;
                        p.passing += 12;
                        p.vision -= 12;
                        p.decisions -= 6;
                    }
                    Profile::Central => {
                        p.aerial -= 12;
                        p.passing -= 12;
                        p.vision += 12;
                        p.decisions += 6;
                    }
                }
            }
            players.push(p);
        }
    }
    TeamData {
        id: id.to_string(),
        name: id.to_string(),
        formation: "4-3-3".to_string(),
        play_style: PlayStyle::Balanced,
        tactics,
        players,
    }
}

fn with_width(width: TacticsPitchWidth) -> TacticsConfig {
    TacticsConfig {
        width,
        ..TacticsConfig::default()
    }
}

fn with_shape(defensive_shape: DefensiveShape) -> TacticsConfig {
    TacticsConfig {
        defensive_shape,
        ..TacticsConfig::default()
    }
}

fn play(path: Path, home: &TeamData, away: &TeamData, seed: u64) -> MatchReport {
    let mut rng = StdRng::seed_from_u64(seed);
    let config = MatchConfig::default();
    match path {
        Path::Batch => simulate_with_rng(home, away, &config, &mut rng),
        Path::Live => {
            let mut state =
                LiveMatchState::new(home.clone(), away.clone(), config, vec![], vec![], false);
            while !state.is_finished() {
                state.step_minute(&mut rng);
            }
            state.into_report()
        }
    }
}

/// One side of one match, in numbers.
#[derive(Clone, Copy, Default)]
struct Line {
    points: f64,
    goals_for: f64,
    goals_against: f64,
    shots: f64,
    shots_against: f64,
    crosses: f64,
    /// Beaten men who went inside instead of crossing.
    inside: f64,
}

fn line(report: &MatchReport, side: Side) -> Line {
    let (mine, theirs) = match side {
        Side::Home => (&report.home_stats, &report.away_stats),
        Side::Away => (&report.away_stats, &report.home_stats),
    };
    let count = |kind: EventType| {
        report
            .events
            .iter()
            .filter(|e| e.event_type == kind && e.side == side)
            .count() as f64
    };
    let crosses = count(EventType::Cross);
    Line {
        points: match mine.goals.cmp(&theirs.goals) {
            std::cmp::Ordering::Greater => 3.0,
            std::cmp::Ordering::Equal => 1.0,
            std::cmp::Ordering::Less => 0.0,
        },
        goals_for: f64::from(mine.goals),
        goals_against: f64::from(theirs.goals),
        shots: f64::from(mine.shots),
        shots_against: f64::from(theirs.shots),
        crosses,
        inside: count(EventType::Dribble) - crosses,
    }
}

/// `subject` against `reference` over `matches` seeds, home and away alternating, on every core.
fn series(
    path: Path,
    subject: &TeamData,
    reference: &TeamData,
    matches: u64,
    set: u64,
) -> Vec<Line> {
    let threads = 8u64;
    let chunk = matches.div_ceil(threads);
    std::thread::scope(|scope| {
        let handles: Vec<_> = (0..threads)
            .map(|t| {
                scope.spawn(move || {
                    (t * chunk..((t + 1) * chunk).min(matches))
                        .map(|n| {
                            let seed = set * 10_000_000 + n;
                            if n % 2 == 0 {
                                line(&play(path, subject, reference, seed), Side::Home)
                            } else {
                                line(&play(path, reference, subject, seed), Side::Away)
                            }
                        })
                        .collect::<Vec<_>>()
                })
            })
            .collect();
        handles
            .into_iter()
            .flat_map(|h| h.join().expect("study thread"))
            .collect()
    })
}

fn mean_se(values: impl Iterator<Item = f64>) -> (f64, f64) {
    let v: Vec<f64> = values.collect();
    let n = v.len() as f64;
    let mean = v.iter().sum::<f64>() / n;
    let var = v.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / (n - 1.0);
    (mean, (var / n).sqrt())
}

fn env(name: &str, default: u64) -> u64 {
    std::env::var(name)
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(default)
}

fn effect(a: &[Line], b: &[Line], read: fn(&Line) -> f64) -> (f64, f64) {
    mean_se(a.iter().zip(b).map(|(x, y)| read(x) - read(y)))
}

#[test]
#[ignore = "measurement study: run in release"]
fn width_factorial() {
    let matches = env("WIDTH_MATCHES", 20_000);
    let set = env("WIDTH_SEED", 1);
    println!(
        "WIDTH_HEADER matches {matches} seed-set {set}; effects are against Normal, same seeds"
    );
    for path in [Path::Batch, Path::Live] {
        // Calibration: two neutral sides, and a side six better or worse.
        for delta in [0i16, 6, -6] {
            let own = side(
                "s",
                (70 + delta) as u8,
                Profile::Level,
                TacticsConfig::default(),
            );
            let other = side("r", 70, Profile::Level, TacticsConfig::default());
            let rows = series(path, &own, &other, matches * 2, set);
            let home = mean_se(rows.iter().map(|r| r.points));
            let goals = mean_se(rows.iter().map(|r| r.goals_for + r.goals_against));
            let shots = mean_se(rows.iter().map(|r| r.shots + r.shots_against));
            let crosses = mean_se(rows.iter().map(|r| r.crosses));
            let at_home = mean_se(
                rows.iter()
                    .enumerate()
                    // `series` returns its rows in seed order, and even seeds are home matches.
                    .filter(|(i, _)| i.is_multiple_of(2))
                    .map(|(_, r)| r.points),
            );
            println!(
                "WIDTH_CAL {path:?} strength {delta:+}: goals {:.3}+-{:.3} shots {:.2} points {:.3}+-{:.3} home-points {:.3} crosses {:.2}",
                goals.0, goals.1, shots.0, home.0, home.1, at_home.0, crosses.0
            );
        }
        for profile in [Profile::Level, Profile::WingAndAir, Profile::Central] {
            for shape in [
                DefensiveShape::Compact,
                DefensiveShape::Normal,
                DefensiveShape::Stretched,
            ] {
                for delta in [0i16, 6, -6] {
                    let level = (70 + delta) as u8;
                    let other = side("r", 70, Profile::Level, with_shape(shape));
                    let run = |width| {
                        series(
                            path,
                            &side("s", level, profile, with_width(width)),
                            &other,
                            matches,
                            set,
                        )
                    };
                    let normal = run(TacticsPitchWidth::Normal);
                    for width in [TacticsPitchWidth::Narrow, TacticsPitchWidth::Wide] {
                        let rows = run(width);
                        let (pts, se) = effect(&rows, &normal, |r| r.points);
                        let (gf, gf_se) = effect(&rows, &normal, |r| r.goals_for);
                        let (ga, _) = effect(&rows, &normal, |r| r.goals_against);
                        let (sh, _) = effect(&rows, &normal, |r| r.shots);
                        let (cr, _) = effect(&rows, &normal, |r| r.crosses);
                        let (ins, _) = effect(&rows, &normal, |r| r.inside);
                        println!(
                            "WIDTH_ROW {path:?} {profile:?} vs {shape:?} strength {delta:+} {width:?}: pts {pts:+.3}+-{se:.3} gf {gf:+.3}+-{gf_se:.3} ga {ga:+.3} shots {sh:+.2} crosses {cr:+.2} inside {ins:+.2}"
                        );
                    }
                }
            }
        }
    }
}

/// How many of `team`'s own crosses and of the men it sent inside there were over `matches` seeds.
fn routes(path: Path, width: TacticsPitchWidth, role: PlayerRole, matches: u64) -> (f64, f64) {
    let mut subject = side("s", 70, Profile::Level, with_width(width));
    for p in &mut subject.players {
        if p.position == Position::Forward {
            p.role = role;
        }
    }
    let other = side("r", 70, Profile::Level, TacticsConfig::default());
    let rows = series(path, &subject, &other, matches, 3);
    (
        rows.iter().map(|r| r.crosses).sum(),
        rows.iter().map(|r| r.inside).sum(),
    )
}

/// Given the same two sides on both match paths,
/// when one plays wide, normally and narrow,
/// then it crosses in that order and goes inside in the opposite one.
#[test]
fn width_moves_the_ball_between_the_flank_and_the_middle_on_both_paths() {
    for path in [Path::Batch, Path::Live] {
        let at = |w| routes(path, w, PlayerRole::Standard, 200);
        let wide = at(TacticsPitchWidth::Wide);
        let normal = at(TacticsPitchWidth::Normal);
        let narrow = at(TacticsPitchWidth::Narrow);
        assert!(wide.0 > normal.0 && normal.0 > narrow.0, "{path:?} crosses");
        assert!(wide.1 < normal.1 && normal.1 < narrow.1, "{path:?} inside");
        assert!(wide.1 > 0.0 && narrow.0 > 0.0, "{path:?} keeps both routes");
    }
}

/// Given forwards told to hold the touchline or to come inside,
/// when the side's width is the same,
/// then the first cross more and the second go inside more, on both match paths.
#[test]
fn a_forwards_role_leans_on_the_route_on_both_paths() {
    for path in [Path::Batch, Path::Live] {
        let at = |role| {
            let (crosses, inside) = routes(path, TacticsPitchWidth::Normal, role, 200);
            crosses / (crosses + inside)
        };
        let (wide, cutting_in) = (at(PlayerRole::WideForward), at(PlayerRole::InsideForward));
        assert!(wide > cutting_in + 0.05, "{path:?}: {wide} {cutting_in}");
    }
}

/// Given a side that never touched its width and one that chose Normal,
/// when both play the same seeds,
/// then every event of the match is the same, on both match paths.
#[test]
fn choosing_normal_width_is_the_default() {
    let other = side("r", 70, Profile::Level, with_shape(DefensiveShape::Compact));
    let untouched = side("s", 70, Profile::Level, TacticsConfig::default());
    let normal = side(
        "s",
        70,
        Profile::Level,
        with_width(TacticsPitchWidth::Normal),
    );
    for path in [Path::Batch, Path::Live] {
        for seed in 0..10 {
            let read = |s: &TeamData| {
                serde_json::to_value(play(path, s, &other, seed)).expect("a report serializes")
            };
            assert_eq!(read(&untouched), read(&normal), "{path:?} seed {seed}");
        }
    }
}

/// Shots taken for each time a side went the given way, over `matches` seeds against a block of the
/// given shape: a cross is followed by a shot at once when it is won; a man sent inside leaves the
/// ball in the box, and the shot is the side's next event.
fn shots_per_try(path: Path, route: EventType, shape: DefensiveShape, matches: u64) -> f64 {
    let subject = side("s", 70, Profile::Level, TacticsConfig::default());
    let other = side("r", 70, Profile::Level, with_shape(shape));
    let is_shot = |kind: EventType| {
        matches!(
            kind,
            EventType::Goal
                | EventType::ShotOnTarget
                | EventType::ShotSaved
                | EventType::ShotOffTarget
                | EventType::ShotBlocked
        )
    };
    let (mut tries, mut shots) = (0u32, 0u32);
    for seed in 0..matches {
        let events = play(path, &subject, &other, seed).events;
        for (index, event) in events.iter().enumerate() {
            let own = |i: usize| events.get(i).filter(|e| e.side == Side::Home);
            // A beaten man who did not cross went inside.
            let crossed = own(index + 1).is_some_and(|e| e.event_type == EventType::Cross);
            if event.side != Side::Home
                || event.event_type != route
                || (route == EventType::Dribble && crossed)
            {
                continue;
            }
            tries += 1;
            shots += u32::from(own(index + 1).is_some_and(|e| is_shot(e.event_type.clone())));
        }
    }
    f64::from(shots) / f64::from(tries)
}

/// Given one attacking side against blocks of each shape,
/// when it crosses and when it goes inside,
/// then a compact block gives up the flank and a stretched one its middle, on both match paths:
///   the shape read is the defending side's.
#[test]
fn the_defenders_shape_decides_which_route_pays_on_both_paths() {
    for path in [Path::Batch, Path::Live] {
        let at = |route, shape| shots_per_try(path, route, shape, 600);
        let (compact, stretched) = (DefensiveShape::Compact, DefensiveShape::Stretched);
        let cross = (
            at(EventType::Cross, compact),
            at(EventType::Cross, stretched),
        );
        let inside = (
            at(EventType::Dribble, compact),
            at(EventType::Dribble, stretched),
        );
        println!("{path:?} shots a try: cross {cross:?} inside {inside:?}");
        assert!(cross.0 > cross.1, "{path:?} cross {cross:?}");
        assert!(inside.0 < inside.1, "{path:?} inside {inside:?}");
    }
}

/// Given a cross that is won,
/// when the shot follows it at once,
/// then it is a forward's: the man the cross was aimed at, never the one who delivered it unless
///   he is a forward himself.
#[test]
fn the_shot_after_a_cross_is_a_forwards_on_both_paths() {
    let subject = side(
        "s",
        74,
        Profile::WingAndAir,
        with_width(TacticsPitchWidth::Wide),
    );
    let other = side("r", 70, Profile::Level, with_shape(DefensiveShape::Compact));
    for path in [Path::Batch, Path::Live] {
        let mut shots = 0;
        for seed in 0..60 {
            let events = play(path, &subject, &other, seed).events;
            for pair in events.windows(2) {
                if pair[0].event_type == EventType::Cross
                    && pair[1].side == pair[0].side
                    && pair[1].event_type != EventType::Clearance
                {
                    let shooter = pair[1].player_id.as_deref().unwrap_or_default();
                    assert!(
                        shooter.contains("Forward"),
                        "{path:?} seed {seed}: {shooter}"
                    );
                    shots += 1;
                }
            }
        }
        assert!(shots > 50, "{path:?}: only {shots} shots followed a cross");
    }
}

/// Given sides that cross, go inside and shoot,
/// when a match ends,
/// then its statistics count every goal of its events once, and no more goals than shots on target.
#[test]
fn every_goal_and_shot_from_a_route_is_counted_once() {
    let subject = side(
        "s",
        74,
        Profile::WingAndAir,
        with_width(TacticsPitchWidth::Wide),
    );
    let other = side("r", 70, Profile::Level, with_shape(DefensiveShape::Compact));
    for path in [Path::Batch, Path::Live] {
        for seed in 0..60 {
            let report = play(path, &subject, &other, seed);
            for (side, stats) in [
                (Side::Home, &report.home_stats),
                (Side::Away, &report.away_stats),
            ] {
                let goals = report
                    .events
                    .iter()
                    .filter(|e| {
                        e.side == side
                            && matches!(e.event_type, EventType::Goal | EventType::PenaltyGoal)
                    })
                    .count();
                assert_eq!(
                    goals,
                    usize::from(stats.goals),
                    "{path:?} {side:?} seed {seed}"
                );
                assert!(stats.shots_on_target <= stats.shots);
                assert!(u16::from(stats.goals) <= stats.shots_on_target);
            }
        }
    }
}

/// Which defensive shape answers which width: what the AI's reply to a wide or a narrow opponent is
/// worth, a match, against leaving the shape alone.
#[test]
#[ignore = "measurement study: run in release"]
fn shape_answers() {
    let matches = env("WIDTH_MATCHES", 20_000);
    let set = env("WIDTH_SEED", 1);
    for path in [Path::Batch, Path::Live] {
        for width in [TacticsPitchWidth::Wide, TacticsPitchWidth::Narrow] {
            let other = side("r", 70, Profile::Level, with_width(width));
            let run = |shape| {
                let own = side("s", 70, Profile::Level, with_shape(shape));
                series(path, &own, &other, matches, set)
            };
            let normal = run(DefensiveShape::Normal);
            for shape in [DefensiveShape::Compact, DefensiveShape::Stretched] {
                let (pts, se) = effect(&run(shape), &normal, |r| r.points);
                println!("WIDTH_ANSWER {path:?} against {width:?}: {shape:?} {pts:+.3}+-{se:.3}");
            }
        }
    }
}
