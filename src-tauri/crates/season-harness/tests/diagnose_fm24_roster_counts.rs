//! MARKET7.1, mission 4: what the FM24 roster counts mean, measured and not argued.
//!
//! Read-only diagnosis, `#[ignore]`d, release mode. It builds the FM24 career in memory from the
//! scratch JSON named by `APFM_WORLD_JSON` (never `world.db`, never an installed career) and prints:
//!
//! * the denominators (clubs in the world, in the player's scope, outside it, players by role);
//! * the per-club senior-count histogram at career initialization and on the first transfer-window
//!   day, for every club, for the clubs of the scope and for the clubs outside it, under the
//!   classification the earlier measurements used (a player registered to the club as a senior) and
//!   under the registration gate's own rule (that, plus the places promised to seniors out on loan);
//! * every crossing of the 30-senior limit by an AI club of the scope between two days, with the
//!   club's registered and promised places the day before and what the newly registered players were.
//!
//! `APFM_WORLD_JSON=… APFM_SEEDS=1,2,3 APFM_SEASONS=3 cargo test --release -p season-harness --test
//! diagnose_fm24_roster_counts -- --ignored --nocapture`

use std::collections::{BTreeMap, HashMap, HashSet};

use domain::player::{PlayerMovementKind, SquadRole};
use ofm_core::game::Game;
use season_harness::driver::{RunOptions, SeasonObserver, run_seasons};
use season_harness::fm24::{build_fm24_career, world_path_from_env};

const LENS: &str = "fm-c-501";
const LIMIT: usize = 30;

/// What a club holds, by the two rules that were used to count it.
#[derive(Default, Clone, Copy)]
struct Held {
    /// Seniors whose `team_id` is the club (a senior on loan counts at the club that has him).
    registered: usize,
    /// Of those, the ones who are there on loan from another club.
    loaned_in: usize,
    /// The club's own seniors who are out on loan: the places the registration gate reserves.
    loaned_out: usize,
    /// Registered with the academy.
    youth: usize,
    /// Everyone with the club's `team_id`.
    everyone: usize,
}

impl Held {
    /// What the registration gate judges the limit on.
    fn gate(self) -> usize {
        self.registered + self.loaned_out
    }
}

fn count(game: &Game) -> HashMap<String, Held> {
    let mut by_club: HashMap<String, Held> = HashMap::new();
    for player in &game.players {
        if let Some(club) = player.team_id.as_deref() {
            let held = by_club.entry(club.to_string()).or_default();
            held.everyone += 1;
            if !player.retired && player.squad_role == SquadRole::Senior {
                held.registered += 1;
                if player.active_loan.is_some() {
                    held.loaned_in += 1;
                }
            }
            if !player.retired && player.squad_role == SquadRole::Youth {
                held.youth += 1;
            }
        }
        if let Some(loan) = &player.active_loan
            && !player.retired
            && player.squad_role == SquadRole::Senior
        {
            by_club
                .entry(loan.parent_team_id.clone())
                .or_default()
                .loaned_out += 1;
        }
    }
    by_club
}

fn histogram(values: impl Iterator<Item = usize>) -> BTreeMap<usize, usize> {
    let mut histogram = BTreeMap::new();
    for value in values {
        *histogram.entry(value).or_default() += 1;
    }
    histogram
}

fn buckets(histogram: &BTreeMap<usize, usize>) -> String {
    let bucket = |low: usize, high: usize| -> usize {
        histogram.range(low..=high).map(|(_, clubs)| *clubs).sum()
    };
    format!(
        "0:{} 1:{} 2-5:{} 6-14:{} 15-29:{} 30:{} 31+:{}",
        bucket(0, 0),
        bucket(1, 1),
        bucket(2, 5),
        bucket(6, 14),
        bucket(15, 29),
        bucket(30, 30),
        bucket(31, usize::MAX),
    )
}

struct Scope {
    user: String,
    in_scope: HashSet<String>,
    team_ids: HashSet<String>,
}

impl Scope {
    fn of(game: &Game) -> Self {
        Self {
            user: game.manager.team_id.clone().unwrap_or_default(),
            in_scope: game.active_team_ids().unwrap_or_default(),
            team_ids: game.teams.iter().map(|team| team.id.clone()).collect(),
        }
    }

    fn is_ai_club_in_scope(&self, club: &str) -> bool {
        club != self.user && self.in_scope.contains(club)
    }
}

