//! FINAL15 A5: an independent economic-health observer.
//!
//! The long-career harness once reported zero violations for a world that was going bankrupt
//! (`career10 generated 10 59 --everything`: three times its wage budgets, 297 of 440 clubs in
//! debt), because it held the books to *accounting* rules only. This module separates two kinds
//! of question, and they fail differently:
//!
//! * **Hard invariants**, which no club's bad luck can excuse: the daily wage watch
//!   ([`WageWatch`]) fails when an AI club that was already over its wage budget, or in debt,
//!   raises its own wage bill by a routine decision (a renewal raise, a signing, a purchase)
//!   that is not an emergency squad-floor repair. Cash-journal reconciliation, population flow
//!   and the registration limits stay with `career10` and `invariants`.
//! * **Model-health indicators**, which describe the whole economy: [`SeasonBooks`] one per
//!   season end, judged by [`systemic_deterioration`]. A club in debt is not a failure; a
//!   sustained, system-wide drift is. The three rules are written down here, once, before the
//!   corrected build was ever run (their constants are documented where they are declared).
//!
//! It reads the game and decides nothing for it.

use std::collections::{BTreeMap, HashMap, HashSet};

use chrono::NaiveDate;
use domain::finance::CashKind;
use domain::player::{Player, PlayerMovementKind};
use ofm_core::end_of_season::EndOfSeasonSummary;
use ofm_core::finances::{player_weekly_wage_for_team, wage_bills_by_club};
use ofm_core::game::Game;

use crate::driver::SeasonObserver;

/// A club-median wage bill above this multiple of the wage budget is a system-wide overrun: a
/// single club may sit there, but when the *median* club does, no club is being held to a budget.
/// The healthy shipped worlds hold 1.00 (the board's policy allows 1.10 at most for a decision).
pub const WAGE_OVERRUN_RATIO: f64 = 1.25;
/// ... for this many consecutive season ends: one bad year is noise, three is a trend.
pub const WAGE_OVERRUN_SEASONS: usize = 3;
/// A share of the world's clubs in debt that is widespread rather than individual misfortune.
pub const WIDESPREAD_DEBT_SHARE: f64 = 0.15;
/// ... for this many consecutive season ends.
pub const WIDESPREAD_DEBT_SEASONS: usize = 2;
/// Aggregate cash that has fallen at every one of this many consecutive season ends is a drain,
/// not a cycle; aggregate cash below zero at a season end is one on its own.
pub const CASH_DECLINE_SEASONS: usize = 3;

/// One season end's picture of the whole economy.
#[derive(Debug, Clone, PartialEq)]
pub struct SeasonBooks {
    pub season: u32,
    pub clubs: usize,
    pub debt_clubs: usize,
    /// Median over clubs of (weekly wage bill / weekly wage budget), clubs with a budget only.
    pub median_wage_ratio: f64,
    /// Sum of every club's cash, whole currency units.
    pub system_cash: i64,
    /// Wages paid over matchday and sponsorship income earned, over the season's journal.
    pub wages_to_recurring_income: f64,
    /// Clubs whose season result was a loss and whose previous season's was too.
    pub persistent_loss_clubs: usize,
}

/// One rule a series of season ends broke, and from which season it did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Deterioration {
    pub rule: &'static str,
    pub from_season: u32,
    pub detail: String,
}

/// Whether `seasons`, in order, show a sustained systemic deterioration. Empty means healthy.
/// Individual clubs in debt never decide it; only a run of season ends over a threshold does.
pub fn systemic_deterioration(seasons: &[SeasonBooks]) -> Vec<Deterioration> {
    let mut found = Vec::new();
    if let Some(start) = first_run(seasons, WAGE_OVERRUN_SEASONS, |s| {
        s.median_wage_ratio > WAGE_OVERRUN_RATIO
    }) {
        found.push(Deterioration {
            rule: "median-club-wage-overrun",
            from_season: seasons[start].season,
            detail: format!(
                "the median club pays more than {WAGE_OVERRUN_RATIO:.2}x its wage budget for {WAGE_OVERRUN_SEASONS}+ consecutive season ends (ratios {})",
                run_values(seasons, start, |s| format!("{:.2}", s.median_wage_ratio))
            ),
        });
    }
    if let Some(start) = first_run(seasons, WIDESPREAD_DEBT_SEASONS, |s| {
        s.clubs > 0 && s.debt_clubs as f64 / s.clubs as f64 >= WIDESPREAD_DEBT_SHARE
    }) {
        found.push(Deterioration {
            rule: "widespread-debt",
            from_season: seasons[start].season,
            detail: format!(
                "at least {:.0}% of clubs are in debt for {WIDESPREAD_DEBT_SEASONS}+ consecutive season ends (clubs in debt {})",
                WIDESPREAD_DEBT_SHARE * 100.0,
                run_values(seasons, start, |s| s.debt_clubs.to_string())
            ),
        });
    }
    if let Some(drain) = cash_drain(seasons) {
        found.push(drain);
    }
    found
}

/// Index of the first season that begins `len` consecutive seasons all satisfying `over`.
fn first_run(
    seasons: &[SeasonBooks],
    len: usize,
    over: impl Fn(&SeasonBooks) -> bool,
) -> Option<usize> {
    seasons
        .windows(len)
        .position(|window| window.iter().all(&over))
}

