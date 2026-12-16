//! What the manager has said to his players and to the press, and how they took it.
//!
//! This is data and nothing else: which words were chosen, on what occasion, and what each player
//! made of them. What the words *do* is decided in the application layer from the situation it
//! derives itself; the ledger is how it knows an occasion has been used, so that reopening a
//! screen, repeating a call or reloading a save cannot draw a second reaction from the same one.

use serde::{Deserialize, Serialize};

/// Days between two discretionary squad meetings. A named rule, not a number in a function: it is
/// what the screen quotes when it explains why a meeting is not available.
pub const MEETING_COOLDOWN_DAYS: i64 = 7;

/// Days over which one interaction still weighs on the next: a squad that has been spoken to, and
/// questioned, three times in a week does not respond to a fourth as it did to the first.
pub const STACKING_WINDOW_DAYS: i64 = 3;

/// Records kept. The oldest go first; the ledger's purpose is the present week and the matches of
/// the last few days, not a history (the news and the inbox hold that).
pub const LEDGER_LIMIT: usize = 80;

/// The occasions on which the manager can speak.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum InteractionKind {
    /// A meeting with the squad outside a match.
    TeamMeeting,
    PreMatchTalk,
    HalfTimeTalk,
    PostMatchTalk,
    PreMatchPress,
    PostMatchPress,
}

impl InteractionKind {
    /// The occasion belongs to one match (and so has a fixture to be about).
    pub fn is_match_bound(self) -> bool {
        self != Self::TeamMeeting
    }

    /// The manager addresses his players, as against the press.
    pub fn is_talk(self) -> bool {
        matches!(
            self,
            Self::TeamMeeting | Self::PreMatchTalk | Self::HalfTimeTalk | Self::PostMatchTalk
        )
    }

    /// The stable identity of an occasion of this kind about one match.
    pub fn match_key(self, competition_id: &str, fixture_id: &str) -> String {
        format!("{}:{competition_id}:{fixture_id}", self.tag())
    }

    /// The word in an occasion's stable identity.
    pub fn tag(self) -> &'static str {
        match self {
            Self::TeamMeeting => "meeting",
            Self::PreMatchTalk => "preTalk",
            Self::HalfTimeTalk => "halfTalk",
            Self::PostMatchTalk => "postTalk",
            Self::PreMatchPress => "prePress",
            Self::PostMatchPress => "postPress",
        }
    }
}

/// How one player took it. Three bands, never a number: what the manager is shown is how the room
/// felt, and the numbers behind it stay out of sight.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ReactionBand {
    Positive,
    Neutral,
    Negative,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Reaction {
    pub player_id: String,
    pub player_name: String,
    pub band: ReactionBand,
}

/// A choice made: the authored topic or question, and the authored option picked in it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Choice {
    pub topic: String,
    pub option: String,
}

/// The part of a match a talk reaches on the pitch. Absent for occasions that are about no match
/// still to be played, and for every record written before talks reached the pitch.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum MatchEffect {
    /// The words were heard before kick-off and shape the whole match.
    WholeMatch,
    /// The words were heard at half time and shape the second half.
    SecondHalf,
}

/// One occasion on which the manager spoke, or was asked to and chose not to.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InteractionRecord {
    /// The occasion's stable identity: `meeting:<club>:2026-10-31`, or
    /// `preTalk:<competition>:<fixture>` for a match. One record per key, ever. (A meeting held
    /// before records named a club is `meeting:2026-10-31`; it still stands for its day.)
    pub key: String,
    /// The club whose squad heard it. Empty on a record written before this was kept: its club is
    /// not known, so it counts for whichever club the manager is at, as it always did, and no club
    /// is invented for it.
    #[serde(default)]
    pub club_id: String,
    pub kind: InteractionKind,
    /// `YYYY-MM-DD`, the game's date when it was held.
    pub date: String,
    /// What it was about, where that is a fixture (a meeting after a heavy defeat names it, so the
    /// same defeat is not the reason for two meetings).
    #[serde(default)]
    pub trigger: String,
    #[serde(default)]
    pub choices: Vec<Choice>,
    /// Declined: the occasion is used up, nobody is affected.
    #[serde(default)]
    pub skipped: bool,
    #[serde(default)]
    pub reactions: Vec<Reaction>,
    /// How the squad's mood moved on the whole, in morale points (the mean over those who heard
    /// it, rounded). Shown as a word, never as this figure.
    #[serde(default)]
    pub mood: i8,
    /// What the words reach on the pitch; `None` for no sporting effect.
    #[serde(default)]
    pub match_effect: Option<MatchEffect>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct InteractionLedger {
    pub records: Vec<InteractionRecord>,
}

impl InteractionLedger {
    /// The record of an occasion, as the club `club_id` sees it: a record of another club's squad is
    /// not this club's occasion, whatever its key.
    pub fn find_for(&self, key: &str, club_id: &str) -> Option<&InteractionRecord> {
        self.records
            .iter()
            .find(|record| record.key == key && record.is_of(club_id))
    }

    /// Adds a record unless the occasion was already used; whether it was added.
    pub fn record(&mut self, record: InteractionRecord) -> bool {
        if self.records.iter().any(|held| held.key == record.key) {
            return false;
        }
        self.records.push(record);
        if self.records.len() > LEDGER_LIMIT {
            let surplus = self.records.len() - LEDGER_LIMIT;
            self.records.drain(..surplus);
        }
        true
    }

