//! GAMEPLAY9 A2: do AI clubs recruit according to their strategy, over a sample large enough to say?
//!
//! `measure_club_strategies` (one seed, one season, 18 purchases in its youth groups) put the
//! youth-share gap between youth-built and other clubs at thirteen points once and at five points
//! after DATA8, against a ten-point assertion. Nothing about a gap measured on a few dozen purchases
//! can tell a weak mechanism from a noisy sample. This study plays many seeds and seasons of the FM24
//! world and writes one line per acquisition and one per club-season, for
//! `scripts/gameplay9/analyse_strategy.py` to aggregate with the club as the unit of repetition.
//!
//! Measurement only, `#[ignore]`d, release mode:
//!
//! `APFM_WORLD_JSON=… APFM_SEEDS=1,2,3 APFM_SEASONS=3 cargo test --release -p season-harness --test
//! measure_strategy_recruitment -- --ignored --nocapture`
//!
//! Lines (pipe separated, one header per kind is printed first):
//! * `STRATBUY`: an AI club's permanent signing (seed, season, day, window kind, buyer, buyer's
//!   `youth_focus`, means, ambition, reputation, age, rating, potential, fee, value, the signing's
//!   rank in his group at the club, the buyer's seniors in that group, whether the buyer also sold
//!   or registered a senior with its academy that day: a room-making day).
//! * `STRATDEAL`: one line per completed AI purchase from the market's deal log: the buyer's
//!   `youth_focus`, the signing's age and ceiling gap, and how many young prospects were among the
//!   options the buyer weighed and among the shortlist it drew them from.
//! * `STRATCLUB`: every AI club at the opening of each season (the profile the market reads on
//!   day 1), with the loans it started that season.

use std::collections::{HashMap, HashSet};

use domain::player::{PlayerMovementKind, SquadRole};
use ofm_core::game::Game;
use ofm_core::transfers::{
    enable_deal_log, set_legacy_prospect_valuation, strategy_reports, take_deal_log,
};
use season_harness::driver::{RunOptions, SeasonObserver, run_seasons};
use season_harness::fm24::{build_fm24_career, world_path_from_env};

const LENS: &str = "fm-c-501";

#[derive(Clone)]
struct Profile {
    youth_focus: f64,
    means: &'static str,
    ambition: &'static str,
}

struct Watch {
    seed: u64,
    seen: HashMap<String, usize>,
    profiles: HashMap<String, Profile>,
    reputation: HashMap<String, u32>,
    manager_club: String,
    buys: Vec<String>,
    deals: Vec<String>,
    loans: HashMap<String, u32>,
    club_lines: Vec<String>,
    season: u32,
}

impl Watch {
    fn new(game: &Game, seed: u64) -> Self {
        Self {
            seed,
            seen: game
                .players
                .iter()
                .map(|p| (p.id.clone(), p.movement_history.len()))
                .collect(),
            profiles: HashMap::new(),
            reputation: game
                .teams
                .iter()
                .map(|t| (t.id.clone(), t.reputation))
                .collect(),
            manager_club: game.manager.team_id.clone().unwrap_or_default(),
            buys: Vec::new(),
            deals: Vec::new(),
            loans: HashMap::new(),
            club_lines: Vec::new(),
            season: 0,
        }
    }

    /// The profile each club has at the opening of a season: what the market reads all season.
    fn read_profiles(&mut self, game: &Game, season: u32) {
        self.season = season;
        self.profiles = strategy_reports(game)
            .into_iter()
            .map(|report| {
                (
                    report.team_id,
                    Profile {
                        youth_focus: report.youth_focus,
                        means: report.means,
                        ambition: report.ambition,
                    },
                )
            })
            .collect();
        self.reputation = game
            .teams
            .iter()
            .map(|t| (t.id.clone(), t.reputation))
            .collect();
        self.loans.clear();
    }

    fn flush_season(&mut self, game: &Game) {
        let seniors = senior_counts(game);
        for team in game.teams.iter().filter(|t| t.id != self.manager_club) {
            let Some(profile) = self.profiles.get(&team.id) else {
                continue;
            };
            self.club_lines.push(format!(
                "STRATCLUB|{}|{}|{}|{:.4}|{}|{}|{}|{}|{}",
                self.seed,
                self.season,
                team.id,
                profile.youth_focus,
                profile.means,
                profile.ambition,
                self.reputation.get(&team.id).copied().unwrap_or(0),
                seniors.get(team.id.as_str()).copied().unwrap_or(0),
                self.loans.get(&team.id).copied().unwrap_or(0),
            ));
        }
    }
}

fn senior_counts(game: &Game) -> HashMap<&str, usize> {
    let mut counts: HashMap<&str, usize> = HashMap::new();
    for player in &game.players {
        if player.squad_role == SquadRole::Senior
            && !player.retired
            && let Some(club) = player.team_id.as_deref()
        {
            *counts.entry(club).or_default() += 1;
        }
    }
    counts
}

