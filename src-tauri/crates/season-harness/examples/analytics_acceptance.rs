//! ANALYTICS26 integrated acceptance: a career played through the real daily turn with the match
//! statistics kept, then every analysis read at each season's end, against a copy of a save, the
//! FM24 world or a generated world.
//!
//! `analytics_acceptance <label> <save:DIR:ID | fm24:CLUB | generated> <seasons> <seed> <work dir>
//!                       [--switch-to CLUB]`
//!
//! Each season ends with: the books reconciling, no club over 30 registration commitments, the
//! season review's money adding up to the journal, a save to SQLite and a load whose world and
//! statistics equal what was saved, the analysis reads answering the same before and after that
//! load and changing nothing, and no attribute or report for a player the club has not seen.
//! `--switch-to` moves the manager after the first season, so a former club's reviews are read.
//! Each problem is a `VIOLATION` line; the exit status says whether there was any.

use std::path::{Path, PathBuf};
use std::time::Instant;

use db::save_manager::SaveManager;
use domain::stats::StatsState;
use ofm_core::analysis::comparison::{self, Familiarity};
use ofm_core::analysis::identity::CompetitionIndex;
use ofm_core::analysis::players::{self, PlayerStatsQuery, Population};
use ofm_core::analysis::team::{self, AnalysisQuery};
use ofm_core::analysis::{CompetitionScope, cohort::Benchmark, match_review, preview};
use ofm_core::end_of_season::is_season_complete;
use ofm_core::game::Game;
use season_harness::driver::{DayPath, RunOptions, SeasonObserver, play_day, roll_season_over};
use season_harness::fingerprint::{fingerprint, fingerprint_hash, first_difference};
use season_harness::long_career;

/// Keeps every captured line, as the game's session does.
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
}

impl Run {
    fn line(&self, kind: &str, body: &str) {
        println!("A26|{}|{kind}|{body}", self.label);
    }

    fn check(&mut self, holds: bool, what: &str) {
        if !holds {
            self.violations += 1;
            println!("A26|{}|VIOLATION|{what}", self.label);
        }
    }
}

/// A world as two loads of one file must agree on it: without the squad-floor log (a session
/// diagnostic that is never saved) and whatever order the competitions are listed in, which the
/// store normalises (the same comparison `long_career_study` makes).
fn canonical(game: &Game) -> String {
    let text = fingerprint(game);
    let mut lines: Vec<&str> = text.lines().filter(|l| !l.starts_with("top_up ")).collect();
    lines.sort_unstable();
    lines.join("\n")
}

/// Where two answers first part, with a little around it.
fn parted(a: &str, b: &str) -> String {
    let at = a
        .bytes()
        .zip(b.bytes())
        .position(|(x, y)| x != y)
        .unwrap_or_else(|| a.len().min(b.len()));
    let around = |text: &str| -> String {
        text.chars()
            .skip(
                text[..at.min(text.len())]
                    .chars()
                    .count()
                    .saturating_sub(120),
            )
            .take(240)
            .collect()
    };
    format!(
        "lengths {}/{} before=…{}… after=…{}…",
        a.len(),
        b.len(),
        around(a),
        around(b)
    )
}

