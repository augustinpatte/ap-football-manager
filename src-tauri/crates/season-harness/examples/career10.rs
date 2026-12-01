//! CAREER10: a complete career played through the real daily turn, with the real save path, and
//! every measure the long-career acceptance asks for written down season by season.
//!
//! `career10 <label> <fm24:CLUB_ID | generated> <seasons> <seed> <out_dir> [--delegated]
//!           [--everything] [--reload-mid N]`
//!
//! * `fm24:CLUB_ID` builds a career at that club of the FM24 world named by `APFM_WORLD_JSON`;
//!   `generated` builds the world the game ships (440 clubs).
//! * Every season ends with a save to a real SQLite file, a complete discard of the game state and a
//!   load of that file (the career continues from what the file held), timed, with the fingerprint
//!   before and after compared; `--reload-mid N` does the same in the middle of season N.
//! * `--delegated` hands every duty of the manager's club to its assistant (`DelegationMode::Full`).
//! * One `C10` line per season and kind (`finance`, `ecosystem`, `market`, `competitions`, `perf`,
//!   `persistence`) goes to stdout and to `<out_dir>/<label>.log`; `C10_VIOLATION` lines are
//!   anything the harness invariants, the lifecycle rules or the probe's own checks refused.
//!
//! The harness decides nothing: it reads public game state, and plays the days with
//! `season_harness::driver::{play_day, roll_season_over}`, the entry points the game uses.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::io::Write;
use std::time::Instant;

use chrono::NaiveDate;
use db::save_manager::SaveManager;
use domain::delegation::DelegationMode;
use domain::finance::CashKind;
use domain::league::{CompetitionType, FixtureStatus};
use domain::player::{PlayerMovementKind, SquadRole};
use domain::season::TransferWindowKind;
use domain::stats::StatsState;
use ofm_core::end_of_season::{self, EndOfSeasonSummary, is_season_complete};
use ofm_core::game::Game;
use season_harness::driver::{RunOptions, SeasonObserver, play_day, roll_season_over};
use season_harness::fingerprint::{fingerprint, first_difference};
use season_harness::fm24::{build_fm24_career, world_path_from_env};
use season_harness::invariants::Invariants;
use season_harness::lifecycle::{self, Lifecycle};
use season_harness::worlds::{Scope, WorldSpec};

fn percentile(sorted: &[f64], p: f64) -> f64 {
    if sorted.is_empty() {
        return 0.0;
    }
    sorted[((sorted.len() - 1) as f64 * p).round() as usize]
}

fn sorted(mut values: Vec<f64>) -> Vec<f64> {
    values.sort_by(f64::total_cmp);
    values
}

fn p(values: &[f64]) -> String {
    format!(
        "p1={:.0} p5={:.0} p50={:.0} p95={:.0} p99={:.0} min={:.0} max={:.0}",
        percentile(values, 0.01),
        percentile(values, 0.05),
        percentile(values, 0.5),
        percentile(values, 0.95),
        percentile(values, 0.99),
        values.first().copied().unwrap_or(0.0),
        values.last().copied().unwrap_or(0.0)
    )
}

fn date(text: &str) -> Option<NaiveDate> {
    NaiveDate::parse_from_str(text, "%Y-%m-%d").ok()
}

struct Log {
    label: String,
    file: std::fs::File,
}

impl Log {
    fn line(&mut self, kind: &str, season: u32, body: &str) {
        let line = format!("C10|{}|{}|{}|{}", self.label, kind, season, body);
        println!("{line}");
        let _ = writeln!(self.file, "{line}");
    }

    fn violation(&mut self, season: u32, what: &str) {
        let line = format!("C10_VIOLATION|{}|{}|{}", self.label, season, what);
        println!("{line}");
        let _ = writeln!(self.file, "{line}");
    }
}

/// Reads the season's picture just before the rollover, and times the days.
struct Probe {
    log: Log,
    user: String,
    /// The calendar year the career's season labels count from.
    season_number: u32,
    day_times: Vec<f64>,
    window_day_times: Vec<f64>,
    last_day: Instant,
    first_day_of_season: Instant,
    previous_ids: HashSet<String>,
    seen_moves: HashMap<String, usize>,
    season_start_date: Option<NaiveDate>,
    rollover_started: Option<Instant>,
    rollover_secs: Vec<f64>,
    rss_mb: Vec<f64>,
    previous_clubs_of_user: usize,
    first_cash: HashMap<String, i64>,
}

