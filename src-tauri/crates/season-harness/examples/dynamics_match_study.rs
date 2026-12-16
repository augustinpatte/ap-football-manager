//! DYNAMICS27 study 1: what a mindset changes in one match, paired on the same fixture, seed and
//! squads (see `docs/validation/squad-dynamics-protocol.md`). Writes one CSV row per fixture,
//! treated side and arm.
//!
//! ```text
//! cargo run --release -p season-harness --example dynamics_match_study -- classic <world> <fixtures>
//! cargo run --release -p season-harness --example dynamics_match_study -- m12 <world> <from> <fixtures>
//! ```

use std::collections::BTreeMap;

use engine::{LiveMatchState, MatchCommand, MatchConfig, MatchReport, Side, TeamData};
use ofm_core::dynamics::influence;
use ofm_core::game::Game;
use ofm_core::live_match_manager::{self, LiveMatchSession, MatchMode};
use ofm_core::spatial_runner;
use season_harness::worlds::WorldSpec;

const CLASSIC_ARMS: [&str; 9] = [
    "neutral", "up", "down", "talk+", "talk-", "leader", "fringe", "tired", "better",
];
const M12_ARMS: [&str; 4] = ["neutral", "up", "down", "talk+"];

fn uniform(arm: &str) -> i8 {
    match arm {
        "up" => 100,
        "down" => -100,
        "talk+" => 50,
        "talk-" => -50,
        _ => 0,
    }
}

/// The highest- and lowest-standing starters of the side.
fn standing_ends(game: &Game, club: &str, starters: &[String]) -> (String, String) {
    let on = game.clock.current_date.date_naive();
    let ranked: Vec<String> = influence::hierarchy(game, club, on)
        .into_iter()
        .map(|s| s.player_id)
        .filter(|id| starters.contains(id))
        .collect();
    (
        ranked.first().cloned().unwrap_or_default(),
        ranked.last().cloned().unwrap_or_default(),
    )
}

fn raise(value: &mut u8) {
    *value = value.saturating_add(8).min(99);
}

/// The treated side's players under `arm`; everyone else neutral.
fn treat(arm: &str, team: &mut TeamData, ends: &(String, String)) {
    for p in &mut team.players {
        p.mindset = uniform(arm);
        match arm {
            "leader" if p.id == ends.0 => p.mindset = 100,
            "fringe" if p.id == ends.1 => p.mindset = 100,
            "tired" => p.condition = p.condition.saturating_sub(25),
            "better" => {
                for v in [
                    &mut p.passing,
                    &mut p.shooting,
                    &mut p.tackling,
                    &mut p.dribbling,
                    &mut p.defending,
                    &mut p.positioning,
                    &mut p.vision,
                    &mut p.decisions,
                    &mut p.composure,
                    &mut p.teamwork,
                ] {
                    raise(v);
                }
            }
            _ => {}
        }
    }
}

fn session(game: &Game, index: usize) -> Result<LiveMatchSession, String> {
    let mut session =
        live_match_manager::create_live_match(game, index, MatchMode::Instant, false)?;
    session.user_side = None;
    Ok(session)
}