fn start(source: &str, seed: u64, work: &Path) -> Result<(Game, StatsState), String> {
    if let Some(rest) = source.strip_prefix("save:") {
        let (dir, id) = rest.rsplit_once(':').ok_or("save:DIR:ID")?;
        // A writable copy: loading migrates the file.
        let copy = work.join("source");
        std::fs::create_dir_all(&copy).map_err(|e| e.to_string())?;
        for entry in std::fs::read_dir(dir).map_err(|e| e.to_string())? {
            let entry = entry.map_err(|e| e.to_string())?;
            let to = copy.join(entry.file_name());
            std::fs::copy(entry.path(), &to).map_err(|e| e.to_string())?;
            // The copy keeps the source's read-only bit; a load migrates the file.
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                std::fs::set_permissions(&to, std::fs::Permissions::from_mode(0o644))
                    .map_err(|e| e.to_string())?;
            }
        }
        let mut manager = SaveManager::init(&copy)?;
        manager.load_saves()?;
        let game = manager.load_game(id)?;
        let stats = manager.load_stats_state(id)?;
        return Ok((game, stats));
    }
    let game = if let Some(club) = source.strip_prefix("fm24:") {
        let world = season_harness::fm24::world_path_from_env().ok_or("set APFM_WORLD_JSON")?;
        season_harness::fm24::build_fm24_career(&world, club, seed)?
    } else {
        season_harness::worlds::WorldSpec::shipped(seed)
            .build()
            .map_err(|e| format!("{e:?}"))?
    };
    Ok((game, StatsState::default()))
}

fn club_of(game: &Game) -> String {
    game.manager.team_id.clone().unwrap_or_default()
}

fn season_of(game: &Game, stats: &StatsState) -> Option<u32> {
    team::season_for(&stats.team_matches, &club_of(game), None)
}

/// Every analysis read the screens make, as one text to compare, and its timings.
fn reads(game: &Game, stats: &StatsState, run: &mut Run, timed: bool) -> String {
    let club = club_of(game);
    let Some(season) = season_of(game, stats) else {
        return String::new();
    };
    let mut out = Vec::new();
    let mut timings = Vec::new();
    let mut read = |name: &str, f: &dyn Fn() -> String| {
        let mut millis = Vec::new();
        let mut answer = String::new();
        for _ in 0..if timed { 5 } else { 1 } {
            let at = Instant::now();
            answer = f();
            millis.push(at.elapsed().as_secs_f64() * 1000.0);
        }
        millis.sort_by(f64::total_cmp);
        timings.push(format!(
            "{name} median={:.2}ms max={:.2}ms bytes={}",
            millis[millis.len() / 2],
            millis[millis.len() - 1],
            answer.len()
        ));
        out.push(answer);
    };
    let index = || CompetitionIndex::of_season(game, season);
    let team_query = |benchmark| AnalysisQuery {
        team_id: club.clone(),
        competition: CompetitionScope::League,
        benchmark,
        ..AnalysisQuery::default()
    };
    read("team", &|| {
        let answer = team::analyse(
            &stats.team_matches,
            &index(),
            &team_query(Benchmark::Competition),
        );
        serde_json::to_string(&answer).unwrap_or_default()
    });
    read("team-worldwide", &|| {
        let answer = team::analyse(
            &stats.team_matches,
            &index(),
            &team_query(Benchmark::Worldwide),
        );
        serde_json::to_string(&answer).unwrap_or_default()
    });
    for population in [Population::Team, Population::Competition] {
        read(&format!("players-{population:?}"), &|| {
            let query = PlayerStatsQuery {
                team_id: club.clone(),
                population,
                competition: CompetitionScope::League,
                limit: 25,
                ..PlayerStatsQuery::default()
            };
            let answer = players::analyse(
                game,
                &stats.player_matches,
                &stats.team_matches,
                &index(),
                &query,
            );
            serde_json::to_string(&answer).unwrap_or_default()
        });
    }
    let rival = preview::next_fixture(game)
        .map(|f| {
            if f.home_team_id == club {
                f.away_team_id.clone()
            } else {
                f.home_team_id.clone()
            }
        })
        .or_else(|| {
            stats
                .team_matches
                .iter()
                .rev()
                .find(|l| l.team_id == club)
                .map(|l| l.opponent_team_id.clone())
        });
    if let Some(rival) = rival.clone() {
        read("opponent", &|| {
            let answer = preview::report_on(
                game,
                &stats.team_matches,
                &stats.player_matches,
                &index(),
                &rival,
            );
            serde_json::to_string(&answer).unwrap_or_default()
        });
    }
    let latest = stats
        .team_matches
        .iter()
        .rev()
        .find(|l| l.team_id == club)
        .map(|l| l.fixture_id.clone());
    if let Some(fixture) = latest {
        read("match", &|| {
            let answer =
                match_review::review_of(game, &stats.team_matches, &stats.player_matches, &fixture);
            serde_json::to_string(&answer).unwrap_or_default()
        });
    }
    let compared = sample_players(game, &club);
    read("compare", &|| {
        let answer =
            comparison::compare(game, &stats.player_matches, &stats.team_matches, &compared);
        serde_json::to_string(&answer).unwrap_or_default()
    });
    if timed {
        for timing in &timings {
            run.line("timing", &format!("season={season} {timing}"));
        }
    }
    let answer = comparison::compare(game, &stats.player_matches, &stats.team_matches, &compared);
    for player in &answer {
        if player.familiarity == Familiarity::Unknown {
            run.check(
                player.attributes.is_none()
                    && player.report.is_none()
                    && player.assessed_ceiling.is_none(),
                &format!(
                    "hidden figures shown for unknown player {}",
                    player.player_id
                ),
            );
        }
    }
    out.join("\n")
}

