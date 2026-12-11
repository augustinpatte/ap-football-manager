//! What the club's youth staff can tell the manager about an academy player's ceiling.
//!
//! A player's `potential` is the development model's ceiling: the simulation reads it and the save
//! keeps it, and it stays exact. The *manager* is not told it. His youth department assesses each
//! youngster and hands over an **estimate** of it, and an estimate can be wrong: the plausible range
//! is an 80 % interval around a noisy reading (the same model as a scout's, `scouting_observation`),
//! so the true ceiling is outside it about one time in five. The youth staff see their own players
//! every day, so their error is smaller than an outside scout's, and a better department is wrong
//! by less: the three tiers (weak, average, strong) read to about 8, 5 and 3 points.
//!
//! The assessment is a pure function of the player, the club, the department's *tier* and the
//! season. There is no stored state, so it reads the same on every render, after every save and
//! reload and from every screen, and it is not redrawn when his rating moves. What it does not do
//! is give the manager a way to solve for the ceiling: the reading's error is drawn once per tier
//! and season, and the error is the same size whatever the department's exact rating inside its
//! tier, so changing staff and reading again brings a new, independent reading, never the same one
//! at a different size. His own *current* ability is not assessed: an academy player is the
//! club's own, and the manager reads his own players exactly (`rating_view`).

use crate::game::Game;
use crate::rating_view::RatingView;
use crate::scouting_dossier::{Confidence, Range};
use crate::scouting_observation::{Combined, MIN_WIDTH, Z_PLAUSIBLE, age_factor, interval, normal};
use crate::staff_system::profile::{StaffProfile, team_staff};
use domain::player::Player;
use domain::staff::StaffPost;
use domain::team::TrainingFocus;
use serde::Serialize;

/// A department rated this well or better is strong.
const STRONG_DEPARTMENT_MIN_RATING: f64 = 70.0;
/// A department rated this well or better, but not strong, is average. An average (50) department
/// sits exactly here; an empty one is rated worse (`VACANT_RATING`).
const AVERAGE_DEPARTMENT_MIN_RATING: f64 = 50.0;

/// What a department's reading is wrong by, in rating points (one standard deviation), per tier.
const STRONG_SIGMA: f64 = 3.0;
const AVERAGE_SIGMA: f64 = 5.0;
const WEAK_SIGMA: f64 = 8.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Tier {
    Weak,
    Average,
    Strong,
}

impl Tier {
    fn of(youth_rating: f64) -> Self {
        if youth_rating >= STRONG_DEPARTMENT_MIN_RATING {
            Self::Strong
        } else if youth_rating >= AVERAGE_DEPARTMENT_MIN_RATING {
            Self::Average
        } else {
            Self::Weak
        }
    }

    fn sigma(self) -> f64 {
        match self {
            Self::Strong => STRONG_SIGMA,
            Self::Average => AVERAGE_SIGMA,
            Self::Weak => WEAK_SIGMA,
        }
    }

    fn confidence(self) -> Confidence {
        match self {
            Self::Strong => Confidence::High,
            Self::Average => Confidence::Moderate,
            Self::Weak => Confidence::Low,
        }
    }

    fn name(self) -> &'static str {
        match self {
            Self::Strong => "strong",
            Self::Average => "average",
            Self::Weak => "weak",
        }
    }

    /// The width, in points, of the range the department reads a ceiling to.
    fn band_width(self) -> u8 {
        (2.0 * Z_PLAUSIBLE * self.sigma()).round() as u8
    }
}

/// What the club's youth department is, in the terms the screen explains it: how well it reads a
/// ceiling, and how much it speeds the academy up.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct YouthCoaching {
    /// The department's rating, 0 to 100 (an empty department is rated below any hire).
    pub rating: u8,
    pub has_staff: bool,
    /// How far the manager can trust an assessment.
    pub confidence: Confidence,
    /// The width, in rating points, of the band the department reads a ceiling to.
    pub band_width: u8,
    /// The extra progression, in percent, that the academy's players (21 and under) get from the
    /// youth coaches; the training model's own figure, 0 with nobody in the seat.
    pub progression_bonus_pct: u8,
}

/// What an assessment is a function of, besides the player's two ratings.
pub(crate) struct Reading<'a> {
    pub team_id: &'a str,
    pub player_id: &'a str,
    pub epoch: &'a str,
    pub tier: Tier,
    pub age: i32,
}