impl Probe {
    fn new(game: &Game, log: Log) -> Self {
        Self {
            log,
            user: game.manager.team_id.clone().unwrap_or_default(),
            season_number: 0,
            day_times: Vec::new(),
            window_day_times: Vec::new(),
            last_day: Instant::now(),
            first_day_of_season: Instant::now(),
            previous_ids: game.players.iter().map(|p| p.id.clone()).collect(),
            seen_moves: game
                .players
                .iter()
                .map(|p| (p.id.clone(), p.movement_history.len()))
                .collect(),
            season_start_date: None,
            rollover_started: None,
            rollover_secs: Vec::new(),
            rss_mb: Vec::new(),
            previous_clubs_of_user: game.teams.len(),
            first_cash: game
                .teams
                .iter()
                .map(|t| (t.id.clone(), t.finance))
                .collect(),
        }
    }

    fn window_kind_of(game: &Game, when: NaiveDate) -> &'static str {
        let Some(anchor) = game.transfer_calendar_anchor.as_deref().and_then(date) else {
            return "unpinned";
        };
        match ofm_core::transfer_windows::window_containing(anchor, when).map(|w| w.kind) {
            Some(TransferWindowKind::Summer) => "summer",
            Some(TransferWindowKind::Winter) => "winter",
            None => "closed",
        }
    }

    fn rss() -> f64 {
        std::process::Command::new("ps")
            .args(["-o", "rss=", "-p", &std::process::id().to_string()])
            .output()
            .ok()
            .and_then(|out| String::from_utf8(out.stdout).ok())
            .and_then(|text| text.trim().parse::<f64>().ok())
            .map_or(0.0, |kb| kb / 1024.0)
    }

    fn finance(&mut self, game: &Game, season: u32) {
        let cash: Vec<f64> = sorted(game.teams.iter().map(|t| t.finance as f64 / 1e6).collect());
        let wage_bills = ofm_core::finances::wage_bills_by_club(game);
        let ratios: Vec<f64> = sorted(
            game.teams
                .iter()
                .filter(|t| t.wage_budget > 0)
                .map(|t| wage_bills.get(&t.id).copied().unwrap_or(0) as f64 / t.wage_budget as f64)
                .collect(),
        );
        let debts = game.teams.iter().filter(|t| t.finance < 0).count();
        let over110 = ratios.iter().filter(|r| **r > 1.10).count();
        let reconciles = ofm_core::finances::journal::journal_matches_cash(game);
        if !reconciles {
            self.log
                .violation(season, "cash does not reconcile with the journal");
        }
        // The season's journal, by kind, over every club.
        let mut by_kind: BTreeMap<String, (usize, i64)> = BTreeMap::new();
        let mut by_club: HashMap<&str, (i64, i64)> = HashMap::new();
        for post in game.cash_journal.iter() {
            if post.kind == CashKind::OpeningBalance {
                continue;
            }
            let entry = by_kind.entry(format!("{:?}", post.kind)).or_default();
            entry.0 += 1;
            entry.1 += post.amount;
            let club = by_club.entry(post.club_id.as_str()).or_default();
            if post.amount >= 0 {
                club.0 += post.amount;
            } else {
                club.1 += post.amount;
            }
        }
        let kinds = by_kind
            .iter()
            .map(|(kind, (n, sum))| format!("{kind}:{n}:{:.1}M", *sum as f64 / 1e6))
            .collect::<Vec<_>>()
            .join(",");
        let net: Vec<f64> = sorted(
            by_club
                .values()
                .map(|(income, spend)| (income + spend) as f64 / 1e6)
                .collect(),
        );
        let values: Vec<f64> = sorted(
            game.players
                .iter()
                .filter(|p| p.squad_role == SquadRole::Senior && p.team_id.is_some())
                .map(|p| p.market_value as f64 / 1e3)
                .collect(),
        );
        let user_cash = game
            .teams
            .iter()
            .find(|t| t.id == self.user)
            .map_or(0.0, |t| t.finance as f64 / 1e6);
        self.log.line(
            "finance",
            season,
            &format!(
                "clubs={} cash_M[{}] debt_clubs={} wage_ratio[p50={:.2} p95={:.2} max={:.2}] over110={} reconciles={} \
                 journal_by_kind[{}] net_M[{}] senior_value_k[{}] user_cash_M={:.1}",
                game.teams.len(),
                p(&cash),
                debts,
                percentile(&ratios, 0.5),
                percentile(&ratios, 0.95),
                ratios.last().copied().unwrap_or(0.0),
                over110,
                reconciles,
                kinds,
                p(&net),
                p(&values),
                user_cash,
            ),
        );
    }

    fn ecosystem(&mut self, game: &Game, season: u32) {
        let mut seniors = 0usize;
        let mut youth = 0usize;
        let mut unregistered = 0usize;
        let mut free_agents = 0usize;
        let mut ages = Vec::new();
        let mut ovrs = Vec::new();
        let today = game.clock.current_date.date_naive();
        let mut groups_by_club: HashMap<&str, [usize; 4]> = HashMap::new();
        for player in game.players.iter().filter(|p| !p.retired) {
            match (&player.team_id, player.squad_role) {
                (None, _) => free_agents += 1,
                (Some(_), SquadRole::Senior) => seniors += 1,
                (Some(_), SquadRole::Youth) => youth += 1,
                (Some(_), SquadRole::Unregistered) => unregistered += 1,
            }
            if player.team_id.is_some() && player.squad_role == SquadRole::Senior {
                ages.push(f64::from(domain::age::age_on_or_unknown(
                    today,
                    &player.date_of_birth,
                )));
                ovrs.push(f64::from(player.ovr));
                if let Some(club) = player.team_id.as_deref() {
                    let group = match player.position.to_group_position() {
                        domain::player::Position::Goalkeeper => 0,
                        domain::player::Position::Defender => 1,
                        domain::player::Position::Midfielder => 2,
                        _ => 3,
                    };
                    groups_by_club.entry(club).or_default()[group] += 1;
                }
            }
        }
        let ages = sorted(ages);
        let ovrs = sorted(ovrs);
        let mut groups_min = [usize::MAX; 4];
        for (club, groups) in &groups_by_club {
            if *club == self.user.as_str() {
                continue;
            }
            for (slot, count) in groups.iter().enumerate() {
                groups_min[slot] = groups_min[slot].min(*count);
            }
        }
        let retired_now = game
            .retired_players
            .iter()
            .filter(|r| r.retired_season as i64 == i64::from(end_of_season_year(game)))
            .count();
        let new_ids = game
            .players
            .iter()
            .filter(|p| !self.previous_ids.contains(&p.id))
            .count();
        let youth_new = game
            .players
            .iter()
            .filter(|p| !self.previous_ids.contains(&p.id) && p.team_id.is_some())
            .count();
        self.previous_ids = game.players.iter().map(|p| p.id.clone()).collect();
        let top_ups = game.squad_floor_top_ups.len();
        // Registration commitments of every club: registered + places held for loanees + pending.
        let over_limit = game
            .teams
            .iter()
            .filter(|t| {
                let capacity = ofm_core::contracts::squad_capacity(game, &t.id);
                capacity.registered_seniors > capacity.senior_limit
            })
            .count();
        let unreg_clubs = {
            let mut clubs: HashSet<&str> = HashSet::new();
            for p in game
                .players
                .iter()
                .filter(|p| p.squad_role == SquadRole::Unregistered && !p.retired)
            {
                if let Some(c) = p.team_id.as_deref() {
                    clubs.insert(c);
                }
            }
            clubs.len()
        };
        self.log.line(
            "ecosystem",
            season,
            &format!(
                "players={} seniors={} youth={} unregistered={} (clubs {}) free_agents={} retired_total={} retired_this_year={} \
                 new_players={} (with club {}) over_limit_clubs={} age_seniors[p5={:.0} p50={:.0} p95={:.0}] \
                 ovr_seniors[p5={:.0} p50={:.0} p95={:.0} max={:.0}] min_group_seniors_ai[gk={} def={} mid={} fwd={}] floor_top_ups_total={}",
                game.players.len(),
                seniors,
                youth,
                unregistered,
                unreg_clubs,
                free_agents,
                game.retired_players.len(),
                retired_now,
                new_ids,
                youth_new,
                over_limit,
                percentile(&ages, 0.05),
                percentile(&ages, 0.5),
                percentile(&ages, 0.95),
                percentile(&ovrs, 0.05),
                percentile(&ovrs, 0.5),
                percentile(&ovrs, 0.95),
                ovrs.last().copied().unwrap_or(0.0),
                groups_min[0],
                groups_min[1],
                groups_min[2],
                groups_min[3],
                top_ups,
            ),
        );
        if groups_min.contains(&0) {
            let active = game.active_team_ids();
            let empty: Vec<String> = groups_by_club
                .iter()
                .filter(|(club, groups)| **club != self.user.as_str() && groups.contains(&0))
                .take(8)
                .map(|(club, groups)| {
                    let in_scope = active
                        .as_ref()
                        .is_none_or(|ids| ids.contains(&club.to_string()));
                    format!("{club}{groups:?} in_scope={in_scope}")
                })
                .collect();
            self.log.line("empty_groups", season, &empty.join(" ; "));
            self.log
                .violation(season, "an AI club has no senior in a position group");
        }
        if over_limit > 0 {
            self.log.violation(
                season,
                &format!("{over_limit} clubs have more than 30 registered seniors"),
            );
        }
    }

    fn market(&mut self, game: &Game, season: u32) {
        let mut per_window: BTreeMap<&str, [usize; 5]> = BTreeMap::new();
        let mut fee_ratios: Vec<f64> = Vec::new();
        let mut cross_border = 0usize;
        let mut permanent = 0usize;
        let mut user_involved = 0usize;
        let country_of: HashMap<&str, &str> = game
            .teams
            .iter()
            .map(|t| (t.id.as_str(), t.country.as_str()))
            .collect();
        let mut renewals = 0usize;
        let mut reassignments = 0usize;
        for player in &game.players {
            let before = self.seen_moves.get(&player.id).copied().unwrap_or(0);
            for entry in player.movement_history.iter().skip(before) {
                let when = date(&entry.date);
                let window = when.map_or("unknown", |d| Self::window_kind_of(game, d));
                let slot = per_window.entry(window).or_default();
                match entry.kind {
                    PlayerMovementKind::PermanentTransfer => {
                        slot[0] += 1;
                        permanent += 1;
                        if let Some(fee) = entry.fee
                            && fee > 0
                            && player.market_value > 0
                        {
                            fee_ratios.push(fee as f64 / player.market_value as f64);
                        }
                        let from = entry
                            .from_team_id
                            .as_deref()
                            .and_then(|t| country_of.get(t));
                        let to = entry.to_team_id.as_deref().and_then(|t| country_of.get(t));
                        if from.is_some() && to.is_some() && from != to {
                            cross_border += 1;
                        }
                    }
                    PlayerMovementKind::LoanStart => slot[1] += 1,
                    PlayerMovementKind::Released => slot[2] += 1,
                    PlayerMovementKind::AcademyReassignment => {
                        slot[3] += 1;
                        reassignments += 1;
                    }
                    PlayerMovementKind::Renewal => renewals += 1,
                    _ => slot[4] += 1,
                }
                let involves_user = entry.from_team_id.as_deref() == Some(self.user.as_str())
                    || entry.to_team_id.as_deref() == Some(self.user.as_str());
                if involves_user
                    && matches!(
                        entry.kind,
                        PlayerMovementKind::PermanentTransfer
                            | PlayerMovementKind::LoanStart
                            | PlayerMovementKind::AcademyReassignment
                    )
                {
                    user_involved += 1;
                }
            }
            self.seen_moves
                .insert(player.id.clone(), player.movement_history.len());
        }
        let fee_ratios = sorted(fee_ratios);
        let windows = per_window
            .iter()
            .map(|(w, c)| {
                format!(
                    "{w}:transfers={} loans={} released={} academy={} other={}",
                    c[0], c[1], c[2], c[3], c[4]
                )
            })
            .collect::<Vec<_>>()
            .join(" | ");
        // Contract lengths of the seniors under contract.
        let today = game.clock.current_date.date_naive();
        let mut years: Vec<f64> = Vec::new();
        for player in game
            .players
            .iter()
            .filter(|p| p.team_id.is_some() && !p.retired)
        {
            if let Some(end) = player.contract_end().and_then(date) {
                years.push((end - today).num_days() as f64 / 365.25);
            }
        }
        let years = sorted(years);
        self.log.line(
            "market",
            season,
            &format!(
                "windows[{}] permanent={} cross_border={} fee_to_value[p10={:.2} p50={:.2} p90={:.2} max={:.2}] renewals={} \
                 academy_reassignments={} contract_years_left[p5={:.1} p50={:.1} p95={:.1}] user_club_moves_it_did_not_ask_for={}",
                windows,
                permanent,
                cross_border,
                percentile(&fee_ratios, 0.1),
                percentile(&fee_ratios, 0.5),
                percentile(&fee_ratios, 0.9),
                fee_ratios.last().copied().unwrap_or(0.0),
                renewals,
                reassignments,
                percentile(&years, 0.05),
                percentile(&years, 0.5),
                percentile(&years, 0.95),
                user_involved,
            ),
        );
        let _ = self.previous_clubs_of_user;
    }

    fn competitions(&mut self, game: &Game, season: u32) {
        let mut parts = Vec::new();
        let mut incomplete = 0usize;
        for competition in game.competitions.iter() {
            let total = competition.fixtures.len();
            let done = competition
                .fixtures
                .iter()
                .filter(|f| f.status == FixtureStatus::Completed)
                .count();
            let counts_league = competition
                .fixtures
                .iter()
                .filter(|f| f.counts_for_league_standings())
                .count();
            if competition.kind == CompetitionType::League && done < total {
                incomplete += 1;
            }
            parts.push(format!(
                "{}:{}/{}:{}",
                competition.id, done, total, counts_league
            ));
        }
        let rest = season_harness::calendar::unplayed_clashes(game).len();
        let dup_ids = lifecycle::fixture_ids_unique(game).len();
        let dup_pairs = lifecycle::league_pairings_not_duplicated(game).len();
        let table_mismatch = lifecycle::standings_match_results(game).len();
        let backwards = lifecycle::postponements_move_forward(game).len();
        for (what, n) in [
            ("duplicate fixture ids", dup_ids),
            ("duplicated league pairings", dup_pairs),
            ("table does not match results", table_mismatch),
            ("a postponement moved backwards", backwards),
        ] {
            if n > 0 {
                self.log.violation(season, &format!("{what}: {n}"));
            }
        }
        self.log.line(
            "competitions",
            season,
            &format!(
                "competitions={} leagues_not_complete={} rest_clashes_unplayed={} duplicate_ids={} duplicate_pairings={} table_mismatch={} archive_editions={} detail[{}]",
                parts.len(),
                incomplete,
                rest,
                dup_ids,
                dup_pairs,
                table_mismatch,
                game.edition_archive.len(),
                parts.join(" "),
            ),
        );
    }

    fn perf(&mut self, season: u32) {
        let times = sorted(self.day_times.clone());
        let windows = sorted(self.window_day_times.clone());
        self.log.line(
            "perf",
            season,
            &format!(
                "days={} day_ms[p50={:.1} p95={:.1} p99={:.1} max={:.1}] window_days={} window_day_ms[p50={:.1} p95={:.1} max={:.1}] rss_mb={:.0}",
                times.len(),
                percentile(&times, 0.5) * 1e3,
                percentile(&times, 0.95) * 1e3,
                percentile(&times, 0.99) * 1e3,
                times.last().copied().unwrap_or(0.0) * 1e3,
                windows.len(),
                percentile(&windows, 0.5) * 1e3,
                percentile(&windows, 0.95) * 1e3,
                windows.last().copied().unwrap_or(0.0) * 1e3,
                Self::rss(),
            ),
        );
        self.day_times.clear();
        self.window_day_times.clear();
    }
}

