//! DATA17: the managed club's continental season in the imported world, from public game state.
//!
//! `continental_season_study <club_id> <seed> <narrow|full> <scratch_dir>`
//!
//! Builds a career at `club_id` of the world named by `APFM_WORLD_JSON` with either the narrowest
//! scope (only what the club plays in) or the screen's default (every region and competition),
//! plays it day by day until the club's European league phase has ended, and prints the club's
//! calendar, checkpoint counts, postponements, prize entries and faults. At 22 November the career
//! is saved, reloaded by a fresh reader and compared. Every line starts with `D17|`.

use std::collections::{BTreeMap, BTreeSet};

use chrono::NaiveDate;
use db::save_manager::SaveManager;
use domain::finance::CashKind;
use domain::league::{CompetitionScope, FixtureStatus, League};
use domain::league_phase::CompetitionStage;
use ofm_core::career::{CareerScope, begin_career};
use ofm_core::game::Game;
use season_harness::driver::{RunOptions, SeasonObserver, play_day};
use season_harness::europe::{clubs_in_two_european_competitions, european};
use season_harness::fm24::{build_fm24_world, world_path_from_env};

struct Quiet;
impl SeasonObserver for Quiet {}

const CHECKPOINTS: [(i32, u32, u32); 4] = [
    (2026, 9, 30),
    (2026, 10, 31),
    (2026, 11, 22),
    (2026, 12, 31),
];

fn date(y: i32, m: u32, d: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(y, m, d).expect("a date")
}

fn parsed(value: &str) -> NaiveDate {
    value[..10].parse().expect("a fixture date")
}

fn is_users(fixture: &domain::league::Fixture, club: &str) -> bool {
    fixture.home_team_id == club || fixture.away_team_id == club
}

fn users_european<'a>(game: &'a Game, club: &str) -> Option<&'a League> {
    european(game).find(|c| c.participant_ids.iter().any(|id| id == club))
}

fn league_phase_over(game: &Game, club: &str) -> bool {
    users_european(game, club).is_none_or(|c| {
        c.league_phase.as_ref().is_some_and(|s| {
            !matches!(
                s.stage,
                CompetitionStage::Created
                    | CompetitionStage::LeaguePhaseScheduled
                    | CompetitionStage::LeaguePhaseInProgress
            )
        })
    })
}

fn checkpoint(game: &Game, club: &str, label: &str) {
    let today = game.clock.current_date.date_naive();
    let mut past_due = 0;
    let mut played = 0;
    let mut scheduled = 0;
    for competition in european(game) {
        for fixture in &competition.fixtures {
            match fixture.status {
                FixtureStatus::Completed => played += 1,
                _ if parsed(&fixture.date) < today => past_due += 1,
                _ => scheduled += 1,
            }
        }
    }
    let mine = users_european(game, club);
    let count = |status: FixtureStatus| {
        mine.map_or(0, |c| {
            c.fixtures
                .iter()
                .filter(|f| is_users(f, club) && f.status == status)
                .count()
        })
    };
    let due_before = mine.map_or(0, |c| {
        c.fixtures
            .iter()
            .filter(|f| is_users(f, club) && parsed(&f.date) < today)
            .count()
    });
    let domestic = game
        .competitions
        .iter()
        .filter(|c| c.scope == CompetitionScope::Domestic)
        .flat_map(|c| &c.fixtures)
        .filter(|f| is_users(f, club) && f.status == FixtureStatus::Completed)
        .count();
    println!(
        "D17|check|{label}|date={today}|europePlayed={played}|europeScheduled={scheduled}|europePastDue={past_due}|userEuroPlayed={}|userEuroScheduled={}|userEuroDated_before={due_before}|userDomesticPlayed={domestic}",
        count(FixtureStatus::Completed),
        count(FixtureStatus::Scheduled),
    );
}