fn snapshot(label: &str, seed: u64, game: &Game, scope: &Scope) {
    let held = count(game);
    let by_role = |role: SquadRole| {
        game.players
            .iter()
            .filter(|player| !player.retired && player.squad_role == role)
            .count()
    };
    println!(
        "SNAPSHOT {label} seed {seed}: clubs in the world {}, in the player's scope {}, AI clubs in scope {}, outside the scope {}; team ids on players that are no club of the world {}; players {} (seniors {}, academy {}, retired {}, without a club {})",
        scope.team_ids.len(),
        scope.in_scope.len(),
        scope
            .in_scope
            .iter()
            .filter(|club| **club != scope.user)
            .count(),
        scope.team_ids.difference(&scope.in_scope).count(),
        held.keys()
            .filter(|id| !scope.team_ids.contains(*id))
            .count(),
        game.players.len(),
        by_role(SquadRole::Senior),
        by_role(SquadRole::Youth),
        game.players.iter().filter(|player| player.retired).count(),
        game.players
            .iter()
            .filter(|player| player.team_id.is_none())
            .count(),
    );
    // Every club of the world, including those with no player at all.
    let every_club = |pick: &dyn Fn(&str) -> bool, rule: &dyn Fn(Held) -> usize| {
        histogram(
            scope
                .team_ids
                .iter()
                .filter(|club| pick(club))
                .map(|club| rule(held.get(club).copied().unwrap_or_default())),
        )
    };
    let all = |_: &str| true;
    let in_scope_ai = |club: &str| scope.is_ai_club_in_scope(club);
    let outside = |club: &str| !scope.in_scope.contains(club);
    let registered = |held: Held| held.registered;
    let gate = |held: Held| held.gate();
    for (name, pick) in [
        ("all clubs", &all as &dyn Fn(&str) -> bool),
        ("AI clubs in scope", &in_scope_ai),
        ("clubs outside the scope", &outside),
    ] {
        let by_registered = every_club(pick, &registered);
        let by_gate = every_club(pick, &gate);
        println!(
            "HISTOGRAM {label} seed {seed} [{name}, {} clubs] registered seniors: {}",
            by_registered.values().sum::<usize>(),
            buckets(&by_registered),
        );
        println!(
            "HISTOGRAM {label} seed {seed} [{name}] registered + places promised to seniors out on loan: {}",
            buckets(&by_gate),
        );
    }
    let scope_registered = every_club(&in_scope_ai, &registered);
    println!(
        "HISTOGRAM_EXACT {label} seed {seed} [AI clubs in scope] seniors per club -> clubs: {scope_registered:?}"
    );
    let outside_registered = every_club(&outside, &registered);
    println!(
        "HISTOGRAM_EXACT {label} seed {seed} [clubs outside the scope] seniors per club -> clubs: {outside_registered:?}"
    );
    let external = histogram(
        held.iter()
            .filter(|(id, _)| !scope.team_ids.contains(*id))
            .map(|(_, held)| held.registered),
    );
    println!(
        "EXTERNAL_IDS {label} seed {seed}: {} team ids carried by players that are no club of the world; registered seniors per id: {}; exact {external:?}",
        external.values().sum::<usize>(),
        buckets(&external),
    );
    let over: Vec<(&String, Held)> = scope
        .team_ids
        .iter()
        .filter_map(|club| held.get(club).map(|held| (club, *held)))
        .filter(|(club, held)| scope.is_ai_club_in_scope(club) && held.registered > LIMIT)
        .collect();
    println!(
        "OVER_LIMIT {label} seed {seed}: AI clubs in scope over {LIMIT} registered seniors {} (over by the gate's rule {}); of those with loaned-in seniors {}; mean loaned-in among them {:.1}; mean academy players {:.1}",
        over.len(),
        scope
            .team_ids
            .iter()
            .filter(|club| scope.is_ai_club_in_scope(club)
                && held.get(*club).is_some_and(|held| held.gate() > LIMIT))
            .count(),
        over.iter().filter(|(_, held)| held.loaned_in > 0).count(),
        over.iter()
            .map(|(_, held)| held.loaned_in as f64)
            .sum::<f64>()
            / over.len().max(1) as f64,
        over.iter().map(|(_, held)| held.youth as f64).sum::<f64>() / over.len().max(1) as f64,
    );
    let one: Vec<&String> = scope
        .team_ids
        .iter()
        .filter(|club| held.get(*club).is_some_and(|held| held.registered == 1))
        .collect();
    let one_in_scope = one
        .iter()
        .filter(|club| scope.in_scope.contains(club.as_str()))
        .count();
    let one_players: usize = one
        .iter()
        .map(|club| held.get(club.as_str()).map_or(0, |held| held.everyone))
        .sum();
    let sample: Vec<String> = one
        .iter()
        .take(4)
        .map(|club| {
            let team = game.teams.iter().find(|team| &team.id == *club);
            format!(
                "{} ({}, {}) holds {:?} players",
                club,
                team.map_or("?", |team| team.name.as_str()),
                team.map_or("?", |team| team.country.as_str()),
                held.get(club.as_str()).map(|held| held.everyone),
            )
        })
        .collect();
    println!(
        "ONE_SENIOR {label} seed {seed}: clubs with exactly one registered senior {} (in the scope {one_in_scope}, outside {}); all their players together {one_players}; examples {sample:?}",
        one.len(),
        one.len() - one_in_scope,
    );
}

