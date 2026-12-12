//! The season's money, read from the cash journal for the days of the season.
//!
//! No new accounting: the journal is the books. What it cannot establish is said, not estimated:
//! a club whose journal begins inside the window (its opening balance was seeded part-way through)
//! has money from before the journal that nothing records, so no figure is given for it.

use std::ops::Bound;

use domain::finance::{CashJournal, CashKind, CashPost};
use domain::season_review::{CashLine, SeasonFinances};

use crate::game::Game;

/// The journal covers the whole window: the club's books opened on or before its first day, and
/// none of its days was folded into a month's total.
fn covers_window(journal: &CashJournal, club: &str, from: &str, to: &str) -> bool {
    let opened_before = journal.iter().any(|p| {
        p.club_id == club && p.kind == CashKind::OpeningBalance && p.date.as_str() <= from
    });
    opened_before && !journal.has_fold_within(club, (Bound::Included(from), Bound::Included(to)))
}

fn total<'a>(posts: impl Iterator<Item = &'a CashPost>) -> i64 {
    posts.map(|p| p.amount).sum()
}

fn lines_of<'a>(posts: impl Iterator<Item = &'a CashPost>) -> Vec<CashLine> {
    let mut lines: Vec<CashLine> = Vec::new();
    for post in posts {
        let kind = crate::serde_name::serde_name(&post.kind);
        match lines.iter_mut().find(|l| l.kind == kind) {
            Some(line) => line.amount += post.amount,
            None => lines.push(CashLine {
                kind,
                amount: post.amount,
            }),
        }
    }
    lines.retain(|l| l.amount != 0);
    lines.sort_by(|a, b| a.kind.cmp(&b.kind));
    lines
}

/// The club's money from `from` to `to` (ISO dates, both inclusive), or `None` when the journal
/// does not cover it.
///
/// The opening cash is what the club held on the first day: every earlier post, and an opening
/// balance written that day (the books of a club open with its first movement). An opening balance
/// credited later in the window is money that appeared on the books then, so it is a movement line
/// of its own, never income. Opening plus net movement is therefore the journal's balance on `to`.
pub(super) fn season_finances(
    game: &Game,
    club: &str,
    from: &str,
    to: &str,
) -> Option<SeasonFinances> {
    let journal = &game.cash_journal;
    if from.is_empty() || !journal.contains_club(club) || !covers_window(journal, club, from, to) {
        return None;
    }
    let club_posts = || journal.iter().filter(|p| p.club_id == club);
    let is_opening_of_day_one =
        |p: &CashPost| p.kind == CashKind::OpeningBalance && p.date.as_str() == from;
    let opening_cash =
        total(club_posts().filter(|p| p.date.as_str() < from || is_opening_of_day_one(p)));
    let later_credits = || {
        club_posts().filter(|p| {
            p.kind == CashKind::OpeningBalance && p.date.as_str() > from && p.date.as_str() <= to
        })
    };
    let movements = || journal.movements_of(club, from..=to).chain(later_credits());
    let net_cash_movement = total(movements());
    let counted = || movements().filter(|p| p.kind.counts_toward_season_totals());
    let income: i64 = counted().map(|p| p.amount).filter(|a| *a > 0).sum();
    let expenses: i64 = counted().map(|p| -p.amount).filter(|a| *a > 0).sum();
    let paid = |kind: CashKind| -total(movements().filter(|p| p.kind == kind));
    Some(SeasonFinances {
        income,
        expenses,
        net_cash_movement,
        closing_cash: opening_cash + net_cash_movement,
        opening_cash: Some(opening_cash),
        player_wages: paid(CashKind::PlayerWages),
        staff_wages: paid(CashKind::StaffWages),
        transfer_fees_paid: paid(CashKind::TransferFeeOut),
        transfer_fees_received: -paid(CashKind::TransferFeeIn),
        lines: lines_of(movements()),
    })
}
