//! The one schedule of transfer windows: when each opens and closes, which one the clock is in,
//! and which registration season it belongs to.
//!
//! Every reader of "is the market open" goes through the [`TransferWindowContext`] this module
//! builds (the AI market, the manager's negotiations, loans, delegated recruitment, the deadline
//! screen, the dashboard), so there is exactly one calendar and no second implementation to drift.
//!
//! The dates are a **model** of a European season, not an official calendar of any association:
//!
//! * the **summer window** opens [`SUMMER_OPENS_DAYS_BEFORE_START`] days before the season's
//!   anchor date and closes [`SUMMER_CLOSES_DAYS_AFTER_START`] days after it (about 1 July to 11
//!   September for a 12 August start);
//! * the **winter window** is the calendar month [`WINTER_MONTHS_AFTER_START_MONTH`] months after
//!   the month the season starts in (January for an August start), [`WINTER_LENGTH_DAYS`] days.
//!
//! The anchor is the career's own calendar fact (`Game::transfer_calendar_anchor`), fixed once and
//! carried forward a year at a time. It is deliberately **not** read from today's fixtures: a
//! postponed opening round, a change of the managed club to another league, a save and a reload
//! cannot move it, so they cannot move a window or reset a seasonal allowance either.

use chrono::{Datelike, Duration, Months, NaiveDate};
use domain::season::{TransferWindowContext, TransferWindowKind, TransferWindowStatus};

/// Days the summer window opens before the anchor date. Real summer windows open at the start of
/// July, about six weeks before a mid-August kick-off; the previous model (30 days) left the
/// first weeks of the close season without a market.
pub const SUMMER_OPENS_DAYS_BEFORE_START: i64 = 42;
/// Days the summer window stays open after the anchor date: the previous model's value, kept so
/// that only the opening moves. Shortening the close as well cut a career's first summer by a week
/// when it starts on 1 July (the delegation study's recruiting seeds fell from 10 of 12 to 8 of 12).
pub const SUMMER_CLOSES_DAYS_AFTER_START: i64 = 30;
/// The winter window is the month this many months after the month the season starts in.
pub const WINTER_MONTHS_AFTER_START_MONTH: u32 = 5;
/// Days the winter window lasts, counting its first and last day.
pub const WINTER_LENGTH_DAYS: i64 = 31;

/// One window of one registration season.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WindowSpan {
    pub kind: TransferWindowKind,
    pub opens_on: NaiveDate,
    pub closes_on: NaiveDate,
}

/// `date` moved `years` years, a 29 February landing on the 28th of a common year.
fn add_years(date: NaiveDate, years: i32) -> NaiveDate {
    let year = date.year() + years;
    NaiveDate::from_ymd_opt(year, date.month(), date.day())
        .or_else(|| NaiveDate::from_ymd_opt(year, date.month(), date.day() - 1))
        .unwrap_or(date)
}

/// The two windows of the registration season whose anchor date is `anchor` shifted by `offset`
/// years: its summer window, then its winter window (which falls in the following calendar year
/// for an autumn start).
pub fn season_windows(anchor: NaiveDate, offset: i32) -> [WindowSpan; 2] {
    let start = add_years(anchor, offset);
    let first_of_start_month = start.with_day(1).unwrap_or(start);
    let winter_opens = first_of_start_month
        .checked_add_months(Months::new(WINTER_MONTHS_AFTER_START_MONTH))
        .unwrap_or(first_of_start_month);
    [
        WindowSpan {
            kind: TransferWindowKind::Summer,
            opens_on: start - Duration::days(SUMMER_OPENS_DAYS_BEFORE_START),
            closes_on: start + Duration::days(SUMMER_CLOSES_DAYS_AFTER_START),
        },
        WindowSpan {
            kind: TransferWindowKind::Winter,
            opens_on: winter_opens,
            closes_on: winter_opens + Duration::days(WINTER_LENGTH_DAYS - 1),
        },
    ]
}

/// Every window of the seasons around `today`, in date order. Four seasons are generated, so the
/// current window (or the next to open) and the one after it are always among them.
fn windows_around(anchor: NaiveDate, today: NaiveDate) -> Vec<WindowSpan> {
    let years_in = today.year() - anchor.year();
    let mut windows: Vec<WindowSpan> = ((years_in - 2)..=(years_in + 1))
        .flat_map(|offset| season_windows(anchor, offset))
        .collect();
    windows.sort_by_key(|window| window.opens_on);
    windows
}

