//! How a scout's reading of a player comes about, and how readings are put together.
//!
//! The model is deliberately small. A player has a *latent* ability and a latent ceiling (the
//! simulation's own numbers, never shown). A scout reads one of them as
//!
//! ```text
//! reading = latent + persistent bias (this scout, this player) + noise (this report)
//! ```
//!
//! with the two errors independent, normal, and sharing the scout's total standard deviation
//! `sigma` in equal parts. `sigma` falls with the scout's judging skill and, for a ceiling, rises
//! for a young player, whose future is not yet written. The displayed range is the 80 % plausible
//! interval around the combined reading, so **it misses the truth about one time in five**, by
//! design: that is what an estimate is.
//!
//! * The bias is a function of the scout and the player only, so a scout who sees a player twice
//!   is wrong the same way twice, and a second report from him narrows only the part of his error
//!   that was noise. A report from a different scout brings a bias of its own and narrows more.
//! * Readings are combined by inverse variance after grouping by scout. They are never
//!   intersected (intersecting two honest intervals that disagree gives a falsely precise answer
//!   or none at all) and nothing is recentred on the truth.
//! * Every draw comes from a key naming the scout, the player and the report, in a namespace of its
//!   own, so a reload or a replayed day reads the same and no other random stream is disturbed.
//!
//! The constants below were fixed before any evaluation; the evaluation did not choose them.

use serde::{Deserialize, Serialize};

use crate::scouting_dossier::Range;

/// The share of the plausible interval: a 80 % central interval of a normal.
pub const Z_PLAUSIBLE: f64 = 1.2816;
/// The share of a scout's error variance that stays the same from one report on a player to the
/// next (the rest is new each report).
pub const BIAS_SHARE: f64 = 0.5;
/// The narrowest range shown, in points from its low to its high end.
pub const MIN_WIDTH: f64 = 2.0;
/// Observations kept per player: the latest.
pub const OBSERVATIONS_KEPT: usize = 8;
/// Readings more than this many days older than the newest of a player do not narrow the range.
/// A young player's ability moves by several points within a season, so a reading from months ago
/// describes a player who is gone; combining it as if it were fresh narrows the range around a
/// number that is no longer his. The old readings are kept and shown as reports, they are only not
/// counted as fresh evidence. Chosen before the final evaluation from the model's own timescale
/// (monthly development steps, a season of about ten months), not fitted to it.
pub const FRESH_DAYS: i64 = 120;
/// Past this (Q over its degrees of freedom), observations are said to disagree: the 95 % point of
/// a chi-square with one degree of freedom.
const DISAGREEMENT_RATIO: f64 = 3.84;

/// Which model wrote a report. A report from before this one stays what it was: it is never
/// re-drawn when a save loads.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ObservationModel {
    /// The range always held the truth; its centre was shifted by a bounded amount.
    #[default]
    Legacy,
    /// This module.
    Noisy,
}

/// One scout's reading on one day: the readings themselves, not a range, so that a later report
/// can be combined with it honestly.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Observation {
    pub scout_id: String,
    pub scouted_on: String,
    pub ability: f32,
    pub ability_sigma: f32,
    pub potential: Option<f32>,
    pub potential_sigma: Option<f32>,
}

/// Standard deviation, in rating points, of a scout of `judging` reading current ability.
pub fn sigma_ability(judging: u8) -> f64 {
    1.0 + 5.0 * f64::from(100 - judging.min(100)) / 100.0
}

/// The same for a ceiling, or `None` for a scout too poor a judge to give one. Harder for a
/// youngster than for a veteran, whose ceiling is mostly his present.
pub fn sigma_potential(judging_potential: u8, age: i32) -> Option<f64> {
    if judging_potential < 30 {
        return None;
    }
    let base = 2.5 + 9.0 * f64::from(100 - judging_potential.min(100)) / 100.0;
    Some(base * age_factor(age))
}

/// A youngster's future is less written than a veteran's: his reading is wider. The academy's
/// assessment of its own players uses the same factor as a scout's reading of a stranger.
pub(crate) fn age_factor(age: i32) -> f64 {
    match age {
        ..=19 => 1.35,
        20..=23 => 1.15,
        _ => 1.0,
    }
}

