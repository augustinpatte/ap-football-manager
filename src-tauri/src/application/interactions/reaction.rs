//! How a player takes what the manager says.
//!
//! The response rules are the team talk's own (personality, trust, unresolved grievances, recent
//! treatment); this module adds the three things a team talk never had: the words can *suit the
//! moment or not* (a fit), the figures are on a modest scale, and everything the manager has said
//! or been asked lately weighs on the next occasion, so stacking one interaction on another is not
//! a way to farm mood.
//!
//! The scale, fixed before any evaluation of it:
//!
//! | how it went | morale points | how often |
//! |---|---|---|
//! | a good reception | +1 to +3 | the common good case |
//! | an exceptional one | up to +5 | a strong-positive roll on well-suited words |
//! | unmoved | 0 | always possible, whatever was said |
//! | a poor reception | -1 to -3 | the common bad case |
//! | an exceptional one | down to -5 | a strong-negative roll on misjudged words |
//!
//! Every figure is then scaled again by [`stacking_percent`] and held under what the player's
//! unresolved grievance allows: words do not cure unpaid wages or a lack of minutes.

use domain::interactions::ReactionBand;
use domain::player::Player;
use ofm_core::player_events::{pick_response_band, ResponseOutcomeBand};
use rand::RngExt;

use super::catalog::{Fit, Stance};
use crate::application::team_talk::{
    build_team_talk_weights, cap_team_talk_delta, reduce_by_recent_team_talk, team_talk_action_key,
    team_talk_delta_for_band, team_talk_weight_total, update_recent_team_talk,
};

/// The share of the team talk's own figures a talk moves a player by.
pub(super) const TALK_SCALE_PERCENT: i32 = 60;
/// The most a press conference moves one player in all, whatever he was asked.
pub(super) const PRESS_PLAYER_LIMIT: i16 = 4;
/// Lowest and highest morale a talk can leave a player with.
const MORALE_FLOOR: i16 = 10;
const MORALE_CEILING: i16 = 100;

/// What the squad has already been through lately, as the share of an interaction's effect that
/// is left for the next one.
pub(super) fn stacking_percent(held_lately: usize) -> i32 {
    match held_lately {
        0 => 100,
        1 => 75,
        2 => 50,
        _ => 25,
    }
}

/// `value * percent / 100`, rounded away from zero so that a small figure is not scaled to
/// nothing by a fair share.
fn scale(value: i16, percent: i32) -> i16 {
    let scaled = i32::from(value) * percent;
    let rounded = if scaled >= 0 {
        (scaled + 50) / 100
    } else {
        (scaled - 50) / 100
    };
    rounded as i16
}

fn move_morale(player: &mut Player, delta: i16) -> i16 {
    let before = i16::from(player.morale);
    let after = (before + delta).clamp(MORALE_FLOOR, MORALE_CEILING);
    player.morale = after as u8;
    after - before
}

fn move_trust(player: &mut Player, delta: i16) {
    let trust = i16::from(player.morale_core.manager_trust);
    player.morale_core.manager_trust = (trust + delta).clamp(0, 100) as u8;
}

fn band_of(delta: i16) -> ReactionBand {
    match delta {
        d if d > 0 => ReactionBand::Positive,
        0 => ReactionBand::Neutral,
        _ => ReactionBand::Negative,
    }
}

/// One player hears a talk. Returns how he took it.
pub(super) fn hear_talk(
    player: &mut Player,
    tone: &str,
    mood: &str,
    fit: Fit,
    stack_percent: i32,
    rng: &mut impl rand::Rng,
) -> ReactionBand {
    let mut weights = build_team_talk_weights(player, tone, mood);
    match fit {
        Fit::Apt => {
            weights.strong_positive += 1;
            weights.mild_positive += 2;
            // Never impossible to take badly: a player who distrusts the manager does.
            weights.mild_negative = weights.mild_negative.saturating_sub(1).max(1);
            weights.strong_negative = 0;
        }
        Fit::Misjudged => {
            weights.mild_negative += 2;
            weights.strong_negative += 1;
            // Never impossible to take well: a loyal player gives the manager the benefit.
            weights.mild_positive = weights.mild_positive.saturating_sub(1).max(1);
            weights.strong_positive = 0;
        }
        Fit::Plain => {}
    }
    if team_talk_weight_total(&weights) == 0 {
        weights.neutral = 1;
    }
    let roll = rng.random_range(0..team_talk_weight_total(&weights));
    let band = pick_response_band(&weights, roll);

    let action_key = team_talk_action_key(tone, mood);
    let base = if band == ResponseOutcomeBand::Neutral {
        0
    } else {
        scale(team_talk_delta_for_band(tone, band), TALK_SCALE_PERCENT)
    };
    let stacked = scale(base, stack_percent);
    let delta = cap_team_talk_delta(
        reduce_by_recent_team_talk(stacked, player, &action_key),
        player,
    );
    let moved = move_morale(player, delta);
    update_recent_team_talk(player, &action_key);
    match band {
        ResponseOutcomeBand::StrongPositive if moved > 0 => move_trust(player, 1),
        ResponseOutcomeBand::StrongNegative if moved < 0 => move_trust(player, -2),
        _ => {}
    }
    band_of(moved)
}

