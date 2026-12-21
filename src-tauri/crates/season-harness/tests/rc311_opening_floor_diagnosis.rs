//! RC31.1 A1: why do AI clubs fall below the squad floor in the imported first season, for how long,
//! and what would cure each case under the existing rules?
//!
//! Read-only, `#[ignore]`d, release mode, the FM24 world named by `APFM_WORLD_JSON`:
//!
//! `APFM_WORLD_JSON=… APFM_SEEDS=1,2,3 cargo test --release -p season-harness --test
//! rc311_opening_floor_diagnosis -- --ignored --nocapture`
//!
//! Per seed it prints one `A1_OPEN` line (the opening state, classified), one `A1_DURATION` line (how
//! many club-days each club spent below the floor in season one and how long each spell lasted),
//! and the clubs that were below the floor on the last day of the first transfer window.

use std::collections::{BTreeMap, HashMap};

use domain::player::{Player, Position, SquadRole};
use ofm_core::game::Game;
use ofm_core::squad_floor::{MIN_PLAYERS_PER_GROUP, MIN_SENIOR_PLAYERS};
use season_harness::driver::{RunOptions, SeasonObserver, run_seasons};
use season_harness::fm24::{build_fm24_career, world_path_from_env};

const LENS: &str = "fm-c-501";

fn group(position: &Position) -> usize {
    match position.to_group_position() {
        Position::Goalkeeper => 0,
        Position::Defender => 1,
        Position::Midfielder => 2,
        _ => 3,
    }
}

#[derive(Default, Clone)]
struct ClubState {
    seniors: [usize; 4],
    /// Seniors of this club out on loan, whose place it holds, by group.
    loaned_out: [usize; 4],
    /// Players of the club on its youth / reserve lists, by group.
    reserves: [usize; 4],
    /// Players of the club with no senior place (unregistered), by group.
    unregistered: [usize; 4],
}

impl ClubState {
    fn total(&self) -> usize {
        self.seniors.iter().sum()
    }
    fn deficits(&self) -> [usize; 4] {
        let mut out = [0; 4];
        for (i, (_, floor)) in MIN_PLAYERS_PER_GROUP.iter().enumerate() {
            out[i] = floor.saturating_sub(self.seniors[i]);
        }
        out
    }
    fn short_of_total(&self) -> usize {
        MIN_SENIOR_PLAYERS.saturating_sub(self.total())
    }
    fn below_floor(&self) -> bool {
        self.deficits().iter().any(|d| *d > 0) || self.short_of_total() > 0
    }
    /// A side of eleven with a keeper can be put out.
    fn can_field(&self) -> bool {
        self.total() >= 11 && self.seniors[0] > 0
    }
}

fn read(game: &Game, user: &str) -> HashMap<String, ClubState> {
    let mut clubs: HashMap<String, ClubState> = HashMap::new();
    for team in &game.teams {
        if team.id != user {
            clubs.entry(team.id.clone()).or_default();
        }
    }
    let mut add = |player: &Player, club: &str, f: &dyn Fn(&mut ClubState, usize)| {
        if let Some(state) = clubs.get_mut(club) {
            f(state, group(&player.position));
        }
    };
    for player in game.players.iter().filter(|p| !p.retired) {
        if let Some(loan) = player.active_loan.as_ref()
            && player.squad_role == SquadRole::Senior
        {
            // A loaned-out senior is registered at the borrower (he counts there) and reserves a
            // place at the parent.
            add(player, &loan.parent_team_id, &|s, g| s.loaned_out[g] += 1);
        }
        let Some(club) = player.team_id.as_deref() else {
            continue;
        };
        match player.squad_role {
            SquadRole::Senior => add(player, club, &|s, g| s.seniors[g] += 1),
            SquadRole::Unregistered => add(player, club, &|s, g| s.unregistered[g] += 1),
            _ => add(player, club, &|s, g| s.reserves[g] += 1),
        }
    }
    clubs
}

fn percentile(sorted: &[u32], pct: f64) -> u32 {
    if sorted.is_empty() {
        return 0;
    }
    let idx = ((sorted.len() - 1) as f64 * pct).round() as usize;
    sorted[idx]
}

struct Watch {
    user: String,
    /// Per club: consecutive days below the floor right now, and the length of each closed spell.
    run: HashMap<String, u32>,
    spells: Vec<(String, u32)>,
    days_below: HashMap<String, u32>,
    cannot_field_days: u32,
    window_end_below: Vec<String>,
    window_end_day: u32,
    first_day_below: usize,
    season_one_over: bool,
}

impl SeasonObserver for Watch {
    fn on_day_end(&mut self, game: &Game, season: u32, day: u32) {
        if season != 1 {
            return;
        }
        let clubs = read(game, &self.user);
        if day == 1 {
            self.first_day_below = clubs.values().filter(|c| c.below_floor()).count();
        }
        for (club, state) in &clubs {
            let below = state.below_floor();
            if !state.can_field() {
                self.cannot_field_days += 1;
            }
            if below {
                *self.days_below.entry(club.clone()).or_default() += 1;
                *self.run.entry(club.clone()).or_default() += 1;
            } else if let Some(len) = self.run.remove(club) {
                self.spells.push((club.clone(), len));
            }
        }
        if day == self.window_end_day {
            self.window_end_below = clubs
                .iter()
                .filter(|(_, c)| c.below_floor())
                .map(|(id, _)| id.clone())
                .collect();
            self.window_end_below.sort();
        }
        self.season_one_over = day >= 365;
    }

