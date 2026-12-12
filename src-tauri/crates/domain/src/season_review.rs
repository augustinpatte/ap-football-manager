//! The review of a finished season, as the manager's club lived it.
//!
//! One record per club and season, written once at the end of the season (before the season's
//! statistics are reset and before any new-season transaction), sealed when the competitions have
//! been renewed, and never rewritten. A field the game could not establish is absent and named in
//! [`SeasonReview::unavailable`], never guessed.
//!
//! **Scope.** A review describes the *club's* season (its table, its competitions, its squad) and,
//! where the manager took charge part-way through, says so: [`SeasonReview::manager_from`] is the
//! day he took charge and [`SeasonReview::partial_tenure`] is set, so the club's results are never
//! presented as his over the whole year.

use serde::{Deserialize, Serialize};

/// Reviews kept: a career of 40 club-seasons, whichever clubs they were at; the oldest go first.
///
/// A review is the manager's own attachment to a season, so the limit is set by what a long career
/// can afford, not by what one club's page lists. A fully detailed review is about 10 KB of JSON
/// (measured in `a_full_review_is_small_enough_to_keep_for_a_career`); reviews more than
/// [`DETAIL_KEPT_SEASONS`] seasons behind the newest are compacted, which keeps the whole archive
/// under 200 KB.
pub const REVIEWS_KEPT: usize = 40;

/// Seasons behind the newest review a review keeps its transfer lines and milestones for. Older
/// ones keep every summary fact (table, competitions, leaders, counts, finances) and say, in
/// [`SeasonReview::compacted`], which detail went.
pub const DETAIL_KEPT_SEASONS: u32 = 12;

/// What the leader lines of a review count.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum LeaderScope {
    /// A review from before the club-season ledger: its leaders were read from the players' season
    /// counters at the end of the season, so a player who joined mid-season may carry goals from a
    /// previous club and a player who had left is missing. Kept as it was written.
    #[default]
    SeasonCounters,
    /// Competitive matches of this club, from the first match the ledger saw to the last.
    ClubCompetitive,
}

/// How the club's division changed at the rollover.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum DivisionMove {
    #[default]
    Stayed,
    Promoted,
    Relegated,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct LeagueResult {
    pub competition_id: String,
    pub name: String,
    pub position: u32,
    pub teams: u32,
    pub points: u32,
    pub won: u32,
    pub drawn: u32,
    pub lost: u32,
    pub goals_for: u32,
    pub goals_against: u32,
    pub champion_id: String,
    pub champion_name: String,
}

/// A cup or continental competition the club entered, and how it ended.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct CompetitionResult {
    pub competition_id: String,
    pub name: String,
    pub champion_id: String,
    pub champion_name: String,
    pub won: bool,
    /// The last knockout round the club played in, when the archived edition has rounds. Empty when
    /// it is not known (a league-phase format, an edition archived without rounds): never guessed.
    pub furthest_round_id: String,
    pub furthest_round_name: String,
    /// The club played the final and did not win it. Only ever set when the rounds are known.
    pub runner_up: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ObjectiveResult {
    /// The objective's own type name, so the screen words it as the objectives screen does.
    pub objective_type: String,
    pub target: u32,
    pub met: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct PlayerLine {
    pub player_id: String,
    pub name: String,
    /// What the line is about: goals, assists, an average rating in tenths, rating points gained.
    pub value: f64,
    /// Appearances behind it, so a reader can weigh it.
    pub appearances: u32,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct MatchLine {
    pub fixture_id: String,
    pub competition_id: String,
    pub date: String,
    pub opponent_id: String,
    pub goals_for: u32,
    pub goals_against: u32,
    pub home: bool,
}

/// A milestone of the season as the review keeps it: the facts, never a sentence, so the screen
/// words it in the reader's language.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct MilestoneLine {
    pub key: String,
    /// A `MilestoneKind` name (`firstGoal`, `clubTitle`, ...).
    pub kind: String,
    /// `player`, `club` or `manager`.
    pub subject: String,
    pub subject_id: String,
    pub subject_name: String,
    pub date: String,
    pub competition_id: String,
    pub value: u32,
    pub detail: String,
}

/// A registered move into or out of the club in the season, as the player's movement ledger records
/// it. A fee is the one agreed and recorded with the move: what was paid, and when, is the club's
/// cash journal's to say.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct MoveLine {
    pub player_id: String,
    pub name: String,
    pub date: String,
    pub other_club_id: String,
    /// `None` is "no fee was recorded", which is not a free move.
    pub fee: Option<u64>,
    pub loan: bool,
    /// A loan turned into a permanent move by the club's purchase option. The player's loan
    /// arrival is a line of its own; this is the later purchase.
    pub conversion: bool,
    /// The player retired after the move: he is no longer on the club's books, and the line says so
    /// without needing him to be.
    pub retired: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Transfers {
    pub arrivals: Vec<MoveLine>,
    pub departures: Vec<MoveLine>,
    /// Fees of the permanent departures less those of the permanent arrivals (a loan is in neither).
    /// A fee agreed, not cash moved: installments and their dates are the cash journal's, and the
    /// finance section's.
    pub net_fees_received: i64,
    /// Fees the movement ledger recorded on loans (what the lender was paid for the loan), kept
    /// apart from the permanent fees. Received less paid.
    pub net_loan_fees_received: i64,
    /// Permanent moves, in or out, whose ledger entry carries no fee at all. They contribute
    /// nothing to either net, and a reader should not take that for zero.
    pub permanent_moves_without_fee: u32,
}

/// One kind of cash the club moved in the season, net (income positive, spending negative).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct CashLine {
    /// The journal's own kind name (`player_wages`, `matchday`, `transfer_fee_in`, ...).
    pub kind: String,
    pub amount: i64,
}