/// A standard normal draw named by `key` (Box–Muller over the keyed generator).
pub(crate) fn normal(key: &str) -> f64 {
    use rand::RngExt;
    let mut rng = crate::seed::rng_from_key(key);
    let u1: f64 = rng.random_range(f64::EPSILON..1.0);
    let u2: f64 = rng.random();
    (-2.0 * u1.ln()).sqrt() * (2.0 * std::f64::consts::PI * u2).cos()
}

/// What a scout reads for a latent value, on the 1 to 99 scale.
pub fn read(
    latent: u8,
    sigma: f64,
    scout_id: &str,
    player_id: &str,
    quantity: &str,
    report_key: &str,
) -> f64 {
    let bias = normal(&format!("scout-bias/{scout_id}/{player_id}/{quantity}"))
        * sigma
        * BIAS_SHARE.sqrt();
    let noise =
        normal(&format!("scout-noise/{report_key}/{quantity}")) * sigma * (1.0 - BIAS_SHARE).sqrt();
    (f64::from(latent) + bias + noise).clamp(1.0, 99.0)
}

/// The readings of one quantity put together.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Combined {
    pub centre: f64,
    pub sigma: f64,
    /// The scouts' readings differ by more than their own errors allow.
    pub disagree: bool,
}

/// Puts `(scout, reading, sigma)` triples together: readings of one scout share a bias and are
/// averaged into one witness whose variance keeps the bias; witnesses are then weighted by the
/// inverse of their variance.
pub fn combine(readings: &[(&str, f64, f64)]) -> Option<Combined> {
    let mut scouts: Vec<&str> = readings.iter().map(|(s, _, _)| *s).collect();
    scouts.sort_unstable();
    scouts.dedup();
    let witnesses: Vec<(f64, f64)> = scouts
        .iter()
        .map(|scout| {
            let mine: Vec<&(&str, f64, f64)> =
                readings.iter().filter(|(s, _, _)| s == scout).collect();
            let n = mine.len() as f64;
            let mean = mine.iter().map(|(_, v, _)| *v).sum::<f64>() / n;
            let sigma = mine.iter().map(|(_, _, s)| *s).sum::<f64>() / n;
            let variance = sigma * sigma * (BIAS_SHARE + (1.0 - BIAS_SHARE) / n);
            (mean, variance)
        })
        .collect();
    if witnesses.is_empty() {
        return None;
    }
    let weight_sum: f64 = witnesses.iter().map(|(_, v)| 1.0 / v).sum();
    let centre = witnesses.iter().map(|(m, v)| m / v).sum::<f64>() / weight_sum;
    // How much more the witnesses scatter than their own errors allow (chi-square per degree of
    // freedom). Above `DISAGREEMENT_RATIO` they are said to disagree, and the combined error is
    // then scaled by the same factor: readings that cannot all be right are less certain than any
    // of them claims, so the range grows instead of shrinking as witnesses are added.
    let dispersion = if witnesses.len() > 1 {
        witnesses
            .iter()
            .map(|(m, v)| (m - centre).powi(2) / v)
            .sum::<f64>()
            / (witnesses.len() as f64 - 1.0)
    } else {
        0.0
    };
    let disagree = dispersion > DISAGREEMENT_RATIO;
    let widening = if disagree { dispersion.sqrt() } else { 1.0 };
    Some(Combined {
        centre,
        sigma: (1.0 / weight_sum).sqrt() * widening,
        disagree,
    })
}

