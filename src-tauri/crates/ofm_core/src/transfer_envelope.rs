//! The board's annual transfer envelope: the one place that decides how much a club may spend on
//! transfers in the season that is starting.
//!
//! The envelope used to be 15 % of the club's cash at every rollover. Cash only ever grows in this
//! economy (a 26-34 % operating margin, no owner dividend), so the envelope grew with it and the
//! pool of players a club could afford grew without a limit (BALANCE11 §3.3, §4.4: cash x4.5 over
//! ten seasons, transfers per season 86 -> 596). The board now plans on what the club *earns*:
//!
//! `envelope = min(cash allowance, revenue ceiling)`
//!
//! - **cash allowance** (15 % of the cash not already promised to deals waiting to register): a
//!   club never plans on money it does not hold,
//!   and the prize money it was just paid is already in its cash, so prizes reach the envelope
//!   here and are not counted twice in the ceiling;
//! - **revenue ceiling** ([`REVENUE_CEILING_PCT`] of the club's yearly recurring income): matchday
//!   and sponsorship over the last 365 days as the cash journal recorded them. Transfer fees,
//!   loan fees, prize money, board support and every other one-off are not recurring income and
//!   are excluded: a club that sold a star does not plan next year's budget on the fee, and a
//!   cup run is not an annuity.
//!
//! What it does not touch: the money a club *receives* for a sale during the season still goes into
//! its envelope when the transfer settles (`transfers::terms::apply_budgets`), so a club may
//! reinvest actual sale proceeds. Only the yearly allocation is capped. No cash is deducted, no
//! contract changes, no club is ever made insolvent: the cap lowers what the board *permits*.
//!
//! A club whose league changed is read against its new division rather than its old one, using the
//! same scales the wage budget rebasing uses (`division_move`): a relegated club plans on at most
//! 140 % of what the median club of its new division earns; a promoted one on at least 75 % of it,
//! so a promotion buys a real chance to reinforce.
//!
//! The yearly renewal runs once per club per rollover, after promotion and relegation, and never
//! while a season is in progress, so no budget the manager already agreed is altered mid-season.
//!
//! **Agreed deals cross the rollover intact.** A purchase agreed and waiting to register has reserved
//! its fee and bonus from the transfer budget (`transfers::pending_fee_commitments`; a bid is judged
//! against the budget *less* that reservation). The renewal keeps that reservation: the new budget is
//! the discretionary envelope above *plus* what the agreed deals reserved. The 20 % ceiling bounds the
//! new discretionary allocation only; a deal agreed under last season's envelope is paid from it. A
//! deal that is cancelled or fails leaves its reservation in the budget, exactly as it does when it
//! fails in mid-season (the budget was never deducted), so nothing is created or destroyed.

use std::collections::HashMap;

use chrono::{Duration, NaiveDate};
use domain::finance::CashKind;

use crate::division_move::{DivisionMove, PROMOTED_SCALE_PCT, RELEGATED_SCALE_PCT};
use crate::game::Game;

/// The share of a club's cash the board allows for transfers in a new season.
pub(crate) const CASH_ALLOWANCE_PCT: f64 = 0.15;
/// The share of a club's yearly recurring income the board allows for transfers.
pub(crate) const REVENUE_CEILING_PCT: i64 = 20;
/// Fewer days of journal than this are not a year to plan on: the ceiling is not applied.
const MIN_OBSERVED_DAYS: i64 = 120;
const DAYS_PER_YEAR: i64 = 365;

/// The cash allowance alone: what a club with no recurring-income history gets, and the first of
/// the two terms of [`envelope`]. Negative cash is a hard zero, never a negative envelope.
pub(crate) fn cash_allowance(cash: i64) -> i64 {
    ((cash as f64 * CASH_ALLOWANCE_PCT) as i64).max(0)
}

/// The transfer envelope of a club with this `cash` and, when its books hold enough of a year,
/// this `yearly_income`. `None` falls back to the cash allowance alone.
pub(crate) fn envelope(cash: i64, yearly_income: Option<i64>) -> i64 {
    let allowance = cash_allowance(cash);
    match yearly_income {
        Some(income) => allowance.min(income.max(0).saturating_mul(REVENUE_CEILING_PCT) / 100),
        None => allowance,
    }
}

