//! The mindset of each player of a side for one match: what the engines are handed at kick-off,
//! and again for the second half. Every club is read by the same rules; only the manager's club
//! has words to hear, because only the manager speaks.

use std::collections::BTreeMap;

use chrono::NaiveDate;
use domain::interactions::{InteractionKind, ReactionBand};
use domain::player::Player;

use super::familiarity::{is_unsettled, tracked_since, welcomed_since_arrival};
use super::mindset::{cohesion_part, mindset, morale_part, talk_part};
use crate::game::Game;

/// The match a mindset is for.
#[derive(Debug, Clone, Copy)]
pub struct MatchOccasion<'a> {
    pub competition_id: &'a str,
    pub fixture_id: &'a str,
    pub date: NaiveDate,
}

impl<'a> MatchOccasion<'a> {
    /// The occasion of one fixture of the career, dated as the fixture is, or today where it
    /// cannot be found.
    pub fn for_fixture(game: &Game, competition_id: &'a str, fixture_id: &'a str) -> Self {
        let date = game
            .competitions_in_play()
            .iter()
            .find(|c| c.id == competition_id)
            .and_then(|c| c.fixtures.iter().find(|f| f.id == fixture_id))
            .and_then(|f| NaiveDate::parse_from_str(&f.date, "%Y-%m-%d").ok())
            .unwrap_or_else(|| game.clock.current_date.date_naive());
        Self {
            competition_id,
            fixture_id,
            date,
        }
    }

    /// The ledger key of the talk of `kind` for this match, the interaction plan's own.
    fn key(&self, kind: InteractionKind) -> String {
        kind.match_key(self.competition_id, self.fixture_id)
    }
}

/// The parts of one player's mindset, for the manager's own dressing room.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MindsetParts {
    pub morale: f32,
    pub cohesion: f32,
    pub talk: f32,
    pub mindset: i8,
}

/// The side's cohesion part, from its starting eleven; `since` is when counting began.
pub fn side_cohesion(
    club_id: &str,
    starters: &[&Player],
    on: NaiveDate,
    since: Option<NaiveDate>,
) -> f32 {
    let unsettled: f32 = starters
        .iter()
        .filter(|p| is_unsettled(p, club_id, on, since))
        .map(|p| {
            if welcomed_since_arrival(p, club_id) {
                0.5
            } else {
                1.0
            }
        })
        .sum();
    cohesion_part(unsettled)
}

/// How each player of the manager's club took the words of `kind` for this match.
fn heard(
    game: &Game,
    club_id: &str,
    occasion: &MatchOccasion<'_>,
    kind: InteractionKind,
) -> BTreeMap<String, ReactionBand> {
    if game.manager.team_id.as_deref() != Some(club_id) {
        return BTreeMap::new();
    }
    game.interactions
        .find_for(&occasion.key(kind), club_id)
        .map(|record| {
            record
                .reactions
                .iter()
                .map(|r| (r.player_id.clone(), r.band))
                .collect()
        })
        .unwrap_or_default()
}

/// The parts of every player of `squad` (starters and bench) for a match of `club_id`, whose
/// starting eleven is `starters`. For the second half the half-time words replace the pre-match
/// ones for those who heard them.
pub fn side_parts(
    game: &Game,
    club_id: &str,
    starters: &[&Player],
    squad: &[&Player],
    occasion: &MatchOccasion<'_>,
    second_half: bool,
) -> BTreeMap<String, MindsetParts> {
    let cohesion = side_cohesion(club_id, starters, occasion.date, tracked_since(game));
    let before = heard(game, club_id, occasion, InteractionKind::PreMatchTalk);
    let at_half = if second_half {
        heard(game, club_id, occasion, InteractionKind::HalfTimeTalk)
    } else {
        BTreeMap::new()
    };
    squad
        .iter()
        .map(|player| {
            let morale = morale_part(player.morale);
            let talk = talk_part(
                at_half
                    .get(&player.id)
                    .or_else(|| before.get(&player.id))
                    .copied(),
            );
            (
                player.id.clone(),
                MindsetParts {
                    morale,
                    cohesion,
                    talk,
                    mindset: mindset(morale, cohesion, talk),
                },
            )
        })
        .collect()
}

/// [`side_parts`], the mindset alone: what a match engine is handed. Every player of `squad` is
/// named, neutral ones included, so that a later reading can bring one back to neutral.
pub fn side_mindsets(
    game: &Game,
    club_id: &str,
    starters: &[&Player],
    squad: &[&Player],
    occasion: &MatchOccasion<'_>,
    second_half: bool,
) -> BTreeMap<String, i8> {
    side_parts(game, club_id, starters, squad, occasion, second_half)
        .into_iter()
        .map(|(id, parts)| (id, parts.mindset))
        .collect()
}

#[cfg(test)]
mod tests;