fn faults(game: &Game, club: &str) -> Vec<String> {
    let mut found = Vec::new();
    for id in clubs_in_two_european_competitions(game) {
        found.push(format!("in two European competitions: {id}"));
    }
    let mut ids = BTreeSet::new();
    for competition in &game.competitions {
        for fixture in &competition.fixtures {
            if !ids.insert(fixture.id.clone()) {
                found.push(format!("fixture id twice: {}", fixture.id));
            }
        }
    }
    let Some(mine) = users_european(game, club) else {
        return found;
    };
    let played = mine
        .fixtures
        .iter()
        .filter(|f| is_users(f, club) && f.status == FixtureStatus::Completed && f.matchday <= 8)
        .count();
    let tabled = mine
        .standings
        .iter()
        .find(|s| s.team_id == club)
        .map_or(0, |s| s.played as usize);
    if tabled != played {
        found.push(format!("table says {tabled} played, fixtures say {played}"));
    }
    let opponents: Vec<&str> = mine
        .fixtures
        .iter()
        .filter(|f| is_users(f, club) && f.matchday <= 8)
        .map(|f| {
            if f.home_team_id == club {
                f.away_team_id.as_str()
            } else {
                f.home_team_id.as_str()
            }
        })
        .collect();
    if opponents.iter().collect::<BTreeSet<_>>().len() != opponents.len() {
        found.push("a league-phase opponent twice".to_string());
    }
    if opponents
        .iter()
        .any(|id| !game.teams.iter().any(|t| t.id == *id))
    {
        found.push("an opponent the world does not have".to_string());
    }
    found
}

/// Saves the career, reads it back with a fresh manager and compares every competition fixture.
fn reload_matches(game: &Game, scratch: &std::path::Path) -> Result<(), String> {
    let saves = scratch.join("saves");
    let id = SaveManager::init(&saves)?.create_save(game, "data17")?;
    let loaded = SaveManager::init(&saves)?.load_game(&id)?;
    let fixtures = |g: &Game| -> BTreeMap<String, String> {
        g.competitions
            .iter()
            .flat_map(|c| &c.fixtures)
            .map(|f| (f.id.clone(), serde_json::to_string(f).unwrap_or_default()))
            .collect()
    };
    let (before, after) = (fixtures(game), fixtures(&loaded));
    if before != after {
        let differing = before
            .iter()
            .filter(|(id, json)| after.get(*id) != Some(json))
            .count();
        return Err(format!("{differing} fixtures differ after reload"));
    }
    Ok(())
}

