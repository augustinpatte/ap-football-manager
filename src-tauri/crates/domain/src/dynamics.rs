//! What the game remembers about a dressing room: how much each player has played for the club he
//! is at, which players have started together at the manager's club, and what happened there.
//! Influence, cohesion and mood are not stored: they are derived from facts when read.

use serde::{Deserialize, Serialize};

/// Partnerships kept, the longest-standing first.
pub const PARTNERSHIP_LIMIT: usize = 200;
/// Events kept, the newest.
pub const EVENT_LIMIT: usize = 30;

/// A player's record of playing for the club he is at, counted since the game began keeping it.
/// A save from before it has none, and is read as neutral rather than guessed.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ClubFamiliarity {
    pub club_id: String,
    /// Competitive matches he has played in for that club.
    pub appearances: u16,
    /// `YYYY-MM-DD` the manager welcomed him to it, if he did.
    pub welcomed_on: Option<String>,
}

/// Two players who have started matches together, `first` before `second`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Partnership {
    pub first: String,
    pub second: String,
    pub starts: u16,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Band {
    Low,
    Middle,
    High,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum DynamicsEventKind {
    Arrived,
    CaptainNamed,
    ConcernRaised,
    ConcernSettled,
    Welcomed,
    MoodChanged,
    CohesionChanged,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DynamicsEvent {
    pub date: String,
    pub kind: DynamicsEventKind,
    #[serde(default)]
    pub player_id: Option<String>,
    /// The player's name as it was, so the line still reads after he has left.
    #[serde(default)]
    pub player_name: Option<String>,
    #[serde(default)]
    pub band: Option<Band>,
}

/// The manager's club's dressing room as it was last looked at.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct DynamicsState {
    /// The club all of it belongs to; a new appointment starts afresh.
    pub club_id: String,
    pub partnerships: Vec<Partnership>,
    pub events: Vec<DynamicsEvent>,
    pub mood: Option<Band>,
    pub cohesion: Option<Band>,
    pub captain_id: Option<String>,
    /// Players with an unresolved grievance at the last look.
    pub concerned: Vec<String>,
    /// Arrivals already announced, as `player_id|date`.
    pub announced_arrivals: Vec<String>,
    /// `YYYY-MM-DD` the game began counting appearances in this career. An arrival before it is
    /// not read as new: what he has played since was not counted. It outlives a club change.
    pub tracking_since: String,
}

impl DynamicsState {
    /// Starts afresh for `club_id` when what is held belongs to another club; the day counting
    /// began is the career's, not the club's.
    pub fn follow(&mut self, club_id: &str) {
        if self.club_id != club_id {
            *self = Self {
                club_id: club_id.to_string(),
                tracking_since: std::mem::take(&mut self.tracking_since),
                ..Self::default()
            };
        }
    }

    pub fn record(&mut self, event: DynamicsEvent) {
        self.events.push(event);
        if self.events.len() > EVENT_LIMIT {
            let surplus = self.events.len() - EVENT_LIMIT;
            self.events.drain(..surplus);
        }
    }

    /// One more start together for every pair of `eleven`, keeping the longest-standing pairs.
    pub fn record_eleven(&mut self, eleven: &[String]) {
        let mut ids: Vec<&String> = eleven.iter().collect();
        ids.sort();
        ids.dedup();
        for (i, first) in ids.iter().enumerate() {
            for second in &ids[i + 1..] {
                match self
                    .partnerships
                    .iter_mut()
                    .find(|p| &p.first == *first && &p.second == *second)
                {
                    Some(pair) => pair.starts = pair.starts.saturating_add(1),
                    None => self.partnerships.push(Partnership {
                        first: (*first).clone(),
                        second: (*second).clone(),
                        starts: 1,
                    }),
                }
            }
        }
        if self.partnerships.len() > PARTNERSHIP_LIMIT {
            self.partnerships.sort_by(|a, b| {
                b.starts
                    .cmp(&a.starts)
                    .then_with(|| a.first.cmp(&b.first))
                    .then_with(|| a.second.cmp(&b.second))
            });
            self.partnerships.truncate(PARTNERSHIP_LIMIT);
        }
    }

    /// A summer passes: old partnerships count for half, and single meetings are forgotten.
    pub fn age_partnerships(&mut self) {
        for pair in &mut self.partnerships {
            pair.starts /= 2;
        }
        self.partnerships.retain(|p| p.starts >= 2);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ids(n: usize) -> Vec<String> {
        (0..n).map(|i| format!("p{i:02}")).collect()
    }

    /// Given the same eleven twice
    /// Then each of its 55 pairs has two starts, and a repeated id counts once.
    #[test]
    fn an_eleven_counts_each_pair_once() {
        let mut state = DynamicsState::default();
        let mut eleven = ids(11);
        eleven.push("p00".into());
        state.record_eleven(&eleven);
        state.record_eleven(&ids(11));
        assert_eq!(state.partnerships.len(), 55);
        assert!(state.partnerships.iter().all(|p| p.starts == 2));
    }

    /// Given far more pairs than are kept
    /// Then the longest-standing are kept and the rest forgotten.
    #[test]
    fn partnerships_are_bounded_by_the_longest_standing() {
        let mut state = DynamicsState::default();
        state.record_eleven(&["a".into(), "b".into()]);
        state.record_eleven(&["a".into(), "b".into()]);
        for k in 0..30 {
            let eleven: Vec<String> = (0..11).map(|i| format!("x{k}-{i}")).collect();
            state.record_eleven(&eleven);
        }
        assert_eq!(state.partnerships.len(), PARTNERSHIP_LIMIT);
        assert!(
            state
                .partnerships
                .iter()
                .any(|p| p.first == "a" && p.starts == 2)
        );
    }

    /// Given a dressing room held for one club
    /// When the manager is at another
    /// Then nothing of the old one is carried over.
    #[test]
    fn a_new_club_starts_afresh() {
        let mut state = DynamicsState {
            tracking_since: "2026-07-01".into(),
            ..DynamicsState::default()
        };
        state.follow("a");
        state.record_eleven(&ids(2));
        state.mood = Some(Band::Low);
        state.follow("a");
        assert_eq!(state.partnerships.len(), 1);
        state.follow("b");
        assert_eq!(
            state,
            DynamicsState {
                club_id: "b".into(),
                tracking_since: "2026-07-01".into(),
                ..DynamicsState::default()
            }
        );
    }

    /// Given a summer
    /// Then partnerships halve and one-off meetings are dropped.
    #[test]
    fn a_summer_halves_partnerships() {
        let mut state = DynamicsState {
            partnerships: vec![
                Partnership {
                    first: "a".into(),
                    second: "b".into(),
                    starts: 30,
                },
                Partnership {
                    first: "a".into(),
                    second: "c".into(),
                    starts: 3,
                },
            ],
            ..DynamicsState::default()
        };
        state.age_partnerships();
        assert_eq!(state.partnerships.len(), 1);
        assert_eq!(state.partnerships[0].starts, 15);
    }
}