fn run_values(
    seasons: &[SeasonBooks],
    start: usize,
    show: impl Fn(&SeasonBooks) -> String,
) -> String {
    seasons[start..]
        .iter()
        .map(show)
        .collect::<Vec<_>>()
        .join(" ")
}

fn cash_drain(seasons: &[SeasonBooks]) -> Option<Deterioration> {
    if let Some(negative) = seasons.iter().find(|s| s.system_cash < 0) {
        return Some(Deterioration {
            rule: "aggregate-cash-negative",
            from_season: negative.season,
            detail: format!(
                "the world's aggregate cash is {} at the season end",
                negative.system_cash
            ),
        });
    }
    let start = seasons
        .windows(CASH_DECLINE_SEASONS + 1)
        .position(|window| {
            window
                .windows(2)
                .all(|pair| pair[1].system_cash < pair[0].system_cash)
        })?;
    Some(Deterioration {
        rule: "aggregate-cash-draining",
        from_season: seasons[start + 1].season,
        detail: format!(
            "aggregate cash fell at {CASH_DECLINE_SEASONS} consecutive season ends (cash {})",
            run_values(seasons, start, |s| s.system_cash.to_string())
        ),
    })
}

// ---------------------------------------------------------------------------------------------
// The daily wage watch: a hard invariant.
// ---------------------------------------------------------------------------------------------

/// What made a club's weekly wage commitment rise on one day.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum RiseKind {
    /// An existing player's wage was raised by a renewal.
    RenewalRaise,
    /// A player arrived by a signing, a purchase or a loan.
    Signing,
    /// The same, made by the squad floor's emergency top-up that day: allowed, and counted.
    FloorEmergency,
    /// A player came back from a loan: a contract the club already had.
    LoanReturn,
    /// Anything else: the youth intake, a graduation, a registration.
    Other,
}

impl RiseKind {
    pub fn name(self) -> &'static str {
        match self {
            Self::RenewalRaise => "renewal_raise",
            Self::Signing => "signing",
            Self::FloorEmergency => "floor_emergency",
            Self::LoanReturn => "loan_return",
            Self::Other => "other",
        }
    }

    /// A routine decision the club chose: the only kind the invariant is about.
    fn is_discretionary(self) -> bool {
        matches!(self, Self::RenewalRaise | Self::Signing)
    }
}

/// One rise of an AI club's weekly wage commitment on one day, on a day the club's whole bill grew.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WageRise {
    pub date: NaiveDate,
    pub club_id: String,
    pub player_id: String,
    pub kind: RiseKind,
    /// The movement entries of that day behind it (`FreeAgentSigning`, `LoanStart`, ...), or `-`.
    pub via: String,
    pub weekly_added: i64,
    /// The club's weekly bill and budget the morning it decided, and its cash then (the previous
    /// day's close, before the signing's fee left it).
    pub bill_before: i64,
    pub wage_budget: i64,
    pub cash: i64,
}

impl WageRise {
    /// Whether the club was already past its wage budget or in debt when it chose to add to it.
    pub fn broke_the_rule(&self) -> bool {
        self.kind.is_discretionary()
            && ((self.wage_budget > 0 && self.bill_before >= self.wage_budget) || self.cash < 0)
    }
}

/// The weekly commitment each club carries for each player, as the previous day left it.
type Commitments = HashMap<(String, String), i64>;

fn commitments(game: &Game) -> Commitments {
    let mut all = Commitments::new();
    for player in &game.players {
        for club in paying_clubs(player) {
            let share = player_weekly_wage_for_team(player, club);
            if share != 0 {
                all.insert((player.id.clone(), club.to_string()), share);
            }
        }
    }
    all
}

fn club_budgets(game: &Game) -> HashMap<String, i64> {
    game.teams
        .iter()
        .map(|team| (team.id.clone(), team.wage_budget))
        .collect()
}

fn club_cash(game: &Game) -> HashMap<String, i64> {
    game.teams
        .iter()
        .map(|team| (team.id.clone(), team.finance))
        .collect()
}

/// The clubs that can be paying him: the borrower and the parent on a loan, else his club.
fn paying_clubs(player: &Player) -> Vec<&str> {
    match &player.active_loan {
        Some(loan) => {
            let mut clubs = vec![loan.loan_team_id.as_str()];
            if loan.parent_team_id != loan.loan_team_id {
                clubs.push(loan.parent_team_id.as_str());
            }
            clubs
        }
        None => player.team_id.as_deref().into_iter().collect(),
    }
}

/// How a rise on `today` came about, from what the player's record says happened that day.
fn classify(
    player: &Player,
    club: &str,
    existed_before: bool,
    today: NaiveDate,
    floor_emergency: bool,
) -> (RiseKind, String) {
    let recent = |entry: &domain::player::PlayerMovementEntry| {
        chrono::NaiveDate::parse_from_str(&entry.date, "%Y-%m-%d")
            .is_ok_and(|date| (today - date).num_days().abs() <= 1)
            && entry.to_team_id.as_deref() == Some(club)
    };
    let kinds: Vec<PlayerMovementKind> = player
        .movement_history
        .iter()
        .rev()
        .take(3)
        .filter(|entry| recent(entry))
        .map(|entry| entry.kind.clone())
        .collect();
    let arrived = kinds.iter().any(|kind| {
        matches!(
            kind,
            PlayerMovementKind::FreeAgentSigning
                | PlayerMovementKind::PermanentTransfer
                | PlayerMovementKind::LoanToBuy
                | PlayerMovementKind::LoanStart
        )
    });
    let via = if kinds.is_empty() {
        "-".to_string()
    } else {
        kinds
            .iter()
            .map(|kind| format!("{kind:?}"))
            .collect::<Vec<_>>()
            .join("+")
    };
    let kind = if kinds.contains(&PlayerMovementKind::LoanReturn) {
        RiseKind::LoanReturn
    } else if arrived {
        if floor_emergency {
            RiseKind::FloorEmergency
        } else {
            RiseKind::Signing
        }
    } else if existed_before && kinds.contains(&PlayerMovementKind::Renewal) {
        if floor_emergency {
            RiseKind::FloorEmergency
        } else {
            RiseKind::RenewalRaise
        }
    } else {
        RiseKind::Other
    };
    (kind, via)
}