fn end_of_season_year(game: &Game) -> i32 {
    use chrono::Datelike;
    game.clock.current_date.year()
}

impl SeasonObserver for Probe {
    fn on_day_end(&mut self, game: &Game, _season: u32, _day: u32) {
        let seconds = self.last_day.elapsed().as_secs_f64();
        self.last_day = Instant::now();
        self.day_times.push(seconds);
        if game.season_context.transfer_window.status
            != domain::season::TransferWindowStatus::Closed
        {
            self.window_day_times.push(seconds);
        }
    }

    fn on_before_rollover(&mut self, game: &Game, _season: u32) {
        self.season_number += 1;
        let season = self.season_number;
        self.finance(game, season);
        self.ecosystem(game, season);
        self.market(game, season);
        self.competitions(game, season);
        self.perf(season);
        self.rollover_started = Some(Instant::now());
        let _ = (
            &self.season_start_date,
            &self.first_day_of_season,
            &self.first_cash,
            &self.rss_mb,
        );
    }

    fn on_season_end(&mut self, _game: &Game, summary: &EndOfSeasonSummary, _season: u32) {
        if let Some(started) = self.rollover_started.take() {
            let secs = started.elapsed().as_secs_f64();
            self.rollover_secs.push(secs);
            self.log.line(
                "rollover",
                self.season_number,
                &format!(
                    "rollover_s={secs:.2} champion_known={}",
                    !summary.league_name.is_empty()
                ),
            );
        }
        self.last_day = Instant::now();
    }
}

