//! The season's money, read from the cash journal for the days of the season.
//!
//! No new accounting: the journal is the books. What it cannot establish is said, not estimated:
//! a club whose books open after the season's first league match, or whose window holds a month
//! folded into one total, gets no figure. Books that open in the summer before that match (a new
//! career's open with its first movement) are read from the day they opened; in a save from before
//! the journal that was first loaded in that summer, earlier money of the summer is not in them.

use std::ops::Bound;

use domain::finance::{CashJournal, CashKind, CashPost};
use domain::season_review::{CashLine, SeasonFinances};

use crate::game::Game;

/// The day the money of a window can be told from: its first day when the club's books were open
/// by then, else the day they opened, when that was still before the season's first league match
/// (a career's books open with its first movement, a few days in). `None` when they opened later,
/// or when a month of the window was folded into one total.
fn books_from<'a>(
    journal: &'a CashJournal,
    club: &str,
    (from, first_match): (&'a str, &str),
    to: &str,
) -> Option<&'a str> {
    let opened = journal
        .iter()
        .filter(|p| p.club_id == club && p.kind == CashKind::OpeningBalance)
        .map(|p| p.date.as_str())
        .min()?;
    if opened > first_match && opened > from {
        return None;
    }
    let start = opened.max(from);
    (!journal.has_fold_within(club, (Bound::Included(start), Bound::Included(to)))).then_some(start)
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

/// The club's money from `from` to `to` (ISO dates, both inclusive; `first_match` is the season's
/// first league day), or `None` when the journal does not cover it. `counted` are the ids of the
/// posts of `from` that the previous season's review already holds: they are part of the opening
/// cash and not of this season's movement.
///
/// The opening cash is what the club held on the first day: every earlier post, and an opening
/// balance written that day (the books of a club open with its first movement). An opening balance
/// credited later in the window is money that appeared on the books then, so it is a movement line
/// of its own, never income. Opening plus net movement is therefore the journal's balance on `to`.
pub(super) fn season_finances(
    game: &Game,
    club: &str,
    (from, first_match): (&str, &str),
    to: &str,
    counted: &[String],
) -> Option<SeasonFinances> {
    let journal = &game.cash_journal;
    if from.is_empty() || !journal.contains_club(club) {
        return None;
    }
    let from = books_from(journal, club, (from, first_match), to)?;
    let club_posts = || journal.iter().filter(|p| p.club_id == club);
    let is_opening_of_day_one =
        |p: &CashPost| p.kind == CashKind::OpeningBalance && p.date.as_str() == from;
    let held_before = |p: &CashPost| counted.contains(&p.id);
    let opening_cash = total(
        club_posts()
            .filter(|p| p.date.as_str() < from || is_opening_of_day_one(p) || held_before(p)),
    );
    let later_credits = || {
        club_posts().filter(|p| {
            p.kind == CashKind::OpeningBalance && p.date.as_str() > from && p.date.as_str() <= to
        })
    };
    let movements = || {
        journal
            .movements_of(club, from..=to)
            .chain(later_credits())
            .filter(|p| !held_before(p))
    };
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