/// The plausible interval as whole points: exactly the integers the continuous 80 % interval
/// holds, so that a true rating (always a whole number) is inside it with the probability the
/// interval promises and no more. Rounding each end to the nearest point instead would give a
/// narrow range a free half point on each side, and the sharpest scouts would claim 80 % and be
/// right 91 % of the time. A range is never empty: an interval holding fewer than three whole points
/// shows the nearest one and its neighbours.
pub fn interval(combined: &Combined) -> Range {
    let half = Z_PLAUSIBLE * combined.sigma;
    let low = (combined.centre - half).ceil().clamp(1.0, 99.0);
    let high = (combined.centre + half).floor().clamp(1.0, 99.0);
    // Never narrower than three points: even the best scout in the game is not that sure, and a
    // range of one point would read as a number.
    if high - low < MIN_WIDTH {
        let nearest = combined.centre.round().clamp(2.0, 98.0) as u8;
        return Range {
            low: nearest - 1,
            high: nearest + 1,
        };
    }
    Range {
        low: low as u8,
        high: high as u8,
    }
}

/// What a report shows for a set of readings of one player.
///
/// **Contract.** Each range is its own 80 % statement about its own quantity; no joint probability
/// is claimed, and they may overlap (a player at or near his ceiling). Two relations hold by
/// construction because they hold of the thing measured: the ceiling's centre is never below the
/// ability's, and its low end is never below the ability range's low end, because a ceiling is not
/// under what a player already is. Clamping can only cost the ceiling range a little coverage, and
/// the calibration reports how much.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DisplayedRanges {
    pub ability: Range,
    pub potential: Option<Range>,
    /// The scouts read his *ability* differently by more than their own errors explain.
    pub ability_disagree: bool,
    /// The scouts read his *ceiling* differently by more than their own errors explain. Reported on
    /// its own: a ceiling can be contested when the ability is not.
    pub potential_disagree: bool,
}

impl DisplayedRanges {
    pub fn any_disagreement(&self) -> bool {
        self.ability_disagree || self.potential_disagree
    }
}

/// The readings that still count as fresh: those within [`FRESH_DAYS`] of the newest. A date that
/// does not read as one is kept (a legacy or hand-made reading is not dropped on a guess).
fn fresh(readings: &[Observation]) -> Vec<&Observation> {
    let date = |o: &Observation| chrono::NaiveDate::parse_from_str(&o.scouted_on, "%Y-%m-%d").ok();
    let newest = readings.iter().filter_map(date).max();
    readings
        .iter()
        .filter(|o| match (date(o), newest) {
            (Some(day), Some(newest)) => (newest - day).num_days() <= FRESH_DAYS,
            _ => true,
        })
        .collect()
}