fn main() {
    let mut args = std::env::args().skip(1);
    let label = args.next().expect("label");
    let spec = args.next().expect("fm24:CLUB or generated");
    let seasons: u32 = args.next().expect("seasons").parse().expect("number");
    let seed: u64 = args.next().expect("seed").parse().expect("number");
    let out_dir = std::path::PathBuf::from(args.next().expect("out dir"));
    let rest: Vec<String> = args.collect();
    let flag = |name: &str| rest.iter().any(|a| a == name);
    let reload_mid: Option<u32> = rest
        .iter()
        .position(|a| a == "--reload-mid")
        .and_then(|i| rest.get(i + 1))
        .and_then(|s| s.parse().ok());
    std::fs::create_dir_all(&out_dir).expect("output folder");
    let _ = std::fs::remove_file(out_dir.join(format!("{label}.log")));
    let file = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(out_dir.join(format!("{label}.log")))
        .expect("log file");
    let mut log = Log {
        label: label.clone(),
        file,
    };

    let started = Instant::now();
    let mut game = if let Some(club) = spec.strip_prefix("fm24:") {
        let path = world_path_from_env().expect("APFM_WORLD_JSON is not set");
        let mut game = build_fm24_career(&path, club, seed).expect("career builds");
        if flag("--everything") {
            game.active_region_ids.clear();
            game.active_competition_ids.clear();
        }
        game
    } else {
        let mut world = WorldSpec::shipped(seed);
        if flag("--everything") {
            world.scope = Scope::Everything;
        }
        world.build().expect("generated world builds")
    };
    let startup = started.elapsed().as_secs_f64();
    let user = game.manager.team_id.clone().unwrap_or_default();
    let user_name = game
        .teams
        .iter()
        .find(|t| t.id == user)
        .map_or_else(String::new, |t| {
            format!(
                "{} (rep {}, finance {:.1}M)",
                t.name,
                t.reputation,
                t.finance as f64 / 1e6
            )
        });
    log.line(
        "start",
        0,
        &format!(
            "spec={spec} seed={seed} seasons={seasons} club={user} {user_name} clubs={} players={} competitions={} startup_s={startup:.2} delegated={} everything={} anchor={:?}",
            game.teams.len(),
            game.players.len(),
            game.competitions.len(),
            flag("--delegated"),
            flag("--everything"),
            game.transfer_calendar_anchor,
        ),
    );
    if flag("--delegated") {
        game.delegation.apply_mode(DelegationMode::Full);
    }

    let save_dir = out_dir.join(format!("{label}-saves"));
    let _ = std::fs::remove_dir_all(&save_dir);
    let mut saves = SaveManager::init(&save_dir).expect("save folder");
    let save_id = saves
        .create_save_with_stats(&game, &StatsState::default(), &label)
        .expect("the opening save");
    let mut invariants = Invariants::new(&game);
    let mut lifecycle = Lifecycle::new(&game);
    let mut probe = Probe::new(
        &game,
        Log {
            label: label.clone(),
            file: std::fs::OpenOptions::new()
                .append(true)
                .open(out_dir.join(format!("{label}.log")))
                .expect("log file"),
        },
    );
    let options = RunOptions::seasons(seasons);

    for season in 1..=seasons {
        let mut day = 0;
        let mut reloaded_mid = false;
        while !is_season_complete(&game) {
            day += 1;
            if day > options.max_days_per_season {
                log.violation(season, "the season did not complete within the day cap");
                break;
            }
            let mut watch = (&mut invariants, &mut (&mut lifecycle, &mut probe));
            if let Err(error) = play_day(&mut game, options, season, day, &mut watch) {
                log.violation(season, &format!("play_day failed: {error}"));
                return finish(&mut log, &invariants, &lifecycle);
            }
            if reload_mid == Some(season) && !reloaded_mid && day == 150 {
                reloaded_mid = true;
                game = save_and_reopen(
                    &mut saves,
                    &save_dir,
                    &save_id,
                    game,
                    &mut log,
                    season,
                    "mid-season",
                );
            }
        }
        let mut watch = (&mut invariants, &mut (&mut lifecycle, &mut probe));
        if let Err(error) = roll_season_over(&mut game, options, season, &mut watch) {
            log.violation(season, &format!("rollover failed: {error}"));
            return finish(&mut log, &invariants, &lifecycle);
        }
        game = save_and_reopen(
            &mut saves,
            &save_dir,
            &save_id,
            game,
            &mut log,
            season,
            "season-end",
        );
        let size = std::fs::metadata(saves.save_db_path(&save_id).expect("save path"))
            .map_or(0, |m| m.len());
        log.line(
            "size",
            season,
            &format!("save_file_mb={:.2}", size as f64 / 1048576.0),
        );
        let _ = end_of_season::is_season_complete(&game);
    }
    finish(&mut log, &invariants, &lifecycle);
    println!(
        "C10_DONE {label} total_s={:.1} rollover_s={:?}",
        started.elapsed().as_secs_f64(),
        probe.rollover_secs
    );
}

