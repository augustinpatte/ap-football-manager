//! CAREER10: a complete career played through the real daily turn, with the real save path, and
//! every measure the long-career acceptance asks for written down season by season.
//!
//! `long_career_study <label> <fm24:CLUB_ID | generated> <seasons> <seed> <out_dir> [--delegated]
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

use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::io::Write;
use std::rc::Rc;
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
use season_harness::economic_health::EconomicHealth;
use season_harness::fingerprint::{fingerprint, first_difference};
use season_harness::fm24::{build_fm24_career, world_path_from_env};
use season_harness::invariants::Invariants;
use season_harness::lifecycle::{self, Lifecycle};
use season_harness::long_career::{self, FlowTable, JournalTotals, SizeClass};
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

/// One sink for the whole run: the driver and the probe write through clones of the same handle.
/// (Two separately opened handles on one file lost the probe's early seasons in the CAREER10 runs.)
/// Every line is flushed as it is written, so a killed run keeps what it measured.
#[derive(Clone)]
struct Log {
    label: String,
    file: Rc<RefCell<std::fs::File>>,
}

impl Log {
    fn emit(&self, line: &str) {
        println!("{line}");
        let mut file = self.file.borrow_mut();
        if let Err(error) = writeln!(file, "{line}").and_then(|()| file.flush()) {
            eprintln!("C10 log write failed: {error}");
        }
    }

    fn line(&self, kind: &str, season: u32, body: &str) {
        self.emit(&format!("C10|{}|{}|{}|{}", self.label, kind, season, body));
    }

    fn violation(&self, season: u32, what: &str) {
        self.emit(&format!("C10_VIOLATION|{}|{}|{}", self.label, season, what));
    }
}