/// The income a club moved to another division is planned on: a relegated club keeps some of its
/// old scale but not all of it, a promoted club is lifted towards its new division.
fn income_after_move(own: i64, division_median: i64, change: Option<DivisionMove>) -> i64 {
    match change {
        Some(DivisionMove::Relegated) => own.min(division_median * RELEGATED_SCALE_PCT / 100),
        Some(DivisionMove::Promoted) => own.max(division_median * PROMOTED_SCALE_PCT / 100),
        None => own,
    }
}

fn median(values: &mut [i64]) -> i64 {
    if values.is_empty() {
        return 0;
    }
    values.sort_unstable();
    values[values.len() / 2]
}

/// Every club's yearly recurring income (matchday and sponsorship, the journal's last 365 days),
/// scaled up to a year when the journal is younger than one. Empty when the journal holds fewer
/// than [`MIN_OBSERVED_DAYS`] days of income: there is no year to plan on yet.
pub(crate) fn yearly_recurring_income(game: &Game) -> HashMap<String, i64> {
    let today = game.clock.current_date.date_naive();
    let since = today - Duration::days(DAYS_PER_YEAR);
    let since_text = since.format("%Y-%m-%d").to_string();
    let mut totals: HashMap<String, i64> = HashMap::new();
    let mut earliest: Option<&str> = None;
    for post in game.cash_journal.iter() {
        if post.date.as_str() > since_text.as_str()
            && matches!(post.kind, CashKind::Matchday | CashKind::Sponsorship)
        {
            *totals.entry(post.club_id.clone()).or_default() += post.amount;
            earliest =
                Some(earliest.map_or(post.date.as_str(), |known| known.min(post.date.as_str())));
        }
    }
    let Some(first) = earliest.and_then(|date| NaiveDate::parse_from_str(date, "%Y-%m-%d").ok())
    else {
        return HashMap::new();
    };
    let observed = ((today - first).num_days() + 1).clamp(1, DAYS_PER_YEAR);
    if observed < MIN_OBSERVED_DAYS {
        return HashMap::new();
    }
    if observed < DAYS_PER_YEAR {
        for income in totals.values_mut() {
            *income = *income * DAYS_PER_YEAR / observed;
        }
    }
    totals
}