/// Save to the real SQLite file, discard every in-memory structure of the game and load the file:
/// the career goes on from what the file held. Returns the loaded game.
fn save_and_reopen(
    saves: &mut SaveManager,
    save_dir: &std::path::Path,
    save_id: &str,
    game: Game,
    log: &mut Log,
    season: u32,
    stage: &str,
) -> Game {
    let before = fingerprint(&game);
    // One number per season to compare two builds of the game on the same seed: equal numbers
    // mean the careers were identical (FNV-1a over the fingerprint text).
    let hash = season_harness::fingerprint::fingerprint_hash(&before);
    log.line(
        "fingerprint",
        season,
        &format!("stage={stage} fnv={hash:016x}"),
    );
    let edition_archive = game.edition_archive.clone();
    let retired = game.retired_players.clone();
    let archived = game.archived_messages.clone();
    let started = Instant::now();
    let stats = StatsState::default();
    saves
        .save_game_with_stats(&game, &stats, save_id)
        .expect("the save succeeds");
    let save_s = started.elapsed().as_secs_f64();
    drop(game);
    let started = Instant::now();
    let mut reopened = SaveManager::init(save_dir).expect("the folder reopens");
    let loaded = reopened.load_game(save_id).expect("the save loads");
    let load_s = started.elapsed().as_secs_f64();
    let after = fingerprint(&loaded);
    // A reload is judged on what the game holds, not on a session diagnostic or on the order the
    // competitions are listed in: the squad-floor top-up log is never saved (the lifecycle suite
    // leaves it out too), and the saved competitions come back in a stable order that need not be
    // the order they were created in. An order difference is reported on its own line.
    let canonical = |text: &str| {
        let mut lines: Vec<&str> = text.lines().filter(|l| !l.starts_with("top_up ")).collect();
        lines.sort_unstable();
        lines.join("\n")
    };
    let (before_c, after_c) = (canonical(&before), canonical(&after));
    let order_changed = {
        let order = |text: &str| -> Vec<String> {
            text.lines()
                .filter(|l| l.starts_with("competition "))
                .map(str::to_string)
                .collect()
        };
        order(&before) != order(&after)
    };
    let difference = (before_c != after_c).then(|| first_difference(&before_c, &after_c));
    log.line(
        "persistence",
        season,
        &format!(
            "stage={stage} save_s={save_s:.2} load_s={load_s:.2} identical={} competition_order_changed={order_changed} archive_kept={} retired_kept={}",
            difference.is_none(),
            loaded.edition_archive.len() == edition_archive.len(),
            loaded.retired_players.len() == retired.len(),
        ),
    );
    if let Some(difference) = difference {
        log.violation(
            season,
            &format!("{stage}: a reload changed the game: {difference}"),
        );
    }
    let _ = archived;
    loaded
}

fn finish(log: &mut Log, invariants: &Invariants, lifecycle: &Lifecycle) {
    log.line(
        "verdict",
        0,
        &format!(
            "invariants_clean={} lifecycle_clean={}",
            invariants.is_clean(),
            lifecycle.is_clean()
        ),
    );
    if !invariants.is_clean() {
        for line in invariants.report().lines().take(40) {
            log.violation(0, &format!("invariant: {line}"));
        }
    }
    if !lifecycle.is_clean() {
        for line in lifecycle.report().lines().take(40) {
            log.violation(0, &format!("lifecycle: {line}"));
        }
    }
}