/// One crossing of the limit by an AI club of the scope, as the day before and the day itself see it.
struct Crossing {
    day: u32,
    date: String,
    in_scope: bool,
    /// Whether the club was already over the limit by the gate's rule when the career opened.
    over_at_the_start: bool,
    gate_before: usize,
    registered_before: usize,
    causes: Vec<&'static str>,
}

struct Diagnosis {
    seed: u64,
    scope: Scope,
    over_by_the_gate_at_the_start: HashSet<String>,
    first_window_day_seen: bool,
    yesterday: HashMap<String, Held>,
    /// Player id -> the club he was a registered senior of yesterday.
    senior_of_yesterday: HashMap<String, String>,
    /// Player id -> the club whose academy he was registered with yesterday.
    youth_of_yesterday: HashMap<String, String>,
    /// Players out on loan yesterday, with the club that owned them.
    on_loan_yesterday: HashMap<String, String>,
    crossings: BTreeMap<u32, Vec<Crossing>>,
}

impl Diagnosis {
    fn classify(&self, game: &Game, club: &str, today: &str) -> Vec<&'static str> {
        game.players
            .iter()
            .filter(|player| {
                player.team_id.as_deref() == Some(club)
                    && !player.retired
                    && player.squad_role == SquadRole::Senior
                    && self
                        .senior_of_yesterday
                        .get(&player.id)
                        .is_none_or(|was| was != club)
            })
            .map(|player| {
                // By state, not by date: a loanee who was out yesterday and is with his owner today
                // came back, whatever day the ledger gives the return.
                if player.active_loan.is_none()
                    && self
                        .on_loan_yesterday
                        .get(&player.id)
                        .is_some_and(|owner| owner == club)
                {
                    return if self.senior_of_yesterday.contains_key(&player.id) {
                        "loan_return_of_a_senior_whose_place_was_held"
                    } else {
                        "loan_return_of_an_academy_player_made_senior"
                    };
                }
                let last = player.movement_history.last();
                match last {
                    Some(entry) if entry.date == today => match entry.kind {
                        PlayerMovementKind::LoanReturn => {
                            if player.contract_club_id() == Some(club) {
                                "loan_return"
                            } else {
                                "loan_return_other"
                            }
                        }
                        PlayerMovementKind::PermanentTransfer => "transfer",
                        PlayerMovementKind::FreeAgentSigning => "free_agent_signing",
                        PlayerMovementKind::LoanStart => "loan_start",
                        PlayerMovementKind::LoanToBuy => "loan_to_buy",
                        _ => "other_movement_today",
                    },
                    _ if self
                        .youth_of_yesterday
                        .get(&player.id)
                        .is_some_and(|was| was == club) =>
                    {
                        "academy_promotion"
                    }
                    _ => "other_no_movement_today",
                }
            })
            .collect()
    }
}