/// Sets the transfer envelope of each of `club_ids` for the season now starting. Called once per
/// club per rollover, after the divisions were redrawn, so a promoted or relegated club is read
/// against the division it now plays in.
pub(crate) fn renew_envelopes(game: &mut Game, club_ids: &[String]) {
    let income = yearly_recurring_income(game);
    let moves = crate::division_move::recent_division_moves(game);
    let renewed: Vec<(String, i64)> = club_ids
        .iter()
        .filter_map(|club_id| {
            let team = game.teams.iter().find(|team| &team.id == club_id)?;
            let planned = income.get(club_id).map(|&own| {
                let change = moves.get(club_id).copied();
                let Some(change) = change else {
                    return own;
                };
                let mut peers: Vec<i64> = crate::end_of_season::club_league_table(game, club_id)
                    .map(|division| {
                        division
                            .participant_ids
                            .iter()
                            .filter(|id| *id != club_id)
                            .filter_map(|id| income.get(id).copied())
                            .collect()
                    })
                    .unwrap_or_default();
                if peers.is_empty() {
                    return own;
                }
                income_after_move(own, median(&mut peers), Some(change))
            });
            // Money already promised to deals agreed and waiting to register belongs to those deals,
            // in both of the club's books: the cash is not cash the board can plan a new season's
            // spending on (counting it would spend it twice), and the transfer budget those deals
            // reserved is carried over on top of the new allowance, so the allowance renewal cannot
            // take it back. Registration then deducts it, leaving exactly the allowance.
            let promised = crate::transfers::pending_fee_commitments(game, club_id);
            Some((
                club_id.clone(),
                envelope(team.finance.saturating_sub(promised.cash), planned)
                    .saturating_add(promised.budget),
            ))
        })
        .collect();
    for (club_id, budget) in renewed {
        if let Some(team) = game.teams.iter_mut().find(|team| team.id == club_id) {
            team.transfer_budget = budget;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Given a club whose cash is far larger than its income
    /// When the board renews the envelope
    /// Then the revenue ceiling, not the cash, decides it.
    #[test]
    fn a_cash_rich_club_is_held_to_its_revenue_ceiling() {
        // 15 % of 2 000 M of cash would be 300 M; income of 100 M allows the ceiling's share of it.
        assert_eq!(
            envelope(2_000_000_000, Some(100_000_000)),
            100_000_000 * REVENUE_CEILING_PCT / 100
        );
    }

    /// Given a club whose income is large and whose cash is small
    /// When the board renews the envelope
    /// Then it plans on the cash it holds, as it always did.
    #[test]
    fn a_cash_poor_club_keeps_its_cash_allowance() {
        assert_eq!(envelope(10_000_000, Some(500_000_000)), 1_500_000);
    }

    /// Given a club with no usable year of books
    /// When the board renews the envelope
    /// Then the cash allowance applies, exactly as before the revenue ceiling existed.
    #[test]
    fn a_club_without_a_year_of_history_gets_the_cash_allowance() {
        assert_eq!(envelope(40_000_000, None), cash_allowance(40_000_000));
        assert_eq!(cash_allowance(40_000_000), 6_000_000);
    }

    /// Given a club in debt or with negative income
    /// When the board renews the envelope
    /// Then the envelope is a hard zero, never negative.
    #[test]
    fn debt_or_a_loss_gives_a_zero_envelope() {
        assert_eq!(envelope(-5_000_000, Some(80_000_000)), 0);
        assert_eq!(envelope(50_000_000, Some(-1)), 0);
    }

    /// Given two clubs with the same cash
    /// When the revenue ceiling applies
    /// Then the club that earns more keeps the bigger envelope.
    #[test]
    fn a_wealthy_club_stays_stronger_than_a_constrained_one() {
        let rich = envelope(1_000_000_000, Some(400_000_000));
        let poor = envelope(1_000_000_000, Some(40_000_000));
        assert!(rich > poor && poor > 0);
    }

    /// Given a relegated club that earned like its old division
    /// When it is read against its new division
    /// Then it plans on at most 140 % of the new division's median income, and a promoted club on
    ///      at least 75 % of it.
    #[test]
    fn a_division_move_rescales_the_income_it_is_planned_on() {
        assert_eq!(
            income_after_move(1_000, 100, Some(DivisionMove::Relegated)),
            140
        );
        assert_eq!(
            income_after_move(100, 100, Some(DivisionMove::Relegated)),
            100
        );
        assert_eq!(income_after_move(10, 100, Some(DivisionMove::Promoted)), 75);
        assert_eq!(
            income_after_move(500, 100, Some(DivisionMove::Promoted)),
            500
        );
        assert_eq!(income_after_move(77, 100, None), 77);
    }

    fn game_on(date: (i32, u32, u32), clubs: &[(&str, i64)]) -> Game {
        use chrono::TimeZone;
        use domain::manager::Manager;
        let teams: Vec<_> = clubs
            .iter()
            .map(|(id, cash)| {
                let mut team = domain::team::Team::new(
                    (*id).to_string(),
                    format!("{id} FC"),
                    "TST".into(),
                    "England".into(),
                    "Town".into(),
                    "Ground".into(),
                    20_000,
                );
                team.finance = *cash;
                team
            })
            .collect();
        let clock = crate::clock::GameClock::new(
            chrono::Utc
                .with_ymd_and_hms(date.0, date.1, date.2, 12, 0, 0)
                .unwrap(),
        );
        let manager = Manager::new(
            "m".into(),
            "A".into(),
            "B".into(),
            "1980-01-01".into(),
            "England".into(),
        );
        Game::new(clock, manager, teams, vec![], vec![], vec![])
    }

    fn post_weekly(
        game: &mut Game,
        club: &str,
        kind: CashKind,
        amount: i64,
        from: &str,
        weeks: i64,
    ) {
        let start = NaiveDate::parse_from_str(from, "%Y-%m-%d").unwrap();
        for week in 0..weeks {
            crate::finances::post(game, club, amount, kind, start + Duration::days(week * 7))
                .unwrap();
        }
    }

    /// Given a club with a year of weekly matchday and sponsorship income plus a one-off transfer
    /// fee and a prize
    /// When the yearly recurring income is read
    /// Then only matchday and sponsorship count.
    #[test]
    fn only_matchday_and_sponsorship_are_recurring_income() {
        let mut game = game_on((2027, 6, 30), &[("alpha", 5_000_000)]);
        post_weekly(
            &mut game,
            "alpha",
            CashKind::Matchday,
            100_000,
            "2026-07-01",
            52,
        );
        post_weekly(
            &mut game,
            "alpha",
            CashKind::Sponsorship,
            300_000,
            "2026-07-01",
            52,
        );
        let date = NaiveDate::from_ymd_opt(2027, 5, 1).unwrap();
        crate::finances::post(
            &mut game,
            "alpha",
            90_000_000,
            CashKind::TransferFeeIn,
            date,
        )
        .unwrap();
        crate::finances::post(&mut game, "alpha", 5_000_000, CashKind::PrizeMoney, date).unwrap();

        let income = yearly_recurring_income(&game);

        assert_eq!(income["alpha"], 52 * 400_000);
    }

    /// Given a journal that holds only four months of income
    /// When the yearly recurring income is read
    /// Then it is scaled to a year; with under 120 days it is not used at all.
    #[test]
    fn a_young_journal_is_scaled_to_a_year_or_ignored() {
        let mut game = game_on((2026, 12, 1), &[("alpha", 5_000_000)]);
        post_weekly(
            &mut game,
            "alpha",
            CashKind::Matchday,
            100_000,
            "2026-08-03",
            17,
        );
        let income = yearly_recurring_income(&game);
        let observed = (NaiveDate::from_ymd_opt(2026, 12, 1).unwrap()
            - NaiveDate::from_ymd_opt(2026, 8, 3).unwrap())
        .num_days()
            + 1;
        assert_eq!(income["alpha"], 17 * 100_000 * 365 / observed);

        let mut thin = game_on((2026, 9, 15), &[("alpha", 5_000_000)]);
        post_weekly(
            &mut thin,
            "alpha",
            CashKind::Matchday,
            100_000,
            "2026-08-03",
            6,
        );
        assert!(yearly_recurring_income(&thin).is_empty());
    }

    /// Given a club the journal knows nothing of, and a year of books for another
    /// When both envelopes are renewed
    /// Then the unknown club keeps its cash allowance and the known one is held to its ceiling.
    #[test]
    fn renewal_uses_the_ceiling_where_there_is_a_year_and_the_allowance_elsewhere() {
        let mut game = game_on(
            (2027, 6, 30),
            &[("rich", 1_000_000_000), ("unknown", 20_000_000)],
        );
        post_weekly(
            &mut game,
            "rich",
            CashKind::Matchday,
            400_000,
            "2026-07-01",
            52,
        );
        game.teams[0].transfer_budget = 1;
        game.teams[1].transfer_budget = 1;

        renew_envelopes(&mut game, &["rich".to_string(), "unknown".to_string()]);

        assert_eq!(
            game.teams[0].transfer_budget,
            52 * 400_000 * REVENUE_CEILING_PCT / 100
        );
        assert_eq!(game.teams[1].transfer_budget, 3_000_000);
    }

    /// Given a club that is not renewed
    /// When another club is renewed
    /// Then its envelope is untouched (no mid-season or foreign-country change).
    #[test]
    fn a_club_that_is_not_renewed_keeps_its_agreed_envelope() {
        let mut game = game_on((2027, 6, 30), &[("a", 100_000_000), ("b", 100_000_000)]);
        game.teams[1].transfer_budget = 7_777_777;
        renew_envelopes(&mut game, &["a".to_string()]);
        assert_eq!(game.teams[1].transfer_budget, 7_777_777);
    }

    /// Given a finished division whose clubs hold cash and an old envelope
    /// When its prize money is paid and its record written
    /// Then no club's transfer envelope is touched: it is set once the ladder has moved, against the
    ///      division the club now plays in (`renew_envelopes`), never at the payout.
    #[test]
    fn paying_a_finished_division_leaves_the_envelopes_to_the_board_renewal() {
        let finished = crate::competition_test_support::table(4, 2);
        let ids = finished.participant_ids.clone();
        let clubs: Vec<(&str, i64)> = ids.iter().map(|id| (id.as_str(), 100_000_000)).collect();
        let mut game = game_on((2033, 7, 1), &clubs);
        for team in &mut game.teams {
            team.transfer_budget = 1_234_567;
        }
        let division = crate::end_of_season::finished_division_of(&finished, 0, "2033-06-30");
        assert_eq!(division.club_ids().len(), 4);

        crate::end_of_season::record_and_pay_finished_division(&mut game, division);

        assert!(
            game.teams
                .iter()
                .all(|team| team.transfer_budget == 1_234_567)
        );
        assert!(game.teams.iter().all(|team| team.history.len() == 1));
    }
}
