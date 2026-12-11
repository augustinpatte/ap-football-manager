//! The career memory: durable, factual milestones of the people and clubs the manager follows.
//!
//! This holds only what the rest of the game would otherwise forget: a debut, a first goal, a
//! hat-trick, an injury and the match he came back in. Facts an immutable record already states
//! (a transfer in the movement ledger, a season row in a player's career, a retirement in the
//! archive) are projected from those records when asked for, never copied here.
//!
//! Every milestone is typed, keyed by what it is about and dated by when the game saw it. No
//! sentence is stored: the screen words an event from its kind and figures in the reader's
//! language.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

/// Most milestones the memory keeps. A followed club produces a few hundred a season; the cap is
/// there so a pathological career cannot grow the save without limit. When it is reached the
/// least significant ones go first (see [`MilestoneKind::weight`]), the count lost is kept in
/// [`CareerMemory::pruned`], and a title or a trophy is never the one to go.
pub const MILESTONE_LIMIT: usize = 12_000;

/// Seasons of per-edition appearance tallies kept (the current one and the one before): all a
/// trophy's eligibility ever reads.
pub const EDITION_TALLY_SEASONS: u32 = 2;

/// Appearances for a club that are worth a landmark.
pub const APPEARANCE_LANDMARKS: [u32; 6] = [25, 50, 100, 200, 300, 500];
/// Goals for a club that are worth a landmark.
pub const GOAL_LANDMARKS: [u32; 5] = [10, 25, 50, 100, 200];
/// Matches in charge that are worth a landmark for the manager.
pub const MANAGER_MATCH_LANDMARKS: [u32; 5] = [50, 100, 250, 500, 1000];
/// Wins in charge that are worth a landmark for the manager.
pub const MANAGER_WIN_LANDMARKS: [u32; 5] = [25, 50, 100, 250, 500];
/// An injury is a major one, worth a milestone and a return, from this many days.
pub const MAJOR_INJURY_DAYS: u32 = 28;
/// A match rating (0 to 10) that is exceptional, over at least [`EXCEPTIONAL_RATING_MINUTES`].
pub const EXCEPTIONAL_RATING: f32 = 9.0;
pub const EXCEPTIONAL_RATING_MINUTES: u8 = 60;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum MilestoneKind {
    // A player's.
    AcademyArrival,
    FirstTeamPromotion,
    /// First minutes in a competitive match for a club.
    FirstAppearance,
    /// First credited goal in a competitive match for a club.
    FirstGoal,
    /// `value` is the number of competitive appearances for `club_id` observed.
    AppearanceLandmark,
    /// `value` is the number of competitive goals for `club_id` observed.
    GoalLandmark,
    /// `value` is the goals scored in one match (three or more, no shootout).
    HatTrick,
    /// A rating of [`EXCEPTIONAL_RATING`] or better over [`EXCEPTIONAL_RATING_MINUTES`].
    ExceptionalRating,
    /// `value` is the days the injury was first seen to last.
    MajorInjury,
    /// The first match he played after a major injury; `detail` is that injury's key.
    ReturnFromInjury,
    /// A competition won with a club the player played for in it; `competition_id` and `season`.
    TrophyWon,
    /// An individual season award; `detail` names the award, `competition_id` its competition.
    AwardWon,
    Retirement,
    // A club's, as the manager's club.
    ClubTitle,
    Promotion,
    Relegation,
    // The manager's.
    ManagerFirstMatch,
    ManagerFirstWin,
    /// `value` is the matches in charge of `club_id`.
    ManagerMatchLandmark,
    /// `value` is the wins in charge of `club_id`.
    ManagerWinLandmark,
    /// The manager took charge of a different club.
    ClubChange,
}

