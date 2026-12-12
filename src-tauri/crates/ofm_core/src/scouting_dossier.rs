//! What the manager's club has learnt by scouting: the reports it holds on players, and the
//! shortlist of players it is following.
//!
//! A scout does not hand the manager a player's hidden numbers. He hands over an *estimate*: a
//! plausible range for the player's current ability and, when he is good enough at judging
//! potential, a wider one for his potential. The range is the 80 % plausible interval of a noisy
//! reading (`scouting_observation`): it is centred on what the scout read, not on the truth, and
//! **the truth lies outside it about one time in five**. A better scout is wrong by less and a
//! youngster's potential is harder to read than a veteran's. A second report from the same scout
//! shares his bias and narrows the range only a little; a report from another scout narrows it
//! more, and readings that disagree widen the answer, they are never intersected away.
//!
//! A report written before this model existed stays as it was: its range held the truth, and it is
//! never re-drawn when a save loads (`ScoutingDossier::model_of`).
//!
//! Nothing here stores a player's true potential or true attributes: the report holds the
//! estimate and the snapshot of attributes *as the scout saw them*, so a screen reading the
//! dossier cannot show more than the club has earned.

use crate::game::{Game, ScoutedPlayer};
use crate::scouting_observation::{
    DisplayedRanges, OBSERVATIONS_KEPT, Observation, ObservationModel, ranges_of, read,
    sigma_ability, sigma_potential,
};
use domain::player::{Player, PlayerAttributes};
use rand::RngExt;
use serde::{Deserialize, Serialize};

const ERR_PLAYER_NOT_FOUND: &str = "be.error.playerNotFound";
const ERR_SHORTLIST_OWN_PLAYER: &str = "be.error.scouting.shortlistOwnPlayer";
const ERR_SHORTLIST_ALREADY: &str = "be.error.scouting.shortlistAlready";
const ERR_SHORTLIST_FULL: &str = "be.error.scouting.shortlistFull";
const ERR_SHORTLIST_NOT_LISTED: &str = "be.error.scouting.shortlistNotListed";

/// Players a manager can follow at once. A shortlist is a working list, not a database.
pub const SHORTLIST_MAX: usize = 30;

/// Reports kept. A club that scouts a player a day for ten seasons does not carry four thousand
/// of them: the oldest are dropped first, and a dropped report only costs the club the estimate,
/// never a player.
const REPORTS_MAX: usize = 400;

/// A closed range of ratings, 1 to 99.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Range {
    pub low: u8,
    pub high: u8,
}

impl Range {
    pub fn mid(self) -> u8 {
        ((u16::from(self.low) + u16::from(self.high)) / 2) as u8
    }

    pub fn width(self) -> u8 {
        self.high - self.low
    }

    pub fn contains(self, value: u8) -> bool {
        (self.low..=self.high).contains(&value)
    }
}

/// How far the report can be trusted, from the width of the estimate.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Confidence {
    Low,
    Moderate,
    High,
}

/// One report on one player: the latest, with how many have been made on him.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ScoutReport {
    pub player_id: String,
    pub scout_id: String,
    pub scout_name: String,
    pub scouted_on: String,
    /// What the scout could judge on the day, after the department's help
    /// (`staff_system::profile::effective_judging`).
    pub judging_ability: u8,
    pub judging_potential: u8,
    /// Reports on this player, counting the ones whose ranges this one was narrowed with.
    pub reports: u32,
    pub ability: Range,
    /// `None` when the scout cannot judge potential at all.
    pub potential: Option<Range>,
    pub age: i32,
    /// Attributes the scout rated well and poorly, by attribute name, from his own reading.
    pub strengths: Vec<String>,
    pub weaknesses: Vec<String>,
}

