//! GAMEPLAY28.1: a real M12 replay of a *career's* match, for the viewer's real-data suites
//! (`src/components/match/*.real.test.ts`). The fixed fixture's replay names its players
//! `home-*`/`away-*`; a career's players have arbitrary ids, which is what the viewer meets in play.
//!
//! ```text
//! cargo run --release -p season-harness --example export_career_replay -- <out.json> [seed] [days] [extra-time|penalties]
//! ```
//!
//! Plays the gate world's career for `days` days (default 30), takes the first scheduled
//! competitive match of the manager's club that the day loop has not yet reached, runs it through the
//! managed engine, and writes the replay to `<out.json>` and the two sides' player ids to
//! `<out.json>.sides.json` (the replay document does not say which roster entries are the home
//! side's; the game does).
//!
//! With `extra-time` (or `penalties`) it does not take "a cup match": a cup tie is only an
//! extra-time replay if it was level after regulation. It plays the world forward day by day and
//! builds the replay of every drawn knockout tie it meets, whoever's club it is, until one really
//! reaches extra time (and, for `penalties`, a shootout). That is read from the replay's own events
//! and the report, never from the fixture's type, and nothing is written when no tie qualifies.
//! `<out.json>.summary.json` holds the compact, player-free facts of the chosen tie.

use domain::league::{FixtureCompetition, FixtureStatus};
use ofm_core::game::Game;
use ofm_core::spatial_runner::build_selected_fixture_replay;
use season_harness::driver::{RunOptions, SeasonObserver, play_day};
use season_harness::worlds::WorldSpec;

struct Quiet;
impl SeasonObserver for Quiet {}

fn next_match(game: &Game) -> Option<(usize, String, String, String)> {
    let club = game.manager.team_id.as_deref()?;
    for competition in &game.competitions {
        for (index, fixture) in competition.fixtures.iter().enumerate() {
            let mine = fixture.home_team_id == club || fixture.away_team_id == club;
            let wanted = fixture.is_competitive();
            if mine && wanted && fixture.status == FixtureStatus::Scheduled {
                return Some((
                    index,
                    competition.id.clone(),
                    fixture.id.clone(),
                    format!("{}|{}", fixture.home_team_id, fixture.away_team_id),
                ));
            }
        }
    }
    None
}

/// Every knockout tie not yet looked at whose two sides are real clubs (a later round's bracket
/// labels are not), in the order the world holds them.
fn drawn_ties(
    game: &Game,
    seen: &mut std::collections::BTreeSet<String>,
) -> Vec<(usize, String, String)> {
    let club = |id: &str| game.teams.iter().any(|team| team.id == id);
    let mut found = Vec::new();
    for competition in &game.competitions {
        for (index, fixture) in competition.fixtures.iter().enumerate() {
            let is_tie = fixture.competition == FixtureCompetition::Cup
                && competition.is_knockout_fixture(&fixture.id);
            if is_tie
                && fixture.status == FixtureStatus::Scheduled
                && club(&fixture.home_team_id)
                && club(&fixture.away_team_id)
                && seen.insert(format!("{}/{}", competition.id, fixture.id))
            {
                found.push((index, competition.id.clone(), fixture.id.clone()));
            }
        }
    }
    found
}

/// What the replay itself says about how the match ended, independent of the report projected
/// from it: the periods its events were played in and the shootout kicks among them.
fn periods_and_kicks(replay_json: &str) -> Result<(Vec<String>, usize), String> {
    let document: serde_json::Value =
        serde_json::from_str(replay_json).map_err(|e| e.to_string())?;
    let events = document["events"]
        .as_array()
        .ok_or("the replay has no events")?;
    let mut periods: Vec<String> = Vec::new();
    for event in events {
        if let Some(period) = event["period"].as_str()
            && !periods.iter().any(|seen| seen == period)
        {
            periods.push(period.to_string());
        }
    }
    let kicks = events
        .iter()
        .filter(|event| event["type"].as_str() == Some("shootout_kick"))
        .count();
    Ok((periods, kicks))
}