impl MilestoneKind {
    /// How much a milestone matters when the memory is full: lower goes first. Titles and
    /// trophies are 100 and are never pruned.
    pub fn weight(self) -> u8 {
        match self {
            Self::ClubTitle | Self::TrophyWon | Self::Promotion | Self::Relegation => 100,
            Self::AwardWon | Self::Retirement | Self::ClubChange => 90,
            Self::FirstTeamPromotion
            | Self::AcademyArrival
            | Self::FirstAppearance
            | Self::FirstGoal
            | Self::ManagerFirstMatch
            | Self::ManagerFirstWin => 70,
            Self::HatTrick | Self::MajorInjury | Self::ReturnFromInjury => 50,
            Self::AppearanceLandmark
            | Self::GoalLandmark
            | Self::ManagerMatchLandmark
            | Self::ManagerWinLandmark => 40,
            Self::ExceptionalRating => 20,
        }
    }

    /// Whether a screen may tell it to the player as news (the rest are kept, not announced).
    pub fn is_notable(self) -> bool {
        self.weight() >= 50 && !matches!(self, Self::ReturnFromInjury)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SubjectKind {
    Player,
    Club,
    Manager,
}

/// How precisely `date` says when it happened.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum DatePrecision {
    /// The day of the match or the decision.
    #[default]
    Day,
    /// The day the game saw it, which can be after the day it happened (a state it watches
    /// rather than an event it is told of). The wording says "by".
    Observed,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Milestone {
    /// Stable identity, by what it is about: `player:<id>:firstGoal:<club>`. One record per key,
    /// ever, so a retry, a reload or a second path to the same fact cannot repeat it.
    pub key: String,
    pub subject: SubjectKind,
    pub subject_id: String,
    pub kind: MilestoneKind,
    pub season: u32,
    /// `YYYY-MM-DD`.
    pub date: String,
    #[serde(default)]
    pub precision: DatePrecision,
    /// The club it happened at (the playing club for a loan, not the one that owns the contract).
    #[serde(default)]
    pub club_id: String,
    #[serde(default)]
    pub competition_id: String,
    #[serde(default)]
    pub fixture_id: String,
    #[serde(default)]
    pub value: u32,
    #[serde(default)]
    pub detail: String,
    /// Whether delivery has dealt with it: told to the manager, or judged not worth telling. A
    /// fact is recorded whatever happens to its delivery.
    #[serde(default)]
    pub announced: bool,
}

/// Appearances and goals observed for one player at one club, in this career.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClubTally {
    pub appearances: u32,
    pub goals: u32,
}

/// What the manager has done in charge of one club.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TenureTally {
    pub matches: u32,
    pub wins: u32,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct CareerMemory {
    /// The day the memory began to watch (`YYYY-MM-DD`), empty until it has. Nothing before it is
    /// claimed: a first goal is "the first recorded in this career", never "the first ever".
    pub tracking_since: String,
    /// The people the memory follows: everyone who has been at the manager's club, or on loan from
    /// it, since tracking began.
    pub tracked_players: BTreeSet<String>,
    pub milestones: Vec<Milestone>,
    /// How many were dropped to stay under [`MILESTONE_LIMIT`].
    pub pruned: u32,
    /// `<player>|<club>` to what was observed.
    pub tallies: BTreeMap<String, ClubTally>,
    /// `<player>|<competition>|<season>|<club>` to the matches he played in that edition for that
    /// club: what a trophy's eligibility reads.
    pub edition_matches: BTreeMap<String, u32>,
    /// A player's squad role the last time he was looked at, to see him promoted.
    pub last_role: BTreeMap<String, String>,
    /// The major injury a player is out with, by its milestone's key: the next match closes it.
    pub open_injuries: BTreeMap<String, String>,
    /// An injury already counted, so a long one is one milestone however many days it runs.
    pub seen_injuries: BTreeSet<String>,
    /// `<club>` to the manager's tally there.
    pub tenures: BTreeMap<String, TenureTally>,
    /// The club the manager was at when last looked at.
    pub manager_club: String,
    /// The latest season of each competition whose archived edition has been read.
    pub editions_read: BTreeMap<String, u32>,
    /// The days the manager was last told of a milestone (a fortnight's worth), the rate limit.
    pub announced_on: Vec<String>,
    /// `<season>|<competition>|<fixture>` of each match already observed in the seasons still read:
    /// a match delivered to the memory twice counts once. A fixture id is only unique within its
    /// competition's edition, so the id alone is not the match.
    pub observed_matches: BTreeSet<String>,
}

impl CareerMemory {
    /// Adds a milestone unless the same fact is already there; whether it was added.
    pub fn record(&mut self, milestone: Milestone) -> bool {
        if self.milestones.iter().any(|held| held.key == milestone.key) {
            return false;
        }
        self.milestones.push(milestone);
        self.prune();
        true
    }