impl ScoutReport {
    /// Trust in the ability reading, from the width of its range: a scout rated about 80 or more gives
    /// high, about 55 to 79 moderate (the width of the range is what is read, so a point of rounding
    /// can move one near a boundary), and more reports on the same player can lift either a step.
    /// The potential range is shown as it is, wider and honest about it; it does not move this.
    pub fn confidence(&self) -> Confidence {
        match self.ability.width() {
            0..=5 => Confidence::High,
            6..=7 => Confidence::Moderate,
            _ => Confidence::Low,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShortlistEntry {
    pub player_id: String,
    pub added_on: String,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ScoutingDossier {
    pub reports: Vec<ScoutReport>,
    pub shortlist: Vec<ShortlistEntry>,
    /// The day through which the staff in charge of the scouting duty have read the reports, so a
    /// report is judged once: a player the manager takes off the shortlist is not put back.
    pub delegate_reviewed_through: String,
    /// The readings behind each current report written by the noisy model, so a later report can
    /// be combined with them honestly. A player with none has a legacy report (or none).
    pub observations: Vec<ObservationSet>,
}

/// The readings of one season on one player.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ObservationSet {
    pub player_id: String,
    pub observations: Vec<Observation>,
}

impl ScoutingDossier {
    pub fn report_on(&self, player_id: &str) -> Option<&ScoutReport> {
        self.reports
            .iter()
            .find(|report| report.player_id == player_id)
    }

    /// The report on him if it is from the current season: not before `season_start` (an ISO date,
    /// which orders like the days it names). With no season start every report is current. The one
    /// statement of "current", read by the screens, the search and the delegated duty alike.
    pub fn current_report_on(
        &self,
        player_id: &str,
        season_start: Option<&str>,
    ) -> Option<&ScoutReport> {
        self.report_on(player_id)
            .filter(|report| season_start.is_none_or(|start| report.scouted_on.as_str() >= start))
    }

    /// Which model wrote the report held on a player: the noisy one when the readings behind it
    /// are here and the latest is the report's own day, the legacy one otherwise.
    pub fn model_of(&self, report: &ScoutReport) -> ObservationModel {
        let behind = self
            .observations
            .iter()
            .find(|set| set.player_id == report.player_id)
            .and_then(|set| set.observations.last());
        if behind.is_some_and(|last| last.scouted_on == report.scouted_on) {
            ObservationModel::Noisy
        } else {
            ObservationModel::Legacy
        }
    }

    /// Whether the scouts who reported on a player read his ability, and his ceiling, too
    /// differently for their own errors to explain: `(ability, potential)`. A flag is a statement
    /// about the ranges it is shown beside, so it is given only when the readings held reproduce
    /// the report's own ranges. `None` when they do not (the report was written by an earlier
    /// rule): whether the scouts agreed on those ranges is not known. A player with no readings has
    /// a legacy report, which has nothing to disagree about.
    pub fn readings_disagree(&self, player_id: &str) -> Option<(bool, bool)> {
        let readings = self
            .observations
            .iter()
            .find(|set| set.player_id == player_id);
        let (Some(report), Some(set)) = (self.report_on(player_id), readings) else {
            return Some((false, false));
        };
        if self.model_of(report) != ObservationModel::Noisy {
            return Some((false, false));
        }
        let ranges = ranges_of(&set.observations)?;
        (ranges.ability == report.ability && ranges.potential == report.potential)
            .then_some((ranges.ability_disagree, ranges.potential_disagree))
    }

    pub fn is_shortlisted(&self, player_id: &str) -> bool {
        self.shortlist
            .iter()
            .any(|entry| entry.player_id == player_id)
    }
}

/// Largest error, in points, a scout of `judging` makes in reading one attribute.
fn attribute_noise(judging: u8) -> i16 {
    match judging {
        80.. => 2,
        60..=79 => 5,
        40..=59 => 8,
        _ => 12,
    }
}

/// The attributes as the scout read them: each moved by up to his error, deterministically.
fn read_attributes(attributes: &PlayerAttributes, judging: u8, key: &str) -> PlayerAttributes {
    let noise = attribute_noise(judging);
    let mut rng = crate::seed::rng_from_key(key);
    let mut read = attributes.clone();
    for value in attribute_slots(&mut read) {
        let delta = rng.random_range(-noise..=noise);
        *value = (i16::from(*value) + delta).clamp(1, 99) as u8;
    }
    read
}

/// Every attribute with its name, in one order, so reading, naming and ranking agree.
fn attribute_slots(attributes: &mut PlayerAttributes) -> [&mut u8; 19] {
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
    } = attributes;
    [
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
    ]
}

const ATTRIBUTE_NAMES: [&str; 19] = [
    "pace",
    "stamina",
    "strength",
    "agility",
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
    "aerial",
];

/// Strengths and weaknesses of the player as read: the attributes that matter for his position,
/// the three highest named as strengths when clearly above his own average, the two lowest as
/// weaknesses when clearly below it.
fn judge_attributes(player: &Player, read: &PlayerAttributes) -> (Vec<String>, Vec<String>) {
    let keeper =
        player.natural_position.to_group_position() == domain::player::Position::Goalkeeper;
    let mut scratch = read.clone();
    let rated: Vec<(&str, u8)> = ATTRIBUTE_NAMES
        .iter()
        .zip(attribute_slots(&mut scratch))
        .filter(|(name, _)| match **name {
            "handling" | "reflexes" => keeper,
            "shooting" | "dribbling" | "tackling" => !keeper,
            _ => true,
        })
        .map(|(name, value)| (*name, *value))
        .collect();
    let mean = rated.iter().map(|(_, v)| i32::from(*v)).sum::<i32>() / rated.len().max(1) as i32;
    let mut ranked = rated;
    ranked.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(b.0)));
    let strengths = ranked
        .iter()
        .take(3)
        .filter(|(_, v)| i32::from(*v) >= mean + 6)
        .map(|(name, _)| (*name).to_string())
        .collect();
    let weaknesses = ranked
        .iter()
        .rev()
        .take(2)
        .filter(|(_, v)| i32::from(*v) <= mean - 8)
        .map(|(name, _)| (*name).to_string())
        .collect();
    (strengths, weaknesses)
}