/// His own player, a player of another club and country, and a retired one when there is one:
/// each the lowest id of its kind, so the choice does not depend on how a list is ordered.
fn sample_players(game: &Game, club: &str) -> Vec<String> {
    let country_of = |team: &str| {
        game.teams
            .iter()
            .find(|t| t.id == team)
            .map(|t| t.country.clone())
    };
    let home = country_of(club);
    let own = game
        .players
        .iter()
        .filter(|p| p.team_id.as_deref() == Some(club))
        .map(|p| &p.id)
        .min()
        .cloned();
    let far = game
        .players
        .iter()
        .filter(|p| {
            p.team_id
                .as_deref()
                .is_some_and(|team| country_of(team) != home)
        })
        .map(|p| &p.id)
        .min()
        .cloned();
    let retired = game.retired_players.iter().map(|p| &p.id).min().cloned();
    [own, far, retired].into_iter().flatten().collect()
}

fn invariants(game: &Game, run: &mut Run, season: u32) {
    run.check(
        ofm_core::finances::journal::journal_matches_cash(game),
        &format!("season {season}: cash does not reconcile with the journal"),
    );
    let registry = game.teams.iter().map(|t| t.id.clone()).collect();
    let registration = long_career::registration_report(&game.players, &registry);
    run.check(
        registration.clubs_over_by_commitments == 0,
        &format!(
            "season {season}: {} clubs over 30 registration commitments",
            registration.clubs_over_by_commitments
        ),
    );
    let ids: std::collections::HashSet<&str> = game.players.iter().map(|p| p.id.as_str()).collect();
    run.check(
        ids.len() == game.players.len(),
        &format!("season {season}: a player id appears twice"),
    );
}

/// The sealed review of the season just rolled: its money adds up to the journal.
fn review(game: &Game, run: &mut Run, club: &str, season: u32) {
    let Some(review) = game.season_reviews.find(club, season) else {
        run.check(false, &format!("season {season}: no review for {club}"));
        return;
    };
    run.check(
        review.sealed,
        &format!("season {season}: review not sealed"),
    );
    let Some(money) = &review.finances else {
        run.line(
            "review",
            &format!(
                "season={season} finances=unavailable ({:?})",
                review.unavailable
            ),
        );
        return;
    };
    let held: i64 = game
        .cash_journal
        .iter()
        .filter(|p| p.club_id == club && p.date.as_str() <= review.ended_on.as_str())
        .map(|p| p.amount)
        .sum();
    let opening = money.opening_cash.unwrap_or_default();
    run.check(
        opening + money.net_cash_movement == money.closing_cash,
        &format!("season {season}: opening plus movement is not closing"),
    );
    // Posts dated on the season's last day made after the seal would differ; none should be larger
    // than the season's movement.
    run.line(
        "review",
        &format!(
            "season={season} opening={opening} net={} closing={} journal_to_end={held} arrivals={:?} departures={:?} leaderMatches={} from={}",
            money.net_cash_movement,
            money.closing_cash,
            review.transfers.as_ref().map(|t| t.arrivals.len()),
            review.transfers.as_ref().map(|t| t.departures.len()),
            review.leader_matches,
            review.started_on,
        ),
    );
    run.check(
        money.closing_cash == held,
        &format!(
            "season {season}: closing cash {} is not the journal's {held}",
            money.closing_cash
        ),
    );
}