    pub fn find(&self, key: &str) -> Option<&Milestone> {
        self.milestones.iter().find(|m| m.key == key)
    }

    pub fn is_tracking(&self) -> bool {
        !self.tracking_since.is_empty()
    }

    /// The milestones about one person or club, oldest first, then by key so the order is stable.
    pub fn about(&self, subject: SubjectKind, subject_id: &str) -> Vec<&Milestone> {
        let mut found: Vec<&Milestone> = self
            .milestones
            .iter()
            .filter(|m| m.subject == subject && m.subject_id == subject_id)
            .collect();
        found.sort_by(|a, b| a.date.cmp(&b.date).then_with(|| a.key.cmp(&b.key)));
        found
    }

    fn prune(&mut self) {
        while self.milestones.len() > MILESTONE_LIMIT {
            let lowest = self
                .milestones
                .iter()
                .map(|m| m.kind.weight())
                .min()
                .unwrap_or(0);
            if lowest >= 100 {
                return;
            }
            // The oldest of the least significant kind.
            let Some(index) = self
                .milestones
                .iter()
                .position(|m| m.kind.weight() == lowest)
            else {
                return;
            };
            self.milestones.remove(index);
            self.pruned += 1;
        }
    }

    /// Notes a match as observed; `false` when it already was.
    pub fn observe_match_once(
        &mut self,
        season: u32,
        competition_id: &str,
        fixture_id: &str,
    ) -> bool {
        self.observed_matches
            .insert(match_key(season, competition_id, fixture_id))
    }