/// The academy's reading of a ceiling, as a pure function: the one the game runs and the
/// calibration measures. Drawn once per player, club, tier and season: nothing in it moves with his
/// rating or with the department's exact rating, so there is no second reading to solve against.
pub(crate) fn assess_ceiling(reading: &Reading<'_>, ovr: u8, potential: u8) -> Range {
    let sigma = reading.tier.sigma() * age_factor(reading.age);
    let latent = f64::from(potential.max(ovr));
    let error = normal(&format!(
        "academy-reading/{}/{}/{}/{}",
        reading.team_id,
        reading.player_id,
        reading.tier.name(),
        reading.epoch
    )) * sigma;
    let centre = (latent + error).clamp(1.0, 99.0);
    let range = interval(&Combined {
        centre,
        sigma,
        disagree: false,
    });
    // A ceiling cannot be under what he already is. Lifting the low end to his ability must not
    // collapse the range onto a point, which would read as a number and, for a player at his
    // ceiling, would be exactly the true one: the model's minimum width holds here as everywhere,
    // except at the top of the scale, where there is no room above.
    let low = range.low.max(ovr.min(99));
    let high = range
        .high
        .max(low.saturating_add(MIN_WIDTH as u8))
        .min(99)
        .max(low);
    Range { low, high }
}

/// The assessment of the club's academy players, found once for a list: the department's rating
/// is read from the staff a single time.
pub(crate) struct AcademyLens<'a> {
    game: &'a Game,
    team_id: String,
    youth_rating: f64,
    tier: Tier,
    /// The season the readings belong to: a new season is a new reading.
    epoch: String,
}

impl<'a> AcademyLens<'a> {
    /// `None` when the manager has no club.
    pub(crate) fn of(game: &'a Game) -> Option<Self> {
        let team_id = game.manager.team_id.clone()?;
        let youth_rating = StaffProfile::of(game, &team_id).youth;
        let epoch = game
            .season_context
            .season_start
            .clone()
            .unwrap_or_else(|| game.clock.current_date.format("%Y").to_string());
        Some(Self {
            game,
            team_id,
            youth_rating,
            tier: Tier::of(youth_rating),
            epoch,
        })
    }

    /// The range his department reads for the player's ceiling (an estimate, which can miss);
    /// `None` for a player who is not the club's own (a stranger's ceiling is scouting's to
    /// estimate, not the academy's).
    pub(crate) fn ceiling_range_of(&self, player: &Player) -> Option<Range> {
        let own = player.team_id.as_deref() == Some(self.team_id.as_str())
            || player.contract_club_id() == Some(self.team_id.as_str());
        own.then(|| self.read_ceiling(player))
    }

    fn read_ceiling(&self, player: &Player) -> Range {
        let age = domain::age::age_on_or_unknown(
            self.game.clock.current_date.date_naive(),
            &player.date_of_birth,
        );
        assess_ceiling(
            &Reading {
                team_id: &self.team_id,
                player_id: &player.id,
                epoch: &self.epoch,
                tier: self.tier,
                age,
            },
            player.ovr,
            player.potential,
        )
    }

    /// The ceiling as the screens read it, in the shape the rating projection uses for an estimate.
    pub(crate) fn ceiling_of(&self, player: &Player) -> Option<RatingView> {
        let range = self.ceiling_range_of(player)?;
        Some(RatingView::Estimate {
            low: range.low,
            high: range.high,
            confidence: self.tier.confidence(),
            // Youth staff watch the academy every day: an assessment is never an old report.
            current: true,
            scouted_on: self.game.clock.current_date.date_naive().to_string(),
        })
    }

    /// The player as the manager's screens may reason about him: his true rating, and for ceiling
    /// the middle of the band. Everything the academy review decides, it decides on this copy, so
    /// no verdict, reason or ordering can depend on a figure the manager was not given.
    pub(crate) fn believed(&self, player: &Player) -> Player {
        let mut believed = player.clone();
        // Fails closed: a player who is not the club's has no assessment, so the copy carries no
        // ceiling beyond his rating rather than the figure the model holds.
        believed.potential = self
            .ceiling_range_of(player)
            .map_or(player.ovr, |range| range.mid());
        believed
    }

    pub(crate) fn coaching(&self) -> YouthCoaching {
        let staff = team_staff(self.game, &self.team_id);
        let youth_mult =
            crate::training::compute_coaching_bonus(&staff, &TrainingFocus::Technical).youth_mult;
        YouthCoaching {
            rating: self.youth_rating.round().clamp(0.0, 100.0) as u8,
            has_staff: staff
                .iter()
                .any(|s| matches!(s.post(), StaffPost::YouthCoach | StaffPost::HeadOfYouth)),
            confidence: self.tier.confidence(),
            band_width: self.tier.band_width(),
            progression_bonus_pct: ((youth_mult - 1.0) * 100.0).round().clamp(0.0, 100.0) as u8,
        }
    }
}

#[cfg(test)]
mod tests;