/// Diffs every club's wage commitments from one day to the next and reports each rise at an AI
/// club whose bill grew that day (net of what left), naming its cause. The manager's club is never judged: its manager chooses.
pub struct WageWatch {
    previous: Commitments,
    /// Each club's cash as the previous day left it: the cash it had when it decided, before a
    /// signing's fee left it.
    previous_cash: HashMap<String, i64>,
    /// Each club's wage budget as the previous day left it: the budget it decided under. A budget
    /// rebased during the day is not one the club's decision could have known.
    previous_budget: HashMap<String, i64>,
    user_club: String,
}

impl WageWatch {
    pub fn new(game: &Game) -> Self {
        Self {
            previous: commitments(game),
            previous_cash: club_cash(game),
            previous_budget: club_budgets(game),
            user_club: game.manager.team_id.clone().unwrap_or_default(),
        }
    }

    /// The rises the day just ended made, and the picture it left for tomorrow's diff.
    pub fn after_day(&mut self, game: &Game) -> Vec<WageRise> {
        let today = game.clock.current_date.date_naive();
        let now = commitments(game);
        let mut bill_before: HashMap<&str, i64> = HashMap::new();
        for ((_, club), weekly) in &self.previous {
            *bill_before.entry(club.as_str()).or_default() += weekly;
        }
        // What the day did to each club's whole bill: a club that signs a replacement the day a
        // contract ends has not raised its bill, and the rule is about the bill, not about arrivals.
        let mut bill_after: HashMap<&str, i64> = HashMap::new();
        for ((_, club), weekly) in &now {
            *bill_after.entry(club.as_str()).or_default() += weekly;
        }
        let floor_clubs: HashSet<&str> = game
            .squad_floor_top_ups
            .iter()
            .filter(|top_up| {
                NaiveDate::parse_from_str(&top_up.date, "%Y-%m-%d")
                    .is_ok_and(|date| (today - date).num_days().abs() <= 1)
            })
            .map(|top_up| top_up.team_id.as_str())
            .collect();
        let players: HashMap<&str, &Player> = game
            .players
            .iter()
            .map(|player| (player.id.as_str(), player))
            .collect();
        let teams: HashMap<&str, i64> = game
            .teams
            .iter()
            .map(|team| (team.id.as_str(), team.wage_budget))
            .collect();
        let mut rises = Vec::new();
        for ((player_id, club), weekly) in &now {
            let before = self.previous.get(&(player_id.clone(), club.clone()));
            let added = weekly - before.copied().unwrap_or(0);
            let net = bill_after.get(club.as_str()).copied().unwrap_or(0)
                - bill_before.get(club.as_str()).copied().unwrap_or(0);
            if added <= 0 || net <= 0 || *club == self.user_club {
                continue;
            }
            let Some(player) = players.get(player_id.as_str()) else {
                continue;
            };
            // The budget the club decided under; one it did not yet have is read as today's.
            let Some(budget) = self
                .previous_budget
                .get(club.as_str())
                .or_else(|| teams.get(club.as_str()))
            else {
                continue;
            };
            let cash = self.previous_cash.get(club.as_str()).copied().unwrap_or(0);
            let (kind, via) = classify(
                player,
                club,
                before.is_some(),
                today,
                floor_clubs.contains(club.as_str()),
            );
            rises.push(WageRise {
                date: today,
                club_id: club.clone(),
                player_id: player_id.clone(),
                kind,
                via,
                weekly_added: added,
                bill_before: bill_before.get(club.as_str()).copied().unwrap_or(0),
                wage_budget: *budget,
                cash,
            });
        }
        self.previous = now;
        self.previous_cash = club_cash(game);
        self.previous_budget = club_budgets(game);
        rises
    }
}

// ---------------------------------------------------------------------------------------------
// The observer
// ---------------------------------------------------------------------------------------------

/// Plugs the watch and the season-end series into a run. Lines are returned for the caller to
/// log; a violation is a hard-invariant breach, a verdict is a model-health one.
pub struct EconomicHealth {
    watch: WageWatch,
    pub books: Vec<SeasonBooks>,
    /// Season, by kind: `(count, weekly wage added)`, all AI clubs.
    season_rises: BTreeMap<RiseKind, (usize, i64)>,
    /// The same for the rises made past the wage budget or in debt, by kind.
    season_over_budget: BTreeMap<RiseKind, (usize, i64)>,
    /// Hard-invariant breaches this season, and the first of the run for the log.
    pub violations: Vec<WageRise>,
    /// Every breach of the run, counted as they happen (the per-season list above is drained).
    pub breaches_total: usize,
    pub first_events: Vec<WageRise>,
    previous_loss_clubs: HashSet<String>,
    lines: Vec<(u32, String)>,
    season: u32,
}