/// The ranges a report shows for a set of readings of one player, and whether his scouts disagree
/// about each: what `record_report` writes and what the calibration studies measure, one
/// function, so a study cannot pass on code the game does not run.
pub fn ranges_of(readings: &[Observation]) -> Option<DisplayedRanges> {
    let readings = fresh(readings);
    let ability: Vec<(&str, f64, f64)> = readings
        .iter()
        .map(|o| {
            (
                o.scout_id.as_str(),
                f64::from(o.ability),
                f64::from(o.ability_sigma),
            )
        })
        .collect();
    let ability = combine(&ability)?;
    let ability_range = interval(&ability);
    let potential: Vec<(&str, f64, f64)> = readings
        .iter()
        .filter_map(|o| {
            Some((
                o.scout_id.as_str(),
                f64::from(o.potential?),
                f64::from(o.potential_sigma?),
            ))
        })
        .collect();
    let potential = combine(&potential);
    let potential_disagree = potential.is_some_and(|c| c.disagree);
    // A scout's ceiling is read against his ability *reading*, which `ranges_of` shows beside it, so
    // a floor at the ability range's low end is all that is applied here; the academy, which knows
    // the player's rating exactly, floors at that and also keeps the minimum width
    // (`academy_assessment::assess_ceiling`). The two differ on purpose, and the displayed-range
    // calibration (D11) holds that this one never shows a point.
    let potential_range = potential.map(|mut c| {
        c.centre = c.centre.max(ability.centre);
        let range = interval(&c);
        let low = range.low.max(ability_range.low);
        Range {
            low,
            high: range.high.max(low),
        }
    });
    Some(DisplayedRanges {
        ability: ability_range,
        potential: potential_range,
        ability_disagree: ability.disagree,
        potential_disagree,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Given better and worse judges and older and younger players
    /// Then a better judge always has the smaller error, a youngster's ceiling is the harder
    /// one, and a judge below the floor gives no ceiling.
    #[test]
    fn skill_and_age_set_the_error() {
        assert!(sigma_ability(90) < sigma_ability(60) && sigma_ability(60) < sigma_ability(30));
        assert!(sigma_potential(85, 25) < sigma_potential(55, 25));
        assert!(sigma_potential(65, 18) > sigma_potential(65, 22));
        assert!(sigma_potential(65, 22) > sigma_potential(65, 28));
        assert_eq!(sigma_potential(25, 25), None);
    }

    /// Given the same scout, player and report
    /// Then the reading is the same however often it is made; a different report differs, and so
    /// does a different scout.
    #[test]
    fn a_reading_is_a_function_of_scout_player_and_report() {
        let a = read(70, 3.0, "s1", "p", "ovr", "r1");
        assert_eq!(a, read(70, 3.0, "s1", "p", "ovr", "r1"));
        assert_ne!(a, read(70, 3.0, "s1", "p", "ovr", "r2"));
        assert_ne!(a, read(70, 3.0, "s2", "p", "ovr", "r1"));
    }

    /// Given one scout reading one player in many reports
    /// Then the reports share a bias: their mean error does not shrink towards zero the way
    /// independent errors would, while two scouts' mean error does.
    #[test]
    fn one_scouts_reports_share_a_bias_and_two_scouts_do_not() {
        let mut same = 0.0;
        let mut apart = 0.0;
        let trials = 400;
        for n in 0..trials {
            let player = format!("p{n}");
            let from_one: f64 = (0..16)
                .map(|r| read(70, 4.0, "s1", &player, "ovr", &format!("{player}/a{r}")) - 70.0)
                .sum::<f64>()
                / 16.0;
            let from_many: f64 = (0..16)
                .map(|r| {
                    read(
                        70,
                        4.0,
                        &format!("s{r}"),
                        &player,
                        "ovr",
                        &format!("{player}/b{r}"),
                    ) - 70.0
                })
                .sum::<f64>()
                / 16.0;
            same += from_one * from_one;
            apart += from_many * from_many;
        }
        let (same, apart) = (
            (same / f64::from(trials)).sqrt(),
            (apart / f64::from(trials)).sqrt(),
        );
        // The bias is half the variance: sixteen reports of one scout keep about 0.71 of sigma.
        assert!(
            same > 2.4 && same < 3.3,
            "one scout, sixteen reports: {same}"
        );
        assert!(apart < 1.4, "sixteen scouts: {apart}");
    }

    /// Given readings, the combined error is no worse than the best single witness and a second
    /// scout narrows more than a second report of the first.
    #[test]
    fn a_second_scout_narrows_more_than_a_second_report() {
        let one = combine(&[("s1", 70.0, 4.0)]).unwrap();
        let two_reports = combine(&[("s1", 70.0, 4.0), ("s1", 72.0, 4.0)]).unwrap();
        let two_scouts = combine(&[("s1", 70.0, 4.0), ("s2", 72.0, 4.0)]).unwrap();
        assert!(two_reports.sigma < one.sigma);
        assert!(two_scouts.sigma < two_reports.sigma);
        assert!((two_scouts.centre - 71.0).abs() < 1e-9);
    }

    /// Given two scouts who disagree far more than their errors allow
    /// Then the result says so, is centred between them, and is not collapsed to a point or to
    /// either reading.
    #[test]
    fn disagreement_is_reported_not_intersected_away() {
        let c = combine(&[("s1", 55.0, 2.0), ("s2", 75.0, 2.0)]).unwrap();
        assert!(c.disagree);
        assert!((c.centre - 65.0).abs() < 1e-9);
        let range = interval(&c);
        assert!(range.width() >= 2, "{range:?}");
        // Wider than either scout's own interval: a disagreement is less certain than one voice.
        let alone = interval(&combine(&[("s1", 55.0, 2.0)]).unwrap());
        assert!(range.width() > alone.width(), "{range:?} vs {alone:?}");
        let agree = combine(&[("s1", 70.0, 3.0), ("s2", 71.0, 3.0)]).unwrap();
        assert!(!agree.disagree);
    }

    /// Given a plausible interval with fractional ends
    /// Then the range is exactly the whole points inside it: no point of free coverage at either end.
    #[test]
    fn the_range_holds_exactly_the_whole_points_inside_the_interval() {
        // 70.0 +- 2.5632: the interval is [67.44, 72.56], whose whole points are 68 to 72.
        let range = interval(&Combined {
            centre: 70.0,
            sigma: 2.0,
            disagree: false,
        });
        assert_eq!((range.low, range.high), (68, 72));
        // Narrower than three points is widened to three, around the nearest point.
        let tight = interval(&Combined {
            centre: 70.2,
            sigma: 0.3,
            disagree: false,
        });
        assert_eq!((tight.low, tight.high), (69, 71));
    }

    /// Given a reading at either end of the scale
    /// Then the interval stays on the scale and is never empty.
    #[test]
    fn the_interval_stays_on_the_scale() {
        for centre in [1.0, 2.5, 50.0, 97.0, 99.0] {
            let range = interval(&Combined {
                centre,
                sigma: 6.0,
                disagree: false,
            });
            assert!((1..=99).contains(&range.low) && (1..=99).contains(&range.high));
            assert!(range.low <= range.high);
        }
    }

    fn seen(scout: &str, on: &str, ability: f32, potential: Option<f32>) -> Observation {
        Observation {
            scout_id: scout.into(),
            scouted_on: on.into(),
            ability,
            ability_sigma: 3.0,
            potential,
            potential_sigma: potential.map(|_| 5.0),
        }
    }

    /// Given two scouts who agree on his ability and are far apart on his ceiling
    /// Then the ceiling's disagreement is reported on its own and is not hidden behind an ability
    ///   that is not contested; the ceiling range is the wider for it.
    #[test]
    fn a_contested_ceiling_is_not_shown_as_consensus() {
        let contested = ranges_of(&[
            seen("a", "2026-08-01", 70.0, Some(72.0)),
            seen("b", "2026-08-01", 71.0, Some(92.0)),
        ])
        .unwrap();
        assert!(!contested.ability_disagree && contested.potential_disagree);
        assert!(contested.any_disagreement());
        let agreed = ranges_of(&[
            seen("a", "2026-08-01", 70.0, Some(80.0)),
            seen("b", "2026-08-01", 71.0, Some(81.0)),
        ])
        .unwrap();
        assert!(!agreed.any_disagreement());
        let wide = contested.potential.unwrap();
        let calm = agreed.potential.unwrap();
        assert!(wide.width() > calm.width(), "{wide:?} vs {calm:?}");
    }

    /// Given a reading from months ago and one from today of a player who has improved
    /// Then the old one does not narrow the range around a player who is gone: the range is the
    ///   fresh reading's alone. Inside the window the old one still counts.
    #[test]
    fn a_stale_reading_does_not_narrow_the_range() {
        let today = seen("a", "2027-02-01", 70.0, None);
        let months_ago = seen("b", "2026-08-01", 60.0, None);
        let alone = ranges_of(std::slice::from_ref(&today)).unwrap().ability;
        let with_stale = ranges_of(&[months_ago.clone(), today.clone()])
            .unwrap()
            .ability;
        assert_eq!(with_stale, alone);
        let recent = seen("b", "2027-01-05", 60.0, None);
        let with_recent = ranges_of(&[recent, today]).unwrap().ability;
        assert_ne!(with_recent, alone);
    }

    /// Given a ceiling reading near the ability reading
    /// Then the shown ceiling never starts below the ability range, and is never a point.
    #[test]
    fn the_ceiling_range_is_coherent_with_the_ability_range() {
        for potential in [40.0_f32, 60.0, 70.0, 71.0, 90.0] {
            let shown = ranges_of(&[seen("a", "2026-08-01", 70.0, Some(potential))]).unwrap();
            let ceiling = shown.potential.unwrap();
            assert!(
                ceiling.low >= shown.ability.low,
                "{ceiling:?} vs {:?}",
                shown.ability
            );
            assert!(ceiling.high >= ceiling.low);
        }
    }
}
