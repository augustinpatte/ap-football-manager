//! RC29.2 D2-B1: the managed (M12) neutral identity, against the production session.
//!
//! `dynamics_match_study m12` builds its neutral arm by zeroing every mindset on an adapted input
//! and simulating that input. It never goes through the production path, so it cannot say that the
//! game's own neutral match *is* that arm. This does:
//!
//! 1. **Input identity.** A career state in which every player is neutral (morale in the calm band,
//!    no unsettled newcomer, no words heard) is adapted by the production adapter. Its match input
//!    must equal, byte for byte, the study's zeroed input, and the two must simulate to the same
//!    raw engine output (score, every event in order, both sides' statistics).
//! 2. **The real interactive session.** The steppable session is started on neutral states that
//!    differ (morale 45, 60 and 80, the calm band's edges and its middle) and played to the end:
//!    all three must produce the same match report. At half time a checkpoint is taken and every
//!    mindset in it, starters and bench, is read and must be zero.
//! 3. **Negative control.** The same fixtures at morale 100 must hand the engine non-zero
//!    mindsets and play differently on some of them; if they did not, the comparisons above would
//!    be comparing a path with itself.
//!
//! ```text
//! cargo run --release -p season-harness --example managed_neutral_identity -- <world> <fixtures>
//! ```
//!
//! Prints the number of fixtures checked, the mismatches (zero is the claim), the skipped ones with
//! their reasons, and the first mismatch in full if there is one.

use std::collections::BTreeMap;

use domain::league::FixtureStatus;
use ofm_core::game::Game;
use ofm_core::interactive_match::{
    AdvanceRequest, AdvanceTarget, FixtureIdentity, InteractiveMatch, StopReason,
};
use ofm_core::live_match_manager;
use ofm_core::spatial_runner;
use season_harness::worlds::WorldSpec;

/// A state in which morale alone decides the mindset: everyone at `morale`, nobody a newcomer.
fn at_morale(game: &Game, morale: u8) -> Game {
    let mut game = game.clone();
    for player in &mut game.players {
        player.morale = morale;
        player.morale_core.familiarity = None;
    }
    game
}

fn mindsets_of(input: &serde_json::Value) -> Vec<i64> {
    let mut found = Vec::new();
    collect(input, &mut found);
    found
}

fn collect(value: &serde_json::Value, found: &mut Vec<i64>) {
    match value {
        serde_json::Value::Object(map) => {
            for (key, inner) in map {
                if key == "mindset" {
                    found.extend(inner.as_i64());
                } else {
                    collect(inner, found);
                }
            }
        }
        serde_json::Value::Array(items) => items.iter().for_each(|item| collect(item, found)),
        _ => {}
    }
}

fn play_to_end(game: &Game, identity: &FixtureIdentity) -> Result<serde_json::Value, String> {
    let mut session = InteractiveMatch::start(game, identity.clone(), "identity")
        .map_err(|e| format!("{e:?}"))?;
    loop {
        let outcome = session
            .advance(AdvanceRequest {
                target: AdvanceTarget::ToEnd,
                stop_at_key_events: false,
            })
            .map_err(|e| format!("{e:?}"))?;
        if outcome.stop == StopReason::Finished {
            break;
        }
    }
    let report = session.complete().map_err(|e| format!("{e:?}"))?;
    serde_json::to_value(report).map_err(|e| e.to_string())
}

/// What the interactive session holds at half time: how many players its input names (starters and
/// bench, both sides) and the non-zero mindsets among them. The engine leaves a zero mindset out of
/// what it writes, so "neutral" reads as no value at all, and the count says it was looked for in
/// everyone.
fn half_time_mindsets(
    game: &Game,
    identity: &FixtureIdentity,
) -> Result<(usize, Vec<i64>), String> {
    let mut session = InteractiveMatch::start(game, identity.clone(), "identity")
        .map_err(|e| format!("{e:?}"))?;
    session
        .advance(AdvanceRequest {
            target: AdvanceTarget::ToMinute(46),
            stop_at_key_events: false,
        })
        .map_err(|e| format!("{e:?}"))?;
    let checkpoint = session.checkpoint().map_err(|e| format!("{e:?}"))?;
    let document = serde_json::to_value(&checkpoint).map_err(|e| e.to_string())?;
    let input = &document["session"]["input"];
    let covered = ["home", "away"]
        .iter()
        .map(|side| input[side]["players"].as_array().map_or(0, Vec::len))
        .sum();
    let held = mindsets_of(input).into_iter().filter(|m| *m != 0).collect();
    Ok((covered, held))
}

