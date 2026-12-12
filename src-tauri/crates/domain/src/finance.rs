use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::ops::{Bound, Deref, RangeBounds};
use std::sync::Arc;

use crate::team::FinancialTransactionKind;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct CashPost {
    pub id: String,
    pub club_id: String,
    /// Positive is income, negative is expense. Integer euros.
    pub amount: i64,
    pub kind: CashKind,
    /// Game-clock date (`YYYY-MM-DD`), never wall-clock.
    pub date: String,
}

/// Chart of accounts. Additive — never `#[serde(other)]`.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "snake_case")]
pub enum CashKind {
    OpeningBalance,
    PlayerWages,
    StaffWages,
    Matchday,
    Sponsorship,
    CommercialCampaign,
    PrizeMoney,
    TransferFeeOut,
    TransferFeeIn,
    /// Paid to a player on joining, on top of his wage.
    SigningBonus,
    LoanFee,
    ContractTermination,
    BoardSupport,
    Facilities,
    Upkeep,
    Other,
}

impl CashKind {
    /// Income a club can plan on from play and its commercial side: the gate, the sponsor, a
    /// campaign and prize money. (The transfer envelope deliberately counts a narrower set.)
    pub fn is_recurring_income(self) -> bool {
        matches!(
            self,
            Self::Matchday | Self::Sponsorship | Self::CommercialCampaign | Self::PrizeMoney
        )
    }

    /// A cost a club carries every year apart from its players' wages.
    pub fn is_recurring_non_wage_cost(self) -> bool {
        matches!(self, Self::StaffWages | Self::Upkeep | Self::Facilities)
    }

    pub fn counts_toward_season_totals(self) -> bool {
        !matches!(
            self,
            Self::OpeningBalance | Self::TransferFeeIn | Self::TransferFeeOut | Self::LoanFee
        )
    }

    pub fn from_legacy_ledger(kind: FinancialTransactionKind) -> Self {
        match kind {
            FinancialTransactionKind::PrizeMoney => Self::PrizeMoney,
            FinancialTransactionKind::ContractTermination => Self::ContractTermination,
            FinancialTransactionKind::BoardSupport => Self::BoardSupport,
            FinancialTransactionKind::CommercialCampaign => Self::CommercialCampaign,
        }
    }
}

/// Append-only cash journal. `Clone` is a pointer bump; writers copy-on-write.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CashJournal {
    posts: Arc<Vec<CashPost>>,
    clubs: Arc<HashSet<String>>,
}

impl Deref for CashJournal {
    type Target = [CashPost];

    fn deref(&self) -> &[CashPost] {
        &self.posts
    }
}

/// Prefix of the id of a post that stands for many (see [`CashJournal::fold_before`]).
pub const FOLDED_ID_PREFIX: &str = "fold:";

/// One fold's group: club, kind name, `YYYY-MM`; and what it gathers: the kind, the exact total and
/// the original posts (kept if the total cannot be represented).
type FoldKey = (String, String, String);
type FoldTotal = (CashKind, i128, Vec<CashPost>);