/// The first breaches kept whole, so the first decisions that created unaffordable growth can be
/// read; later ones are counted.
const FIRST_EVENTS_KEPT: usize = 25;

impl EconomicHealth {
    pub fn new(game: &Game) -> Self {
        Self {
            watch: WageWatch::new(game),
            books: Vec::new(),
            season_rises: BTreeMap::new(),
            season_over_budget: BTreeMap::new(),
            violations: Vec::new(),
            breaches_total: 0,
            first_events: Vec::new(),
            previous_loss_clubs: HashSet::new(),
            lines: Vec::new(),
            season: 0,
        }
    }

    /// Lines written since the last call: `(season, "kind|body")`.
    pub fn take_lines(&mut self) -> Vec<(u32, String)> {
        std::mem::take(&mut self.lines)
    }

    fn season_books(&mut self, game: &Game, season: u32) -> SeasonBooks {
        let bills = wage_bills_by_club(game);
        let mut ratios: Vec<f64> = game
            .teams
            .iter()
            .filter(|team| team.wage_budget > 0)
            .map(|team| bills.get(&team.id).copied().unwrap_or(0) as f64 / team.wage_budget as f64)
            .collect();
        ratios.sort_by(f64::total_cmp);
        let median = ratios.get(ratios.len() / 2).copied().unwrap_or(0.0);
        let mut net: HashMap<&str, i64> = HashMap::new();
        let (mut wages, mut income) = (0i64, 0i64);
        for post in game.cash_journal.iter() {
            if post.kind == CashKind::OpeningBalance {
                continue;
            }
            *net.entry(post.club_id.as_str()).or_default() += post.amount;
            match post.kind {
                CashKind::PlayerWages => wages += -post.amount,
                CashKind::Matchday | CashKind::Sponsorship => income += post.amount,
                _ => {}
            }
        }
        let loss_clubs: HashSet<String> = net
            .iter()
            .filter(|(_, total)| **total < 0)
            .map(|(club, _)| (*club).to_string())
            .collect();
        let persistent = loss_clubs.intersection(&self.previous_loss_clubs).count();
        self.previous_loss_clubs = loss_clubs;
        SeasonBooks {
            season,
            clubs: game.teams.len(),
            debt_clubs: game.teams.iter().filter(|team| team.finance < 0).count(),
            median_wage_ratio: median,
            system_cash: game.teams.iter().map(|team| team.finance).sum(),
            wages_to_recurring_income: if income > 0 {
                wages as f64 / income as f64
            } else {
                0.0
            },
            persistent_loss_clubs: persistent,
        }
    }

    fn close_season(&mut self, game: &Game) {
        self.season += 1;
        let season = self.season;
        let rises = |table: &BTreeMap<RiseKind, (usize, i64)>| {
            table
                .iter()
                .map(|(kind, (count, added))| format!("{}:{count}:+{added}/wk", kind.name()))
                .collect::<Vec<_>>()
                .join(",")
        };
        self.lines.push((
            season,
            format!(
                "wage_growth|all_ai[{}] over_budget_or_in_debt[{}] breaches={} (first {} kept)",
                rises(&self.season_rises),
                rises(&self.season_over_budget),
                self.violations.len(),
                self.first_events.len()
            ),
        ));
        let books = self.season_books(game, season);
        self.lines.push((
            season,
            format!(
                "econ_health|clubs={} debt_clubs={} debt_share={:.3} median_wage_ratio={:.2} system_cash_M={:.1} wages_to_recurring_income={:.2} persistent_loss_clubs={}",
                books.clubs,
                books.debt_clubs,
                books.debt_clubs as f64 / books.clubs.max(1) as f64,
                books.median_wage_ratio,
                books.system_cash as f64 / 1e6,
                books.wages_to_recurring_income,
                books.persistent_loss_clubs,
            ),
        ));
        self.books.push(books);
        self.season_rises.clear();
        self.season_over_budget.clear();
    }

    /// The model-health verdict line over the seasons so far.
    /// Whether the run's season series shows a sustained systemic deterioration: the condition
    /// the acceptance command must fail on, not merely print.
    pub fn is_systemic_failure(&self) -> bool {
        !systemic_deterioration(&self.books).is_empty()
    }

    pub fn verdict_line(&self) -> String {
        let found = systemic_deterioration(&self.books);
        if found.is_empty() {
            format!(
                "econ_verdict|PASS seasons={} total_breaches={}",
                self.books.len(),
                self.breaches_total
            )
        } else {
            let reasons = found
                .iter()
                .map(|d| format!("{} from season {}: {}", d.rule, d.from_season, d.detail))
                .collect::<Vec<_>>()
                .join(" ## ");
            format!("econ_verdict|FAIL {reasons}")
        }
    }
}

impl SeasonObserver for EconomicHealth {
    fn on_day_end(&mut self, game: &Game, _season: u32, _day: u32) {
        for rise in self.watch.after_day(game) {
            let entry = self.season_rises.entry(rise.kind).or_default();
            entry.0 += 1;
            entry.1 += rise.weekly_added;
            if rise.broke_the_rule() || rise.kind == RiseKind::FloorEmergency {
                let entry = self.season_over_budget.entry(rise.kind).or_default();
                entry.0 += 1;
                entry.1 += rise.weekly_added;
            }
            if rise.broke_the_rule() {
                if self.first_events.len() < FIRST_EVENTS_KEPT {
                    self.first_events.push(rise.clone());
                }
                self.breaches_total += 1;
                self.violations.push(rise);
            }
        }
    }

