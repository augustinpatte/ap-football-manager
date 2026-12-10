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

/// One occasion on which the manager spoke, or was asked to and chose not to.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InteractionRecord {
    /// The occasion's stable identity: `meeting:2026-10-31`, or
    /// `preTalk:<competition>:<fixture>` for a match. One record per key, ever.
    pub key: String,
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
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct InteractionLedger {
    pub records: Vec<InteractionRecord>,
}

impl InteractionLedger {
    pub fn find(&self, key: &str) -> Option<&InteractionRecord> {
        self.records.iter().find(|record| record.key == key)
    }

    /// Adds a record unless the occasion was already used; whether it was added.
    pub fn record(&mut self, record: InteractionRecord) -> bool {
        if self.find(&record.key).is_some() {
            return false;
        }
        self.records.push(record);
        if self.records.len() > LEDGER_LIMIT {
            let surplus = self.records.len() - LEDGER_LIMIT;
            self.records.drain(..surplus);
        }
        true
    }

    /// The latest record of this kind that was not a decline.
    pub fn last_held(&self, kind: InteractionKind) -> Option<&InteractionRecord> {
        self.records
            .iter()
            .rev()
            .find(|record| record.kind == kind && !record.skipped)
    }

    /// Interactions held (not declined) on or after `since` (`YYYY-MM-DD`): what the squad has
    /// already been through lately.
    pub fn held_since(&self, since: &str) -> usize {
        self.records
            .iter()
            .filter(|record| !record.skipped && record.date.as_str() >= since)
            .count()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record(key: &str, kind: InteractionKind, date: &str, skipped: bool) -> InteractionRecord {
        InteractionRecord {
            key: key.into(),
            kind,
            date: date.into(),
            trigger: String::new(),
            choices: vec![],
            skipped,
            reactions: vec![],
            mood: 0,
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
        assert_eq!(ledger.find("a").map(|r| r.mood), Some(0));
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
        assert!(ledger.find("k0").is_none());
        assert!(ledger.find(&format!("k{}", LEDGER_LIMIT + 19)).is_some());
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
        assert!(ledger.find("m").is_some());
        assert!(ledger.last_held(InteractionKind::TeamMeeting).is_none());
        assert_eq!(ledger.held_since("2026-08-01"), 0);
    }

    /// Given a ledger saved before the feature existed (an empty object)
    /// Then it loads as an empty ledger.
    #[test]
    fn an_old_save_reads_as_an_empty_ledger() {
        let ledger: InteractionLedger = serde_json::from_str("{}").expect("loads");
        assert!(ledger.records.is_empty());
    }
}