fn print_calendar(game: &Game, club: &str, opening: &BTreeMap<String, String>) {
    let name = |id: &str| {
        game.teams
            .iter()
            .find(|t| t.id == id)
            .map_or(id.to_string(), |t| t.name.clone())
    };
    let mut mine: Vec<_> = game
        .competitions
        .iter()
        .flat_map(|c| c.fixtures.iter().map(move |f| (c, f)))
        .filter(|(_, f)| is_users(f, club))
        .collect();
    mine.sort_by(|a, b| (&a.1.date, &a.1.id).cmp(&(&b.1.date, &b.1.id)));
    for (competition, fixture) in mine {
        let home = fixture.home_team_id == club;
        let opponent = name(if home {
            &fixture.away_team_id
        } else {
            &fixture.home_team_id
        });
        let result = fixture.result.as_ref().map_or("-".to_string(), |r| {
            format!("{}-{}", r.home_goals, r.away_goals)
        });
        let first = opening.get(&fixture.id);
        let moved = fixture.postponement.as_ref().map_or_else(
            || match first {
                Some(date) if *date != fixture.date => format!("redated from {date}"),
                Some(_) => String::new(),
                None => "dated during the season".to_string(),
            },
            |p| format!("postponed from {} ({:?})", p.original_date, p.reason),
        );
        println!(
            "D17|fixture|{}|{}|md{}|{}|{opponent}|{:?}|{result}|{moved}",
            &fixture.date[..10],
            competition.id,
            fixture.matchday,
            if home { "H" } else { "A" },
            fixture.status,
        );
    }
}

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [club, seed, scope, scratch] = args.as_slice() else {
        return Err(
            "usage: continental_season_study <club_id> <seed> <narrow|full> <scratch_dir>".into(),
        );
    };
    let seed: u64 = seed.parse().map_err(|_| "seed".to_string())?;
    let path = world_path_from_env().ok_or("APFM_WORLD_JSON is not a file")?;
    let (mut game, stats) = build_fm24_world(&path, seed)?;
    let chosen = match scope.as_str() {
        "narrow" => CareerScope::default(),
        "full" => CareerScope {
            regions: None,
            competitions: Some(game.competitions.iter().map(|c| c.id.clone()).collect()),
        },
        other => return Err(format!("unknown scope {other}")),
    };
    begin_career(&mut game, club, chosen, stats)?;

    let registered: Vec<String> = game
        .competitions
        .iter()
        .filter(|c| c.participant_ids.iter().any(|id| id == club))
        .map(|c| c.id.clone())
        .collect();
    println!(
        "D17|career|club={club}|seed={seed}|scope={scope}|registered={registered:?}|activeCompetitions={}",
        game.active_competition_ids.len()
    );
    let european_id = users_european(&game, club).map(|c| c.id.clone());
    match users_european(&game, club) {
        Some(c) => {
            let state = c.league_phase.as_ref();
            println!(
                "D17|europe|{}|participants={}|stage={:?}|drawError={:?}|userFixtures={}|active={}",
                c.id,
                c.participant_ids.len(),
                state.map(|s| s.stage),
                state.and_then(|s| s.draw_error.clone()),
                c.fixtures.iter().filter(|f| is_users(f, club)).count(),
                game.active_competition_ids.contains(&c.id),
            );
        }
        None => println!("D17|europe|none"),
    }
    let opening: BTreeMap<String, String> = game
        .competitions
        .iter()
        .flat_map(|c| &c.fixtures)
        .map(|f| (f.id.clone(), f.date.clone()))
        .collect();

    let options = RunOptions::seasons(1);
    let mut next = 0;
    let mut reload = "not reached".to_string();
    let mut day = 0;
    let limit = date(2027, 3, 1);
    let mut phase_end_reported = false;
    while game.clock.current_date.date_naive() < limit {
        day += 1;
        play_day(&mut game, options, 2026, day, &mut Quiet).map_err(|e| e.to_string())?;
        let today = game.clock.current_date.date_naive();
        if next < CHECKPOINTS.len() {
            let (y, m, d) = CHECKPOINTS[next];
            if today > date(y, m, d) {
                checkpoint(&game, club, &format!("{y}-{m:02}-{d:02}"));
                for fault in faults(&game, club) {
                    println!("D17|fault|{today}|{fault}");
                }
                if (m, d) == (11, 22) {
                    let dir = std::path::Path::new(scratch);
                    reload = reload_matches(&game, dir).map_or_else(|e| e, |()| "equal".into());
                    println!("D17|reload|{today}|{reload}");
                }
                next += 1;
            }
        }
        if !phase_end_reported && next >= 3 && league_phase_over(&game, club) {
            checkpoint(&game, club, "league-phase-end");
            phase_end_reported = true;
        }
        if phase_end_reported && next >= CHECKPOINTS.len() {
            break;
        }
    }
    if !phase_end_reported {
        println!("D17|fault|the league phase had not ended by {limit}");
    }
    print_calendar(&game, club, &opening);
    for fault in faults(&game, club) {
        println!("D17|fault|end|{fault}");
    }
    let prizes: Vec<_> = game
        .cash_journal
        .iter()
        .filter(|p| p.club_id == *club && p.kind == CashKind::PrizeMoney)
        .map(|p| (p.date.clone(), p.amount))
        .collect();
    println!("D17|prize|{european_id:?}|{prizes:?}");
    if let Some(c) = european_id.and_then(|id| game.competitions.iter().find(|c| c.id == id)) {
        let state = c.league_phase.as_ref();
        println!(
            "D17|end|date={}|stage={:?}|tablePlayed={:?}|reload={reload}",
            game.clock.current_date.date_naive(),
            state.map(|s| s.stage),
            c.standings
                .iter()
                .find(|s| s.team_id == *club)
                .map(|s| (s.played, s.won, s.drawn, s.lost, s.points)),
        );
    }
    Ok(())
}