impl SeasonObserver for Diagnosis {
    fn on_day_end(&mut self, game: &Game, season: u32, day: u32) {
        let today = game.clock.current_date.format("%Y-%m-%d").to_string();
        let held = count(game);
        if season == 1
            && !self.first_window_day_seen
            && game.season_context.transfer_window.days_remaining.is_some()
        {
            self.first_window_day_seen = true;
            snapshot("first transfer-window day", self.seed, game, &self.scope);
        }
        for (club, now) in &held {
            if club == &self.scope.user
                || !self.scope.team_ids.contains(club)
                || now.registered <= LIMIT
            {
                continue;
            }
            let Some(before) = self.yesterday.get(club) else {
                continue;
            };
            if before.registered > LIMIT {
                continue;
            }
            let causes = self.classify(game, club, &today);
            self.crossings.entry(season).or_default().push(Crossing {
                day,
                date: today.clone(),
                in_scope: self.scope.in_scope.contains(club),
                over_at_the_start: self.over_by_the_gate_at_the_start.contains(club),
                gate_before: before.gate(),
                registered_before: before.registered,
                causes,
            });
        }
        self.senior_of_yesterday = game
            .players
            .iter()
            .filter(|player| !player.retired && player.squad_role == SquadRole::Senior)
            .filter_map(|player| Some((player.id.clone(), player.team_id.clone()?)))
            .collect();
        self.youth_of_yesterday = game
            .players
            .iter()
            .filter(|player| !player.retired && player.squad_role == SquadRole::Youth)
            .filter_map(|player| Some((player.id.clone(), player.team_id.clone()?)))
            .collect();
        self.on_loan_yesterday = game
            .players
            .iter()
            .filter_map(|player| {
                let loan = player.active_loan.as_ref()?;
                Some((player.id.clone(), loan.parent_team_id.clone()))
            })
            .collect();
        self.yesterday = held;
    }

    fn on_before_rollover(&mut self, _game: &Game, season: u32) {
        let crossings = self.crossings.remove(&season).unwrap_or_default();
        let mut by_cause: BTreeMap<String, usize> = BTreeMap::new();
        let mut by_day: BTreeMap<u32, usize> = BTreeMap::new();
        let mut already_promised_over = 0;
        let mut by_date: BTreeMap<String, usize> = BTreeMap::new();
        for crossing in &crossings {
            let mut causes = crossing.causes.clone();
            causes.sort_unstable();
            causes.dedup();
            *by_cause.entry(causes.join("+")).or_default() += 1;
            *by_day.entry(crossing.day).or_default() += 1;
            *by_date.entry(crossing.date.clone()).or_default() += 1;
            if crossing.gate_before > LIMIT {
                already_promised_over += 1;
            }
        }
        println!(
            "CROSSINGS seed {} season {season}: {} crossings of {LIMIT} by AI clubs of the world (of them in the scope {}); by cause of the newly registered players {by_cause:?}; of them the gate (registered + promised places) was already over {LIMIT} the day before in {already_promised_over}; registered the day before (min..max) {:?}; days (day of season -> crossings) {by_day:?}; dates with more than three {:?}; of the crossing clubs over the limit by the gate's rule when the career opened {}",
            self.seed,
            crossings.len(),
            crossings
                .iter()
                .filter(|crossing| crossing.in_scope)
                .count(),
            crossings
                .iter()
                .map(|crossing| crossing.registered_before)
                .min()
                .zip(
                    crossings
                        .iter()
                        .map(|crossing| crossing.registered_before)
                        .max()
                ),
            by_date
                .iter()
                .filter(|(_, crossings)| **crossings > 3)
                .collect::<Vec<_>>(),
            crossings
                .iter()
                .filter(|crossing| crossing.over_at_the_start)
                .count(),
        );
    }
}

#[test]
#[ignore = "diagnosis: prints what the FM24 roster counts are, per snapshot"]
fn fm24_roster_counts_and_limit_crossings() {
    let Some(path) = world_path_from_env() else {
        println!("SKIPPED: APFM_WORLD_JSON is not set");
        return;
    };
    let seeds: Vec<u64> = std::env::var("APFM_SEEDS")
        .unwrap_or_else(|_| "1".to_string())
        .split(',')
        .filter_map(|seed| seed.trim().parse().ok())
        .collect();
    let seasons: u32 = std::env::var("APFM_SEASONS")
        .ok()
        .and_then(|seasons| seasons.parse().ok())
        .unwrap_or(2);
    for seed in seeds {
        let mut game = build_fm24_career(&path, LENS, seed).expect("the career builds");
        let scope = Scope::of(&game);
        snapshot("career initialization", seed, &game, &scope);
        let over_by_the_gate_at_the_start: HashSet<String> = count(&game)
            .into_iter()
            .filter(|(club, held)| scope.team_ids.contains(club) && held.gate() > LIMIT)
            .map(|(club, _)| club)
            .collect();
        let mut diagnosis = Diagnosis {
            seed,
            scope,
            over_by_the_gate_at_the_start,
            first_window_day_seen: false,
            yesterday: count(&game),
            senior_of_yesterday: HashMap::new(),
            youth_of_yesterday: HashMap::new(),
            on_loan_yesterday: HashMap::new(),
            crossings: BTreeMap::new(),
        };
        run_seasons(&mut game, RunOptions::seasons(seasons), &mut diagnosis).expect("seasons play");
    }
}
