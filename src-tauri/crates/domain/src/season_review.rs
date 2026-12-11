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

/// Reviews kept (about a dozen seasons at one club); the oldest go first.
pub const REVIEWS_KEPT: usize = 16;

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
    pub fee: Option<u64>,
    pub loan: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Transfers {
    pub arrivals: Vec<MoveLine>,
    pub departures: Vec<MoveLine>,
    /// Fees of the permanent departures less those of the permanent arrivals (a loan is in neither).
    pub net_fees_received: i64,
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
    pub top_scorer: Option<PlayerLine>,
    pub assist_leader: Option<PlayerLine>,
    pub best_rated: Option<PlayerLine>,
    pub academy_breakthrough: Option<PlayerLine>,
    pub most_improved: Option<PlayerLine>,
    pub largest_win: Option<MatchLine>,
    /// The milestones of the season, most significant first.
    pub milestones: Vec<MilestoneLine>,
    pub transfers: Option<Transfers>,
    pub squad: SquadChange,
    pub previous: Option<PreviousSeason>,
    /// The parts of this review the game had no way to establish for this season, by name.
    pub unavailable: Vec<String>,
    /// Set when the review was completed after the rollover; a sealed review is not changed.
    pub sealed: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SeasonReviews {
    pub reviews: Vec<SeasonReview>,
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
        true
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
}