    /// The latest record of this kind, at this club, that was not a decline.
    pub fn last_held_for(
        &self,
        kind: InteractionKind,
        club_id: &str,
    ) -> Option<&InteractionRecord> {
        self.records
            .iter()
            .rev()
            .find(|record| record.kind == kind && !record.skipped && record.is_of(club_id))
    }

    /// Interactions held (not declined) at this club on or after `since` (`YYYY-MM-DD`): what its
    /// squad has already been through lately.
    pub fn held_since_for(&self, since: &str, club_id: &str) -> usize {
        self.records
            .iter()
            .filter(|record| {
                !record.skipped && record.date.as_str() >= since && record.is_of(club_id)
            })
            .count()
    }
}

impl InteractionRecord {
    /// Whether this was said to `club_id`'s squad. A record that names no club (written before the
    /// club was kept) cannot be proved to belong to another, so it belongs to this one.
    pub fn is_of(&self, club_id: &str) -> bool {
        self.club_id.is_empty() || self.club_id == club_id
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record(key: &str, kind: InteractionKind, date: &str, skipped: bool) -> InteractionRecord {
        InteractionRecord {
            key: key.into(),
            club_id: String::new(),
            kind,
            date: date.into(),
            trigger: String::new(),
            choices: vec![],
            skipped,
            reactions: vec![],
            mood: 0,
            match_effect: None,
        }
    }

    /// Given an occasion already recorded
    /// When the same occasion is recorded again
    /// Then the ledger refuses, and the first record stands.
    #[test]
    fn an_occasion_can_only_be_used_once() {
        let mut ledger = InteractionLedger::default();
        assert!(ledger.record(record(
            "a",
            InteractionKind::TeamMeeting,
            "2026-08-01",
            false
        )));
        let mut second = record("a", InteractionKind::TeamMeeting, "2026-08-09", false);
        second.mood = 4;
        assert!(!ledger.record(second));
        assert_eq!(ledger.find_for("a", "").map(|r| r.mood), Some(0));
    }

    /// Given more records than the ledger keeps
    /// Then the oldest go and the newest stay.
    #[test]
    fn the_ledger_does_not_grow_without_bound() {
        let mut ledger = InteractionLedger::default();
        for day in 0..(LEDGER_LIMIT + 20) {
            ledger.record(record(
                &format!("k{day}"),
                InteractionKind::TeamMeeting,
                "2026-08-01",
                false,
            ));
        }
        assert_eq!(ledger.records.len(), LEDGER_LIMIT);
        assert!(ledger.find_for("k0", "").is_none());
        assert!(
            ledger
                .find_for(&format!("k{}", LEDGER_LIMIT + 19), "")
                .is_some()
        );
    }

    /// Given a declined occasion
    /// Then it uses the occasion up but counts for nothing: not as the last meeting held and not
    /// towards what the squad has been through.
    #[test]
    fn a_decline_uses_the_occasion_but_weighs_on_nobody() {
        let mut ledger = InteractionLedger::default();
        ledger.record(record(
            "m",
            InteractionKind::TeamMeeting,
            "2026-08-02",
            true,
        ));
        assert!(ledger.find_for("m", "").is_some());
        assert!(
            ledger
                .last_held_for(InteractionKind::TeamMeeting, "")
                .is_none()
        );
        assert_eq!(ledger.held_since_for("2026-08-01", ""), 0);
    }

    /// Given a ledger saved before the feature existed (an empty object)
    /// Then it loads as an empty ledger.
    #[test]
    fn an_old_save_reads_as_an_empty_ledger() {
        let ledger: InteractionLedger = serde_json::from_str("{}").expect("loads");
        assert!(ledger.records.is_empty());
    }

    /// Given a record written before clubs were kept, and one written at another club
    /// When the ledger is read for a club
    /// Then the old record counts for that club, as it always did, and the other club's does not.
    #[test]
    fn a_record_counts_for_its_club_and_an_unnamed_one_for_any() {
        let mut ledger = InteractionLedger::default();
        ledger.record(record(
            "old",
            InteractionKind::TeamMeeting,
            "2026-08-02",
            false,
        ));
        let mut elsewhere = record("away", InteractionKind::TeamMeeting, "2026-08-03", false);
        elsewhere.club_id = "other".into();
        ledger.record(elsewhere);
        assert!(ledger.find_for("old", "mine").is_some());
        assert!(ledger.find_for("away", "mine").is_none());
        assert_eq!(
            ledger
                .last_held_for(InteractionKind::TeamMeeting, "mine")
                .map(|r| r.key.as_str()),
            Some("old")
        );
        assert_eq!(ledger.held_since_for("2026-08-01", "mine"), 1);
    }

    /// Given a v076 record saved without a club
    /// Then it loads with no club named, and none is made up.
    #[test]
    fn a_record_saved_before_clubs_were_kept_names_none() {
        let json = r#"{"key":"meeting:2026-08-02","kind":"teamMeeting","date":"2026-08-02"}"#;
        let loaded: InteractionRecord = serde_json::from_str(json).expect("loads");
        assert!(loaded.club_id.is_empty());
    }
}
