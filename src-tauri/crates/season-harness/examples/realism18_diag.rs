//! REALISM18 A1: what the managed club fields, and how it does at home and away.
//!
//! `realism18_diag <club_id> <seed> <until YYYY-MM-DD> [--delegate] [--no-transfers]`
//!
//! `--delegate` hands every duty to the assistant (Full delegation, the owner's configuration);
//! `--no-transfers` then switches the transfer duties off, as an experimental control.
//!
//! Builds a career at `club_id` in the world named by `APFM_WORLD_JSON` (the screen's default
//! "everything" scope), plays it day by day exactly as `data17_europe` does, and on every day the
//! club has a fixture prepares that fixture on a clone of the game (as a kick-off does) to read the
//! two elevens the engine would receive. Lines start with `R18|`.

use chrono::NaiveDate;
use domain::league::{Fixture, FixtureStatus};
use ofm_core::career::{CareerScope, begin_career};
use ofm_core::game::Game;
use ofm_core::live_match_manager::{MatchMode, kick_off_live_match};
use season_harness::driver::{RunOptions, SeasonObserver, play_day};
use season_harness::fm24::{build_fm24_world, world_path_from_env};

struct Quiet;
impl SeasonObserver for Quiet {}

struct Preview {
    side: String,
    formation: String,
    style: String,
    mean_ovr: f64,
    mean_condition: f64,
    names: String,
    bench_ovr: f64,
    best_available: f64,
}

fn describe(team: &engine::TeamData) -> Preview {
    let n = team.players.len().max(1) as f64;
    Preview {
        side: team.name.clone(),
        formation: team.formation.clone(),
        style: format!("{:?}", team.play_style),
        mean_ovr: team.players.iter().map(|p| f64::from(p.ovr)).sum::<f64>() / n,
        mean_condition: team
            .players
            .iter()
            .map(|p| f64::from(p.condition))
            .sum::<f64>()
            / n,
        names: team
            .players
            .iter()
            .map(|p| format!("{}:{:?}:{}/{}", p.name, p.position, p.ovr, p.condition))
            .collect::<Vec<_>>()
            .join(", "),
        bench_ovr: 0.0,
        best_available: 0.0,
    }
}

/// The mean rating of the best eleven the club could name today: its best goalkeeper and ten best
/// outfield players among registered seniors who can play. A position-blind reference, so it can
/// only overstate what a legal formation allows.
fn best_available(game: &Game, club: &str) -> f64 {
    let mut keepers = Vec::new();
    let mut outfield = Vec::new();
    for p in &game.players {
        if p.team_id.as_deref() == Some(club)
            && p.squad_role == domain::player::SquadRole::Senior
            && !p.retired
            && p.can_play()
        {
            if p.natural_position == domain::player::Position::Goalkeeper {
                keepers.push(f64::from(p.ovr));
            } else {
                outfield.push(f64::from(p.ovr));
            }
        }
    }
    keepers.sort_by(|a, b| b.total_cmp(a));
    outfield.sort_by(|a, b| b.total_cmp(a));
    let picked: Vec<f64> = keepers
        .into_iter()
        .take(1)
        .chain(outfield.into_iter().take(10))
        .collect();
    picked.iter().sum::<f64>() / picked.len().max(1) as f64
}