    fn on_season_end(&mut self, game: &Game, _summary: &EndOfSeasonSummary, _season: u32) {
        self.close_season(game);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn books(season: u32, ratio: f64, debt: usize, cash_m: i64) -> SeasonBooks {
        SeasonBooks {
            season,
            clubs: 440,
            debt_clubs: debt,
            median_wage_ratio: ratio,
            system_cash: cash_m * 1_000_000,
            wages_to_recurring_income: 0.5,
            persistent_loss_clubs: 0,
        }
    }

    /// The historical failing ten-season run, `career10 generated 10 59 --everything` at
    /// `bfe0c978` and at `87598875` (RELEASE14 §2): median wage / budget, clubs in debt and the
    /// world's cash (the finance and economy lines of final-gen-everything.stdout), per season
    /// end. Copied from the log, not reconstructed.
    fn historical_collapse() -> Vec<SeasonBooks> {
        let ratios = [1.00, 1.12, 1.30, 1.49, 1.72, 1.89, 2.14, 2.40, 2.84, 3.16];
        let debts = [0, 0, 2, 37, 121, 184, 221, 247, 277, 297];
        let cash = [
            4_375, 6_018, 7_222, 7_891, 7_521, 5_852, 3_577, 997, -2_337, -6_702,
        ];
        (0..10)
            .map(|i| books(i as u32 + 1, ratios[i], debts[i], cash[i]))
            .collect()
    }

    /// Given the historical failing full-world run
    /// When it is judged
    /// Then every one of the three rules names it: the check is not tuned to one symptom.
    #[test]
    fn the_historical_full_world_collapse_fails_the_economic_health_check() {
        let rules: Vec<&str> = systemic_deterioration(&historical_collapse())
            .iter()
            .map(|d| d.rule)
            .collect();

        assert!(rules.contains(&"median-club-wage-overrun"), "{rules:?}");
        assert!(rules.contains(&"widespread-debt"), "{rules:?}");
        assert!(rules.contains(&"aggregate-cash-negative"), "{rules:?}");
    }

    /// Given the default-scope generated world's shape (wage/budget 1.00, nobody in debt, cash
    /// growing from 4.5 B to 16.7 B)
    /// When it is judged
    /// Then it is healthy.
    #[test]
    fn a_healthy_default_world_passes() {
        let healthy: Vec<SeasonBooks> = (0..10)
            .map(|i| books(i + 1, 1.0, 0, 4_500 + 1_200 * i as i64))
            .collect();

        assert!(systemic_deterioration(&healthy).is_empty());
    }

    /// Given a world in which a fifth of the clubs go into debt for one season only
    /// When it is judged
    /// Then it is not a systemic deterioration: one bad year is not a trend.
    #[test]
    fn one_bad_season_of_debt_is_not_a_sustained_deterioration() {
        let mut seasons: Vec<SeasonBooks> = (0..10)
            .map(|i| books(i + 1, 1.0, 5, 4_500 + 500 * i as i64))
            .collect();
        seasons[4].debt_clubs = 120;
        seasons[4].median_wage_ratio = 1.4;

        assert!(systemic_deterioration(&seasons).is_empty());
    }

    /// Given a world in which individual clubs are always in difficulty (8 % of them in debt
    /// every season, like the FM24 careers) but the median club is on budget and cash grows
    /// When it is judged
    /// Then a club's debt is allowed: no rule fires.
    #[test]
    fn some_clubs_in_debt_every_season_is_allowed() {
        let seasons: Vec<SeasonBooks> = (0..10)
            .map(|i| books(i + 1, 1.02, 35, 12_000 + 4_000 * i as i64))
            .collect();

        assert!(systemic_deterioration(&seasons).is_empty());
    }

    /// Given aggregate cash that falls at four consecutive season ends while staying positive
    /// When it is judged
    /// Then the drain is named, though no club is yet in debt.
    #[test]
    fn a_sustained_cash_drain_is_named_before_it_goes_negative() {
        let cash = [9_000, 8_000, 7_000, 6_000, 5_000];
        let seasons: Vec<SeasonBooks> = cash
            .iter()
            .enumerate()
            .map(|(i, c)| books(i as u32 + 1, 1.0, 0, *c))
            .collect();

        let found = systemic_deterioration(&seasons);

        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!(found[0].rule, "aggregate-cash-draining");
    }

    /// Given a median wage ratio exactly at, and just above, the overrun threshold
    /// When the series is judged over the required number of seasons
    /// Then only a run of the full length strictly above it fires: N-1 seasons, or a ratio at the
    ///      threshold, does not.
    #[test]
    fn the_wage_overrun_rule_fires_on_exactly_its_run_length_and_threshold() {
        let run = |ratio: f64, len: u32| -> Vec<SeasonBooks> {
            (0..len)
                .map(|i| books(i + 1, ratio, 0, 5_000 + 100 * i as i64))
                .collect()
        };
        let fires = |series: &[SeasonBooks]| {
            systemic_deterioration(series)
                .iter()
                .any(|d| d.rule == "median-club-wage-overrun")
        };
        assert!(fires(&run(
            WAGE_OVERRUN_RATIO + 0.01,
            WAGE_OVERRUN_SEASONS as u32
        )));
        assert!(!fires(&run(
            WAGE_OVERRUN_RATIO + 0.01,
            WAGE_OVERRUN_SEASONS as u32 - 1
        )));
        assert!(!fires(&run(
            WAGE_OVERRUN_RATIO,
            WAGE_OVERRUN_SEASONS as u32 + 3
        )));
    }

    /// Given a share of clubs in debt exactly at, and just below, the widespread-debt threshold
    /// When it persists for the required seasons
    /// Then the threshold is inclusive and the run length exact.
    #[test]
    fn the_debt_rule_is_inclusive_at_its_share_and_exact_in_its_run() {
        let at = (WIDESPREAD_DEBT_SHARE * 440.0).ceil() as usize;
        let series = |debt: usize, len: u32| -> Vec<SeasonBooks> {
            (0..len)
                .map(|i| books(i + 1, 1.0, debt, 5_000 + 100 * i as i64))
                .collect()
        };
        let fires = |s: &[SeasonBooks]| {
            systemic_deterioration(s)
                .iter()
                .any(|d| d.rule == "widespread-debt")
        };
        assert!(fires(&series(at, WIDESPREAD_DEBT_SEASONS as u32)));
        assert!(!fires(&series(at - 1, WIDESPREAD_DEBT_SEASONS as u32 + 2)));
        assert!(!fires(&series(at, WIDESPREAD_DEBT_SEASONS as u32 - 1)));
    }

    /// Given cash that falls at exactly the required number of consecutive season ends (and one fewer)
    /// When judged
    /// Then the drain is named at the required length and not before; a cash of exactly zero is not negative.
    #[test]
    fn the_cash_rule_needs_its_full_run_and_only_negative_cash_is_negative() {
        let falling = |len: usize| -> Vec<SeasonBooks> {
            (0..len)
                .map(|i| books(i as u32 + 1, 1.0, 0, 9_000 - 100 * i as i64))
                .collect()
        };
        let drains = |s: &[SeasonBooks]| {
            systemic_deterioration(s)
                .iter()
                .any(|d| d.rule == "aggregate-cash-draining")
        };
        assert!(drains(&falling(CASH_DECLINE_SEASONS + 1)));
        assert!(!drains(&falling(CASH_DECLINE_SEASONS)));
        let zero = vec![books(1, 1.0, 0, 0)];
        assert!(systemic_deterioration(&zero).is_empty());
        let below = vec![books(1, 1.0, 0, -1)];
        assert_eq!(
            systemic_deterioration(&below)[0].rule,
            "aggregate-cash-negative"
        );
    }

    /// Given a club with no wage budget at all
    /// When it adds a wage while in credit
    /// Then it is no breach: with nothing to exceed, only debt counts.
    #[test]
    fn a_club_with_no_wage_budget_breaks_the_rule_only_in_debt() {
        assert!(!rise(RiseKind::Signing, 500, 0, 5).broke_the_rule());
        assert!(rise(RiseKind::Signing, 500, 0, -1).broke_the_rule());
    }

    fn rise(kind: RiseKind, bill: i64, budget: i64, cash: i64) -> WageRise {
        WageRise {
            date: NaiveDate::from_ymd_opt(2033, 8, 1).unwrap(),
            club_id: "ai".into(),
            player_id: "p".into(),
            kind,
            via: String::new(),
            weekly_added: 100,
            bill_before: bill,
            wage_budget: budget,
            cash,
        }
    }

    /// Given a raise or a signing by an AI club already at its wage budget, or in debt
    /// When the rule is applied
    /// Then it is a breach; the same decision by a club with room is not.
    #[test]
    fn a_routine_rise_past_the_budget_or_in_debt_is_a_breach() {
        assert!(rise(RiseKind::RenewalRaise, 1_000, 1_000, 5).broke_the_rule());
        assert!(rise(RiseKind::Signing, 500, 1_000, -1).broke_the_rule());
        assert!(!rise(RiseKind::Signing, 500, 1_000, 5).broke_the_rule());
    }

    /// Given the rises that are not a club's own routine choice (an emergency squad-floor
    /// signing, a loan return, the youth intake)
    /// When the rule is applied to a club past its budget
    /// Then none is a breach: they are counted, never forbidden.
    #[test]
    fn an_emergency_or_a_contract_already_held_is_not_a_breach() {
        for kind in [
            RiseKind::FloorEmergency,
            RiseKind::LoanReturn,
            RiseKind::Other,
        ] {
            assert!(!rise(kind, 2_000, 1_000, -50).broke_the_rule(), "{kind:?}");
        }
    }
}

/// `WageWatch::after_day` on a real two-day `Game`: what it reports for a decision the club made,
/// and what it must not report. Its pure rules are tested above; these are the part that reads
/// the game, which is where a mislabelled cause or a wrong filter would turn the invariant
/// silently green.
#[cfg(test)]
mod wage_watch_tests {
    use super::*;
    use chrono::{TimeZone, Utc};
    use domain::contract_ledger::{ContractRecord, ContractSource};
    use domain::manager::Manager;
    use domain::player::{PlayerMovementEntry, Position};
    use domain::team::Team;
    use ofm_core::clock::GameClock;
    use ofm_core::squad_floor::{Shortage, SquadFloorTopUp};