    fn on_before_rollover(&mut self, _game: &Game, season: u32) {
        if season == 1 {
            for (club, len) in self.run.drain() {
                self.spells.push((club, len));
            }
        }
    }
}

#[test]
#[ignore = "RC31.1 A1 diagnosis; needs APFM_WORLD_JSON"]
fn diagnose_the_opening_floor_deficit() {
    let Some(path) = world_path_from_env() else {
        eprintln!("SKIPPED: APFM_WORLD_JSON not set");
        return;
    };
    let seeds: Vec<u64> = std::env::var("APFM_SEEDS")
        .unwrap_or_else(|_| "1".into())
        .split(',')
        .filter_map(|s| s.trim().parse().ok())
        .collect();
    let window_end_day: u32 = std::env::var("APFM_WINDOW_END_DAY")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(60);
    for seed in seeds {
        let mut game = build_fm24_career(&path, LENS, seed).expect("career");
        let user = game.manager.team_id.clone().unwrap_or_default();
        let open = read(&game, &user);
        let mut causes: BTreeMap<&str, u32> = BTreeMap::new();
        let mut per_group = [0u32; 4];
        let mut unfieldable = 0;
        for state in open.values().filter(|c| c.below_floor()) {
            let deficits = state.deficits();
            for (g, d) in deficits.iter().enumerate() {
                if *d > 0 {
                    per_group[g] += 1;
                }
            }
            if !state.can_field() {
                unfieldable += 1;
            }
            // What would cure this club under the rules, in order of preference.
            let covered_by =
                |pool: &[usize; 4]| deficits.iter().zip(pool).all(|(need, have)| have >= need);
            let cause = if state.short_of_total() > 0 && deficits.iter().all(|d| *d == 0) {
                "total below 15 only"
            } else if covered_by(&state.loaned_out) {
                "cured by loan returns"
            } else if covered_by(&state.reserves) {
                "cured by reserve/youth promotion"
            } else if covered_by(&state.unregistered) {
                "cured by registering an unregistered player"
            } else {
                let mut mixed = [0; 4];
                for (g, slot) in mixed.iter_mut().enumerate() {
                    *slot = state.loaned_out[g] + state.reserves[g] + state.unregistered[g];
                }
                if covered_by(&mixed) {
                    "cured by a mix of own players"
                } else {
                    "needs an outside player (free agent / transfer)"
                }
            };
            *causes.entry(cause).or_default() += 1;
        }
        println!(
            "A1_OPEN seed {seed}: AI clubs {}, below the floor on opening {}, cannot field 11 with a keeper {unfieldable}; deficient groups GK/DEF/MID/FWD {per_group:?}; causes {causes:?}",
            open.len(),
            open.values().filter(|c| c.below_floor()).count(),
        );
        // The RC31 volume study counted "new floor breaches" over every team id carried by a senior,
        // clubs of the world or not. Count the ids that are not clubs of the world.
        let club_ids: std::collections::HashSet<&str> =
            game.teams.iter().map(|t| t.id.as_str()).collect();
        let mut outside: HashMap<&str, ([usize; 4], usize)> = HashMap::new();
        for player in game.players.iter().filter(|p| !p.retired) {
            if player.squad_role == SquadRole::Senior
                && let Some(id) = player
                    .team_id
                    .as_deref()
                    .filter(|id| !club_ids.contains(id))
            {
                let entry = outside.entry(id).or_default();
                entry.0[group(&player.position)] += 1;
                entry.1 += 1;
            }
        }
        let outside_below = outside
            .values()
            .filter(|(groups, total)| {
                *total < MIN_SENIOR_PLAYERS
                    || groups
                        .iter()
                        .zip(MIN_PLAYERS_PER_GROUP)
                        .any(|(held, (_, floor))| *held < floor)
            })
            .count();
        println!(
            "A1_OUTSIDE seed {seed}: team ids carrying seniors that are not clubs of the world {} of which below the floor {outside_below}; seniors on them {}",
            outside.len(),
            outside.values().map(|(_, n)| n).sum::<usize>()
        );
        let mut watch = Watch {
            user: user.clone(),
            run: HashMap::new(),
            spells: Vec::new(),
            days_below: HashMap::new(),
            cannot_field_days: 0,
            window_end_below: Vec::new(),
            window_end_day,
            first_day_below: 0,
            season_one_over: false,
        };
        run_seasons(&mut game, RunOptions::seasons(1), &mut watch).expect("the season plays");
        let mut lengths: Vec<u32> = watch.spells.iter().map(|(_, l)| *l).collect();
        lengths.sort_unstable();
        let club_days: u32 = watch.days_below.values().sum();
        let mut per_club: Vec<u32> = watch.days_below.values().copied().collect();
        per_club.sort_unstable();
        println!(
            "A1_DURATION seed {seed}: clubs ever below {} (first day {}), club-days below {club_days}, club-days unable to field a side {}; spells {} lengths p50/p90/max {}/{}/{}; days per club p50/p90/max {}/{}/{}; below on window-end day {} : {}",
            watch.days_below.len(),
            watch.first_day_below,
            watch.cannot_field_days,
            lengths.len(),
            percentile(&lengths, 0.5),
            percentile(&lengths, 0.9),
            lengths.last().copied().unwrap_or(0),
            percentile(&per_club, 0.5),
            percentile(&per_club, 0.9),
            per_club.last().copied().unwrap_or(0),
            window_end_day,
            watch.window_end_below.len(),
        );
        println!(
            "A1_STUCK seed {seed}: {:?}",
            watch.window_end_below.iter().take(40).collect::<Vec<_>>()
        );
    }
}