/// Writes a finished scouting job into the dossier and returns the report and the attributes as
/// the scout read them (the report's inbox message shows the same numbers the profile will).
///
/// A report from the same season as the one it replaces is narrowed with it; one from an earlier
/// season replaces it, because a player changes between seasons.
pub(crate) fn record_report(
    game: &mut Game,
    assignment_id: &str,
    scout_id: &str,
    player_id: &str,
) -> Option<(ScoutReport, PlayerAttributes)> {
    let scout = game.staff.iter().find(|s| s.id == scout_id)?;
    let (judging_ability, judging_potential) =
        crate::staff_system::profile::effective_judging(game, scout);
    let scout_name = format!("{} {}", scout.first_name, scout.last_name);
    let player = game.players.iter().find(|p| p.id == player_id)?;
    let today = game.clock.current_date.format("%Y-%m-%d").to_string();
    let age =
        domain::age::age_on_or_unknown(game.clock.current_date.date_naive(), &player.date_of_birth);

    let key = format!("scout-estimate/{assignment_id}/{today}");
    // What the scout read, in the namespaces of his own bias and this report's noise.
    let sigma_a = sigma_ability(judging_ability);
    let sigma_p = sigma_potential(judging_potential, age);
    let latent_ceiling = player.potential.max(player.ovr);
    let observation = Observation {
        scout_id: scout_id.to_string(),
        scouted_on: today.clone(),
        ability: read(player.ovr, sigma_a, scout_id, player_id, "ovr", &key) as f32,
        ability_sigma: sigma_a as f32,
        potential: sigma_p
            .map(|sigma| read(latent_ceiling, sigma, scout_id, player_id, "pot", &key) as f32),
        potential_sigma: sigma_p.map(|sigma| sigma as f32),
    };
    let read_attrs = read_attributes(&player.attributes, judging_ability, &format!("{key}/attrs"));
    let (strengths, weaknesses) = judge_attributes(player, &read_attrs);

    let season_start = game.season_context.season_start.as_deref();
    let previous = game
        .scouting_dossier
        .current_report_on(player_id, season_start)
        .cloned();
    let reports = previous.as_ref().map_or(1, |old| old.reports + 1);
    // Readings of this season are kept; a report from a legacy model, or from an earlier season,
    // is not a reading of the player as he is now and starts a new set.
    let mut readings: Vec<Observation> = previous
        .as_ref()
        .filter(|old| game.scouting_dossier.model_of(old) == ObservationModel::Noisy)
        .and_then(|_| {
            game.scouting_dossier
                .observations
                .iter()
                .find(|set| set.player_id == player_id)
                .map(|set| set.observations.clone())
        })
        .unwrap_or_default();
    readings.push(observation);
    if readings.len() > OBSERVATIONS_KEPT {
        readings.remove(0);
    }
    let DisplayedRanges {
        ability, potential, ..
    } = ranges_of(&readings)?;
    let read = read_attrs;
    let report = ScoutReport {
        player_id: player_id.to_string(),
        scout_id: scout_id.to_string(),
        scout_name,
        scouted_on: today.clone(),
        judging_ability,
        judging_potential,
        reports,
        ability,
        potential,
        age,
        strengths,
        weaknesses,
    };

    let dossier = &mut game.scouting_dossier;
    dossier.reports.retain(|old| old.player_id != player_id);
    dossier.reports.push(report.clone());
    dossier
        .observations
        .retain(|set| set.player_id != player_id);
    dossier.observations.push(ObservationSet {
        player_id: player_id.to_string(),
        observations: readings,
    });
    if dossier.reports.len() > REPORTS_MAX {
        dossier
            .reports
            .sort_by(|a, b| a.scouted_on.cmp(&b.scouted_on));
        let excess = dossier.reports.len() - REPORTS_MAX;
        dossier.reports.drain(..excess);
        // A reading with no report in front of it is never read again.
        let held: std::collections::HashSet<&str> = dossier
            .reports
            .iter()
            .map(|r| r.player_id.as_str())
            .collect();
        dossier
            .observations
            .retain(|set| held.contains(set.player_id.as_str()));
    }
    game.scouted_players.retain(|s| s.player_id != player_id);
    game.scouted_players.push(ScoutedPlayer {
        player_id: player_id.to_string(),
        scouted_on: today,
        attributes: read.clone(),
    });
    Some((report, read))
}