/// The fixture's match with `arm` applied to `treated`, everything else as production builds it.
fn classic(game: &Game, index: usize, arm: &str, treated: Side) -> Result<MatchReport, String> {
    let mut session = session(game, index)?;
    let snapshot = session.snapshot();
    let fixture = &game.league.as_ref().ok_or("no league")?.fixtures[index];
    let club = match treated {
        Side::Home => &fixture.home_team_id,
        Side::Away => &fixture.away_team_id,
    };
    let (mut home, mut away) = (snapshot.home_team.clone(), snapshot.away_team.clone());
    let (mut home_bench, mut away_bench) =
        (snapshot.home_bench.clone(), snapshot.away_bench.clone());
    for p in home
        .players
        .iter_mut()
        .chain(&mut away.players)
        .chain(&mut home_bench)
        .chain(&mut away_bench)
    {
        p.mindset = 0;
    }
    let team = match treated {
        Side::Home => &mut home,
        Side::Away => &mut away,
    };
    let starters: Vec<String> = team.players.iter().map(|p| p.id.clone()).collect();
    treat(arm, team, &standing_ends(game, club, &starters));
    let bench = match treated {
        Side::Home => &mut home_bench,
        Side::Away => &mut away_bench,
    };
    for p in bench {
        p.mindset = uniform(arm);
    }
    let mut state = LiveMatchState::new(
        home,
        away,
        MatchConfig::default(),
        home_bench,
        away_bench,
        false,
    );
    for (side, pieces) in [
        (Side::Home, &snapshot.home_set_pieces),
        (Side::Away, &snapshot.away_set_pieces),
    ] {
        let mut commands = Vec::new();
        if let Some(id) = &pieces.captain {
            commands.push(MatchCommand::SetCaptain {
                side,
                player_id: id.clone(),
            });
        }
        if let Some(id) = &pieces.penalty_taker {
            commands.push(MatchCommand::SetPenaltyTaker {
                side,
                player_id: id.clone(),
            });
        }
        if let Some(id) = &pieces.free_kick_taker {
            commands.push(MatchCommand::SetFreeKickTaker {
                side,
                player_id: id.clone(),
            });
        }
        if let Some(id) = &pieces.corner_taker {
            commands.push(MatchCommand::SetCornerTaker {
                side,
                player_id: id.clone(),
            });
        }
        for command in commands {
            state.apply_command(command)?;
        }
    }
    session.match_state = state;
    session.run_to_completion();
    Ok(session.match_state.into_report())
}

struct Row {
    treated_goals: u8,
    other_goals: u8,
    treated_shots: u16,
    other_shots: u16,
    cards: u16,
}

fn row_of(report: &MatchReport, treated: Side) -> Row {
    let (mine, other) = match treated {
        Side::Home => (&report.home_stats, &report.away_stats),
        Side::Away => (&report.away_stats, &report.home_stats),
    };
    let (mg, og) = match treated {
        Side::Home => (report.home_goals, report.away_goals),
        Side::Away => (report.away_goals, report.home_goals),
    };
    Row {
        treated_goals: mg,
        other_goals: og,
        treated_shots: mine.shots,
        other_shots: other.shots,
        cards: u16::from(mine.yellow_cards) + u16::from(mine.red_cards),
    }
}

fn print(fixture: &str, treated: Side, arm: &str, gap: i32, r: &Row) {
    println!(
        "{fixture},{},{arm},{gap},{},{},{},{},{}",
        if treated == Side::Home {
            "home"
        } else {
            "away"
        },
        r.treated_goals,
        r.other_goals,
        r.treated_shots,
        r.other_shots,
        r.cards
    );
}

/// The treated side's mean starting rating minus the other's: strength gap in rating points.
fn gap(game: &Game, index: usize, treated: Side) -> Result<i32, String> {
    let snapshot = session(game, index)?.snapshot();
    let mean = |team: &TeamData| {
        team.players.iter().map(|p| i32::from(p.ovr)).sum::<i32>()
            / team.players.len().max(1) as i32
    };
    let (h, a) = (mean(&snapshot.home_team), mean(&snapshot.away_team));
    Ok(if treated == Side::Home { h - a } else { a - h })
}