/// The club's money over the season, read from the cash journal for the days of the season. Euros.
///
/// `income` and `expenses` count what the club's own season totals count (play and commercial
/// income, wages, running costs), so they match the finance screen; transfer fees, loan fees and
/// the opening balance are not in them and are listed apart in `lines`. `net_cash_movement` is every
/// post of the window, so `opening_cash + net_cash_movement == closing_cash`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct SeasonFinances {
    pub income: i64,
    pub expenses: i64,
    pub net_cash_movement: i64,
    pub closing_cash: i64,
    /// The balance on the first day of the window; `None` when the journal does not cover it.
    pub opening_cash: Option<i64>,
    pub player_wages: i64,
    pub staff_wages: i64,
    /// Transfer fees paid out and taken in over the window (installments as they were paid), both
    /// as positive amounts. Cash movement, not income or expenses, and not the fees *agreed*.
    pub transfer_fees_paid: i64,
    pub transfer_fees_received: i64,
    pub lines: Vec<CashLine>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct SquadChange {
    pub arrived: u32,
    pub left: u32,
    pub promoted_from_academy: u32,
}

/// What the season is compared with: the previous review of the same club.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct PreviousSeason {
    pub season: u32,
    pub position: u32,
    pub points: u32,
    pub goals_for: u32,
    pub goals_against: u32,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct SeasonReview {
    pub season: u32,
    pub club_id: String,
    pub club_name: String,
    pub manager_id: String,
    pub manager_name: String,
    /// The day the manager took charge, when that was after the season began.
    pub manager_from: Option<String>,
    pub partial_tenure: bool,
    pub league: Option<LeagueResult>,
    pub division_move: DivisionMove,
    pub next_division_id: String,
    pub next_division_name: String,
    pub competitions: Vec<CompetitionResult>,
    pub objectives: Vec<ObjectiveResult>,
    /// What the leader lines below count (see [`LeaderScope`]).
    pub leader_scope: LeaderScope,
    /// The club's competitive matches the ledger saw, which the leader lines cover. For a review
    /// where the manager took charge part-way (`partial_tenure`) this is less than the season.
    pub leader_matches: u32,
    /// The first day the ledger saw a match; `None` for a review from before the ledger.
    pub leader_from: Option<String>,
    pub top_scorer: Option<PlayerLine>,
    pub assist_leader: Option<PlayerLine>,
    pub best_rated: Option<PlayerLine>,
    pub academy_breakthrough: Option<PlayerLine>,
    pub most_improved: Option<PlayerLine>,
    pub largest_win: Option<MatchLine>,
    /// The milestones of the season, most significant first.
    pub milestones: Vec<MilestoneLine>,
    pub transfers: Option<Transfers>,
    /// The season's money; `None` when the journal could not establish it (named in `unavailable`).
    pub finances: Option<SeasonFinances>,
    /// The window the finances and transfers cover: the season's first day and the day the review
    /// was captured, both inclusive. Empty on a review from before they were recorded.
    pub started_on: String,
    pub ended_on: String,
    pub squad: SquadChange,
    pub previous: Option<PreviousSeason>,
    /// The parts of this review the game had no way to establish for this season, by name.
    pub unavailable: Vec<String>,
    /// The ids of the club's cash posts dated `ended_on` that this review counted. The clock does
    /// not move at the rollover, so more can be posted that day: the next season's review takes
    /// the rest of the day and leaves these. `None` on a review from before this was recorded.
    #[serde(default)]
    pub closing_day_posts: Option<Vec<String>>,
    /// Set when the review was completed after the rollover; a sealed review is not changed.
    pub sealed: bool,
    /// Detail dropped to keep a long career's archive small (`transferLines`, `milestones`); the
    /// summary facts they came from (counts, net fees) stay.
    pub compacted: Vec<String>,
}