fn users_club(game: &Game) -> Option<&str> {
    game.manager.team_id.as_deref()
}

/// Puts a player on the manager's shortlist.
pub fn shortlist_add(game: &mut Game, player_id: &str) -> Result<(), String> {
    let player = game
        .players
        .iter()
        .find(|p| p.id == player_id)
        .ok_or(ERR_PLAYER_NOT_FOUND)?;
    if player.team_id.as_deref() == users_club(game) && player.team_id.is_some() {
        return Err(ERR_SHORTLIST_OWN_PLAYER.to_string());
    }
    if game.scouting_dossier.is_shortlisted(player_id) {
        return Err(ERR_SHORTLIST_ALREADY.to_string());
    }
    if game.scouting_dossier.shortlist.len() >= SHORTLIST_MAX {
        return Err(ERR_SHORTLIST_FULL.to_string());
    }
    let added_on = game.clock.current_date.format("%Y-%m-%d").to_string();
    game.scouting_dossier.shortlist.push(ShortlistEntry {
        player_id: player_id.to_string(),
        added_on,
    });
    Ok(())
}

pub fn shortlist_remove(game: &mut Game, player_id: &str) -> Result<(), String> {
    let before = game.scouting_dossier.shortlist.len();
    game.scouting_dossier
        .shortlist
        .retain(|entry| entry.player_id != player_id);
    if game.scouting_dossier.shortlist.len() == before {
        return Err(ERR_SHORTLIST_NOT_LISTED.to_string());
    }
    Ok(())
}