fn preview(game: &Game, fixture: &Fixture) -> Result<(Preview, Preview), String> {
    let mut clone = game.clone();
    let mut f = fixture.clone();
    f.status = FixtureStatus::Scheduled;
    clone.league = Some(domain::league::League {
        id: "r18-diag".into(),
        name: "diag".into(),
        kind: domain::league::CompetitionType::League,
        fixtures: vec![f],
        ..domain::league::League::default()
    });
    let session = kick_off_live_match(&mut clone, 0, MatchMode::Instant, false)?;
    let snap = session.match_state.snapshot();
    Ok((describe(&snap.home_team), describe(&snap.away_team)))
}

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [club, seed, until] = args.get(0..3).ok_or("usage")? else {
        return Err(
            "usage: realism18_diag <club_id> <seed> <until> [--delegate] [--no-transfers]".into(),
        );
    };
    let flag = |name: &str| args.iter().any(|a| a == name);
    let seed: u64 = seed.parse().map_err(|_| "seed".to_string())?;
    let until: NaiveDate = until.parse().map_err(|_| "until".to_string())?;
    let path = world_path_from_env().ok_or("APFM_WORLD_JSON is not a file")?;
    let (mut game, stats) = build_fm24_world(&path, seed)?;
    let scope = CareerScope {
        regions: None,
        competitions: Some(game.competitions.iter().map(|c| c.id.clone()).collect()),
    };
    begin_career(&mut game, club, scope, stats)?;
    if flag("--delegate") {
        game.delegation
            .apply_mode(domain::delegation::DelegationMode::Full);
        if flag("--no-transfers") {
            use domain::delegation::Duty;
            for duty in [Duty::PlayerRecruitment, Duty::Offers] {
                game.delegation.set(duty, false, false);
            }
        }
    }

    let options = RunOptions::seasons(1);
    let mut day = 0;
    let mut tally = std::collections::BTreeMap::<&str, (u32, u32, u32, u32, u32)>::new();
    while game.clock.current_date.date_naive() < until {
        day += 1;
        let today = game.clock.current_date.format("%Y-%m-%d").to_string();
        let mut todays: Vec<(String, Fixture)> = Vec::new();
        for competition in &game.competitions {
            for fixture in &competition.fixtures {
                if fixture.date.starts_with(&today)
                    && fixture.status == FixtureStatus::Scheduled
                    && (fixture.home_team_id == *club || fixture.away_team_id == *club)
                {
                    todays.push((competition.id.clone(), fixture.clone()));
                }
            }
        }
        let previews: Vec<_> = todays
            .iter()
            .map(|(c, f)| (c.clone(), f.clone(), preview(&game, f)))
            .collect();
        play_day(&mut game, options, 2026, day, &mut Quiet).map_err(|e| e.to_string())?;
        for (competition, fixture, shown) in previews {
            let Some(played) = game
                .competitions
                .iter()
                .find(|c| c.id == competition)
                .and_then(|c| c.fixtures.iter().find(|f| f.id == fixture.id))
            else {
                continue;
            };
            let (hg, ag) = played.result.as_ref().map_or((0, 0), |r| {
                (u32::from(r.home_goals), u32::from(r.away_goals))
            });
            let home = fixture.home_team_id == *club;
            let (gf, ga) = if home { (hg, ag) } else { (ag, hg) };
            let key = if home { "home" } else { "away" };
            let entry = tally.entry(key).or_default();
            entry.0 += 1;
            entry.1 += gf;
            entry.2 += ga;
            entry.3 += u32::from(gf > ga);
            entry.4 += u32::from(gf == ga);
            match shown {
                Ok((h, a)) => {
                    let (mut mine, theirs) = if home { (h, &a) } else { (a, &h) };
                    mine.best_available = best_available(&game, club);
                    let (mine, theirs) = (&mine, theirs);
                    println!(
                        "R18|match|{today}|{competition}|{}|{}-{}|mine={} {} {} ovr={:.1} best={:.1} cond={:.0}|theirs={} {} {} ovr={:.1} cond={:.0}",
                        if home { "H" } else { "A" },
                        gf,
                        ga,
                        mine.side,
                        mine.formation,
                        mine.style,
                        mine.mean_ovr,
                        mine.best_available,
                        mine.mean_condition,
                        theirs.side,
                        theirs.formation,
                        theirs.style,
                        theirs.mean_ovr,
                        theirs.mean_condition,
                    );
                    if let Some(team) = game.teams.iter().find(|t| t.id == *club) {
                        println!(
                            "R18|tactics|{today}|{:?}|{:?}",
                            team.play_style, team.tactics_phase
                        );
                    }
                    println!("R18|xi|{today}|mine|{}", mine.names);
                    println!("R18|xi|{today}|theirs|{}", theirs.names);
                }
                Err(e) => println!("R18|match|{today}|{competition}|preview failed: {e}"),
            }
        }
    }
    for (key, (n, gf, ga, w, d)) in &tally {
        println!("R18|tally|{key}|played={n}|gf={gf}|ga={ga}|w={w}|d={d}");
    }
    Ok(())
}