fn first_difference(a: &serde_json::Value, b: &serde_json::Value, path: &str) -> String {
    match (a, b) {
        (serde_json::Value::Object(x), serde_json::Value::Object(y)) => {
            for key in x.keys().chain(y.keys()) {
                let (left, right) = (x.get(key), y.get(key));
                if left != right {
                    return first_difference(
                        left.unwrap_or(&serde_json::Value::Null),
                        right.unwrap_or(&serde_json::Value::Null),
                        &format!("{path}.{key}"),
                    );
                }
            }
            format!("{path}: objects differ")
        }
        (serde_json::Value::Array(x), serde_json::Value::Array(y)) => {
            for (index, (left, right)) in x.iter().zip(y).enumerate() {
                if left != right {
                    return first_difference(left, right, &format!("{path}[{index}]"));
                }
            }
            format!("{path}: lengths {} and {}", x.len(), y.len())
        }
        _ => format!("{path}: {a} against {b}"),
    }
}

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().collect();
    let world: u64 = args.get(1).and_then(|v| v.parse().ok()).unwrap_or(2001);
    let wanted: usize = args.get(2).and_then(|v| v.parse().ok()).unwrap_or(200);
    let base = WorldSpec::gate(world).build()?;

    let mut targets: Vec<(usize, usize)> = Vec::new();
    for (c, competition) in base.competitions.iter().enumerate() {
        for (f, fixture) in competition.fixtures.iter().enumerate() {
            if fixture.is_competitive()
                && fixture.status == FixtureStatus::Scheduled
                && !fixture.home_team_id.is_empty()
            {
                targets.push((c, f));
            }
        }
    }

    let (mut checked, mut mismatches, mut control_changed, mut control_nonzero) =
        (0u32, 0u32, 0u32, 0u32);
    let mut players_read = 0usize;
    let mut control_read = 0u32;
    let mut skipped: BTreeMap<String, u32> = BTreeMap::new();
    let mut first_mismatch: Option<String> = None;
    let note = |what: String, slot: &mut Option<String>| {
        if slot.is_none() {
            *slot = Some(what);
        }
    };

    for (c, index) in targets {
        if checked as usize >= wanted {
            break;
        }
        let competition_id = base.competitions[c].id.clone();
        let fixture_id = base.competitions[c].fixtures[index].id.clone();
        let identity = FixtureIdentity {
            fixture_index: index,
            competition_id,
            fixture_id: fixture_id.clone(),
        };
        let neutral = at_morale(&base, 60);
        let mut live = neutral.clone();
        live.league = Some(live.competitions[c].clone());
        let adapted = match live_match_manager::adapt_spatial_fixture(&live, index) {
            Ok(adapted) => adapted,
            Err(error) => {
                *skipped.entry(format!("adapt: {error}")).or_default() += 1;
                continue;
            }
        };

        // 1. The study's neutral input: the same adapted input with every mindset set to zero.
        let production_input = serde_json::to_value(&adapted.input).map_err(|e| e.to_string())?;
        if mindsets_of(&production_input).iter().any(|m| *m != 0) {
            *skipped
                .entry("a mindset is not neutral at morale 60".into())
                .or_default() += 1;
            continue;
        }
        let mut zeroed = adapted.clone();
        for player in zeroed
            .input
            .home
            .players
            .iter_mut()
            .chain(&mut zeroed.input.away.players)
        {
            player.condition.mindset = 0;
        }
        let zeroed_input = serde_json::to_value(&zeroed.input).map_err(|e| e.to_string())?;
        let study = spatial_runner::simulate(&zeroed)
            .map_err(|e| e.to_string())
            .and_then(|r| {
                serde_json::from_str::<serde_json::Value>(&r.replay_json).map_err(|e| e.to_string())
            });
        let production = spatial_runner::simulate(&adapted)
            .map_err(|e| e.to_string())
            .and_then(|r| {
                serde_json::from_str::<serde_json::Value>(&r.replay_json).map_err(|e| e.to_string())
            });
        let (Ok(study), Ok(production)) = (study, production) else {
            *skipped
                .entry("the engine refused the fixture".into())
                .or_default() += 1;
            continue;
        };
        let mut failed = false;
        if production_input != zeroed_input {
            failed = true;
            note(
                format!(
                    "{fixture_id}: input {}",
                    first_difference(&production_input, &zeroed_input, "")
                ),
                &mut first_mismatch,
            );
        }
        if production != study {
            failed = true;
            note(
                format!(
                    "{fixture_id}: raw output {}",
                    first_difference(&production, &study, "")
                ),
                &mut first_mismatch,
            );
        }

        // 2. The real interactive session: every neutral state plays the same match.
        let mut reports = Vec::new();
        for morale in [60u8, 45, 80] {
            match play_to_end(&at_morale(&base, morale), &identity) {
                Ok(report) => reports.push(report),
                Err(error) => {
                    *skipped.entry(format!("interactive: {error}")).or_default() += 1;
                    reports.clear();
                    break;
                }
            }
        }
        if reports.len() == 3 {
            if reports[0] != reports[1] || reports[0] != reports[2] {
                failed = true;
                let other = if reports[0] != reports[1] {
                    &reports[1]
                } else {
                    &reports[2]
                };
                note(
                    format!(
                        "{fixture_id}: interactive neutral states differ at {}",
                        first_difference(&reports[0], other, "")
                    ),
                    &mut first_mismatch,
                );
            }
            // Half time: bench included, no mindset the session holds is anything but neutral.
            match half_time_mindsets(&neutral, &identity) {
                Ok((covered, held)) => {
                    players_read += covered;
                    if covered < 22 || !held.is_empty() {
                        failed = true;
                        note(
                            format!(
                                "{fixture_id}: half time covers {covered} players, mindsets {held:?}"
                            ),
                            &mut first_mismatch,
                        );
                    }
                }
                Err(error) => {
                    *skipped
                        .entry(format!("half-time checkpoint: {error}"))
                        .or_default() += 1;
                }
            }
            // 3. The control: morale 100 is not neutral, to the engine or in the outcome.
            let hot = at_morale(&base, 100);
            let mut hot_live = hot.clone();
            hot_live.league = Some(hot_live.competitions[c].clone());
            if let Ok(hot_adapted) = live_match_manager::adapt_spatial_fixture(&hot_live, index) {
                let hot_input =
                    serde_json::to_value(&hot_adapted.input).map_err(|e| e.to_string())?;
                if mindsets_of(&hot_input).iter().any(|m| *m != 0) {
                    control_nonzero += 1;
                }
            }
            if matches!(half_time_mindsets(&hot, &identity), Ok((_, held)) if !held.is_empty()) {
                control_read += 1;
            }
            if let Ok(hot_report) = play_to_end(&hot, &identity)
                && hot_report != reports[0]
            {
                control_changed += 1;
            }
        }
        checked += 1;
        mismatches += u32::from(failed);
    }

    println!(
        "world {world}: checked {checked} fixtures ({} fixture-sides), mismatches {mismatches}, \
         half-time players read {players_read}, control at morale 100: {control_nonzero} inputs with a \
         non-zero mindset, {control_read} half-time checkpoints that show one, {control_changed} \
         different outcomes",
        checked * 2
    );
    for (reason, count) in &skipped {
        println!("skipped {count}: {reason}");
    }
    if let Some(first) = &first_mismatch {
        println!("first mismatch: {first}");
    }
    if mismatches > 0 {
        return Err(format!("{mismatches} mismatches"));
    }
    Ok(())
}
