//! What a side does once it has beaten its man in the attacking third: round the outside and a
//! cross, or inside, through the middle of the block.
//!
//! One statement of the rule for both five-zone paths (`engine::resolution`, one shot, and
//! `live_match::zone_resolution`, minute by minute), so a match watched and a match simulated price
//! the same choice the same way.
//!
//! The two routes meet different resistance. A cross is won in the air, by the ball the crosser puts
//! in and the man who attacks it, against markers' heading and positioning. The ball inside is won on
//! the ground, by the carrier's feet and eye, against the markers' positioning and tackling. The
//! block's shape decides which of the two it is set up to stop: a compact block leaves the flanks and
//! crowds the middle, a stretched one covers the flanks and leaves gaps between its men. Pitch width
//! is only how often a side takes each route. It buys nothing by itself: its worth is the worth of the
//! route it favours, with these players against that block.
//!
//! What a lost ball costs differs too. Going round the outside commits the wide men past the ball,
//! so a cleared cross is broken on more often than a ball lost in front of the block.

use rand::{Rng, RngExt};

use crate::shared::PlayerSnap;
use crate::types::{DefensiveShape, PlayerRole, Side, TacticsConfig, TacticsPitchWidth, Zone};

/// How much better the man running onto a cross stands than the one turning to defend it.
const ATTACKING_THE_CROSS: f64 = 1.60;
/// How much better the man carrying the ball inside stands than the block he has already broken into.
const CARRYING_INSIDE: f64 = 4.8;
/// How often the side that clears a cross breaks straight into the other half's last third.
const BREAK_FROM_A_CROSS: f64 = 0.65;
/// The same for a ball lost inside, in front of the block.
const BREAK_FROM_INSIDE: f64 = 0.35;

/// The way a side goes after beating its man.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Route {
    Cross,
    Inside,
}

/// Chance that `carrier` goes round the outside: the side's width, leaned on by what he is asked to
/// do on the flank. `role_weight` is the match's price on roles
/// ([`crate::types::MatchConfig::role_support_weight`]): at 0 a role changes nothing here either.
fn cross_probability(tactics: &TacticsConfig, carrier: PlayerRole, role_weight: f64) -> f64 {
    let width = match tactics.width {
        TacticsPitchWidth::Wide => 0.85,
        TacticsPitchWidth::Normal => 0.60,
        TacticsPitchWidth::Narrow => 0.33,
    };
    let lean = match carrier {
        PlayerRole::WideForward => 0.08,
        PlayerRole::InsideForward | PlayerRole::InvertedWinger => -0.08,
        _ => 0.0,
    };
    (width + lean * role_weight).clamp(0.0, 1.0)
}

/// The route `carrier` takes.
pub(crate) fn choose_route<R: Rng>(
    tactics: &TacticsConfig,
    carrier: &PlayerSnap,
    role_weight: f64,
    rng: &mut R,
) -> Route {
    if rng.random_range(0.0..1.0f64) < cross_probability(tactics, carrier.role, role_weight) {
        Route::Cross
    } else {
        Route::Inside
    }
}

/// How well a block of this shape covers a ball from the flank.
fn flank_cover(shape: DefensiveShape) -> f64 {
    match shape {
        DefensiveShape::Compact => 0.80,
        DefensiveShape::Normal => 1.0,
        DefensiveShape::Stretched => 1.30,
    }
}

/// How well a block of this shape covers its own middle.
fn middle_cover(shape: DefensiveShape) -> f64 {
    match shape {
        DefensiveShape::Compact => 2.10,
        DefensiveShape::Normal => 1.0,
        DefensiveShape::Stretched => 0.28,
    }
}

fn mean(values: &[u8]) -> f64 {
    values.iter().map(|v| f64::from(*v)).sum::<f64>() / values.len() as f64
}

fn chance(attack: f64, defence: f64) -> f64 {
    attack / (attack + defence).max(f64::MIN_POSITIVE)
}

/// Chance that `target` gets his head to `crosser`'s ball before `marker` does.
pub(crate) fn cross_is_won(
    crosser: &PlayerSnap,
    target: &PlayerSnap,
    marker: &PlayerSnap,
    shape: DefensiveShape,
) -> f64 {
    let ball = mean(&[crosser.passing, crosser.vision]);
    let attack = 0.65 * f64::from(target.aerial) + 0.35 * ball;
    let defence = 0.65 * f64::from(marker.aerial) + 0.35 * f64::from(marker.positioning);
    chance(attack * ATTACKING_THE_CROSS, defence * flank_cover(shape))
}

/// Chance that `carrier` gets through the middle of the block to the edge of a shot.
pub(crate) fn inside_gets_through(
    carrier: &PlayerSnap,
    marker: &PlayerSnap,
    shape: DefensiveShape,
) -> f64 {
    let attack = mean(&[carrier.dribbling, carrier.vision, carrier.decisions]);
    let defence = mean(&[marker.positioning, marker.tackling, marker.decisions]);
    chance(attack * CARRYING_INSIDE, defence * middle_cover(shape))
}

