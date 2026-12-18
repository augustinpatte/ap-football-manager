//! DYNAMICS27 long-career acceptance: a career played through the real daily turn with the manager
//! holding meetings, talking before matches and welcoming arrivals, checked at every season's end.
//! Not a check run by CI: it takes minutes a season.
//!
//! ```text
//! APFM_DYN_CAREER="label|save:DIR:ID or fm24:CLUB or generated|seasons|seed|work dir|switch club|full|quiet" \
//!   cargo test --release --lib dynamics_career -- --ignored --nocapture
//! ```
//!
//! `quiet` as the last part is the matched control: the same career with the manager saying
//! nothing (no talk, meeting or welcome), so a run with and without interaction differ in that
//! alone.
//!
//! Every season: no club over 30 registration commitments, the books reconcile, a save and load
//! give back the same world and dressing room, the dressing room stays bounded, reading it changes
//! nothing, and the figures that could inflate (morale, mindsets) are printed.

use std::path::{Path, PathBuf};
use std::time::Instant;

use db::save_manager::SaveManager;
use domain::interactions::{Choice, InteractionKind, LEDGER_LIMIT};
use domain::player::SquadRole;
use domain::stats::StatsState;
use ofm_core::dynamics::{actions, room};
use ofm_core::end_of_season::is_season_complete;
use ofm_core::game::Game;
use season_harness::driver::{play_day, roll_season_over, DayPath, RunOptions, SeasonObserver};
use season_harness::fingerprint::{fingerprint, first_difference};
use season_harness::long_career;

use crate::application::interactions::{commit_in, offer_in, Request};

#[derive(Default)]
struct Kept(StatsState);

impl SeasonObserver for Kept {
    fn on_stats_captured(&mut self, stats: &StatsState) {
        self.0.append(stats.clone());
    }
}

struct Run {
    label: String,
    violations: u32,
    talks: u32,
    meetings: u32,
    welcomes: u32,
    room_ms: Vec<f64>,
}

impl Run {
    fn line(&self, kind: &str, body: &str) {
        println!("D27|{}|{kind}|{body}", self.label);
    }

    fn check(&mut self, holds: bool, what: &str) {
        if !holds {
            self.violations += 1;
            println!("D27|{}|VIOLATION|{what}", self.label);
        }
    }
}

fn start(source: &str, seed: u64, work: &Path) -> (Game, StatsState) {
    if let Some(rest) = source.strip_prefix("save:") {
        let (dir, id) = rest.rsplit_once(':').expect("save:DIR:ID");
        let copy = work.join("source");
        std::fs::create_dir_all(&copy).expect("work dir");
        for entry in std::fs::read_dir(dir).expect("saves").flatten() {
            let to = copy.join(entry.file_name());
            std::fs::copy(entry.path(), &to).expect("copy");
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                std::fs::set_permissions(&to, std::fs::Permissions::from_mode(0o644))
                    .expect("writable copy");
            }
        }
        let mut saves = SaveManager::init(&copy).expect("saves");
        saves.load_saves().expect("index");
        let game = saves.load_game(id).expect("load");
        let stats = saves.load_stats_state(id).expect("stats");
        return (game, stats);
    }
    let game = if let Some(club) = source.strip_prefix("fm24:") {
        let world = season_harness::fm24::world_path_from_env().expect("APFM_WORLD_JSON");
        season_harness::fm24::build_fm24_career(&world, club, seed).expect("fm24 career")
    } else {
        season_harness::worlds::WorldSpec::gate(seed)
            .build()
            .expect("world")
    };
    (game, StatsState::default())
}

/// The first option of the first topic, rotating through options over time so that apt and
/// misjudged words are both said.
fn choose(
    game: &mut Game,
    kind: InteractionKind,
    fixture: Option<(&str, &str)>,
    turn: u32,
) -> bool {
    let request = Request {
        kind,
        competition_id: fixture.map(|(c, _)| c.to_string()),
        fixture_id: fixture.map(|(_, f)| f.to_string()),
    };
    let offer = offer_in(game, None, &request);
    if !offer.available || offer.held.is_some() {
        return false;
    }
    let topic = &offer.topics[turn as usize % offer.topics.len()];
    let choice = Choice {
        topic: topic.id.clone(),
        option: topic.options[turn as usize % topic.options.len()].clone(),
    };
    matches!(
        commit_in(game, None, &request, &[choice], false),
        Ok((_, true))
    )
}