/// A European competition's state, as the probe compares it day to day: fixtures, stage, champion,
/// prize payments posted, season, the draw's refusal, how many draws were refused.
type EuroState = (
    usize,
    String,
    Option<String>,
    usize,
    u32,
    Option<String>,
    u32,
);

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
    /// The player ids after the previous rollover (at the start: the opening world).
    ids_after_previous_rollover: HashSet<String>,
    ids_before_rollover: HashSet<String>,
    /// The authoritative club registry (`Game::teams`) at the start: external borrowers and
    /// outside clubs are never counted as simulated clubs.
    registry: HashSet<String>,
    classes: HashMap<String, SizeClass>,
    journal_after_previous_rollover: JournalTotals,
    system_cash_after_previous_rollover: i64,
    seen_moves: HashMap<String, usize>,
    season_start_date: Option<NaiveDate>,
    rollover_started: Option<Instant>,
    rollover_secs: Vec<f64>,
    rss_mb: Vec<f64>,
    /// The European competitions as of the previous day.
    euro_seen: BTreeMap<String, EuroState>,
    /// `market_participation()` at the end of the previous day, and the season's days summed by calendar window.
    participation_seen: [u64; ofm_core::transfers::PARTICIPATION_COUNTERS],
    participation_by_window:
        BTreeMap<&'static str, [u64; ofm_core::transfers::PARTICIPATION_COUNTERS]>,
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
            ids_after_previous_rollover: game.players.iter().map(|p| p.id.clone()).collect(),
            ids_before_rollover: HashSet::new(),
            registry: game.teams.iter().map(|t| t.id.clone()).collect(),
            classes: long_career::size_classes(
                &game
                    .teams
                    .iter()
                    .map(|t| (t.id.clone(), t.reputation))
                    .collect::<Vec<_>>(),
            ),
            journal_after_previous_rollover: JournalTotals::read(&game.cash_journal),
            system_cash_after_previous_rollover: game.teams.iter().map(|t| t.finance).sum(),
            seen_moves: game
                .players
                .iter()
                .map(|p| (p.id.clone(), p.movement_history.len()))
                .collect(),
            season_start_date: None,
            rollover_started: None,
            rollover_secs: Vec::new(),
            rss_mb: Vec::new(),
            euro_seen: BTreeMap::new(),
            participation_seen: ofm_core::transfers::market_participation(),
            participation_by_window: BTreeMap::new(),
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
                if let Some(club) = player
                    .team_id
                    .as_deref()
                    .filter(|club| self.registry.contains(*club))
                {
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
        let in_scope = game.active_team_ids();
        for (club, groups) in &groups_by_club {
            if *club == self.user.as_str()
                || in_scope.as_ref().is_some_and(|ids| !ids.contains(*club))
            {
                continue;
            }
            for (slot, count) in groups.iter().enumerate() {
                groups_min[slot] = groups_min[slot].min(*count);
            }
        }
        let top_ups = game.squad_floor_top_ups.len();
        // Registered seniors and full registration commitments are different numbers: a club
        // with 29 registered seniors that holds three return places is over the limit.
        let registration = long_career::registration_report(&game.players, &self.registry);
        let over_limit = registration.clubs_over_by_commitments;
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
                "players={} seniors={} youth={} unregistered={} (clubs {}) free_agents={} retired_total={} \
                 over_limit_clubs_by_commitments={} over_limit_clubs_by_registration={} age_seniors[p5={:.0} p50={:.0} p95={:.0}] \
                 ovr_seniors[p5={:.0} p50={:.0} p95={:.0} max={:.0}] min_group_seniors_ai[gk={} def={} mid={} fwd={}] floor_top_ups_total={}",
                game.players.len(),
                seniors,
                youth,
                unregistered,
                unreg_clubs,
                free_agents,
                game.retired_players.len(),
                over_limit,
                registration.clubs_over_by_registration,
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
        // Thin squads are reported with their scope. Only a club that is simulated in full, or the
        // manager can meet, is a violation: a dormant club is held at its opening state by design.
        let thin = long_career::clubs_missing_a_position_group(
            &game.players,
            &self.registry,
            in_scope.as_ref(),
        );
        if !thin.is_empty() {
            let listed: Vec<String> = thin
                .iter()
                .take(12)
                .map(|(club, groups, simulated)| format!("{club}{groups:?} in_scope={simulated}"))
                .collect();
            // The manager's own club is the manager's to fill (the harness's manager decides nothing).
            let simulated_thin = thin
                .iter()
                .filter(|(club, _, simulated)| *simulated && *club != self.user)
                .count();
            self.log.line(
                "empty_groups",
                season,
                &format!(
                    "thin_clubs={} of_which_in_scope={simulated_thin} {}",
                    thin.len(),
                    listed.join(" ; ")
                ),
            );
            if simulated_thin > 0 {
                self.log.violation(
                    season,
                    "a club simulated in full has no senior in a position group",
                );
            }
        }
        if over_limit > 0 {
            self.log.violation(
                season,
                &format!("{over_limit} clubs have more than 30 full registration commitments"),
            );
        }
    }

    fn market(&mut self, game: &Game, season: u32) {
        let mut per_window: BTreeMap<&str, [usize; 5]> = BTreeMap::new();
        // transfers, free-agent signings, loans, releases, released-within-180d-of-arriving, sold-within-180d
        let mut per_month_window: BTreeMap<&str, [usize; 6]> = BTreeMap::new();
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
            for (index, entry) in player.movement_history.iter().enumerate().skip(before) {
                let when = date(&entry.date);
                // Version-agnostic calendar reading, so a baseline build (which has no winter
                // window) and this one are bucketed identically.
                let month_window = when.map_or("unknown", month_window_of);
                let monthly = per_month_window.entry(month_window).or_default();
                match entry.kind {
                    PlayerMovementKind::PermanentTransfer => monthly[0] += 1,
                    PlayerMovementKind::FreeAgentSigning => monthly[1] += 1,
                    PlayerMovementKind::LoanStart => monthly[2] += 1,
                    PlayerMovementKind::Released => monthly[3] += 1,
                    _ => {}
                }
                if matches!(
                    entry.kind,
                    PlayerMovementKind::Released | PlayerMovementKind::PermanentTransfer
                ) && let Some(when) = when
                    && let Some(club) = entry.from_team_id.as_deref()
                    && arrived_within(&player.movement_history[..index], club, when, 180)
                {
                    // A player the club acquired in the last 180 days and is already selling
                    // or releasing: a purchase that added nothing lasting.
                    match entry.kind {
                        PlayerMovementKind::Released => monthly[4] += 1,
                        _ => monthly[5] += 1,
                    }
                }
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
        let calendar_windows = per_month_window
            .iter()
            .map(|(w, c)| {
                format!(
                    "{w}:transfers={} free_agent_signings={} loans={} releases={} released_within_180d_of_arriving={} sold_within_180d_of_arriving={}",
                    c[0], c[1], c[2], c[3], c[4], c[5]
                )
            })
            .collect::<Vec<_>>()
            .join(" | ");
        self.log
            .line("market_calendar", season, &format!("[{calendar_windows}]"));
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

    fn retired_ids(game: &Game) -> HashSet<String> {
        game.retired_players.iter().map(|r| r.id.clone()).collect()
    }

    fn population_line(&self, label: &str, season: u32, flow: &long_career::PopulationFlow) {
        self.log.line(
            label,
            season,
            &format!(
                "opening={} +newgens={} +promoted_from_registry={} -retired={} -other_removed={} closing={} reconciles={}",
                flow.opening,
                flow.newgens,
                flow.promoted_from_registry,
                flow.retired,
                flow.other_removed,
                flow.closing,
                flow.reconciles(),
            ),
        );
    }

    fn census_line(&mut self, game: &Game, season: u32) {
        let in_scope = game.active_team_ids();
        let census = long_career::census(&game.players, &self.registry, in_scope.as_ref());
        let registration = long_career::registration_report(&game.players, &self.registry);
        self.log.line(
            "census",
            season,
            &format!(
                "registry_clubs={} in_scope_clubs={} dormant_clubs={} in_scope[seniors={} academy={} unregistered={}] \
                 dormant[seniors={} academy={} unregistered={}] external_borrowers={} external_registry_players={} \
                 genuine_free_agents={} national_pool={} retired_in_active_list={} retired_archive={}",
                census.registry_clubs,
                census.in_scope_clubs,
                census.dormant_clubs,
                census.in_scope.seniors,
                census.in_scope.academy,
                census.in_scope.unregistered,
                census.dormant.seniors,
                census.dormant.academy,
                census.dormant.unregistered,
                census.external_borrowers,
                census.external_registry_players,
                census.genuine_free_agents,
                census.national_pool,
                census.retired_in_active_list,
                game.retired_players.len(),
            ),
        );
        self.log.line(
            "registration",
            season,
            &format!(
                "registered_seniors={} held_loan_return_places={} pending_purchases={} pending_loans={} full_commitments={} \
                 clubs_over_by_registration={} clubs_over_by_commitments={} recruitment_capacity={} clubs_with_capacity={}/{}",
                registration.registered_seniors,
                registration.held_loan_return_places,
                registration.pending_purchases,
                registration.pending_loans,
                registration.full_commitments,
                registration.clubs_over_by_registration,
                registration.clubs_over_by_commitments,
                registration.recruitment_capacity,
                registration.clubs_with_capacity,
                registration.clubs,
            ),
        );
    }

    /// The career's opening picture: the denominators the rest of the log is read against, and the
    /// clubs that open without a senior in a position group, with their scope.
    fn opening(&mut self, game: &Game) {
        self.census_line(game, 0);
        let in_scope = game.active_team_ids();
        let thin = long_career::clubs_missing_a_position_group(
            &game.players,
            &self.registry,
            in_scope.as_ref(),
        );
        let simulated = thin.iter().filter(|(_, _, simulated)| *simulated).count();
        self.log.line(
            "opening_thin_clubs",
            0,
            &format!(
                "thin_clubs={} in_scope={simulated} dormant={} {}",
                thin.len(),
                thin.len() - simulated,
                thin.iter()
                    .take(16)
                    .map(|(club, groups, s)| format!("{club}{groups:?} in_scope={s}"))
                    .collect::<Vec<_>>()
                    .join(" ; ")
            ),
        );
    }

    /// Where the season's money came from and went, from the journal's own totals: the cash
    /// identity of the whole world, and the same by club size. Read after the rollover so the
    /// season's prize money and end-of-year posts belong to the season they were earned in.
    fn economy(&mut self, game: &Game, season: u32) {
        let now = JournalTotals::read(&game.cash_journal);
        let flows = now.since(&self.journal_after_previous_rollover);
        self.journal_after_previous_rollover = now;
        let table = FlowTable::of(&flows, &self.classes);
        let identity = table.identity();
        let system_cash: i64 = game.teams.iter().map(|t| t.finance).sum();
        let cash_change = system_cash - self.system_cash_after_previous_rollover;
        self.system_cash_after_previous_rollover = system_cash;
        let m = |v: i64| format!("{:.1}", v as f64 / 1e6);
        self.log.line(
            "economy",
            season,
            &format!(
                "flows_M[matchday={} sponsorship={} prize={} board_support={} campaigns_net={} other={} \
                 player_wages={} staff_wages={} upkeep={} facilities={} signing_bonuses={} terminations={}] \
                 transfers_and_loans_net_M={} total_change_M={} identity_complete={} system_cash_M={} \
                 system_cash_change_M={} cash_change_equals_journal={}",
                m(identity.matchday),
                m(identity.sponsorship),
                m(identity.prize_money),
                m(identity.board_support),
                m(identity.commercial_campaigns_net),
                m(identity.other),
                m(identity.player_wages),
                m(identity.staff_wages),
                m(identity.upkeep),
                m(identity.facilities),
                m(identity.signing_bonuses),
                m(identity.terminations),
                m(identity.transfers_and_loans_net),
                m(identity.total_change),
                identity.is_complete(),
                m(system_cash),
                m(cash_change),
                cash_change == identity.total_change,
            ),
        );
        if !identity.is_complete() {
            self.log
                .violation(season, "the cash identity does not name every kind posted");
        }
        let gross =
            |kind: &str, class: &BTreeMap<String, i64>| class.get(kind).copied().unwrap_or(0);
        for class in SizeClass::ALL {
            let members: Vec<&String> = self
                .classes
                .iter()
                .filter(|(_, c)| **c == class)
                .map(|(id, _)| id)
                .collect();
            let cash = sorted(
                game.teams
                    .iter()
                    .filter(|t| self.classes.get(&t.id) == Some(&class))
                    .map(|t| t.finance as f64 / 1e6)
                    .collect(),
            );
            let in_debt = cash.iter().filter(|c| **c < 0.0).count();
            // The transfer envelopes the clubs of this class took into the season just starting
            // (the rollover has renewed them), read against the revenue of the season just ended.
            let envelope = sorted(
                game.teams
                    .iter()
                    .filter(|t| self.classes.get(&t.id) == Some(&class))
                    .map(|t| t.transfer_budget as f64 / 1e6)
                    .collect(),
            );
            let empty = BTreeMap::new();
            let kinds = table.by_class.get(&class).unwrap_or(&empty);
            let revenue =
                gross("Matchday", kinds) + gross("Sponsorship", kinds) + gross("PrizeMoney", kinds);
            let wages = -(gross("PlayerWages", kinds) + gross("StaffWages", kinds));
            let transfer_spend = -gross("TransferFeeOut", kinds);
            let transfer_in = gross("TransferFeeIn", kinds);
            let costs_other = -(gross("Upkeep", kinds)
                + gross("Facilities", kinds)
                + gross("ContractTermination", kinds)
                + gross("SigningBonus", kinds));
            let operating = revenue - wages - costs_other;
            let n = members.len().max(1) as f64;
            self.log.line(
                "economy_class",
                season,
                &format!(
                    "class={} clubs={} cash_M[p10={:.1} p50={:.1} p90={:.1} sum={:.0}] \
                     envelope_M[p10={:.2} p50={:.2} p90={:.2} sum={:.0}] envelope_to_revenue={:.3} in_debt={} per_club_M[revenue={:.1} wages={:.1} upkeep_facilities_terminations_bonuses={:.1} \
                     operating_result={:.1} transfer_spend={:.1} transfer_income={:.1} board_support={:.2}] wages_to_revenue={:.2} transfer_spend_to_revenue={:.2}",
                    class.name(),
                    members.len(),
                    percentile(&cash, 0.1),
                    percentile(&cash, 0.5),
                    percentile(&cash, 0.9),
                    cash.iter().sum::<f64>(),
                    percentile(&envelope, 0.1),
                    percentile(&envelope, 0.5),
                    percentile(&envelope, 0.9),
                    envelope.iter().sum::<f64>(),
                    if revenue > 0 {
                        envelope.iter().sum::<f64>() * 1e6 / revenue as f64
                    } else {
                        0.0
                    },
                    in_debt,
                    revenue as f64 / n / 1e6,
                    wages as f64 / n / 1e6,
                    costs_other as f64 / n / 1e6,
                    operating as f64 / n / 1e6,
                    transfer_spend as f64 / n / 1e6,
                    transfer_in as f64 / n / 1e6,
                    gross("BoardSupport", kinds) as f64 / n / 1e6,
                    if revenue > 0 { wages as f64 / revenue as f64 } else { 0.0 },
                    if revenue > 0 { transfer_spend as f64 / revenue as f64 } else { 0.0 },
                ),
            );
        }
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

/// Summer is June to September, winter December to February: a reading of the calendar that does
/// not ask the game for its transfer window, so the same bucketing applies to an older build.
fn month_window_of(when: NaiveDate) -> &'static str {
    use chrono::Datelike;
    match when.month() {
        6..=9 => "summer",
        12 | 1 | 2 => "winter",
        _ => "other",
    }
}

/// Whether the player arrived at `club` (by purchase, free signing or loan-to-buy) within `days`
/// before `when`, reading only the earlier part of his movement history.
fn arrived_within(
    earlier: &[domain::player::PlayerMovementEntry],
    club: &str,
    when: NaiveDate,
    days: i64,
) -> bool {
    earlier.iter().rev().any(|entry| {
        matches!(
            entry.kind,
            PlayerMovementKind::PermanentTransfer
                | PlayerMovementKind::FreeAgentSigning
                | PlayerMovementKind::LoanToBuy
        ) && entry.to_team_id.as_deref() == Some(club)
            && date(&entry.date).is_some_and(|d| (when - d).num_days() <= days)
    })
}

impl SeasonObserver for Probe {
    fn on_day_end(&mut self, game: &Game, _season: u32, _day: u32) {
        let seconds = self.last_day.elapsed().as_secs_f64();
        self.last_day = Instant::now();
        self.day_times.push(seconds);
        let now = ofm_core::transfers::market_participation();
        let window = month_window_of(game.clock.current_date.date_naive());
        let slot = self.participation_by_window.entry(window).or_default();
        for (index, total) in now.iter().enumerate() {
            slot[index] += total - self.participation_seen[index];
        }
        self.participation_seen = now;
        // Any change in a European competition's state is an event worth a line: the edition's
        // fixtures appearing or vanishing, a stage change, a champion, the prize keys posted.
        for competition in game.competitions.iter().filter(|c| c.id.starts_with("eu-")) {
            let state = competition.league_phase.as_ref();
            let now_state = (
                competition.fixtures.len(),
                state.map_or_else(|| "none".to_string(), |s| format!("{:?}", s.stage)),
                state.and_then(|s| s.champion_id.clone()),
                state.map_or(0, |s| s.payments_posted.len()),
                competition.season,
                state.and_then(|s| s.draw_error.clone()),
                state.map_or(0, |s| s.draw_attempts),
            );
            if self.euro_seen.get(&competition.id) != Some(&now_state) {
                self.log.line(
                    "euro_event",
                    _season,
                    &format!(
                        "date={} comp={} season_field={} fixtures={} stage={} champion={:?} payments_posted={} draw_error={:?} draw_attempts={}",
                        game.clock.current_date.format("%Y-%m-%d"),
                        competition.id,
                        now_state.4,
                        now_state.0,
                        now_state.1,
                        now_state.2,
                        now_state.3,
                        now_state.5,
                        now_state.6,
                    ),
                );
                // The first sighting of each refused edition: the retry loop reports the same refusal
                // daily, and the first draw attempt's field is the one worth replaying.
                let first_sighting = self
                    .euro_seen
                    .get(&competition.id)
                    .is_none_or(|before| before.5.is_none() || before.4 != now_state.4);
                if now_state.5.is_some() && first_sighting {
                    // The field the draw refused, so the refusal can be replayed offline. The
                    // coefficients are what seeds the pots, so they are part of the field.
                    let coefficients =
                        ofm_core::league_phase::coefficient::european_coefficients(game);
                    let rows: Vec<String> = competition
                        .participant_ids
                        .iter()
                        .map(|id| {
                            let team = game.teams.iter().find(|t| &t.id == id);
                            format!(
                                "{id}\t{}\t{}\t{}",
                                team.map_or("?", |t| t.football_nation.as_str()),
                                team.map_or(0, |t| t.reputation),
                                coefficients.get(id).copied().unwrap_or(0)
                            )
                        })
                        .collect();
                    self.log.line(
                        "refused_field",
                        _season,
                        &format!(
                            "comp={} season={} salt={} clubs=[{}]",
                            competition.id,
                            competition.season,
                            game.seed,
                            rows.join(";")
                        ),
                    );
                }
                self.euro_seen.insert(competition.id.clone(), now_state);
            }
        }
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
        let participation = self
            .participation_by_window
            .iter()
            .map(|(window, c)| {
                format!(
                    "{window}:club_days={} positional_need={} squad_need={} loan_need={} selected={} review_day={} closing_need={} whole_market={}",
                    c[0], c[1], c[2], c[3], c[4], c[5], c[6], c[7]
                )
            })
            .collect::<Vec<_>>()
            .join(" | ");
        self.log.line(
            "market_participation",
            season,
            &format!("[{participation}]"),
        );
        self.participation_by_window.clear();
        // The stretch since the previous rollover: what happened to the player records in play.
        let retired = Self::retired_ids(game);
        let flow = long_career::population_flow(
            &self.ids_after_previous_rollover,
            &game.players,
            &retired,
            |id| id.starts_with("fm-p-"),
        );
        self.population_line("population_in_season", season, &flow);
        self.ids_before_rollover = game.players.iter().map(|p| p.id.clone()).collect();
        self.rollover_started = Some(Instant::now());
        let _ = (
            &self.season_start_date,
            &self.first_day_of_season,
            &self.first_cash,
            &self.rss_mb,
        );
    }

    fn on_season_end(&mut self, game: &Game, summary: &EndOfSeasonSummary, _season: u32) {
        // The rollover archives the retired and brings in the youth intake: the flow across it is
        // read here, where the retirements finally exist (before it, they read zero).
        let retired = Self::retired_ids(game);
        let flow = long_career::population_flow(
            &self.ids_before_rollover,
            &game.players,
            &retired,
            |id| id.starts_with("fm-p-"),
        );
        self.population_line("population_rollover", self.season_number, &flow);
        if !flow.reconciles() {
            self.log
                .violation(self.season_number, "the population flow does not reconcile");
        }
        self.ids_after_previous_rollover = game.players.iter().map(|p| p.id.clone()).collect();
        self.census_line(game, self.season_number);
        self.economy(game, self.season_number);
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
    let file = std::fs::OpenOptions::new()
        .create(true)
        .write(true)
        .truncate(true)
        .open(out_dir.join(format!("{label}.log")))
        .expect("log file");
    let log = Log {
        label: label.clone(),
        file: Rc::new(RefCell::new(file)),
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
    // The scope the new-game screen writes when every region and competition is ticked: the same
    // set of competitions as `--everything`, but listed, not left empty (which the game reads as
    // "unscoped"). FINAL15 A2 compares the two representations.
    if flag("--explicit-everything") {
        game.active_competition_ids = game
            .competitions
            .iter()
            .map(|competition| competition.id.clone())
            .collect();
        game.active_region_ids = game
            .competitions
            .iter()
            .filter_map(|competition| competition.region_id.clone())
            .collect::<std::collections::BTreeSet<_>>()
            .into_iter()
            .collect();
    }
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
    let mut probe = Probe::new(&game, log.clone());
    let mut health = EconomicHealth::new(&game);
    probe.opening(&game);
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
            let mut watch = (
                &mut invariants,
                &mut (&mut lifecycle, &mut (&mut probe, &mut health)),
            );
            if let Err(error) = play_day(&mut game, options, season, day, &mut watch) {
                log.violation(season, &format!("play_day failed: {error}"));
                return finish(&log, &invariants, &lifecycle);
            }
            if reload_mid == Some(season) && !reloaded_mid && day == 150 {
                reloaded_mid = true;
                game = save_and_reopen(
                    &mut saves,
                    &save_dir,
                    &save_id,
                    game,
                    &log,
                    season,
                    "mid-season",
                );
            }
        }
        let mut watch = (
            &mut invariants,
            &mut (&mut lifecycle, &mut (&mut probe, &mut health)),
        );
        if let Err(error) = roll_season_over(&mut game, options, season, &mut watch) {
            log.violation(season, &format!("rollover failed: {error}"));
            return finish(&log, &invariants, &lifecycle);
        }
        game = save_and_reopen(
            &mut saves,
            &save_dir,
            &save_id,
            game,
            &log,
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
        log_career_memory(&log, &game, season, size);
        let _ = end_of_season::is_season_complete(&game);
        flush_economic_health(&log, &mut health, season);
    }
    finish(&log, &invariants, &lifecycle);
    let economy_failed = report_economic_health(&log, &health);
    println!(
        "C10_DONE {label} total_s={:.1} rollover_s={:?}",
        started.elapsed().as_secs_f64(),
        probe.rollover_secs
    );
    // A run whose economy collapsed is not a pass: the verdict above is printed for the log, and
    // the exit status is what a script or CI job reads. The per-decision wage breaches are not
    // part of this status until they are known to be genuine (FINAL15.1 §B).
    if economy_failed {
        std::process::exit(3);
    }
}

/// What the career's long memories weigh and how fast they answer: the milestones, the development
/// readings and the season reviews (JSON as they are saved), the broad payload the screens receive,
/// and the time of the three queries a profile makes.
fn log_career_memory(log: &Log, game: &Game, season: u32, save_bytes: u64) {
    let json_len = |text: Result<String, serde_json::Error>| text.map_or(0, |t| t.len());
    let memory_bytes = json_len(serde_json::to_string(&game.career_memory));
    let development_bytes = json_len(serde_json::to_string(&game.development));
    let reviews_bytes = json_len(serde_json::to_string(&game.season_reviews));
    let wire_bytes = serde_json::to_vec(&game.ui_clone()).map_or(0, |v| v.len());
    let player = game
        .manager
        .team_id
        .as_deref()
        .and_then(|club| {
            game.players
                .iter()
                .find(|p| p.team_id.as_deref() == Some(club))
        })
        .map(|p| p.id.clone());
    let time = |f: &dyn Fn()| {
        let started = Instant::now();
        f();
        started.elapsed().as_secs_f64() * 1000.0
    };
    let (timeline_ms, development_ms) = player.as_ref().map_or((0.0, 0.0), |id| {
        (
            time(&|| {
                let _ = ofm_core::career_memory::query_player_timeline(game, id);
            }),
            time(&|| {
                let _ = ofm_core::development_history::query_player_development(game, id);
            }),
        )
    });
    log.line(
        "memory",
        season,
        &format!(
            "milestones={} tracked={} milestones_kb={:.1} development_samples={} development_kb={:.1} reviews={} reviews_kb={:.1} memory_share_of_save={:.3} ui_clone_mb={:.2} timeline_ms={timeline_ms:.2} development_ms={development_ms:.2}",
            game.career_memory.milestones.len(),
            game.career_memory.tracked_players.len(),
            memory_bytes as f64 / 1024.0,
            game.development.total(),
            development_bytes as f64 / 1024.0,
            game.season_reviews.reviews.len(),
            reviews_bytes as f64 / 1024.0,
            (memory_bytes + development_bytes + reviews_bytes) as f64 / save_bytes.max(1) as f64,
            wire_bytes as f64 / 1048576.0,
        ),
    );
}

/// Save to the real SQLite file, discard every in-memory structure of the game and load the file:
/// the career goes on from what the file held. Returns the loaded game.
fn save_and_reopen(
    saves: &mut SaveManager,
    save_dir: &std::path::Path,
    save_id: &str,
    game: Game,
    log: &Log,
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

/// The economic-health lines of the season that just ended, and its hard-invariant breaches.
fn flush_economic_health(log: &Log, health: &mut EconomicHealth, season: u32) {
    for (line_season, body) in health.take_lines() {
        let (kind, rest) = body.split_once('|').unwrap_or(("econ", body.as_str()));
        log.line(kind, line_season, rest);
    }
    let breaches = std::mem::take(&mut health.violations);
    if !breaches.is_empty() {
        let added: i64 = breaches.iter().map(|rise| rise.weekly_added).sum();
        log.violation(
            season,
            &format!(
                "{} unauthorized AI wage increases past the wage budget or in debt (+{added} a week in all)",
                breaches.len()
            ),
        );
    }
}

/// The whole run's model-health verdict, and the first decisions that broke the wage rule.
fn report_economic_health(log: &Log, health: &EconomicHealth) -> bool {
    for (kind, rises) in [
        ("wage_breach", &health.first_events),
        ("wage_required_growth", &health.first_required_growth),
    ] {
        for rise in rises {
            log.line(kind, 0, &rise.describe());
        }
    }
    let run_totals = health
        .run_verdicts
        .iter()
        .map(|(verdict, (count, added))| format!("{}:{count}:+{added}/wk", verdict.name()))
        .collect::<Vec<_>>()
        .join(",");
    log.line("decision_verdicts_run", 0, &run_totals);
    let verdict = health.verdict_line();
    let (kind, rest) = verdict
        .split_once('|')
        .unwrap_or(("econ_verdict", verdict.as_str()));
    log.line(kind, 0, rest);
    let failed = health.is_systemic_failure();
    if failed {
        log.emit(&format!("C10_ECON_HEALTH|{}|{}", log.label, rest));
    }
    failed
}

fn finish(log: &Log, invariants: &Invariants, lifecycle: &Lifecycle) {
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