    /// Drops the per-edition tallies, and the observed matches, older than
    /// [`EDITION_TALLY_SEASONS`] before `season`.
    pub fn forget_old_edition_tallies(&mut self, season: u32) {
        let first_kept = season.saturating_sub(EDITION_TALLY_SEASONS - 1);
        self.observed_matches.retain(|key| {
            key.split('|')
                .next()
                .and_then(|s| s.parse::<u32>().ok())
                .is_none_or(|s| s >= first_kept)
        });
        self.edition_matches.retain(|key, _| {
            key.split('|')
                .nth(2)
                .and_then(|s| s.parse::<u32>().ok())
                .is_none_or(|s| s >= first_kept)
        });
    }
}

/// `<season>|<competition>|<fixture>`: what makes a match this match.
pub fn match_key(season: u32, competition_id: &str, fixture_id: &str) -> String {
    format!("{season}|{competition_id}|{fixture_id}")
}

/// `<player>|<club>`.
pub fn tally_key(player_id: &str, club_id: &str) -> String {
    format!("{player_id}|{club_id}")
}

/// `<player>|<competition>|<season>|<club>`.
pub fn edition_key(player_id: &str, competition_id: &str, season: u32, club_id: &str) -> String {
    format!("{player_id}|{competition_id}|{season}|{club_id}")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn milestone(key: &str, kind: MilestoneKind, date: &str) -> Milestone {
        Milestone {
            key: key.into(),
            subject: SubjectKind::Player,
            subject_id: "p1".into(),
            kind,
            season: 2026,
            date: date.into(),
            precision: DatePrecision::Day,
            club_id: "c1".into(),
            competition_id: String::new(),
            fixture_id: String::new(),
            value: 0,
            detail: String::new(),
            announced: false,
        }
    }

    /// Given a fact already recorded
    /// When the same fact arrives again by another path
    /// Then it is refused and the first stands.
    #[test]
    fn a_fact_is_remembered_once() {
        let mut memory = CareerMemory::default();
        assert!(memory.record(milestone("a", MilestoneKind::FirstGoal, "2026-08-01")));
        let mut again = milestone("a", MilestoneKind::FirstGoal, "2026-09-09");
        again.value = 7;
        assert!(!memory.record(again));
        assert_eq!(
            memory.find("a").map(|m| m.date.as_str()),
            Some("2026-08-01")
        );
    }

    /// Given a memory over its limit
    /// Then the least significant go first, the loss is counted, and a title never goes.
    #[test]
    fn a_full_memory_drops_the_least_significant_and_keeps_titles() {
        let mut memory = CareerMemory::default();
        memory.record(milestone("title", MilestoneKind::ClubTitle, "2026-05-01"));
        for n in 0..MILESTONE_LIMIT {
            memory.record(milestone(
                &format!("rating{n}"),
                MilestoneKind::ExceptionalRating,
                "2026-08-01",
            ));
        }
        memory.record(milestone("goal", MilestoneKind::FirstGoal, "2026-08-02"));
        assert_eq!(memory.milestones.len(), MILESTONE_LIMIT);
        assert!(memory.find("title").is_some() && memory.find("goal").is_some());
        assert!(memory.find("rating0").is_none());
        assert_eq!(memory.pruned, 2);
    }

    /// Given milestones recorded out of order
    /// Then a subject's list is oldest first and stable for equal dates.
    #[test]
    fn a_subjects_milestones_are_in_a_stable_order() {
        let mut memory = CareerMemory::default();
        memory.record(milestone("b", MilestoneKind::HatTrick, "2026-09-01"));
        memory.record(milestone("c", MilestoneKind::FirstGoal, "2026-08-01"));
        memory.record(milestone("a", MilestoneKind::FirstAppearance, "2026-08-01"));
        let keys: Vec<&str> = memory
            .about(SubjectKind::Player, "p1")
            .iter()
            .map(|m| m.key.as_str())
            .collect();
        assert_eq!(keys, ["a", "c", "b"]);
    }

    /// Given a save from before the memory existed
    /// Then it loads empty and claims no tracking.
    #[test]
    fn an_old_save_reads_as_an_empty_untracked_memory() {
        let memory: CareerMemory = serde_json::from_str("{}").expect("loads");
        assert!(!memory.is_tracking() && memory.milestones.is_empty());
    }

    /// Given edition tallies of several seasons
    /// Then only the current and the previous season are kept.
    #[test]
    fn old_edition_tallies_are_forgotten() {
        let mut memory = CareerMemory::default();
        for season in 2020..=2026 {
            memory
                .edition_matches
                .insert(edition_key("p", "league", season, "c"), 3);
        }
        memory.forget_old_edition_tallies(2026);
        assert_eq!(memory.edition_matches.len(), 2);
    }

    /// Given matches observed in several seasons, and one match offered again
    /// Then a repeat is refused, a same-id fixture of another competition or season is another
    ///   match, and only the current and the previous season's are kept.
    #[test]
    fn a_match_is_observed_once_and_old_ones_are_forgotten() {
        let mut memory = CareerMemory::default();
        assert!(memory.observe_match_once(2026, "league", "fx1"));
        assert!(!memory.observe_match_once(2026, "league", "fx1"));
        assert!(memory.observe_match_once(2026, "cup", "fx1"));
        assert!(memory.observe_match_once(2025, "league", "fx1"));
        assert!(memory.observe_match_once(2024, "league", "fx1"));
        memory.forget_old_edition_tallies(2026);
        assert_eq!(memory.observed_matches.len(), 3);
        assert!(
            !memory
                .observed_matches
                .contains(&match_key(2024, "league", "fx1"))
        );
    }
}