    const AI: &str = "ai-club";
    const USER: &str = "user-club";

    fn club(id: &str, wage_budget: i64, cash: i64) -> Team {
        let mut team = Team::new(
            id.to_string(),
            id.to_string(),
            id.to_string(),
            "ENG".to_string(),
            "Town".to_string(),
            "Ground".to_string(),
            10_000,
        );
        team.wage_budget = wage_budget;
        team.finance = cash;
        team
    }

    fn attributes() -> domain::player::PlayerAttributes {
        domain::player::PlayerAttributes {
            pace: 50,
            stamina: 50,
            strength: 50,
            agility: 50,
            passing: 50,
            shooting: 50,
            tackling: 50,
            dribbling: 50,
            defending: 50,
            positioning: 50,
            vision: 50,
            decisions: 50,
            composure: 50,
            aggression: 50,
            teamwork: 50,
            leadership: 50,
            handling: 50,
            reflexes: 50,
            aerial: 50,
        }
    }

    fn player(id: &str) -> Player {
        Player::new(
            id.to_string(),
            id.to_string(),
            id.to_string(),
            "2000-01-01".to_string(),
            "ENG".to_string(),
            Position::Forward,
            attributes(),
        )
    }

    /// Two clubs, the manager at `USER`, a player on `AI`'s books at a wage of 1 000 a week.
    fn game(ai_budget: i64, ai_cash: i64) -> Game {
        let mut manager = Manager::new(
            "m".to_string(),
            "M".to_string(),
            "M".to_string(),
            "1980-01-01".to_string(),
            "England".to_string(),
        );
        manager.hire(USER.to_string());
        let mut game = Game::new(
            GameClock::new(Utc.with_ymd_and_hms(2026, 8, 3, 0, 0, 0).unwrap()),
            manager,
            vec![
                club(AI, ai_budget, ai_cash),
                club(USER, 1_000_000, 1_000_000),
            ],
            vec![player("incumbent")],
            vec![],
            vec![],
        );
        put_on_books(
            &mut game,
            "incumbent",
            AI,
            1_000,
            PlayerMovementKind::InitialContract,
        );
        game
    }