/// The stored document, and beside it the shape the application hands the viewer.
fn write_replay(out: &str, replay_json: &str) -> Result<(), String> {
    let view = ofm_core::replay_view::replay_for_viewing(replay_json).ok_or("no viewer shape")?;
    std::fs::write(format!("{out}.view.json"), view)
        .and_then(|()| std::fs::write(out, replay_json))
        .map_err(|error| error.to_string())
}

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().collect();
    let out = args
        .get(1)
        .ok_or("usage: <out.json> [seed] [days] [extra-time|penalties]")?;
    let seed: u64 = args.get(2).and_then(|v| v.parse().ok()).unwrap_or(7);
    let days: u32 = args.get(3).and_then(|v| v.parse().ok()).unwrap_or(30);
    let wanted = args.get(4).map(String::as_str);
    let mut game = WorldSpec::gate(seed).build()?;
    let options = RunOptions::seasons(1);

    if let Some(kind) = wanted.filter(|kind| matches!(*kind, "extra-time" | "penalties")) {
        let shootout_required = kind == "penalties";
        let (mut seen, mut examined) = (std::collections::BTreeSet::new(), 0usize);
        for day in 1..=days {
            for (index, competition, fixture) in drawn_ties(&game, &mut seen) {
                examined += 1;
                let replay = build_selected_fixture_replay(&game, index, &competition, &fixture)
                    .map_err(|error| format!("{error:?}"))?;
                let (periods, kicks) = periods_and_kicks(&replay.replay_json)?;
                let in_extra_time = periods.iter().any(|p| p.starts_with("extra_time"));
                let report = &replay.report;
                // The report and the replay must agree before either is believed.
                if report.extra_time_played != in_extra_time {
                    return Err(format!(
                        "{fixture}: the report says extra time {} and the replay's periods are {periods:?}",
                        report.extra_time_played
                    ));
                }
                if !in_extra_time || (shootout_required && kicks == 0) {
                    continue;
                }
                if report.total_minutes <= 90 {
                    return Err(format!(
                        "{fixture}: extra time recorded in {} minutes",
                        report.total_minutes
                    ));
                }
                let fixture_row = game
                    .competitions
                    .iter()
                    .find(|c| c.id == competition)
                    .and_then(|c| c.fixtures.get(index))
                    .ok_or("the fixture vanished")?;
                let (home, away) = (
                    fixture_row.home_team_id.clone(),
                    fixture_row.away_team_id.clone(),
                );
                write_replay(out, &replay.replay_json)?;
                let ids = |team: &str| -> Vec<String> {
                    game.players
                        .iter()
                        .filter(|p| p.team_id.as_deref() == Some(team))
                        .map(|p| p.id.clone())
                        .collect()
                };
                std::fs::write(
                    format!("{out}.sides.json"),
                    serde_json::json!({ "home": ids(&home), "away": ids(&away) }).to_string(),
                )
                .map_err(|e| e.to_string())?;
                let summary = serde_json::json!({
                    "seed": seed,
                    "day": day,
                    "competition": competition,
                    "fixture": fixture,
                    "regulationAndExtraTimeScore": [report.home_goals, report.away_goals],
                    "levelAfterExtraTime": report.home_goals == report.away_goals,
                    "extraTimePlayed": report.extra_time_played,
                    "totalMinutes": report.total_minutes,
                    "penalties": [report.home_penalties, report.away_penalties],
                    "shootoutKicksInReplay": kicks,
                    "replayPeriods": periods,
                    "tiesExamined": examined,
                });
                std::fs::write(
                    format!("{out}.summary.json"),
                    serde_json::to_string_pretty(&summary).map_err(|e| e.to_string())?,
                )
                .map_err(|e| e.to_string())?;
                eprintln!(
                    "wrote {out}: {home} v {away}, {}-{} after {} minutes, penalties {:?}/{:?} ({examined} ties examined)",
                    report.home_goals,
                    report.away_goals,
                    report.total_minutes,
                    report.home_penalties,
                    report.away_penalties
                );
                return Ok(());
            }
            play_day(&mut game, options, 1, day, &mut Quiet).map_err(|error| format!("{error}"))?;
        }
        return Err(format!(
            "no drawn knockout tie reached {kind} in {days} days ({examined} examined): nothing was written"
        ));
    }

    for day in 1..=days {
        play_day(&mut game, options, 1, day, &mut Quiet).map_err(|error| format!("{error}"))?;
    }
    let (index, competition, fixture, sides) =
        next_match(&game).ok_or("the manager's club has no such match left to play")?;
    let (home, away) = sides.split_once('|').ok_or("sides")?;
    let replay = build_selected_fixture_replay(&game, index, &competition, &fixture)
        .map_err(|error| format!("{error:?}"))?;
    write_replay(out, &replay.replay_json)?;
    let ids = |team: &str| -> Vec<String> {
        game.players
            .iter()
            .filter(|p| p.team_id.as_deref() == Some(team))
            .map(|p| p.id.clone())
            .collect()
    };
    let sides = serde_json::json!({ "home": ids(home), "away": ids(away) });
    std::fs::write(format!("{out}.sides.json"), sides.to_string()).map_err(|e| e.to_string())?;
    eprintln!(
        "wrote {out} ({} bytes) for {home} v {away}",
        replay.replay_json.len()
    );
    Ok(())
}