fn m12(game: &Game, index: usize) -> Result<(), String> {
    let adapted = live_match_manager::adapt_spatial_fixture(game, index)?;
    let fixture = game.league.as_ref().ok_or("no league")?.fixtures[index]
        .id
        .clone();
    let play = |input: &ofm_core::spatial_adapter::AdaptedMatch| -> Result<_, String> {
        spatial_runner::simulate(input).map_err(|e| e.to_string())
    };
    let neutral_input = {
        let mut a = adapted.clone();
        for p in a
            .input
            .home
            .players
            .iter_mut()
            .chain(&mut a.input.away.players)
        {
            p.condition.mindset = 0;
        }
        a
    };
    let neutral = play(&neutral_input)?.result;
    for treated in [Side::Home, Side::Away] {
        let gap = gap(game, index, treated)?;
        for arm in M12_ARMS {
            let result = if arm == "neutral" {
                neutral.clone()
            } else {
                let mut a = neutral_input.clone();
                let team = if treated == Side::Home {
                    &mut a.input.home
                } else {
                    &mut a.input.away
                };
                for p in &mut team.players {
                    p.condition.mindset = uniform(arm);
                }
                play(&a)?.result
            };
            let (mine, other) = match treated {
                Side::Home => (&result.home_stats, &result.away_stats),
                Side::Away => (&result.away_stats, &result.home_stats),
            };
            let (mg, og) = match treated {
                Side::Home => (result.score.home, result.score.away),
                Side::Away => (result.score.away, result.score.home),
            };
            print(
                &fixture,
                treated,
                arm,
                gap,
                &Row {
                    treated_goals: mg,
                    other_goals: og,
                    treated_shots: mine.shots,
                    other_shots: other.shots,
                    cards: u16::from(mine.yellow_cards) + u16::from(mine.red_cards),
                },
            );
        }
    }
    Ok(())
}

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().collect();
    let number = |i: usize, d: usize| args.get(i).and_then(|a| a.parse().ok()).unwrap_or(d);
    let engine = args.get(1).map_or("classic", String::as_str);
    let world = number(2, 1) as u64;
    let mut game = WorldSpec::gate(world).build()?;
    // Every club competition's fixtures, each played as the competition in the live slot.
    let mut every: Vec<(usize, usize)> = Vec::new();
    for (c, competition) in game.competitions.iter().enumerate() {
        for (f, fixture) in competition.fixtures.iter().enumerate() {
            if fixture.is_competitive()
                && fixture.status == domain::league::FixtureStatus::Scheduled
                && !fixture.home_team_id.is_empty()
            {
                every.push((c, f));
            }
        }
    }
    let count = every.len();
    println!("fixture,side,arm,gap,goals,against,shots,shots_against,cards");
    if engine == "m12" {
        let (from, n) = (number(3, 0), number(4, 10));
        for &(competition, index) in every.iter().skip(from).take(n.min(count)) {
            game.league = Some(game.competitions[competition].clone());
            // A side the day cannot field is left out rather than stopping the study.
            if let Err(error) = m12(&game, index) {
                eprintln!("skipped {index}: {error}");
            }
        }
        return Ok(());
    }
    let n = number(3, 500);
    let mut mismatches = 0;
    let mut checked = BTreeMap::new();
    for &(competition, index) in every.iter().take(n.min(count)) {
        game.league = Some(game.competitions[competition].clone());
        let fixture = game.league.as_ref().ok_or("no league")?.fixtures[index]
            .id
            .clone();
        if session(&game, index).is_err() {
            eprintln!("skipped {index}");
            continue;
        }
        // Criterion 1: the production session, mindsets cleared, is the neutral arm.
        let mut production = session(&game, index)?;
        let zero = |team: &TeamData, bench: &[engine::PlayerData]| {
            team.players
                .iter()
                .chain(bench)
                .map(|p| (p.id.clone(), 0))
                .collect::<std::collections::HashMap<_, _>>()
        };
        let snap = production.snapshot();
        production
            .match_state
            .set_mindsets(Side::Home, &zero(&snap.home_team, &snap.home_bench));
        production
            .match_state
            .set_mindsets(Side::Away, &zero(&snap.away_team, &snap.away_bench));
        production.run_to_completion();
        let production = production.match_state.into_report();
        let neutral = classic(&game, index, "neutral", Side::Home)?;
        if serde_json::to_value(&production).ok() != serde_json::to_value(&neutral).ok() {
            mismatches += 1;
        }
        checked.insert(index, ());
        for treated in [Side::Home, Side::Away] {
            let gap = gap(&game, index, treated)?;
            for arm in CLASSIC_ARMS {
                let report = classic(&game, index, arm, treated)?;
                print(&fixture, treated, arm, gap, &row_of(&report, treated));
            }
        }
    }
    eprintln!(
        "neutral identity: {} fixtures, {mismatches} mismatches",
        checked.len()
    );
    Ok(())
}