impl CashJournal {
    /// Replaces every post dated before `cutoff` (`YYYY-MM-DD`) by one post per club, kind and month,
    /// and returns the ids of the posts it created.
    ///
    /// A club's cash is the sum of its posts, and a fold changes no sum: each created post carries
    /// the exact total of the posts it replaces, in its first day of the month, so a club's balance,
    /// and its total by kind and month, are what they were. What is lost is the single payment: after
    /// a fold a month before the cutoff is one weekly-wages line, not four. An opening balance is
    /// kept as it is (it is the club's starting point, and there is one), and a post that is
    /// itself a fold is never folded again, so the operation is idempotent. The kept posts stay in
    /// their order and the created ones follow them, which is the order a reload from storage gives.
    pub fn fold_before(&mut self, cutoff: &str) -> Vec<String> {
        use std::collections::BTreeMap;
        let foldable = |post: &CashPost| {
            post.date.as_str() < cutoff
                && post.kind != CashKind::OpeningBalance
                && !post.id.starts_with(FOLDED_ID_PREFIX)
        };
        if !self.posts.iter().any(foldable) {
            return Vec::new();
        }
        let mut totals: BTreeMap<FoldKey, FoldTotal> = BTreeMap::new();
        let mut kept = Vec::with_capacity(self.posts.len());
        for post in self.posts.iter() {
            if foldable(post) {
                let month = post.date.get(..7).unwrap_or(&post.date).to_string();
                let kind_name = format!("{:?}", post.kind);
                let entry = totals
                    .entry((post.club_id.clone(), kind_name, month))
                    .or_insert((post.kind, 0, Vec::new()));
                entry.1 += i128::from(post.amount);
                entry.2.push(post.clone());
            } else {
                kept.push(post.clone());
            }
        }
        let mut created = Vec::with_capacity(totals.len());
        for ((club_id, kind_name, month), (kind, total, originals)) in totals {
            // A month's total of one club and kind is far inside i64: it is a few hundred posts of
            // wages. A total that were not is not folded: its posts are kept as they are, so the
            // balance never changes.
            let Ok(amount) = i64::try_from(total) else {
                kept.extend(originals);
                continue;
            };
            let id = format!("{FOLDED_ID_PREFIX}{club_id}:{kind_name}:{month}");
            created.push(id.clone());
            kept.push(CashPost {
                id,
                club_id,
                amount,
                kind,
                date: format!("{month}-01"),
            });
        }
        *self = Self::from_vec(kept);
        created
    }

    pub fn from_vec(posts: Vec<CashPost>) -> Self {
        let clubs = posts.iter().map(|post| post.club_id.clone()).collect();
        Self {
            posts: Arc::new(posts),
            clubs: Arc::new(clubs),
        }
    }