/// The opening of the summer window of the registration season `today` is in: the latest summer
/// opening that is not after `today`. It moves once a year and never in between, whichever window
/// is open.
pub(crate) fn season_start_for(anchor: NaiveDate, today: NaiveDate) -> NaiveDate {
    windows_around(anchor, today)
        .into_iter()
        .filter(|window| window.kind == TransferWindowKind::Summer && window.opens_on <= today)
        .map(|window| window.opens_on)
        .max()
        .unwrap_or_else(|| season_windows(anchor, 0)[0].opens_on)
}

/// The window of the career's calendar that contains `date`, if one does: for a study that reads
/// the dates of past moves against the windows they fell in.
pub fn window_containing(anchor: NaiveDate, date: NaiveDate) -> Option<WindowSpan> {
    windows_around(anchor, date)
        .into_iter()
        .find(|window| window.opens_on <= date && date <= window.closes_on)
}

fn format_date(date: NaiveDate) -> String {
    date.format("%Y-%m-%d").to_string()
}

/// The window context for `today` under the schedule anchored at `anchor`.
pub(crate) fn derive_window_context(anchor: NaiveDate, today: NaiveDate) -> TransferWindowContext {
    let windows = windows_around(anchor, today);
    let current = windows
        .iter()
        .position(|window| window.opens_on <= today && today <= window.closes_on);
    let described = current.or_else(|| windows.iter().position(|window| window.opens_on > today));
    let Some(index) = described else {
        return TransferWindowContext::default();
    };
    let window = windows[index];
    let following = windows.get(index + 1);

    let (status, days_until_opens, days_remaining) = if current.is_some() {
        let remaining = (window.closes_on - today).num_days();
        let status = if remaining == 0 {
            TransferWindowStatus::DeadlineDay
        } else {
            TransferWindowStatus::Open
        };
        (status, None, Some(remaining))
    } else {
        (
            TransferWindowStatus::Closed,
            Some((window.opens_on - today).num_days()),
            None,
        )
    };

    TransferWindowContext {
        status,
        opens_on: Some(format_date(window.opens_on)),
        closes_on: Some(format_date(window.closes_on)),
        days_until_opens,
        days_remaining,
        kind: Some(window.kind),
        following_opens_on: following.map(|next| format_date(next.opens_on)),
        following_kind: following.map(|next| next.kind),
        season_started_on: Some(format_date(season_start_for(anchor, today))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn day(year: i32, month: u32, day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(year, month, day).unwrap()
    }

    /// The anchor of the tests: a season that starts on 12 August 2026.
    fn anchor() -> NaiveDate {
        day(2026, 8, 12)
    }

    fn context(today: NaiveDate) -> TransferWindowContext {
        derive_window_context(anchor(), today)
    }

    /// Given a mid-August season start
    /// When its two windows are laid out
    /// Then the summer window runs from the start of July to mid-September, and the
    ///      winter window is the whole of January.
    #[test]
    fn a_season_has_a_summer_window_and_a_january_window() {
        let [summer, winter] = season_windows(anchor(), 0);
        assert_eq!(summer.kind, TransferWindowKind::Summer);
        assert_eq!(
            (summer.opens_on, summer.closes_on),
            (day(2026, 7, 1), day(2026, 9, 11))
        );
        assert_eq!(winter.kind, TransferWindowKind::Winter);
        assert_eq!(
            (winter.opens_on, winter.closes_on),
            (day(2027, 1, 1), day(2027, 1, 31))
        );
    }

    /// Given a day in the middle of the season, between the two windows
    /// When the context is derived
    /// Then the market is closed, the next window is the winter one, and the one after it is the
    ///      next summer's.
    #[test]
    fn between_the_windows_the_next_one_is_the_winter_window() {
        let context = context(day(2026, 11, 15));
        assert_eq!(context.status, TransferWindowStatus::Closed);
        assert_eq!(context.kind, Some(TransferWindowKind::Winter));
        assert_eq!(context.opens_on.as_deref(), Some("2027-01-01"));
        assert_eq!(context.days_until_opens, Some(47));
        assert_eq!(context.days_remaining, None);
        assert_eq!(context.following_kind, Some(TransferWindowKind::Summer));
        assert_eq!(context.following_opens_on.as_deref(), Some("2027-07-01"));
    }

    /// Given a day in January
    /// When the context is derived
    /// Then the winter window is open and reports its own deadline, then the deadline day.
    #[test]
    fn the_winter_window_is_open_in_january_and_ends_on_its_last_day() {
        let open = context(day(2027, 1, 10));
        assert_eq!(open.status, TransferWindowStatus::Open);
        assert_eq!(open.kind, Some(TransferWindowKind::Winter));
        assert_eq!(open.closes_on.as_deref(), Some("2027-01-31"));
        assert_eq!(open.days_remaining, Some(21));
        assert_eq!(open.following_opens_on.as_deref(), Some("2027-07-01"));

        let last = context(day(2027, 1, 31));
        assert_eq!(last.status, TransferWindowStatus::DeadlineDay);
        assert_eq!(last.days_remaining, Some(0));

        let after = context(day(2027, 2, 1));
        assert_eq!(after.status, TransferWindowStatus::Closed);
        assert_eq!(after.opens_on.as_deref(), Some("2027-07-01"));
    }

    /// Given the boundary days of the summer window
    /// When the context is derived on each
    /// Then the day before it opens is closed, the first day is open, the last is the deadline day
    ///      and the day after is closed again.
    #[test]
    fn the_summer_window_boundaries_are_exact() {
        assert_eq!(
            context(day(2026, 6, 30)).status,
            TransferWindowStatus::Closed
        );
        assert_eq!(context(day(2026, 6, 30)).days_until_opens, Some(1));
        assert_eq!(context(day(2026, 7, 1)).status, TransferWindowStatus::Open);
        assert_eq!(context(day(2026, 7, 1)).days_remaining, Some(72));
        assert_eq!(
            context(day(2026, 9, 11)).status,
            TransferWindowStatus::DeadlineDay
        );
        assert_eq!(
            context(day(2026, 9, 12)).status,
            TransferWindowStatus::Closed
        );
    }

    /// Given every day of three years
    /// When each day's context is derived
    /// Then each year holds exactly one summer and one winter window, and the registration season
    ///      boundary moves once a year, on the opening of the summer window, never in January.
    #[test]
    fn one_summer_and_one_winter_window_per_season_and_one_boundary_per_year() {
        let mut openings = Vec::new();
        let mut boundaries = Vec::new();
        let mut date = day(2026, 7, 1);
        let mut previous_open = false;
        let mut previous_kind = None;
        while date < day(2029, 7, 1) {
            let context = context(date);
            let open = context.status != TransferWindowStatus::Closed;
            if open && (!previous_open || context.kind != previous_kind) {
                openings.push((date, context.kind.unwrap()));
            }
            previous_open = open;
            previous_kind = context.kind;
            let boundary = context.season_started_on.clone().unwrap();
            if boundaries.last() != Some(&boundary) {
                boundaries.push(boundary);
            }
            date += Duration::days(1);
        }
        let kinds: Vec<_> = openings.iter().map(|(_, kind)| *kind).collect();
        assert_eq!(
            kinds,
            vec![
                TransferWindowKind::Summer,
                TransferWindowKind::Winter,
                TransferWindowKind::Summer,
                TransferWindowKind::Winter,
                TransferWindowKind::Summer,
                TransferWindowKind::Winter,
            ]
        );
        assert_eq!(boundaries, ["2026-07-01", "2027-07-01", "2028-07-01"]);
    }

    /// Given the same date derived twice
    /// When nothing about the career changed
    /// Then the context is identical: it depends only on the anchor and the day.
    #[test]
    fn the_context_depends_only_on_the_anchor_and_the_day() {
        assert_eq!(context(day(2027, 1, 20)), context(day(2027, 1, 20)));
    }

    /// Given a season that starts on 29 February
    /// When its windows are laid out for a common year
    /// Then the 29th lands on the 28th and no window is lost.
    #[test]
    fn a_leap_day_anchor_still_has_both_windows_in_a_common_year() {
        let [summer, winter] = season_windows(day(2028, 2, 29), 1);
        assert_eq!(summer.closes_on, day(2029, 2, 28) + Duration::days(30));
        assert_eq!(winter.opens_on, day(2029, 7, 1));
    }

    /// Given a southern-hemisphere-style season that starts in March
    /// When its windows are laid out
    /// Then the winter window falls five months later and the two never overlap.
    #[test]
    fn a_march_season_has_its_second_window_in_august() {
        let [summer, winter] = season_windows(day(2026, 3, 8), 0);
        assert_eq!(winter.opens_on, day(2026, 8, 1));
        assert!(summer.closes_on < winter.opens_on);
        assert!(winter.closes_on < season_windows(day(2026, 3, 8), 1)[0].opens_on);
    }
}