/// What one player did for the club in a season's competitive matches, as the matches were played:
/// his club at the match, not the club he is at now.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct LedgerLine {
    pub player_id: String,
    /// The name at the time, so a player who has since left or retired is still named.
    pub name: String,
    pub appearances: u32,
    pub goals: u32,
    pub assists: u32,
    pub rated_appearances: u32,
    pub rating_sum: f64,
}

/// The running account of one club's season, fed once per finished match by the canonical result
/// path (`career_memory::observe_match`) and consumed by `season_review::capture`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ClubSeasonLedger {
    pub club_id: String,
    pub season: u32,
    /// The date of the first match counted.
    pub from: String,
    /// Competitive matches of the club counted.
    pub matches: u32,
    /// Fixture ids already counted, so a match can never be counted twice.
    pub counted: Vec<String>,
    pub players: Vec<LedgerLine>,
}

impl ClubSeasonLedger {
    pub fn line_mut(&mut self, player_id: &str, name: &str) -> &mut LedgerLine {
        let at = self
            .players
            .iter()
            .position(|l| l.player_id == player_id)
            .unwrap_or_else(|| {
                self.players.push(LedgerLine {
                    player_id: player_id.to_string(),
                    name: name.to_string(),
                    ..LedgerLine::default()
                });
                self.players.len() - 1
            });
        &mut self.players[at]
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SeasonReviews {
    pub reviews: Vec<SeasonReview>,
    /// Seasons in progress. Each is dropped when its review is captured, or at the next capture if
    /// the manager left the club first, so at most a season or two are ever held.
    pub ledgers: Vec<ClubSeasonLedger>,
}

impl SeasonReviews {
    pub fn find(&self, club_id: &str, season: u32) -> Option<&SeasonReview> {
        self.reviews
            .iter()
            .find(|r| r.club_id == club_id && r.season == season)
    }

    pub fn find_mut(&mut self, club_id: &str, season: u32) -> Option<&mut SeasonReview> {
        self.reviews
            .iter_mut()
            .find(|r| r.club_id == club_id && r.season == season)
    }

    /// The latest review of a club before `season`.
    pub fn previous_of(&self, club_id: &str, season: u32) -> Option<&SeasonReview> {
        self.reviews
            .iter()
            .filter(|r| r.club_id == club_id && r.season < season)
            .max_by_key(|r| r.season)
    }

    /// Adds a review unless the club's season has one already; whether it was added.
    pub fn record(&mut self, review: SeasonReview) -> bool {
        if self.find(&review.club_id, review.season).is_some() {
            return false;
        }
        self.reviews.push(review);
        self.reviews
            .sort_by(|a, b| (a.season, &a.club_id).cmp(&(b.season, &b.club_id)));
        while self.reviews.len() > REVIEWS_KEPT {
            self.reviews.remove(0);
        }
        self.compact_old();
        true
    }

    /// The ledger of a club's season, started on `date` when there is none.
    pub fn ledger_mut(&mut self, club_id: &str, season: u32, date: &str) -> &mut ClubSeasonLedger {
        let at = self
            .ledgers
            .iter()
            .position(|l| l.club_id == club_id && l.season == season)
            .unwrap_or_else(|| {
                self.ledgers.push(ClubSeasonLedger {
                    club_id: club_id.to_string(),
                    season,
                    from: date.to_string(),
                    ..ClubSeasonLedger::default()
                });
                self.ledgers.len() - 1
            });
        &mut self.ledgers[at]
    }

    /// Takes the ledger of a club's season out, and drops every ledger of that season or an earlier
    /// one: a season that ended without a capture (the manager had left) is never reviewed.
    pub fn take_ledger(&mut self, club_id: &str, season: u32) -> Option<ClubSeasonLedger> {
        let taken = self
            .ledgers
            .iter()
            .position(|l| l.club_id == club_id && l.season == season)
            .map(|at| self.ledgers.remove(at));
        self.ledgers.retain(|l| l.season > season);
        taken
    }

    /// Drops the transfer lines and milestones of the reviews more than [`DETAIL_KEPT_SEASONS`]
    /// seasons behind the newest, and says so on each. Counts and net fees stay. Idempotent.
    fn compact_old(&mut self) {
        let Some(newest) = self.reviews.iter().map(|r| r.season).max() else {
            return;
        };
        for review in self
            .reviews
            .iter_mut()
            .filter(|r| r.season + DETAIL_KEPT_SEASONS < newest)
        {
            if let Some(transfers) = review.transfers.as_mut()
                && !(transfers.arrivals.is_empty() && transfers.departures.is_empty())
            {
                transfers.arrivals.clear();
                transfers.departures.clear();
                review.compacted.push("transferLines".into());
            }
            if !review.milestones.is_empty() {
                review.milestones.clear();
                review.compacted.push("milestones".into());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn review(club: &str, season: u32) -> SeasonReview {
        SeasonReview {
            club_id: club.into(),
            season,
            ..SeasonReview::default()
        }
    }

    /// Given a club's season already reviewed
    /// When the same season is offered again
    /// Then it is refused and the first stands: a review is written once.
    #[test]
    fn a_season_is_reviewed_once() {
        let mut reviews = SeasonReviews::default();
        let mut first = review("a", 2026);
        first.club_name = "first".into();
        assert!(reviews.record(first));
        let mut again = review("a", 2026);
        again.club_name = "second".into();
        assert!(!reviews.record(again));
        assert_eq!(reviews.find("a", 2026).unwrap().club_name, "first");
        assert!(reviews.record(review("b", 2026)));
    }

    /// Given reviews of several seasons, then the previous one is the latest earlier season of the
    /// same club, and the oldest go when the limit is reached.
    #[test]
    fn the_previous_review_and_the_limit() {
        let mut reviews = SeasonReviews::default();
        for season in 2000..2000 + REVIEWS_KEPT as u32 + 4 {
            reviews.record(review("a", season));
        }
        assert_eq!(reviews.reviews.len(), REVIEWS_KEPT);
        assert!(reviews.find("a", 2000).is_none());
        let latest = 2000 + REVIEWS_KEPT as u32 + 3;
        assert_eq!(reviews.previous_of("a", latest).unwrap().season, latest - 1);
        assert!(reviews.previous_of("b", latest).is_none());
    }

    /// Given a save from before reviews existed
    /// Then it loads with none, and a review with only some fields loads with the rest empty.
    #[test]
    fn old_saves_and_partial_records_load() {
        let none: SeasonReviews = serde_json::from_str("{}").unwrap();
        assert!(none.reviews.is_empty());
        let part: SeasonReview = serde_json::from_str(r#"{"season":2026,"clubId":"a"}"#).unwrap();
        assert!(part.league.is_none() && part.unavailable.is_empty() && !part.sealed);
    }

    fn detailed(club: &str, season: u32) -> SeasonReview {
        let line = |n: u32| MoveLine {
            player_id: format!("p{n}"),
            name: format!("Player Number {n}"),
            date: format!("{season}-08-{:02}", n % 28 + 1),
            other_club_id: "some-other-club-id".into(),
            fee: Some(1_500_000),
            ..MoveLine::default()
        };
        SeasonReview {
            club_id: club.into(),
            club_name: "A Club With A Reasonably Long Name".into(),
            manager_name: "Some Manager".into(),
            season,
            transfers: Some(Transfers {
                arrivals: (0..20).map(line).collect(),
                departures: (20..40).map(line).collect(),
                ..Transfers::default()
            }),
            milestones: (0..12)
                .map(|n| MilestoneLine {
                    key: format!("player:p{n}:goals100:{club}"),
                    kind: "goalLandmark".into(),
                    subject: "player".into(),
                    subject_id: format!("p{n}"),
                    subject_name: format!("Player Number {n}"),
                    date: format!("{season}-09-01"),
                    competition_id: "league".into(),
                    value: 100,
                    detail: String::new(),
                })
                .collect(),
            finances: Some(SeasonFinances {
                lines: (0..9)
                    .map(|n| CashLine {
                        kind: format!("kind_{n}"),
                        amount: 1_000_000,
                    })
                    .collect(),
                ..SeasonFinances::default()
            }),
            sealed: true,
            ..SeasonReview::default()
        }
    }

    /// Given a manager's career of 35 club-seasons at three clubs
    /// Then every one is retained and each is told apart by club and season, not by the year.
    #[test]
    fn a_long_career_keeps_every_club_season() {
        let mut reviews = SeasonReviews::default();
        for season in 2000..2035 {
            let club = ["a", "b", "c"][(season as usize / 5) % 3];
            assert!(reviews.record(review(club, season)));
        }
        assert_eq!(reviews.reviews.len(), 35);
        assert!(reviews.find("a", 2000).is_some() || reviews.find("b", 2000).is_some());
        // The same year at another club is a different review.
        assert!(reviews.record(review("z", 2034)));
    }

    /// Given a full-detail review for each of 40 seasons
    /// Then the reviews older than the detail window are compacted (and say what went), the newest
    ///   keep their lines, the summary facts of the old ones stay, compacting twice changes nothing,
    ///   and the archive stays small.
    #[test]
    fn a_full_review_is_small_enough_to_keep_for_a_career() {
        let one = serde_json::to_string(&detailed("a", 2000)).unwrap().len();
        assert!(one < 12_000, "one detailed review is {one} bytes");
        let mut reviews = SeasonReviews::default();
        for season in 2000..2000 + REVIEWS_KEPT as u32 {
            reviews.record(detailed("a", season));
        }
        let newest = 2000 + REVIEWS_KEPT as u32 - 1;
        let old = reviews.find("a", 2000).unwrap();
        assert!(old.transfers.as_ref().unwrap().arrivals.is_empty());
        assert!(old.milestones.is_empty());
        assert_eq!(old.compacted, ["transferLines", "milestones"]);
        assert!(old.sealed && old.finances.is_some() && old.club_name.starts_with("A Club"));
        let recent = reviews.find("a", newest).unwrap();
        assert_eq!(recent.transfers.as_ref().unwrap().arrivals.len(), 20);
        assert!(recent.compacted.is_empty());
        let before = reviews.clone();
        reviews.compact_old();
        assert_eq!(reviews, before);
        let total = serde_json::to_string(&reviews).unwrap().len();
        assert!(total < 200_000, "the archive is {total} bytes");
    }

    /// Given a review saved before the club-season ledger, finances and stages existed
    /// Then it loads as it was: its leaders are marked as read from season counters, and the new
    ///   parts are absent rather than invented.
    #[test]
    fn a_review_from_before_the_ledger_is_labelled_not_rewritten() {
        let old = r#"{"season":2026,"clubId":"a","topScorer":{"playerId":"p","name":"N","value":20.0,"appearances":30},"sealed":true}"#;
        let review: SeasonReview = serde_json::from_str(old).unwrap();
        assert_eq!(review.leader_scope, LeaderScope::SeasonCounters);
        assert!(review.finances.is_none() && review.leader_from.is_none());
        assert_eq!(review.top_scorer.as_ref().unwrap().value, 20.0);
        assert!(review.sealed && review.compacted.is_empty());
    }

    /// Given a ledger for a season in progress
    /// When it is taken out
    /// Then it is the club's, and every ledger of that season or earlier is gone with it.
    #[test]
    fn taking_a_ledger_drops_the_stale_ones() {
        let mut reviews = SeasonReviews::default();
        reviews.ledger_mut("a", 2026, "2026-08-01").matches = 3;
        reviews.ledger_mut("b", 2026, "2026-08-01");
        reviews.ledger_mut("a", 2027, "2027-08-01");
        let taken = reviews.take_ledger("a", 2026).expect("the club's ledger");
        assert_eq!(taken.matches, 3);
        assert_eq!(reviews.ledgers.len(), 1);
        assert_eq!(reviews.ledgers[0].season, 2027);
    }
}