/// Where the ball is when `att_side` has lost it on `route`: at the feet of a side breaking into its
/// own attacking third, or won and settled in midfield.
pub(crate) fn lost_ball_zone<R: Rng>(route: Route, att_side: Side, rng: &mut R) -> Zone {
    let breaks = match route {
        Route::Cross => BREAK_FROM_A_CROSS,
        Route::Inside => BREAK_FROM_INSIDE,
    };
    if rng.random_range(0.0..1.0f64) < breaks {
        Zone::attacking_third(att_side.opposite())
    } else {
        Zone::Midfield
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::SeedableRng;
    use rand::rngs::StdRng;

    /// A man rated 70 in everything the routes read, shaped by `with`.
    fn man(with: impl FnOnce(&mut PlayerSnap)) -> PlayerSnap {
        let mut snap = PlayerSnap {
            aerial: 70,
            passing: 70,
            vision: 70,
            dribbling: 70,
            decisions: 70,
            positioning: 70,
            tackling: 70,
            ..PlayerSnap::nobody()
        };
        with(&mut snap);
        snap
    }

    fn width(width: TacticsPitchWidth) -> TacticsConfig {
        TacticsConfig {
            width,
            ..TacticsConfig::default()
        }
    }

    /// Given a wide, a default and a narrow side,
    /// when the same man beats his marker,
    /// then the wider the side the more often he crosses, and each still uses both routes.
    #[test]
    fn width_sets_how_often_the_ball_goes_round_the_outside() {
        let chance = |w| cross_probability(&width(w), PlayerRole::Standard, 1.0);
        let (wide, normal, narrow) = (
            chance(TacticsPitchWidth::Wide),
            chance(TacticsPitchWidth::Normal),
            chance(TacticsPitchWidth::Narrow),
        );
        assert!(wide > normal && normal > narrow, "{wide} {normal} {narrow}");
        for role in [PlayerRole::WideForward, PlayerRole::InsideForward] {
            for w in [TacticsPitchWidth::Wide, TacticsPitchWidth::Narrow] {
                let p = cross_probability(&width(w), role, 1.0);
                assert!(p > 0.0 && p < 1.0, "{role:?}: {p}");
            }
        }
    }

    /// Given a wide forward and an inside forward in the same side,
    /// when each beats his marker,
    /// then the wide forward crosses more and the inside forward cuts in more.
    #[test]
    fn a_wide_role_decides_the_route_of_the_man_who_has_it() {
        let normal = TacticsConfig::default();
        let standard = cross_probability(&normal, PlayerRole::Standard, 1.0);
        assert!(cross_probability(&normal, PlayerRole::WideForward, 1.0) > standard);
        assert!(cross_probability(&normal, PlayerRole::InsideForward, 1.0) < standard);
        assert!(cross_probability(&normal, PlayerRole::InvertedWinger, 1.0) < standard);
    }

    /// Given level players,
    /// when the block is compact, normal and stretched in turn,
    /// then the flank gets harder as the middle gets easier: no shape stops both.
    #[test]
    fn a_block_that_closes_the_middle_leaves_the_flank() {
        let m = man(|_| {});
        let flank = |s| cross_is_won(&m, &m, &m, s);
        let middle = |s| inside_gets_through(&m, &m, s);
        assert!(flank(DefensiveShape::Compact) > flank(DefensiveShape::Normal));
        assert!(flank(DefensiveShape::Normal) > flank(DefensiveShape::Stretched));
        assert!(middle(DefensiveShape::Compact) < middle(DefensiveShape::Normal));
        assert!(middle(DefensiveShape::Normal) < middle(DefensiveShape::Stretched));
    }

    /// Given a better crosser, a better header and a better marker in turn,
    /// when the cross comes in,
    /// then each of the three men changes the odds in his own side's favour.
    #[test]
    fn the_crosser_the_target_and_the_marker_all_decide_a_cross() {
        let level = man(|_| {});
        let crosser = man(|p| p.passing = 90);
        let tall = man(|p| p.aerial = 90);
        let shape = DefensiveShape::Normal;
        let base = cross_is_won(&level, &level, &level, shape);
        assert!(cross_is_won(&crosser, &level, &level, shape) > base);
        assert!(cross_is_won(&level, &tall, &level, shape) > base);
        assert!(cross_is_won(&level, &level, &tall, shape) < base);
    }

    /// Given a better dribbler and a better reader of the game at the back,
    /// when the ball goes inside,
    /// then the first helps the attack, the second the block, and heading matters to neither.
    #[test]
    fn the_ball_inside_is_won_on_the_ground() {
        let level = man(|_| {});
        let dribbler = man(|p| p.dribbling = 90);
        let reader = man(|p| p.positioning = 90);
        let tall = man(|p| p.aerial = 95);
        let shape = DefensiveShape::Normal;
        let base = inside_gets_through(&level, &level, shape);
        assert!(inside_gets_through(&dribbler, &level, shape) > base);
        assert!(inside_gets_through(&level, &reader, shape) < base);
        assert_eq!(inside_gets_through(&tall, &tall, shape), base);
    }

    /// Given many balls lost on each route,
    /// when the other side wins them,
    /// then a cleared cross is broken on more often, and the rest settle in midfield.
    #[test]
    fn a_lost_cross_costs_more_than_a_ball_lost_inside() {
        let breaks = |route| {
            let mut rng = StdRng::seed_from_u64(7);
            (0..2_000)
                .filter(|_| {
                    let zone = lost_ball_zone(route, Side::Home, &mut rng);
                    let broke = zone == Zone::attacking_third(Side::Away);
                    assert!(broke || zone == Zone::Midfield, "{zone:?}");
                    broke
                })
                .count()
        };
        let (cross, inside) = (breaks(Route::Cross), breaks(Route::Inside));
        assert!(cross > inside + 300, "{cross} {inside}");
        assert!(inside > 0);
    }

    /// Given players with nothing in the attributes a route reads,
    /// when the odds are worked out,
    /// then they are still a probability.
    #[test]
    fn a_man_with_no_attributes_still_gives_a_probability() {
        let nobody = PlayerSnap::nobody();
        let shape = DefensiveShape::Compact;
        for p in [
            cross_is_won(&nobody, &nobody, &nobody, shape),
            inside_gets_through(&nobody, &nobody, shape),
        ] {
            assert!((0.0..=1.0).contains(&p), "{p}");
        }
    }
}
