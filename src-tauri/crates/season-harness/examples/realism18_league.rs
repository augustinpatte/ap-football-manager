//! REALISM18 C4: whole-season tables of every domestic league in the corrected world.
//!
//! `realism18_league <club_id> <seed> <out.jsonl> [seasons]`
//!
//! Builds a career at `club_id` in the screen's default "everything" scope (so every competition is
//! played by the production day), plays `seasons` seasons through the production day and rollover
//! entry points, and writes one JSON line per domestic league and season: each club's opening
//! strength (best goalkeeper plus ten best outfield players by rating, registered seniors only),
//! its final record, and the league's scoreline counts. The managed club makes no decisions, so
//! the evaluation excludes the league it plays in.

use std::collections::BTreeMap;

use domain::league::{CompetitionScope, CompetitionType, FixtureStatus};
use domain::player::Position;
use ofm_core::career::{CareerScope, begin_career};
use ofm_core::end_of_season::EndOfSeasonSummary;
use ofm_core::game::Game;
use season_harness::driver::{RunOptions, SeasonObserver, run_seasons};
use season_harness::fm24::{build_fm24_world, world_path_from_env};
use serde_json::json;

fn opening_strength(game: &Game) -> BTreeMap<String, f64> {
    let mut by_club: BTreeMap<&str, Vec<&domain::player::Player>> = BTreeMap::new();
    for p in &game.players {
        if let Some(team) = p.team_id.as_deref()
            && p.squad_role == domain::player::SquadRole::Senior
            && !p.retired
        {
            by_club.entry(team).or_default().push(p);
        }
    }
    by_club
        .into_iter()
        .map(|(club, mut players)| {
            players.sort_by(|a, b| b.ovr.cmp(&a.ovr).then_with(|| a.id.cmp(&b.id)));
            let keeper = players
                .iter()
                .find(|p| p.natural_position == Position::Goalkeeper)
                .map_or(0.0, |p| f64::from(p.ovr));
            let outfield: Vec<f64> = players
                .iter()
                .filter(|p| p.natural_position != Position::Goalkeeper)
                .take(10)
                .map(|p| f64::from(p.ovr))
                .collect();
            let total = keeper + outfield.iter().sum::<f64>();
            (club.to_string(), total / (1 + outfield.len()) as f64)
        })
        .collect()
}

struct Recorder {
    out: std::fs::File,
    seed: u64,
    strength: BTreeMap<String, f64>,
    user_league: Option<String>,
    season_index: u32,
}

impl SeasonObserver for Recorder {
    fn on_before_rollover(&mut self, game: &Game, season: u32) {
        use std::io::Write;
        self.season_index = season;
        let name = |id: &str| {
            game.teams
                .iter()
                .find(|t| t.id == id)
                .map_or(id.to_string(), |t| t.name.clone())
        };
        for competition in game.competitions.iter().filter(|c| {
            c.kind == CompetitionType::League
                && c.scope == CompetitionScope::Domestic
                && c.standings.len() >= 8
        }) {
            let mut scorelines = BTreeMap::<String, u32>::new();
            let (mut n, mut hg, mut ag, mut hw, mut d, mut aw) =
                (0u32, 0u32, 0u32, 0u32, 0u32, 0u32);
            for fixture in &competition.fixtures {
                if fixture.status != FixtureStatus::Completed
                    || !fixture.counts_for_league_standings()
                {
                    continue;
                }
                let Some(result) = &fixture.result else {
                    continue;
                };
                n += 1;
                hg += u32::from(result.home_goals);
                ag += u32::from(result.away_goals);
                match result.home_goals.cmp(&result.away_goals) {
                    std::cmp::Ordering::Greater => hw += 1,
                    std::cmp::Ordering::Equal => d += 1,
                    std::cmp::Ordering::Less => aw += 1,
                }
                *scorelines
                    .entry(format!("{}-{}", result.home_goals, result.away_goals))
                    .or_default() += 1;
            }
            let mut rows: Vec<_> = competition.standings.iter().collect();
            rows.sort_by(|a, b| {
                b.points
                    .cmp(&a.points)
                    .then(b.goal_difference().cmp(&a.goal_difference()))
                    .then(b.goals_for.cmp(&a.goals_for))
                    .then(a.team_id.cmp(&b.team_id))
            });
            let clubs: Vec<_> = rows
                .iter()
                .enumerate()
                .map(|(i, s)| {
                    json!({
                        "id": s.team_id, "name": name(&s.team_id), "pos": i + 1,
                        "strength": self.strength.get(&s.team_id),
                        "pts": s.points, "gf": s.goals_for, "ga": s.goals_against,
                        "w": s.won, "d": s.drawn, "l": s.lost, "played": s.played,
                    })
                })
                .collect();
            let line = json!({
                "seed": self.seed, "season": season, "league": competition.id,
                "leagueName": competition.name,
                "isUserLeague": self.user_league.as_deref() == Some(competition.id.as_str()),
                "matches": n, "homeGoals": hg, "awayGoals": ag,
                "homeWins": hw, "draws": d, "awayWins": aw,
                "scorelines": scorelines, "clubs": clubs,
            });
            writeln!(self.out, "{line}").expect("write");
        }
    }

    fn on_season_end(&mut self, game: &Game, _summary: &EndOfSeasonSummary, _season: u32) {
        self.strength = opening_strength(game);
    }
}

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let club = args.first().ok_or("club")?.clone();
    let seed: u64 = args.get(1).ok_or("seed")?.parse().map_err(|_| "seed")?;
    let out = args.get(2).ok_or("out")?.clone();
    let seasons: u32 = args.get(3).map_or(1, |s| s.parse().expect("seasons"));
    let path = world_path_from_env().ok_or("APFM_WORLD_JSON is not a file")?;
    let (mut game, stats) = build_fm24_world(&path, seed)?;
    let scope = CareerScope {
        regions: None,
        competitions: Some(game.competitions.iter().map(|c| c.id.clone()).collect()),
    };
    begin_career(&mut game, &club, scope, stats)?;
    let user_league = game
        .competitions
        .iter()
        .find(|c| {
            c.kind == CompetitionType::League
                && c.scope == CompetitionScope::Domestic
                && c.participant_ids.iter().any(|id| *id == club)
        })
        .map(|c| c.id.clone());
    let mut recorder = Recorder {
        out: std::fs::File::create(&out).map_err(|e| e.to_string())?,
        seed,
        strength: opening_strength(&game),
        user_league,
        season_index: 0,
    };
    let started = std::time::Instant::now();
    run_seasons(&mut game, RunOptions::seasons(seasons), &mut recorder)
        .map_err(|e| e.to_string())?;
    println!(
        "R18L|done|seed={seed}|seasons={seasons}|seconds={:.0}",
        started.elapsed().as_secs_f64()
    );
    Ok(())
}