fn save_and_reload(
    game: &Game,
    stats: &StatsState,
    run: &mut Run,
    work: &Path,
    season: u32,
) -> Result<(Game, StatsState), String> {
    let dir = work.join(format!("season-{season}"));
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let before = canonical(game);
    let before_stats = serde_json::to_string(&(&stats.player_matches, &stats.team_matches))
        .map_err(|e| e.to_string())?;
    let mut manager = SaveManager::init(&dir)?;
    let at = Instant::now();
    let id = manager.create_save_with_stats(game, stats, "acceptance")?;
    let saved = at.elapsed().as_secs_f64();
    let at = Instant::now();
    let loaded = manager.load_game(&id)?;
    let loaded_stats = manager.load_stats_state(&id)?;
    let load = at.elapsed().as_secs_f64();
    let after = canonical(&loaded);
    run.check(
        after == before,
        &format!(
            "season {season}: the reloaded world differs: {}",
            first_difference(&before, &after)
        ),
    );
    run.check(
        serde_json::to_string(&(&loaded_stats.player_matches, &loaded_stats.team_matches))
            .map_err(|e| e.to_string())?
            == before_stats,
        &format!("season {season}: the reloaded statistics differ"),
    );
    let bytes: u64 = std::fs::read_dir(&dir)
        .map_err(|e| e.to_string())?
        .flatten()
        .filter(|e| e.path().extension().is_some_and(|x| x == "db"))
        .filter_map(|e| e.metadata().ok())
        .map(|m| m.len())
        .sum();
    let reviews = serde_json::to_vec(&game.season_reviews)
        .map(|v| v.len())
        .unwrap_or(0);
    let memory = serde_json::to_vec(&game.career_memory)
        .map(|v| v.len())
        .unwrap_or(0);
    let development = serde_json::to_vec(&game.development)
        .map(|v| v.len())
        .unwrap_or(0);
    let unnamed = stats
        .team_matches
        .iter()
        .filter(|l| {
            l.competition_id.is_empty() && CompetitionScope::Competitive.admits(&l.competition)
        })
        .count();
    // Lines written before v078 that no record can place in a competition any more.
    let mut indexes = std::collections::BTreeMap::new();
    let unresolved = stats
        .team_matches
        .iter()
        .filter(|l| l.competition_id.is_empty() && l.competition.is_competitive())
        .filter(|l| {
            let index = indexes
                .entry(l.season)
                .or_insert_with(|| CompetitionIndex::of_season(game, l.season));
            index
                .resolve(ofm_core::analysis::identity::LineKey {
                    recorded: "",
                    season: l.season,
                    fixture_id: &l.fixture_id,
                    home: &l.home_team_id,
                    away: &l.away_team_id,
                })
                .is_none()
        })
        .count();
    run.line(
        "persistence",
        &format!(
            "season={season} save_s={saved:.2} load_s={load:.2} db_bytes={bytes} team_lines={} player_lines={} unnamed_competitive_lines={unnamed} unresolved={unresolved} reviews={} reviews_bytes={reviews} memory_bytes={memory} development_bytes={development} hash={:016x}",
            stats.team_matches.len(),
            stats.player_matches.len(),
            game.season_reviews.reviews.len(),
            fingerprint_hash(&fingerprint(game)),
        ),
    );
    std::fs::remove_dir_all(&dir).map_err(|e| e.to_string())?;
    Ok((loaded, loaded_stats))
}