/// Takes off the shortlist the players the club can no longer pursue: retired, gone from the
/// world, or now at the manager's own club (signed, or loaned in). Daily, and free when the
/// shortlist is empty.
pub(crate) fn prune_shortlist(game: &mut Game) {
    if game.scouting_dossier.shortlist.is_empty() {
        return;
    }
    let own = game.manager.team_id.clone();
    let pursuable: std::collections::HashSet<&str> = game
        .players
        .iter()
        .filter(|p| !p.retired && (p.team_id.is_none() || p.team_id != own))
        .map(|p| p.id.as_str())
        .collect();
    let kept: Vec<ShortlistEntry> = game
        .scouting_dossier
        .shortlist
        .iter()
        .filter(|entry| pursuable.contains(entry.player_id.as_str()))
        .cloned()
        .collect();
    game.scouting_dossier.shortlist = kept;
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Given attributes each holding a different value
    /// When the dossier names them through its own slot order
    /// Then each name carries the value of the attribute of that name. The dossier's order is not
    ///      the development history's stored one (`aerial` is last here), and neither may be read
    ///      with the other's names: each is tied to the names, by name.
    #[test]
    fn the_dossiers_names_follow_its_slots() {
        let mut attributes: PlayerAttributes = serde_json::from_value(serde_json::json!({
            "pace": 11, "stamina": 12, "strength": 13, "agility": 14, "passing": 15,
            "shooting": 16, "tackling": 17, "dribbling": 18, "defending": 19, "positioning": 20,
            "vision": 21, "decisions": 22, "composure": 23, "aggression": 24, "teamwork": 25,
            "leadership": 26, "handling": 27, "reflexes": 28, "aerial": 29
        }))
        .unwrap();
        let by_name = serde_json::to_value(&attributes).unwrap();
        for (name, slot) in ATTRIBUTE_NAMES.iter().zip(attribute_slots(&mut attributes)) {
            assert_eq!(u64::from(*slot), by_name[name].as_u64().unwrap(), "{name}");
        }
    }

    /// Given two scouts far apart on a player's ceiling, and a report carrying the ranges their
    ///       readings give now
    /// When the disagreement is read, and then read beside a report whose ranges an earlier rule
    ///      wrote from the same readings
    /// Then the first says the ceiling is contested, and the second says nothing either way: a flag
    ///      is never shown beside a range it does not describe.
    #[test]
    fn a_flag_is_given_only_for_the_ranges_its_readings_produced() {
        let seen = |scout: &str, potential: f32| Observation {
            scout_id: scout.into(),
            scouted_on: "2026-08-01".into(),
            ability: 70.0,
            ability_sigma: 3.0,
            potential: Some(potential),
            potential_sigma: Some(5.0),
        };
        let readings = vec![seen("a", 72.0), seen("b", 92.0)];
        let ranges = ranges_of(&readings).unwrap();
        let report = ScoutReport {
            player_id: "p".into(),
            scout_id: "b".into(),
            scout_name: "B".into(),
            scouted_on: "2026-08-01".into(),
            judging_ability: 80,
            judging_potential: 80,
            reports: 2,
            ability: ranges.ability,
            potential: ranges.potential,
            age: 20,
            strengths: vec![],
            weaknesses: vec![],
        };
        let mut dossier = ScoutingDossier {
            reports: vec![report],
            observations: vec![ObservationSet {
                player_id: "p".into(),
                observations: readings,
            }],
            ..ScoutingDossier::default()
        };
        assert_eq!(dossier.readings_disagree("p"), Some((false, true)));

        dossier.reports[0].potential = Some(Range { low: 74, high: 80 });
        assert_eq!(dossier.readings_disagree("p"), None);
        assert_eq!(
            dossier.readings_disagree("never-scouted"),
            Some((false, false))
        );
    }

    /// Given reports whose ability ranges are narrow, middling and wide
    /// When their confidence is read
    /// Then it falls with the width of the ability range, and the potential range (or its
    ///      absence) does not change it.
    #[test]
    fn confidence_follows_the_ability_range() {
        let base = ScoutReport {
            player_id: "p".into(),
            scout_id: "s".into(),
            scout_name: "S".into(),
            scouted_on: "2026-08-01".into(),
            judging_ability: 80,
            judging_potential: 80,
            reports: 1,
            ability: Range { low: 68, high: 72 },
            potential: Some(Range { low: 70, high: 76 }),
            age: 20,
            strengths: vec![],
            weaknesses: vec![],
        };
        assert_eq!(base.confidence(), Confidence::High);
        let middling = ScoutReport {
            ability: Range { low: 66, high: 72 },
            ..base.clone()
        };
        assert_eq!(middling.confidence(), Confidence::Moderate);
        let wide = ScoutReport {
            ability: Range { low: 58, high: 74 },
            ..base.clone()
        };
        assert_eq!(wide.confidence(), Confidence::Low);
        let blind = ScoutReport {
            potential: None,
            ..base
        };
        assert_eq!(blind.confidence(), Confidence::High);
    }
}