/// What the manager does with his mornings: a talk before a match, a Monday meeting, a welcome.
fn manage(game: &mut Game, run: &mut Run) {
    let Some(club) = game.manager.team_id.clone() else {
        return;
    };
    let today = game.clock.current_date.format("%Y-%m-%d").to_string();
    let fixture = game.competitions.iter().find_map(|c| {
        c.fixtures
            .iter()
            .find(|f| {
                f.date == today
                    && f.is_competitive()
                    && f.status == domain::league::FixtureStatus::Scheduled
                    && (f.home_team_id == club || f.away_team_id == club)
            })
            .map(|f| (c.id.clone(), f.id.clone()))
    });
    if let Some((competition, fixture)) = fixture {
        if choose(
            game,
            InteractionKind::PreMatchTalk,
            Some((&competition, &fixture)),
            run.talks,
        ) {
            run.talks += 1;
        }
    } else if chrono::Datelike::weekday(&game.clock.current_date) == chrono::Weekday::Mon
        && choose(game, InteractionKind::TeamMeeting, None, run.meetings)
    {
        run.meetings += 1;
    }
    let newcomers: Vec<String> = room::dressing_room(game)
        .map(|r| {
            r.newcomers
                .into_iter()
                .filter(|n| !n.welcomed)
                .map(|n| n.player_id)
                .collect()
        })
        .unwrap_or_default();
    for id in newcomers {
        if actions::welcome(game, &id).is_ok() {
            run.welcomes += 1;
        }
    }
}

/// Morale and mindsets across the simulated clubs' seniors, to see whether anything creeps.
fn social(game: &Game) -> String {
    let on = game.clock.current_date.date_naive();
    let seniors: Vec<_> = game
        .players
        .iter()
        .filter(|p| !p.retired && p.squad_role == SquadRole::Senior && p.team_id.is_some())
        .collect();
    let n = seniors.len().max(1) as f64;
    let high = seniors.iter().filter(|p| p.morale > 80).count() as f64 / n;
    let low = seniors.iter().filter(|p| p.morale < 45).count() as f64 / n;
    let since = ofm_core::dynamics::familiarity::tracked_since(game);
    let unsettled = seniors
        .iter()
        .filter(|p| {
            p.team_id
                .as_deref()
                .is_some_and(|t| ofm_core::dynamics::familiarity::is_unsettled(p, t, on, since))
        })
        .count() as f64
        / n;
    let familiar: f64 = seniors
        .iter()
        .filter_map(|p| p.morale_core.familiarity.as_ref())
        .map(|f| f64::from(f.appearances))
        .sum::<f64>()
        / n;
    format!("morale_high={high:.3} morale_low={low:.3} unsettled={unsettled:.3} appearances_mean={familiar:.1}")
}

fn end_of_season(
    game: &Game,
    stats: &StatsState,
    run: &mut Run,
    work: &Path,
    season: u32,
) -> (Game, StatsState) {
    run.check(
        ofm_core::finances::journal::journal_matches_cash(game),
        &format!("season {season}: cash does not reconcile"),
    );
    let registry = game.teams.iter().map(|t| t.id.clone()).collect();
    let registration = long_career::registration_report(&game.players, &registry);
    run.check(
        registration.clubs_over_by_commitments == 0,
        &format!("season {season}: a club over 30 commitments"),
    );
    run.check(
        game.dynamics.partnerships.len() <= domain::dynamics::PARTNERSHIP_LIMIT
            && game.dynamics.events.len() <= domain::dynamics::EVENT_LIMIT
            && game.interactions.records.len() <= LEDGER_LIMIT,
        &format!("season {season}: a dressing-room store outgrew its bound"),
    );
    let before = fingerprint(game);
    for _ in 0..50 {
        let at = Instant::now();
        let _ = room::dressing_room(game);
        run.room_ms.push(at.elapsed().as_secs_f64() * 1000.0);
    }
    let room_bytes = room::dressing_room(game)
        .and_then(|r| serde_json::to_vec(&r).ok())
        .map_or(0, |b| b.len());
    run.check(
        fingerprint(game) == before,
        &format!("season {season}: reading the room changed the game"),
    );

    let dir = work.join(format!("season-{season}"));
    std::fs::create_dir_all(&dir).expect("dir");
    let mut saves = SaveManager::init(&dir).expect("saves");
    let at = Instant::now();
    let id = saves
        .create_save_with_stats(game, stats, "dynamics")
        .expect("save");
    let save_s = at.elapsed().as_secs_f64();
    let at = Instant::now();
    let loaded = saves.load_game(&id).expect("load");
    let loaded_stats = saves.load_stats_state(&id).expect("stats");
    let load_s = at.elapsed().as_secs_f64();
    let canonical = |g: &Game| {
        let mut lines: Vec<String> = fingerprint(g)
            .lines()
            .filter(|l| !l.starts_with("top_up "))
            .map(str::to_string)
            .collect();
        lines.sort_unstable();
        lines.join("\n")
    };
    let (a, b) = (canonical(game), canonical(&loaded));
    run.check(
        a == b,
        &format!(
            "season {season}: reload differs: {}",
            first_difference(&a, &b)
        ),
    );
    run.check(
        loaded.dynamics == game.dynamics && loaded.interactions == game.interactions,
        &format!("season {season}: the dressing room differs after reload"),
    );
    let familiar = |g: &Game| {
        let mut v: Vec<_> = g
            .players
            .iter()
            .filter_map(|p| p.morale_core.familiarity.clone().map(|f| (p.id.clone(), f)))
            .collect();
        v.sort_by(|a, b| a.0.cmp(&b.0));
        v
    };
    run.check(
        familiar(&loaded) == familiar(game),
        &format!("season {season}: familiarity differs after reload"),
    );
    let bytes: u64 = std::fs::read_dir(&dir)
        .expect("dir")
        .flatten()
        .filter(|e| e.path().extension().is_some_and(|x| x == "db"))
        .filter_map(|e| e.metadata().ok())
        .map(|m| m.len())
        .sum();
    run.room_ms.sort_by(f64::total_cmp);
    let pct = |q: f64| {
        run.room_ms
            .get(((run.room_ms.len() as f64 - 1.0) * q) as usize)
            .copied()
            .unwrap_or(0.0)
    };
    run.line(
        "season-end",
        &format!(
            "season={season} {} save_s={save_s:.2} load_s={load_s:.2} db_bytes={bytes} room_ms_median={:.2} room_ms_p95={:.2} room_bytes={room_bytes} dynamics_bytes={} ledger={} partnerships={} talks={} meetings={} welcomes={}",
            social(game),
            pct(0.5),
            pct(0.95),
            serde_json::to_vec(&game.dynamics).map_or(0, |v| v.len()),
            game.interactions.records.len(),
            game.dynamics.partnerships.len(),
            run.talks,
            run.meetings,
            run.welcomes,
        ),
    );
    std::fs::remove_dir_all(&dir).expect("cleanup");
    (loaded, loaded_stats)
}

