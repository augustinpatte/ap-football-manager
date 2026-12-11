//! A player's development as the club has seen it: one compact reading a month, from the day the
//! club began to keep them.
//!
//! What a sample holds is only what the club's own staff could read of one of its own players on
//! that day: his current rating and attributes, never the ceiling the development model holds (a
//! youngster's *assessed* ceiling band is kept as the staff gave it that day, which is an estimate
//! and may be wrong). A player the club did not own is never sampled, and a sample is never
//! written for a date that has passed or inferred from a later value, so a gap is a gap.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::player::PlayerAttributes;

/// Samples kept for one player (twenty years of months), oldest dropped first.
pub const SAMPLES_PER_PLAYER: usize = 240;
/// Samples kept in all. Beyond it the oldest of players the club no longer owns go first, then
/// the oldest of anyone's.
pub const SAMPLE_LIMIT: usize = 30_000;

/// The attributes of a sample, in the order [`attribute_values`] writes them.
pub const ATTRIBUTE_ORDER: [&str; 19] = [
    "pace",
    "stamina",
    "strength",
    "agility",
    "aerial",
    "passing",
    "shooting",
    "tackling",
    "dribbling",
    "defending",
    "positioning",
    "vision",
    "decisions",
    "composure",
    "aggression",
    "teamwork",
    "leadership",
    "handling",
    "reflexes",
];

/// The attributes as a sample stores them. Written with every field named, so a new attribute is
/// a compile error here until it has a place in the order.
pub fn attribute_values(a: &PlayerAttributes) -> [u8; 19] {
    let PlayerAttributes {
        pace,
        stamina,
        strength,
        agility,
        passing,
        shooting,
        tackling,
        dribbling,
        defending,
        positioning,
        vision,
        decisions,
        composure,
        aggression,
        teamwork,
        leadership,
        handling,
        reflexes,
        aerial,
    } = *a;
    [
        pace,
        stamina,
        strength,
        agility,
        aerial,
        passing,
        shooting,
        tackling,
        dribbling,
        defending,
        positioning,
        vision,
        decisions,
        composure,
        aggression,
        teamwork,
        leadership,
        handling,
        reflexes,
    ]
}

fn mean_of(values: &[u8]) -> u8 {
    let sum: u32 = values.iter().map(|v| u32::from(*v)).sum();
    ((sum + values.len() as u32 / 2) / values.len() as u32) as u8
}

/// The three groups the profile shows, as the mean of their attributes (goalkeeping skills are in
/// the sample but in none of these).
pub fn group_means(attrs: &[u8; 19]) -> (u8, u8, u8) {
    let physical = mean_of(&attrs[0..5]);
    let technical = mean_of(&attrs[5..10]);
    let mental = mean_of(&attrs[10..17]);
    (technical, mental, physical)
}