impl SeasonObserver for Watch {
    fn on_day_end(&mut self, game: &Game, season: u32, day: u32) {
        if day == 1 {
            self.read_profiles(game, season);
        }
        let today = game.clock.current_date.date_naive();
        // The market's own record of what each buyer weighed: the pool its preference acted on.
        for deal in take_deal_log() {
            let Some(profile) = self.profiles.get(&deal.buyer_id) else {
                continue;
            };
            self.deals.push(format!(
                "STRATDEAL|{}|{}|{}|{:.4}|{}|{}|{}|{}|{}|{}",
                self.seed,
                season,
                deal.buyer_id,
                profile.youth_focus,
                deal.age,
                i32::from(deal.potential) - i32::from(deal.ovr),
                deal.pool_size,
                deal.pool_young,
                deal.shortlist_size,
                deal.shortlist_young,
            ));
        }
        let kind = game
            .season_context
            .transfer_window
            .kind
            .map_or("None", |kind| match kind {
                domain::season::TransferWindowKind::Summer => "Summer",
                domain::season::TransferWindowKind::Winter => "Winter",
            });
        // Clubs that sold a senior or registered one with the academy today: a room-making day.
        let mut made_room: HashSet<String> = HashSet::new();
        let mut new_entries = Vec::new();
        for (index, player) in game.players.iter().enumerate() {
            let before = self.seen.get(&player.id).copied().unwrap_or(0);
            for entry in player.movement_history.iter().skip(before) {
                if matches!(
                    entry.kind,
                    PlayerMovementKind::AcademyReassignment | PlayerMovementKind::PermanentTransfer
                ) && let Some(from) = entry.from_team_id.as_deref()
                {
                    made_room.insert(from.to_string());
                }
                new_entries.push((index, entry.clone()));
            }
            self.seen
                .insert(player.id.clone(), player.movement_history.len());
        }
        for (index, entry) in new_entries {
            let Some(to) = entry.to_team_id.as_deref() else {
                continue;
            };
            if to == self.manager_club || entry.from_team_id.as_deref() == Some(&self.manager_club)
            {
                continue;
            }
            match entry.kind {
                PlayerMovementKind::LoanStart => {
                    *self.loans.entry(to.to_string()).or_default() += 1;
                }
                PlayerMovementKind::PermanentTransfer => {
                    let player = &game.players[index];
                    let Some(profile) = self.profiles.get(to) else {
                        continue;
                    };
                    let group = player.position.to_group_position();
                    let mut group_ovr: Vec<u8> = game
                        .players
                        .iter()
                        .filter(|p| {
                            p.team_id.as_deref() == Some(to)
                                && p.squad_role == SquadRole::Senior
                                && p.position.to_group_position() == group
                        })
                        .map(|p| p.ovr)
                        .collect();
                    group_ovr.sort_unstable_by(|a, b| b.cmp(a));
                    let rank = group_ovr
                        .iter()
                        .position(|ovr| *ovr <= player.ovr)
                        .unwrap_or(0)
                        + 1;
                    let age = domain::age::age_on_or_unknown(today, &player.date_of_birth);
                    self.buys.push(format!(
                        "STRATBUY|{}|{}|{}|{}|{}|{:.4}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}",
                        self.seed,
                        season,
                        day,
                        kind,
                        to,
                        profile.youth_focus,
                        profile.means,
                        profile.ambition,
                        self.reputation.get(to).copied().unwrap_or(0),
                        age,
                        player.ovr,
                        player.potential,
                        entry.fee.unwrap_or(0),
                        player.market_value,
                        rank,
                        group_ovr.len(),
                        u8::from(made_room.contains(to)),
                    ));
                }
                _ => {}
            }
        }
    }

    fn on_before_rollover(&mut self, game: &Game, _season: u32) {
        self.flush_season(game);
    }
}

fn seeds_from_env() -> Vec<u64> {
    std::env::var("APFM_SEEDS")
        .unwrap_or_else(|_| "1,2,3".to_string())
        .split(',')
        .filter_map(|seed| seed.trim().parse().ok())
        .collect()
}

#[test]
#[ignore = "measurement: needs APFM_WORLD_JSON and minutes of release-mode simulation"]
fn strategy_recruitment_lines() {
    let Some(path) = world_path_from_env() else {
        return;
    };
    let seasons: u32 = std::env::var("APFM_SEASONS")
        .ok()
        .and_then(|value| value.parse().ok())
        .unwrap_or(3);
    println!(
        "STRATBUY|seed|season|day|window|buyer|youth_focus|means|ambition|reputation|age|ovr|potential|fee|value|group_rank|group_size|made_room"
    );
    println!(
        "STRATDEAL|seed|season|buyer|youth_focus|age|potential_gap|pool_size|pool_young|shortlist_size|shortlist_young"
    );
    println!("STRATCLUB|seed|season|club|youth_focus|means|ambition|reputation|seniors|loans");
    // `APFM_LEGACY_PROSPECT=1` values a prospect's ceiling as clubs did before the correction, so
    // one binary measures both.
    set_legacy_prospect_valuation(std::env::var_os("APFM_LEGACY_PROSPECT").is_some());
    for seed in seeds_from_env() {
        let mut game = build_fm24_career(&path, LENS, seed).expect("the career builds");
        game.active_region_ids.clear();
        game.active_competition_ids.clear();
        enable_deal_log();
        let mut watch = Watch::new(&game, seed);
        run_seasons(&mut game, RunOptions::seasons(seasons), &mut watch).expect("seasons play");
        for line in watch
            .buys
            .iter()
            .chain(watch.deals.iter())
            .chain(watch.club_lines.iter())
        {
            println!("{line}");
        }
    }
}