/// What still holds the season open, to file a stalled run as a bug: the club's own competitions
/// by fixture status, and every other competition with a fixture left.
fn unfinished(game: &Game) -> String {
    use domain::league::FixtureStatus;
    let club = game.manager.team_id.as_deref().unwrap_or_default();
    let mut lines = vec![format!("today={}", game.clock.current_date.date_naive())];
    for c in &game.competitions {
        let has_club = c.participant_ids.iter().any(|id| id == club);
        let count =
            |status: FixtureStatus| c.fixtures.iter().filter(|f| f.status == status).count();
        let next = c
            .fixtures
            .iter()
            .filter(|f| f.status == FixtureStatus::Scheduled)
            .map(|f| f.date.as_str())
            .min();
        if !has_club && next.is_none() {
            continue;
        }
        lines.push(format!(
            "[{} {:?} season={} scheduled={} done={} all={} next={next:?} mine={has_club}]",
            c.id,
            c.rules.format,
            c.season,
            count(FixtureStatus::Scheduled),
            count(FixtureStatus::Completed),
            c.fixtures.len(),
        ));
    }
    lines.join(" ")
}

#[test]
#[ignore = "a long career: set APFM_DYN_CAREER"]
fn dynamics_career() {
    let Ok(spec) = std::env::var("APFM_DYN_CAREER") else {
        return;
    };
    let parts: Vec<&str> = spec.split('|').collect();
    let (label, source) = (parts[0].to_string(), parts[1]);
    let seasons: u32 = parts[2].parse().expect("seasons");
    let seed: u64 = parts[3].parse().expect("seed");
    let work = PathBuf::from(parts[4]);
    let switch_to = parts
        .get(5)
        .filter(|s| !s.is_empty())
        .map(|s| s.to_string());
    std::fs::create_dir_all(&work).expect("work");
    let full_delegation = parts.get(6) == Some(&"full");
    let manager_speaks = parts.get(7) != Some(&"quiet");

    let mut run = Run {
        label,
        violations: 0,
        talks: 0,
        meetings: 0,
        welcomes: 0,
        room_ms: Vec::new(),
    };
    let (mut game, stats) = start(source, seed, &work);
    if full_delegation {
        game.delegation
            .apply_mode(domain::delegation::DelegationMode::Full);
    }
    let mut kept = Kept(stats);
    let mut options = RunOptions::seasons(seasons);
    options.day_path = DayPath::UserMatchLive;
    run.line(
        "start",
        &format!(
            "club={:?} date={}",
            game.manager.team_id,
            game.clock.current_date.format("%Y-%m-%d")
        ),
    );
    for season in 1..=seasons {
        let at = Instant::now();
        let mut day = 0;
        while !is_season_complete(&game) {
            day += 1;
            if day > options.max_days_per_season {
                run.check(false, &format!("season {season} never completed"));
                run.line("unfinished", &unfinished(&game));
                break;
            }
            if manager_speaks {
                manage(&mut game, &mut run);
            }
            play_day(&mut game, options, season, day, &mut kept).expect("day");
        }
        run.line(
            "season",
            &format!(
                "n={season} days={day} seconds={:.1}",
                at.elapsed().as_secs_f64()
            ),
        );
        roll_season_over(&mut game, options, season, &mut kept).expect("rollover");
        let (loaded, loaded_stats) = end_of_season(&game, &kept.0, &mut run, &work, season);
        game = loaded;
        kept = Kept(loaded_stats);
        if season == 1 {
            if let Some(other) = &switch_to {
                let date = game.clock.current_date.format("%Y-%m-%d").to_string();
                ofm_core::firing::fire_ai_manager_for_team(&mut game, other, &date);
                ofm_core::job_offers::switch_manager_team(&mut game, other, &date).expect("switch");
                run.line("switch", &format!("to={other}"));
            }
        }
    }
    run.line("done", &format!("violations={}", run.violations));
    assert_eq!(run.violations, 0, "{}", run.label);
}
