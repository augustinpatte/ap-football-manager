//! The one psychology model of a match: what a player's state of mind is, from recorded facts.
//!
//! A mindset is -100..=100, 0 neutral. It is a match-only input: it never changes an attribute,
//! a rating, a value, condition, fitness or an injury risk, and the match engines scale only the
//! mental side of an action by it (`engine::MINDSET_SPAN` and the 2D engine's `MINDSET_SPAN`,
//! 8 % at the extremes). Three things make it, each bounded:
//!
//! | part | range | from |
//! |---|---|---|
//! | morale | -0.15..=+0.15 | nothing between [`MORALE_CALM_LOW`] and [`MORALE_CALM_HIGH`]; -0.15 at 15 or less, +0.15 at 100 |
//! | cohesion (the whole side alike) | -0.45..=0 | unsettled arrivals in the eleven |
//! | the words heard for this match | -0.70..=+0.35 | how he took the latest talk (before, or at half time) |
//!
//! Morale and cohesion were set by the DYNAMICS27 study. A larger morale part, or a bonus for a
//! settled eleven, fed results back into themselves: three seasons showed more goals and a wider
//! table, and at 0.25 ten seasons showed morale sinking (a weaker mind loses, losing lowers
//! morale); see `docs/validation/squad-dynamics-and-match-psychology.md`.
//!
//! The sum is held to -1..=+1. Manager trust is deliberately not here: it already shapes how
//! words are taken, and counting it again would be counting it twice.

use domain::interactions::ReactionBand;

/// Morale between these two is ordinary and moves nothing.
pub const MORALE_CALM_LOW: u8 = 45;
pub const MORALE_CALM_HIGH: u8 = 80;
/// At this morale or less the morale part is at its lowest.
const MORALE_LOWEST: f32 = 15.0;
/// The most the morale part moves a mindset.
const MORALE_WEIGHT: f32 = 0.15;
/// What a talk taken well, or badly, is worth for the match it was given for. Words are received
/// well about twice as often as badly, so a bad reception weighs twice a good one: picking words
/// at random is worth nothing on average (DYNAMICS27 study 3), and only fitting words help.
const TALK_GOOD: f32 = 0.35;
const TALK_BAD: f32 = 0.70;
/// What each unsettled arrival beyond the first takes from a side, and the most they take.
const UNSETTLED_EACH: f32 = 0.15;
const UNSETTLED_MOST: f32 = 0.45;
/// -0.15..=+0.15.
pub fn morale_part(morale: u8) -> f32 {
    let morale = f32::from(morale.min(100));
    let (low, high) = (f32::from(MORALE_CALM_LOW), f32::from(MORALE_CALM_HIGH));
    let share = if morale < low {
        -((low - morale) / (low - MORALE_LOWEST)).min(1.0)
    } else if morale > high {
        ((morale - high) / (100.0 - high)).min(1.0)
    } else {
        0.0
    };
    share * MORALE_WEIGHT
}

/// The side's part, from how many of its starters are unsettled arrivals (a welcomed one counts
/// half): a cost of turnover, never a bonus.
pub fn cohesion_part(unsettled: f32) -> f32 {
    -((unsettled - 1.0).max(0.0) * UNSETTLED_EACH).min(UNSETTLED_MOST)
}

/// The part of the latest words heard for this match; nothing without any.
pub fn talk_part(heard: Option<ReactionBand>) -> f32 {
    match heard {
        Some(ReactionBand::Positive) => TALK_GOOD,
        Some(ReactionBand::Negative) => -TALK_BAD,
        Some(ReactionBand::Neutral) | None => 0.0,
    }
}

/// The mindset of the three parts.
pub fn mindset(morale: f32, cohesion: f32, talk: f32) -> i8 {
    ((morale + cohesion + talk).clamp(-1.0, 1.0) * 100.0).round() as i8
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Given ordinary morale, one arrival or none and no words
    /// Then the mindset is exactly neutral.
    #[test]
    fn an_ordinary_player_is_neutral() {
        for morale in MORALE_CALM_LOW..=MORALE_CALM_HIGH {
            assert_eq!(
                mindset(morale_part(morale), cohesion_part(0.0), talk_part(None)),
                0,
                "morale {morale}"
            );
        }
        assert_eq!(mindset(0.0, cohesion_part(1.0), 0.0), 0);
    }

    /// Given the ends of morale
    /// Then each is worth fifteen hundredths of a mindset, and nothing beyond.
    #[test]
    fn morale_is_bounded_each_way() {
        assert_eq!(morale_part(100), 0.15);
        assert_eq!(morale_part(15), -0.15);
        assert_eq!(morale_part(0), -0.15);
        assert!(morale_part(30) < 0.0 && morale_part(30) > -0.15);
        assert!(morale_part(90) > 0.0 && morale_part(90) < 0.15);
    }

    /// Given the edges of the calm band and a point on each slope
    /// Then the band is exactly neutral, the first morale outside it is not, and the slopes are
    /// linear to the extremes (45 to 15 below, 80 to 100 above).
    #[test]
    fn the_calm_band_has_its_edges_where_documented() {
        let near = |a: f32, b: f32| (a - b).abs() < 1e-6;
        assert_eq!(morale_part(45), 0.0);
        assert!(morale_part(44) < 0.0);
        assert_eq!(morale_part(80), 0.0);
        assert!(morale_part(81) > 0.0);
        assert!(
            near(morale_part(30), -0.075),
            "halfway down is half the weight"
        );
        assert!(
            near(morale_part(25), -0.10),
            "a third of the way from the floor"
        );
        assert!(
            near(morale_part(90), 0.075),
            "halfway up is half the weight"
        );
    }

    /// Given a side of many new faces
    /// Then it loses up to the cap, and a settled side gains nothing.
    #[test]
    fn cohesion_only_costs_and_is_bounded() {
        assert_eq!(cohesion_part(0.0), 0.0);
        assert!((cohesion_part(3.0) + 0.30).abs() < 1e-6);
        assert!((cohesion_part(11.0) + 0.45).abs() < 1e-6);
    }

    /// Given every extreme at once
    /// Then the parts add and are held to the range.
    #[test]
    fn the_sum_is_held_to_the_range() {
        let up = mindset(
            morale_part(100),
            0.0,
            talk_part(Some(ReactionBand::Positive)),
        );
        let down = mindset(
            morale_part(0),
            cohesion_part(11.0),
            talk_part(Some(ReactionBand::Negative)),
        );
        assert_eq!((up, down), (50, -100));
    }
}