/// Why a sample was taken.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SampleKind {
    /// The first reading of a player the club already had when it began to keep them.
    Baseline,
    /// The first reading of a player who joined (or came back from outside) after that.
    Arrival,
    /// The first of a month.
    Monthly,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DevelopmentSample {
    /// `YYYY-MM-DD`: the day it was read.
    pub date: String,
    pub kind: SampleKind,
    /// Where he played that day (the borrower, when he was on loan).
    pub club_id: String,
    pub on_loan: bool,
    pub youth: bool,
    pub ovr: u8,
    pub technical: u8,
    pub mental: u8,
    pub physical: u8,
    /// Every attribute, in [`ATTRIBUTE_ORDER`].
    pub attributes: Vec<u8>,
    /// What the season has recorded for him so far (all competitions). It restarts with the
    /// season, so a drop from one sample to the next is a new season, not lost minutes.
    pub season_minutes: u32,
    pub season_appearances: u32,
    pub season_injured_days: u32,
    /// His market value as the game held it, in the game's own units.
    pub market_value: u64,
    /// The band the club's staff gave his ceiling that day, for a youngster; `None` where the
    /// staff give none. It is an assessment, not the ceiling.
    #[serde(default)]
    pub assessed_ceiling: Option<(u8, u8)>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct DevelopmentHistory {
    /// The day the club began to keep readings, empty until it has.
    pub tracking_since: String,
    pub samples: BTreeMap<String, Vec<DevelopmentSample>>,
}

impl DevelopmentHistory {
    pub fn is_tracking(&self) -> bool {
        !self.tracking_since.is_empty()
    }

    pub fn total(&self) -> usize {
        self.samples.values().map(Vec::len).sum()
    }

    pub fn of(&self, player_id: &str) -> &[DevelopmentSample] {
        self.samples.get(player_id).map_or(&[], Vec::as_slice)
    }

    /// Adds a reading unless one is already held for that player and day; whether it was added.
    /// A reading dated before the player's latest is refused: the past is not rewritten.
    pub fn record(&mut self, player_id: &str, sample: DevelopmentSample) -> bool {
        let held = self.samples.entry(player_id.to_string()).or_default();
        if held.last().is_some_and(|last| last.date >= sample.date) {
            return false;
        }
        held.push(sample);
        if held.len() > SAMPLES_PER_PLAYER {
            held.remove(0);
        }
        true
    }

    /// Keeps the whole under [`SAMPLE_LIMIT`]: the oldest reading of a player the club no longer
    /// owns first, then the oldest of anyone's. `owned` says who is still the club's.
    pub fn trim(&mut self, owned: impl Fn(&str) -> bool) {
        while self.total() > SAMPLE_LIMIT {
            let victim = self
                .samples
                .iter()
                .filter(|(id, held)| !held.is_empty() && !owned(id))
                .min_by(|a, b| a.1[0].date.cmp(&b.1[0].date).then_with(|| a.0.cmp(b.0)))
                .or_else(|| {
                    self.samples
                        .iter()
                        .filter(|(_, held)| !held.is_empty())
                        .min_by(|a, b| a.1[0].date.cmp(&b.1[0].date).then_with(|| a.0.cmp(b.0)))
                })
                .map(|(id, _)| id.clone());
            let Some(victim) = victim else { return };
            if let Some(held) = self.samples.get_mut(&victim) {
                held.remove(0);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(date: &str, ovr: u8) -> DevelopmentSample {
        DevelopmentSample {
            date: date.into(),
            kind: SampleKind::Monthly,
            club_id: "c".into(),
            on_loan: false,
            youth: false,
            ovr,
            technical: 60,
            mental: 60,
            physical: 60,
            attributes: vec![60; 19],
            season_minutes: 0,
            season_appearances: 0,
            season_injured_days: 0,
            market_value: 1,
            assessed_ceiling: None,
        }
    }

    /// Given a reading already held for a day
    /// When another is offered for the same day, or an earlier one
    /// Then both are refused and the first stands.
    #[test]
    fn a_day_is_read_once_and_the_past_is_not_rewritten() {
        let mut history = DevelopmentHistory::default();
        assert!(history.record("p", sample("2026-09-01", 70)));
        assert!(!history.record("p", sample("2026-09-01", 99)));
        assert!(!history.record("p", sample("2026-08-01", 99)));
        assert!(history.record("p", sample("2026-10-01", 72)));
        assert_eq!(
            history.of("p").iter().map(|s| s.ovr).collect::<Vec<_>>(),
            [70, 72]
        );
    }

    /// Given a player with more readings than the cap
    /// Then the oldest go.
    #[test]
    fn a_players_readings_are_capped_oldest_first() {
        let mut history = DevelopmentHistory::default();
        for n in 0..(SAMPLES_PER_PLAYER + 5) {
            history.record("p", sample(&format!("{:04}-01-01", 1000 + n), 50));
        }
        assert_eq!(history.of("p").len(), SAMPLES_PER_PLAYER);
        assert_eq!(history.of("p")[0].date, "1005-01-01");
    }

    /// Given the whole over its limit
    /// Then a player the club no longer owns loses his oldest before an owned one does.
    #[test]
    fn trimming_spares_the_players_the_club_still_owns() {
        let mut history = DevelopmentHistory::default();
        for n in 0..(SAMPLE_LIMIT / 2 + 3) {
            history
                .samples
                .entry("owned".into())
                .or_default()
                .push(sample(&format!("2030-{n:05}"), 60));
            history
                .samples
                .entry("gone".into())
                .or_default()
                .push(sample(&format!("2020-{n:05}"), 60));
        }
        history.trim(|id| id == "owned");
        assert_eq!(history.total(), SAMPLE_LIMIT);
        assert_eq!(history.of("owned").len(), SAMPLE_LIMIT / 2 + 3);
    }

    /// Given a spread of attributes
    /// Then the three groups are the means of the attributes the profile groups them by.
    #[test]
    fn the_groups_are_the_means_the_profile_shows() {
        let mut attrs = [50u8; 19];
        attrs[0..5].copy_from_slice(&[80, 80, 80, 80, 80]);
        attrs[5..10].copy_from_slice(&[60, 60, 60, 60, 61]);
        attrs[10..17].copy_from_slice(&[40, 40, 40, 40, 40, 40, 41]);
        assert_eq!(group_means(&attrs), (60, 40, 80));
    }

    /// Given a save from before the history existed
    /// Then it loads empty and claims no tracking.
    #[test]
    fn an_old_save_reads_as_an_empty_history() {
        let history: DevelopmentHistory = serde_json::from_str("{}").unwrap();
        assert!(!history.is_tracking() && history.total() == 0);
    }

    /// Given attributes each holding a different value
    /// When they are written as a sample's array
    /// Then every position holds the attribute [`ATTRIBUTE_ORDER`] names there, read by name through
    ///   the player's own serialization, so a mapping that drifted from the names fails here.
    #[test]
    fn the_stored_order_maps_every_position_to_its_named_attribute() {
        let attributes = PlayerAttributes {
            pace: 11,
            stamina: 12,
            strength: 13,
            agility: 14,
            passing: 15,
            shooting: 16,
            tackling: 17,
            dribbling: 18,
            defending: 19,
            positioning: 20,
            vision: 21,
            decisions: 22,
            composure: 23,
            aggression: 24,
            teamwork: 25,
            leadership: 26,
            handling: 27,
            reflexes: 28,
            aerial: 29,
        };
        let by_name = serde_json::to_value(&attributes).unwrap();
        let stored = attribute_values(&attributes);
        for (position, name) in ATTRIBUTE_ORDER.iter().enumerate() {
            assert_eq!(
                u64::from(stored[position]),
                by_name[name].as_u64().unwrap(),
                "position {position} is {name}"
            );
        }
    }

    /// Given the contract file the frontend's mirror of the order is also tested against
    /// Then the Rust constant is exactly that order: a saved sample is positional, so the order
    ///   changes only by a migration, never by an edit on one side.
    #[test]
    fn the_stored_order_is_the_contract_the_frontend_mirrors() {
        let contract: serde_json::Value = serde_json::from_str(include_str!(
            "../../../../src/lib/developmentAttributeOrder.contract.json"
        ))
        .unwrap();
        let order: Vec<&str> = contract["order"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_str().unwrap())
            .collect();
        assert_eq!(order, ATTRIBUTE_ORDER);
    }
}