    /// Writes `club` as the player's employer at `wage`, the way a signing or a renewal does: the
    /// club, and the contract entry in his ledger that `Player::wage` reads.
    fn put_on_books(game: &mut Game, id: &str, club: &str, wage: u32, kind: PlayerMovementKind) {
        let today = game
            .clock
            .current_date
            .date_naive()
            .format("%Y-%m-%d")
            .to_string();
        let player = game
            .players
            .iter_mut()
            .find(|p| p.id == id)
            .expect("the player");
        player.team_id = Some(club.to_string());
        player
            .record_movement(PlayerMovementEntry {
                to_team_id: Some(club.to_string()),
                contract: Some(ContractRecord {
                    start: Some(today.clone()),
                    end: Some("2029-06-30".to_string()),
                    weekly_wage: wage,
                    source: ContractSource::FreeAgent,
                }),
                ..PlayerMovementEntry::new(today, kind)
            })
            .expect("the ledger records the contract");
    }

    fn next_day(game: &mut Game) {
        game.clock.advance_days(1);
    }

    fn add_player(game: &mut Game, id: &str) {
        game.players.push(player(id));
    }

    /// Given an AI club at its wage budget and in debt, which signs a player on a new day
    /// When the watch looks at the day
    /// Then it reports one signing with the books the club decided under, and it is a breach.
    #[test]
    fn a_signing_by_a_club_at_its_budget_and_in_debt_is_reported_as_a_breach() {
        let mut game = game(1_000, -5);
        let mut watch = WageWatch::new(&game);
        add_player(&mut game, "arrival");
        put_on_books(
            &mut game,
            "arrival",
            AI,
            300,
            PlayerMovementKind::FreeAgentSigning,
        );
        next_day(&mut game);

        let rises = watch.after_day(&game);

        assert_eq!(rises.len(), 1);
        let rise = &rises[0];
        assert_eq!(rise.player_id, "arrival");
        assert_eq!(rise.kind, RiseKind::Signing);
        assert_eq!(
            (
                rise.weekly_added,
                rise.bill_before,
                rise.wage_budget,
                rise.cash
            ),
            (300, 1_000, 1_000, -5)
        );
        assert!(rise.broke_the_rule());
    }

    /// Given an AI club with room under its budget and cash in hand, which signs a player
    /// When the watch looks at the day
    /// Then the signing is reported, and it is not a breach.
    #[test]
    fn a_signing_within_the_budget_is_reported_and_is_not_a_breach() {
        let mut game = game(5_000, 100_000);
        let mut watch = WageWatch::new(&game);
        add_player(&mut game, "arrival");
        put_on_books(
            &mut game,
            "arrival",
            AI,
            300,
            PlayerMovementKind::FreeAgentSigning,
        );
        next_day(&mut game);

        let rises = watch.after_day(&game);

        assert_eq!(rises.len(), 1);
        assert!(!rises[0].broke_the_rule());
    }

    /// Given a club past its budget whose player's contract ends on the day it signs his
    /// replacement at the same wage
    /// When the watch looks at the day
    /// Then nothing is reported: the rule is about the club's bill, not about arrivals.
    #[test]
    fn a_replacement_signed_the_day_a_contract_ends_is_not_a_rise() {
        let mut game = game(1_000, -5);
        let mut watch = WageWatch::new(&game);
        game.players[0].team_id = None;
        add_player(&mut game, "replacement");
        put_on_books(
            &mut game,
            "replacement",
            AI,
            1_000,
            PlayerMovementKind::FreeAgentSigning,
        );
        next_day(&mut game);

        assert!(watch.after_day(&game).is_empty());
    }