/// How a squad member takes the stance of a press answer. The same words land differently on a
/// leader, on a player who does not trust the manager, on one who cannot carry expectation.
fn press_base(player: &Player, stance: Stance) -> i16 {
    let composure = i16::from(player.attributes.composure);
    let leadership = i16::from(player.attributes.leadership);
    let trust = i16::from(player.morale_core.manager_trust);
    match stance {
        Stance::Measured => 1,
        Stance::Candid => 1,
        Stance::Confident => match (composure, leadership) {
            (c, _) if c < 45 => -1,
            (_, l) if l >= 60 => 3,
            _ => 2,
        },
        Stance::Defiant => match (leadership, trust) {
            (l, _) if l >= 60 => 1,
            (_, t) if t < 35 => -1,
            _ => 0,
        },
        Stance::Closed => {
            if trust >= 70 {
                0
            } else {
                -1
            }
        }
        Stance::Praising | Stance::Demanding | Stance::Deflecting => 0,
    }
}

/// What one answer does to one squad member, before the totals are held and scaled.
pub(super) fn press_answer_delta(player: &Player, stance: Stance) -> i16 {
    press_base(player, stance)
}

/// What an answer about a named player does to him, given how he played (a mark out of ten).
pub(super) fn named_player_delta(
    player: &Player,
    stance: Stance,
    rating: Option<f32>,
) -> (i16, i16) {
    let leadership = i16::from(player.attributes.leadership);
    let mark = rating.unwrap_or(6.5);
    match stance {
        Stance::Praising if mark >= 6.8 => (4, 1),
        Stance::Praising => (2, 1),
        Stance::Demanding if mark >= 7.0 => (-4, -2),
        Stance::Demanding if mark < 6.0 && leadership >= 55 => (1, 0),
        Stance::Demanding if mark < 6.0 => (-2, -1),
        Stance::Demanding => (-1, 0),
        Stance::Deflecting if mark >= 7.0 => (-1, 0),
        _ => (0, 0),
    }
}

/// Applies a press conference's total to a player: held, scaled, and bounded.
pub(super) fn hear_press(player: &mut Player, total: i16, stack_percent: i32) -> ReactionBand {
    let held = total.clamp(-PRESS_PLAYER_LIMIT, PRESS_PLAYER_LIMIT);
    let delta = cap_team_talk_delta(scale(held, stack_percent), player);
    band_of(move_morale(player, delta))
}

/// Applies the figures an answer about a named player gives him.
pub(super) fn hear_named(player: &mut Player, morale: i16, trust: i16, stack_percent: i32) {
    let delta = cap_team_talk_delta(scale(morale, stack_percent), player);
    move_morale(player, delta);
    move_trust(player, trust);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A fair share of a small figure does not round it to nothing, and never changes its sign.
    #[test]
    fn scaling_keeps_a_small_figure_and_its_sign() {
        assert_eq!(scale(1, 75), 1);
        assert_eq!(scale(-1, 75), -1);
        assert_eq!(scale(5, 25), 1);
        assert_eq!(scale(-5, 25), -1);
        assert_eq!(scale(0, 25), 0);
        assert_eq!(scale(9, 60), 5);
    }

    /// The more the squad has been through lately, the less the next occasion moves it.
    #[test]
    fn stacking_only_ever_reduces() {
        let shares: Vec<i32> = (0..5).map(stacking_percent).collect();
        assert_eq!(shares, vec![100, 75, 50, 25, 25]);
    }
}
