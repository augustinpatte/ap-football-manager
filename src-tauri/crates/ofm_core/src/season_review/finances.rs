//! The season's money, read from the cash journal for the days of the season.
//!
//! No new accounting: the journal is the books. What it cannot establish is said, not estimated:
//! a club whose journal begins inside the window (its opening balance was seeded part-way through)
//! has money from before the journal that nothing records, so no figure is given for it.

use domain::finance::{CashKind, CashPost, FOLDED_ID_PREFIX};
use domain::season_review::{CashLine, SeasonFinances};

use crate::game::Game;

fn kind_name(kind: CashKind) -> String {
    serde_json::to_value(kind)
        .ok()
        .and_then(|v| v.as_str().map(str::to_string))
        .unwrap_or_default()
}

/// The club's journal covers the whole window: it opened on or before its first day, and no post
/// of the window has been folded into a month's total that began earlier.
fn covers_window(posts: &[&CashPost], from: &str) -> bool {
    let opened_before = posts
        .iter()
        .any(|p| p.kind == CashKind::OpeningBalance && p.date.as_str() <= from);
    let month_start = from.get(..7).map(|m| format!("{m}-01")).unwrap_or_default();
    let folded_into_window = posts
        .iter()
        .any(|p| p.id.starts_with(FOLDED_ID_PREFIX) && p.date.as_str() >= month_start.as_str());
    opened_before && !folded_into_window
}

/// The club's money from `from` to `to` (ISO dates, both inclusive), or `None` when the journal
/// does not cover it.
pub(super) fn season_finances(
    game: &Game,
    club: &str,
    from: &str,
    to: &str,
) -> Option<SeasonFinances> {
    if from.is_empty() || !game.cash_journal.contains_club(club) {
        return None;
    }
    let posts: Vec<&CashPost> = game
        .cash_journal
        .iter()
        .filter(|p| p.club_id == club)
        .collect();
    if !covers_window(&posts, from) {
        return None;
    }
    let before = |p: &CashPost| p.date.as_str() < from;
    let inside = |p: &CashPost| {
        p.kind != CashKind::OpeningBalance && p.date.as_str() >= from && p.date.as_str() <= to
    };
    let window = || posts.iter().copied().filter(|p| inside(p));
    let opening_cash: i64 = posts.iter().filter(|p| before(p)).map(|p| p.amount).sum();
    let net_cash_movement: i64 = window().map(|p| p.amount).sum();
    let counted = || window().filter(|p| p.kind.counts_toward_season_totals());
    let income: i64 = counted().map(|p| p.amount).filter(|a| *a > 0).sum();
    let expenses: i64 = counted().map(|p| -p.amount).filter(|a| *a > 0).sum();
    let paid =
        |kind: CashKind| -> i64 { window().filter(|p| p.kind == kind).map(|p| -p.amount).sum() };
    let mut lines: Vec<CashLine> = Vec::new();
    for post in window() {
        let kind = kind_name(post.kind);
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
    Some(SeasonFinances {
        income,
        expenses,
        net_cash_movement,
        closing_cash: opening_cash + net_cash_movement,
        opening_cash: Some(opening_cash),
        player_wages: paid(CashKind::PlayerWages),
        staff_wages: paid(CashKind::StaffWages),
        lines,
    })
}