    /// Given the manager's own club, in debt, signing a player
    /// When the watch looks at the day
    /// Then it is never judged: its manager chooses.
    #[test]
    fn the_managers_own_club_is_never_judged() {
        let mut game = game(1_000, -5);
        game.teams[1].finance = -5;
        let mut watch = WageWatch::new(&game);
        add_player(&mut game, "arrival");
        put_on_books(
            &mut game,
            "arrival",
            USER,
            300,
            PlayerMovementKind::FreeAgentSigning,
        );
        next_day(&mut game);

        assert!(watch.after_day(&game).is_empty());
    }

    /// Given a club that signs a player on the day its board rebases its wage budget upward
    /// When the watch looks at the day
    /// Then the rise carries the budget the club decided under, not the one it was given later.
    #[test]
    fn a_budget_rebased_during_the_day_is_not_the_one_the_club_decided_under() {
        let mut game = game(1_000, 100_000);
        let mut watch = WageWatch::new(&game);
        game.teams[0].wage_budget = 50_000;
        add_player(&mut game, "arrival");
        put_on_books(
            &mut game,
            "arrival",
            AI,
            300,
            PlayerMovementKind::FreeAgentSigning,
        );
        next_day(&mut game);

        let rises = watch.after_day(&game);

        assert_eq!(rises[0].wage_budget, 1_000);
        assert!(rises[0].broke_the_rule());
    }

    /// Given a club past its budget that signs a player on a day the squad floor recorded a
    /// top-up for it
    /// When the watch looks at the day
    /// Then the rise is a floor emergency, which is allowed and so is not a breach.
    #[test]
    fn a_signing_on_the_day_of_a_floor_top_up_is_an_emergency_not_a_breach() {
        let mut game = game(1_000, -5);
        let mut watch = WageWatch::new(&game);
        add_player(&mut game, "arrival");
        put_on_books(
            &mut game,
            "arrival",
            AI,
            300,
            PlayerMovementKind::FreeAgentSigning,
        );
        game.squad_floor_top_ups.push(SquadFloorTopUp {
            date: game.clock.current_date.format("%Y-%m-%d").to_string(),
            team_id: AI.to_string(),
            short: vec![(Shortage::Group(Position::Forward), 1)],
            unfilled: vec![],
        });
        next_day(&mut game);

        let rises = watch.after_day(&game);

        assert_eq!(rises[0].kind, RiseKind::FloorEmergency);
        assert!(!rises[0].broke_the_rule());
    }

    /// Given a club past its budget that raises an existing player's wage by a renewal
    /// When the watch looks at the day
    /// Then it reports a renewal raise, and it is a breach.
    #[test]
    fn a_renewal_raise_by_a_club_past_its_budget_is_a_breach() {
        let mut game = game(1_000, 100_000);
        let mut watch = WageWatch::new(&game);
        put_on_books(
            &mut game,
            "incumbent",
            AI,
            1_200,
            PlayerMovementKind::Renewal,
        );
        next_day(&mut game);

        let rises = watch.after_day(&game);

        assert_eq!(rises.len(), 1);
        assert_eq!(rises[0].kind, RiseKind::RenewalRaise);
        assert_eq!(rises[0].weekly_added, 200);
        assert!(rises[0].broke_the_rule());
    }

    /// Given the picture one day leaves
    /// When the next day changes nothing
    /// Then the watch reports nothing: yesterday's signing is not reported twice.
    #[test]
    fn a_rise_is_reported_on_its_day_only() {
        let mut game = game(1_000, -5);
        let mut watch = WageWatch::new(&game);
        add_player(&mut game, "arrival");
        put_on_books(
            &mut game,
            "arrival",
            AI,
            300,
            PlayerMovementKind::FreeAgentSigning,
        );
        next_day(&mut game);
        assert_eq!(watch.after_day(&game).len(), 1);
        next_day(&mut game);

        assert!(watch.after_day(&game).is_empty());
    }

    /// Given the historical failing run's season series in the observer
    /// When the run is judged
    /// Then it is a systemic failure, and a healthy series is not: the verdict the acceptance
    /// command exits on.
    #[test]
    fn the_observer_calls_the_historical_collapse_a_systemic_failure_and_a_healthy_run_not() {
        let mut health = EconomicHealth::new(&game(5_000, 100_000));
        health.books = (0..10)
            .map(|i| SeasonBooks {
                season: i as u32 + 1,
                clubs: 440,
                debt_clubs: [0, 0, 2, 37, 121, 184, 221, 247, 277, 297][i],
                median_wage_ratio: [1.00, 1.12, 1.30, 1.49, 1.72, 1.89, 2.14, 2.40, 2.84, 3.16][i],
                system_cash: 4_000_000_000 - i as i64 * 1_000_000_000,
                wages_to_recurring_income: 0.5,
                persistent_loss_clubs: 0,
            })
            .collect();
        assert!(health.is_systemic_failure());
        assert!(health.verdict_line().contains("FAIL"));

        health.books = (0..10)
            .map(|i| SeasonBooks {
                season: i as u32 + 1,
                clubs: 440,
                debt_clubs: 0,
                median_wage_ratio: 1.0,
                system_cash: 4_000_000_000 + i as i64 * 1_000_000_000,
                wages_to_recurring_income: 0.5,
                persistent_loss_clubs: 0,
            })
            .collect();
        assert!(!health.is_systemic_failure());
        assert!(health.verdict_line().contains("PASS"));
    }
}