    pub fn shares_storage_with(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.posts, &other.posts)
    }

    pub fn contains_club(&self, club_id: &str) -> bool {
        self.clubs.contains(club_id)
    }

    pub fn extend(&mut self, posts: impl IntoIterator<Item = CashPost>) {
        let extra: Vec<CashPost> = posts.into_iter().collect();
        if extra.is_empty() {
            return;
        }
        let clubs = Arc::make_mut(&mut self.clubs);
        for post in &extra {
            clubs.insert(post.club_id.clone());
        }
        Arc::make_mut(&mut self.posts).extend(extra);
    }

    /// The club's movements dated within `days` (ISO dates). An opening balance is not a movement:
    /// it is the cash a club had before its first post, written as a post so the journal sums to
    /// the balance.
    pub fn movements_of<'a, R>(
        &'a self,
        club_id: &'a str,
        days: R,
    ) -> impl Iterator<Item = &'a CashPost> + 'a
    where
        R: RangeBounds<&'a str> + 'a,
    {
        self.iter().filter(move |post| {
            post.club_id == club_id
                && post.kind != CashKind::OpeningBalance
                && days.contains(&post.date.as_str())
        })
    }

    /// Whether a month of the club's days within `days` was folded into one post, so that what was
    /// paid on which day can no longer be told. A fold is dated on the first day of its month, so
    /// the month `days` starts in counts whole.
    pub fn has_fold_within<'d>(&self, club_id: &str, days: impl RangeBounds<&'d str>) -> bool {
        let month_start = match days.start_bound() {
            Bound::Included(from) | Bound::Excluded(from) => {
                format!("{}-01", from.get(..7).unwrap_or(from))
            }
            Bound::Unbounded => String::new(),
        };
        let before_the_end = |date: &str| match days.end_bound() {
            Bound::Included(to) => date <= *to,
            Bound::Excluded(until) => date < *until,
            Bound::Unbounded => true,
        };
        self.iter().any(|post| {
            post.club_id == club_id
                && post.id.starts_with(FOLDED_ID_PREFIX)
                && post.date.as_str() >= month_start.as_str()
                && before_the_end(&post.date)
        })
    }

    /// Sum of posts for one club. Folded in `i128` so prefix order cannot panic.
    pub fn cash_for(&self, club_id: &str) -> i64 {
        let sum = self
            .iter()
            .filter(|post| post.club_id == club_id)
            .fold(0i128, |acc, post| acc + i128::from(post.amount));
        i64::try_from(sum).expect("journal overflow is a bug: post_all rejected it")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Given a month folded into one post
    /// Then a window ending before that month does not count it, one ending inside it does, and
    ///   so does one starting inside it.
    #[test]
    fn a_fold_is_counted_only_for_windows_that_reach_its_month() {
        let journal = CashJournal::from_vec(vec![dated(
            "fold:a:PlayerWages:2030-09",
            "a",
            -100,
            CashKind::PlayerWages,
            "2030-09-01",
        )]);
        assert!(!journal.has_fold_within("a", "2030-07-01"..="2030-08-31"));
        assert!(journal.has_fold_within("a", "2030-07-01"..="2030-09-01"));
        assert!(journal.has_fold_within("a", "2030-09-15"..="2030-10-31"));
        assert!(!journal.has_fold_within("a", "2030-07-01".."2030-09-01"));
        assert!(!journal.has_fold_within("b", "2030-07-01"..="2030-12-31"));
    }

    #[test]
    fn cash_kind_serializes_as_snake_case() {
        let json = serde_json::to_string(&CashKind::TransferFeeOut).unwrap();
        assert_eq!(json, "\"transfer_fee_out\"");
        let back: CashKind = serde_json::from_str(&json).unwrap();
        assert_eq!(back, CashKind::TransferFeeOut);
    }

    #[test]
    fn unknown_kind_fails_to_deserialize() {
        let err = serde_json::from_str::<CashKind>("\"not_a_kind\"").unwrap_err();
        assert!(err.to_string().contains("unknown variant"));
    }

    fn dated(id: &str, club: &str, amount: i64, kind: CashKind, date: &str) -> CashPost {
        CashPost {
            id: id.to_string(),
            club_id: club.to_string(),
            amount,
            kind,
            date: date.to_string(),
        }
    }

    fn sample_journal() -> CashJournal {
        CashJournal::from_vec(vec![
            dated("o1", "a", 1_000, CashKind::OpeningBalance, "2030-07-01"),
            dated("w1", "a", -100, CashKind::PlayerWages, "2030-08-04"),
            dated("w2", "a", -100, CashKind::PlayerWages, "2030-08-11"),
            dated("m1", "a", 250, CashKind::Matchday, "2030-08-12"),
            dated("w3", "a", -100, CashKind::PlayerWages, "2030-09-01"),
            dated("b1", "b", -40, CashKind::PlayerWages, "2030-08-05"),
            dated("w9", "a", -100, CashKind::PlayerWages, "2032-03-01"),
        ])
    }

    /// Given a journal with several clubs, kinds and months, when posts before a cutoff are folded,
    /// then every club's balance is exactly what it was.
    #[test]
    fn a_fold_changes_no_club_balance() {
        let mut journal = sample_journal();
        let before = (journal.cash_for("a"), journal.cash_for("b"));

        let created = journal.fold_before("2031-01-01");

        assert!(!created.is_empty());
        assert_eq!((journal.cash_for("a"), journal.cash_for("b")), before);
    }

    /// Given the same journal, when it is folded, then the posts become one per club, kind and
    /// month (wages of August are one post of -200, September's another), the opening balance
    /// and the posts after the cutoff are kept as they are, and the journal is smaller.
    #[test]
    fn a_fold_leaves_one_post_per_club_kind_and_month() {
        let mut journal = sample_journal();
        let length_before = journal.len();

        let mut created = journal.fold_before("2031-01-01");
        created.sort();

        assert_eq!(
            created,
            vec![
                "fold:a:Matchday:2030-08",
                "fold:a:PlayerWages:2030-08",
                "fold:a:PlayerWages:2030-09",
                "fold:b:PlayerWages:2030-08",
            ]
        );
        let august = journal
            .iter()
            .find(|p| p.id == "fold:a:PlayerWages:2030-08")
            .unwrap();
        assert_eq!((august.amount, august.date.as_str()), (-200, "2030-08-01"));
        assert!(
            journal.iter().any(|p| p.id == "o1"),
            "the opening balance is kept"
        );
        assert!(
            journal.iter().any(|p| p.id == "w9"),
            "a post after the cutoff is kept"
        );
        assert!(journal.len() < length_before);
    }

    /// Given a journal that has been folded, when the same cutoff (or a later one) is folded again,
    /// then nothing changes: a fold is never folded, so the operation can run at every rollover.
    #[test]
    fn folding_twice_changes_nothing_the_second_time() {
        let mut journal = sample_journal();
        journal.fold_before("2031-01-01");
        let once = journal.clone();

        assert!(journal.fold_before("2031-01-01").is_empty());
        assert!(
            journal
                .fold_before("2035-01-01")
                .iter()
                .all(|id| id == "w9" || id.starts_with("fold:"))
        );
        assert_eq!(journal.cash_for("a"), once.cash_for("a"));
    }

    /// Given a month whose total does not fit an i64 (two posts of i64::MAX), when it is folded,
    /// then its posts are kept as they are and the club's balance is unchanged: a fold never
    /// loses money, even where it cannot sum it.
    #[test]
    fn a_month_that_cannot_be_summed_is_kept_whole() {
        let mut journal = CashJournal::from_vec(vec![
            dated("big1", "a", i64::MAX, CashKind::Matchday, "2030-08-04"),
            dated("big2", "a", i64::MAX, CashKind::Matchday, "2030-08-11"),
            dated("small", "a", -5, CashKind::PlayerWages, "2030-08-12"),
        ]);
        let before = journal.iter().map(|p| i128::from(p.amount)).sum::<i128>();

        let created = journal.fold_before("2031-01-01");

        assert_eq!(created, vec!["fold:a:PlayerWages:2030-08"]);
        assert!(journal.iter().any(|p| p.id == "big1") && journal.iter().any(|p| p.id == "big2"));
        assert_eq!(
            journal.iter().map(|p| i128::from(p.amount)).sum::<i128>(),
            before
        );
    }

    /// Given a journal folded once, when a later cutoff folds it again, then the first fold's posts
    /// are untouched, exactly the newly old month is folded, and the same cutoff changes nothing.
    #[test]
    fn a_second_fold_touches_only_what_became_old() {
        let mut journal = sample_journal();
        journal.fold_before("2031-01-01");
        let once = journal.clone();
        assert!(journal.fold_before("2031-01-01").is_empty());
        assert_eq!(journal, once);

        let created = journal.fold_before("2035-01-01");

        assert_eq!(created, vec!["fold:a:PlayerWages:2032-03"]);
        for id in [
            "fold:a:PlayerWages:2030-08",
            "fold:a:Matchday:2030-08",
            "o1",
        ] {
            assert!(journal.iter().any(|p| p.id == id), "{id} was disturbed");
        }
    }

    /// Given a journal with nothing older than the cutoff, when it is folded, then it is untouched
    /// (and does not share a new allocation for nothing).
    #[test]
    fn folding_nothing_leaves_the_journal_as_it_was() {
        let mut journal = sample_journal();
        let copy = journal.clone();
        assert!(journal.fold_before("2020-01-01").is_empty());
        assert!(journal.shares_storage_with(&copy));
    }

    fn post(id: &str, amount: i64) -> CashPost {
        CashPost {
            id: id.to_string(),
            club_id: "alpha".to_string(),
            amount,
            kind: CashKind::Other,
            date: "2026-02-16".to_string(),
        }
    }

    #[test]
    fn cash_for_does_not_depend_on_prefix_order() {
        let credits_first =
            CashJournal::from_vec(vec![post("1", i64::MAX), post("2", 1), post("3", -1)]);
        let debit_first =
            CashJournal::from_vec(vec![post("1", i64::MAX), post("3", -1), post("2", 1)]);
        assert_eq!(credits_first.cash_for("alpha"), i64::MAX);
        assert_eq!(debit_first.cash_for("alpha"), i64::MAX);
    }
}