fn main() -> Result<(), String> {
    let mut args = std::env::args().skip(1);
    let label = args.next().ok_or("label")?;
    let source = args.next().ok_or("source")?;
    let seasons: u32 = args
        .next()
        .ok_or("seasons")?
        .parse()
        .map_err(|_| "seasons")?;
    let seed: u64 = args.next().ok_or("seed")?.parse().map_err(|_| "seed")?;
    let work = PathBuf::from(args.next().ok_or("work dir")?);
    let switch_to = (args.next().as_deref() == Some("--switch-to"))
        .then(|| args.next())
        .flatten();
    std::fs::create_dir_all(&work).map_err(|e| e.to_string())?;

    let mut run = Run {
        label,
        violations: 0,
    };
    let at = Instant::now();
    let (mut game, loaded) = start(&source, seed, &work)?;
    let mut kept = Kept(loaded);
    run.line(
        "start",
        &format!(
            "club={} date={} team_lines={} seconds={:.1}",
            club_of(&game),
            game.clock.current_date.format("%Y-%m-%d"),
            kept.0.team_matches.len(),
            at.elapsed().as_secs_f64()
        ),
    );
    // A loaded save's lines predate competition ids: how many of them the records can still name.
    let mut options = RunOptions::seasons(seasons);
    options.day_path = DayPath::UserMatchLive;
    for season in 1..=seasons {
        let at = Instant::now();
        let mut day = 0;
        while !is_season_complete(&game) {
            day += 1;
            if day > options.max_days_per_season {
                run.check(false, &format!("season {season} never completed"));
                break;
            }
            play_day(&mut game, options, season, day, &mut kept).map_err(|e| e.to_string())?;
            if day == 120 {
                let before = fingerprint(&game);
                reads(&game, &kept.0, &mut run, false);
                run.check(
                    fingerprint(&game) == before,
                    "a read changed the game mid-season",
                );
            }
        }
        let club = club_of(&game);
        let label_season = season_of(&game, &kept.0).unwrap_or_default();
        let before = fingerprint(&game);
        reads(&game, &kept.0, &mut run, true);
        run.check(
            fingerprint(&game) == before,
            "a read changed the game at season end",
        );
        let review_season = game
            .league
            .as_ref()
            .map(|l| l.season)
            .unwrap_or(label_season);
        roll_season_over(&mut game, options, season, &mut kept).map_err(|e| e.to_string())?;
        run.line(
            "season",
            &format!(
                "n={season} label={review_season} days={day} seconds={:.1} players={} retired={}",
                at.elapsed().as_secs_f64(),
                game.players.len(),
                game.retired_players.len()
            ),
        );
        invariants(&game, &mut run, season);
        review(&game, &mut run, &club, review_season);

        let answers = reads(&game, &kept.0, &mut run, false);
        let (reloaded, stats) = save_and_reload(&game, &kept.0, &mut run, &work, season)?;
        game = reloaded;
        kept = Kept(stats);
        let again = reads(&game, &kept.0, &mut run, false);
        run.check(
            answers == again,
            &format!(
                "season {season}: an analysis answers differently after the reload: {}",
                parted(&answers, &again)
            ),
        );

        if season == 1
            && let Some(other) = &switch_to
        {
            let former = club_of(&game);
            let date = game.clock.current_date.format("%Y-%m-%d").to_string();
            ofm_core::firing::fire_ai_manager_for_team(&mut game, other, &date);
            ofm_core::job_offers::switch_manager_team(&mut game, other, &date)
                .map_err(|e| format!("switch: {e:?}"))?;
            let listed = ofm_core::season_review::season_review_seasons(&game, Some(&former));
            run.check(!listed.is_empty(), "the former club's reviews are gone");
            run.line(
                "switch",
                &format!("from={former} to={other} former_reviews={}", listed.len()),
            );
        }
    }
    run.line("done", &format!("violations={}", run.violations));
    if run.violations > 0 {
        std::process::exit(1);
    }
    Ok(())
}
