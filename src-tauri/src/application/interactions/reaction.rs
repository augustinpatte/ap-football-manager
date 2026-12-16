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

/// How the dressing room's leaders took it, on balance: the others lean a little the same way.
/// One pass only: the leaders hear it first and nobody's lean reaches them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) enum Lean {
    #[default]
    None,
    With,
    Against,
}

impl Lean {
    /// The balance of the leaders' reactions.
    pub(super) fn of(leaders: &[ReactionBand]) -> Self {
        let balance: i32 = leaders
            .iter()
            .map(|band| match band {
                ReactionBand::Positive => 1,
                ReactionBand::Neutral => 0,
                ReactionBand::Negative => -1,
            })
            .sum();
        match balance {
            0 => Self::None,
            1.. => Self::With,
            _ => Self::Against,
        }
    }
}

/// One player hears a talk. Returns how he took it.
pub(super) fn hear_talk(
    player: &mut Player,
    tone: &str,
    mood: &str,
    fit: Fit,
    lean: Lean,
    stack_percent: i32,
    rng: &mut impl rand::Rng,
) -> ReactionBand {
    let mut weights = build_team_talk_weights(player, tone, mood);
    match lean {
        Lean::With => weights.mild_positive += 1,
        Lean::Against => weights.mild_negative += 1,
        Lean::None => {}
    }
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

/// What one answer does to one squad member, before the totals are held and scaled: how he takes
/// the stance of the answer. The same words land differently on a
/// leader, on a player who does not trust the manager, on one who cannot carry expectation.
pub(super) fn press_answer_delta(player: &Player, stance: Stance) -> i16 {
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

#[cfg(test)]
mod lean_tests {
    use super::*;
    use domain::player::{PlayerAttributes, Position};
    use rand::rngs::StdRng;
    use rand::SeedableRng;

    fn player() -> Player {
        let mut p = Player::new(
            "p".into(),
            "p".into(),
            "p".into(),
            "1996-01-01".into(),
            "England".into(),
            Position::CentralMidfielder,
            PlayerAttributes {
                pace: 60,
                stamina: 60,
                strength: 60,
                agility: 60,
                passing: 60,
                shooting: 60,
                tackling: 60,
                dribbling: 60,
                defending: 60,
                positioning: 60,
                vision: 60,
                decisions: 60,
                composure: 60,
                aggression: 50,
                teamwork: 60,
                leadership: 50,
                handling: 20,
                reflexes: 20,
                aerial: 60,
            },
        );
        p.morale = 60;
        p
    }

    /// Good receptions out of 2,000 seeded ones of the same words under `lean`.
    fn good(lean: Lean) -> usize {
        (0..2_000)
            .filter(|&seed| {
                let mut rng = StdRng::seed_from_u64(seed);
                let mut p = player();
                hear_talk(&mut p, "calm", "drawing", Fit::Plain, lean, 100, &mut rng)
                    == ReactionBand::Positive
            })
            .count()
    }

    /// Given leaders who took it well, then badly, then neither
    /// Then the others take it a little better, then worse, than without them.
    #[test]
    fn the_leaders_lean_moves_the_odds_the_same_way_and_only_a_little() {
        let (with, none, against) = (good(Lean::With), good(Lean::None), good(Lean::Against));
        assert!(with > none && none > against, "{with} {none} {against}");
        assert!(with - none < 300, "a lean, not a decision: {with} {none}");
    }

    /// Given the leaders' reactions
    /// Then the lean is their balance.
    #[test]
    fn the_lean_is_the_balance_of_the_leaders() {
        use ReactionBand::{Negative, Neutral, Positive};
        assert_eq!(Lean::of(&[]), Lean::None);
        assert_eq!(Lean::of(&[Positive, Negative, Neutral]), Lean::None);
        assert_eq!(Lean::of(&[Positive, Positive, Negative]), Lean::With);
        assert_eq!(Lean::of(&[Negative, Neutral]), Lean::Against);
    }
}

/// DYNAMICS27 study 3 (see `docs/validation/squad-dynamics-protocol.md`): what a talk is worth to
/// a mindset, by the fit of the words, over real generated squads with their leaders' lean. Not a
/// check: run by hand.
///
/// ```text
/// cargo test --release --lib talk_value_study -- --ignored --nocapture
/// ```
#[cfg(test)]
mod talk_value_study {
    use super::*;
    use crate::application::interactions::catalog::{self, Fit, TopicDef};
    use domain::interactions::InteractionKind;
    use domain::player::SquadRole;
    use ofm_core::dynamics::influence;
    use ofm_core::game::Game;
    use rand::rngs::StdRng;
    use rand::SeedableRng;
    use season_harness::worlds::WorldSpec;
    use std::collections::BTreeMap;

    /// The mean talk part of one club's seniors hearing `option`, its leaders first.
    fn club_value(game: &Game, club: &str, topic: &TopicDef, option: usize, seed: u64) -> f64 {
        let option = &topic.options[option];
        let leaders = influence::leaders(game, club, game.clock.current_date.date_naive());
        let mut squad: Vec<&Player> = game
            .players
            .iter()
            .filter(|p| p.squad_role == SquadRole::Senior && p.team_id.as_deref() == Some(club))
            .collect();
        squad.sort_by_key(|p| !leaders.contains(&p.id));
        let mut rng = StdRng::seed_from_u64(seed);
        let (mut total, mut heard, mut lean) = (0.0, Vec::new(), Lean::None);
        for player in &squad {
            let leading = leaders.contains(&player.id);
            if !leading {
                lean = Lean::of(&heard);
            }
            let mut p = (*player).clone();
            let band = hear_talk(
                &mut p,
                option.tone,
                topic.mood,
                option.fit,
                lean,
                100,
                &mut rng,
            );
            if leading {
                heard.push(band);
            }
            total += f64::from(ofm_core::dynamics::mindset::talk_part(Some(band)));
        }
        total / squad.len().max(1) as f64
    }

    #[test]
    #[ignore = "a measurement, not a check"]
    fn talk_value_by_fit() {
        let mut by_fit: BTreeMap<&str, Vec<f64>> = BTreeMap::new();
        for world in 1..=4u64 {
            let game = WorldSpec::gate(world).build().expect("a world");
            let clubs: Vec<String> = game.teams.iter().take(40).map(|t| t.id.clone()).collect();
            for kind in [InteractionKind::PreMatchTalk, InteractionKind::HalfTimeTalk] {
                for topic in catalog::topics(kind) {
                    let mut random = 0.0;
                    for (choice, option) in topic.options.iter().enumerate() {
                        let fit = match option.fit {
                            Fit::Apt => "apt",
                            Fit::Plain => "plain",
                            Fit::Misjudged => "misjudged",
                        };
                        let mean = clubs
                            .iter()
                            .enumerate()
                            .map(|(i, club)| {
                                club_value(&game, club, topic, choice, world * 1_000_003 + i as u64)
                            })
                            .sum::<f64>()
                            / clubs.len() as f64;
                        by_fit.entry(fit).or_default().push(mean);
                        random += mean;
                    }
                    by_fit
                        .entry("random")
                        .or_default()
                        .push(random / topic.options.len() as f64);
                }
            }
        }
        for (fit, means) in by_fit {
            let mean = means.iter().sum::<f64>() / means.len() as f64;
            let low = means.iter().copied().fold(f64::MAX, f64::min);
            let high = means.iter().copied().fold(f64::MIN, f64::max);
            println!(
                "{fit:10} mean {mean:+.3} range [{low:+.3}, {high:+.3}] over {} cases",
                means.len()
            );
        }
    }
}
