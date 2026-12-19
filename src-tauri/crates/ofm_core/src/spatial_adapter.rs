//! Pure OFM → spatial-M12 input contract adapter.
//!
//! This module intentionally mirrors the published JSON v1 contract instead of
//! importing `apfm-match-lab`: that repository remains `UNLICENSED`.  It has no
//! state, persistence, Tauri command, or match-engine side effect.
//!
//! The mapping is the provisional I1 matrix.  Direct OFM attributes are copied;
//! documented proxies are calculated in memory only. Phase settings without a
//! one-to-one M12 v1 dial make bounded changes to the closest existing input.

use domain::{
    league::Fixture,
    player::{Footedness, Player, Position as OfmPosition},
    team::{
        BreakSpeed, BuildUpStyle, CounterPressDuration, DefensiveLine, DefensiveShape,
        MarkingStyle, PitchWidth, PlayStyle, PlayerRole, PressingIntensity, TacticsPhaseSettings,
        Tempo,
    },
};
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::collections::HashSet;

use crate::{stable_hash::stable_hash, turn::squad::set_piece_takers_among};

pub const INPUT_SCHEMA_VERSION: u32 = 1;
pub const PITCH_LENGTH_M: f32 = 105.0;
pub const PITCH_WIDTH_M: f32 = 68.0;
pub const MAX_ID_LEN: usize = 64;
pub const MAX_SEED: u64 = (1 << 53) - 1;
const ADAPTATION_VERSION: &str = "ofm-m12-contract-v1";

/// The final OFM selection for one side.  Selection remains owned by OFM's
/// `turn::squad`; callers pass the selected XI and bench into this pure adapter.
pub struct TeamSelection<'a> {
    pub team: &'a domain::team::Team,
    pub starters: Vec<&'a Player>,
    pub bench: Vec<&'a Player>,
}

/// M12's `home_advantage` for a match at a neutral venue (its documented neutral value).
const NEUTRAL_VENUE: f32 = 0.0;
/// M12's `home_advantage` for a normal home match: the middle of its 0..1 range, the value every
/// match has been sent with since the contract was written.
const HOME_VENUE: f32 = 0.5;

/// Everything needed to make one deterministic spatial input.
pub struct MatchSelection<'a> {
    pub fixture: &'a Fixture,
    pub game_seed: u64,
    /// The match is played at a neutral venue (a final), whose "home" side is only a bracket
    /// label: the engine is told there is no home ground.
    pub neutral_venue: bool,
    /// The match is a knockout tie that must produce a winner: the engine plays extra time and a
    /// shootout when it is level after regulation. A league match, which may end level, is not.
    pub allow_extra_time: bool,
    /// Goals this match's home and away sides scored in an earlier leg of the same tie: the engine
    /// decides extra time and the shootout on this match's score plus these, and never adds them to
    /// the score, the events or the statistics. `None` for a match that is a tie by itself.
    pub prior_leg_goals: Option<(u8, u8)>,
    pub home: TeamSelection<'a>,
    pub away: TeamSelection<'a>,
    /// Each player's state of mind for this match (see [`crate::dynamics::mindset`]); a player
    /// not named is neutral.
    pub mindsets: std::collections::BTreeMap<String, i8>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct AdaptedMatch {
    pub input: MatchInput,
    pub metadata: AdaptationMetadata,
    pub input_digest: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct AdaptationMetadata {
    pub version: String,
    /// These settings remain visible to callers but have no M12 v1 field.
    pub unrepresented_tactics: Vec<UnrepresentedTactic>,
    /// Values supplied because OFM has no equivalent persisted field.
    pub defaults: Vec<AppliedDefault>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct UnrepresentedTactic {
    pub setting: &'static str,
    pub value: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AppliedDefault {
    pub field: &'static str,
    /// The input entity receiving the imputed value; `None` is match-level.
    pub subject_id: Option<String>,
    /// Why OFM cannot provide a source value.  This is provenance, never a claim
    /// that the generated value is real player data.
    pub provenance: &'static str,
    pub value: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct MatchInput {
    pub schema_version: u32,
    pub match_id: String,
    pub config: MatchConfig,
    pub home: SpatialTeam,
    pub away: SpatialTeam,
}

/// `MatchConfig.competition` of the engine's integration contract: extra time is played only with
/// `allow_extra_time`, and the shootout only with `shootout`, so a tie needs both to be decided.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct TieRules {
    pub extra_time_half_minutes: u8,
    pub shootout: bool,
    pub shootout_kicks: u8,
    /// The earlier leg's (home, away) goals; absent for a single match, so its input and digest are
    /// what they were before second legs were decided on the aggregate.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub prior_leg_goals: Option<(u8, u8)>,
}

impl TieRules {
    /// Fifteen minutes a half and five kicks each before sudden death: the contract's defaults.
    const KNOCKOUT: Self = Self {
        extra_time_half_minutes: 15,
        shootout: true,
        shootout_kicks: 5,
        prior_leg_goals: None,
    };
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct MatchConfig {
    pub seed: u64,
    pub pitch_length_m: f32,
    pub pitch_width_m: f32,
    pub half_length_minutes: u8,
    pub tick_ms: u16,
    pub frame_interval_ms: u16,
    pub max_substitutions: u8,
    pub allow_extra_time: bool,
    /// How a tie that must produce a winner is settled after regulation. Absent for every other
    /// match, so their input (and its digest) is exactly what it was before ties were played here.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub competition: Option<TieRules>,
    pub home_advantage: f32,
    pub record_frames: bool,
    pub record_events: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SpatialTeam {
    pub id: String,
    pub name: String,
    pub formation: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub out_of_possession_formation: Option<String>,
    pub tactics: Tactics,
    pub lineup: Vec<LineupSlot>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub out_of_possession_lineup: Option<Vec<LineupSlot>>,
    pub players: Vec<SpatialPlayer>,
    pub bench: Vec<String>,
    pub captain: String,
    pub penalty_taker: String,
    pub free_kick_taker: String,
    pub substitution_plan: Vec<()>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct LineupSlot {
    pub player: String,
    pub role: SpatialPosition,
    pub base: Point,
    pub instructions: PlayerInstructions,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Point {
    pub x: f32,
    pub y: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum SpatialPosition {
    Gk,
    Rb,
    Cb,
    Lb,
    Rwb,
    Lwb,
    Dm,
    Cm,
    Am,
    Rm,
    Lm,
    Rw,
    Lw,
    Ss,
    St,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Foot {
    Left,
    Right,
    Both,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SpatialPlayer {
    pub id: String,
    pub name: String,
    pub shirt_number: u8,
    pub natural_position: SpatialPosition,
    pub preferred_foot: Foot,
    pub height_cm: u16,
    pub attributes: Attributes,
    pub condition: Condition,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Attributes {
    pub pace: u8,
    pub acceleration: u8,
    pub stamina: u8,
    pub strength: u8,
    pub agility: u8,
    pub jumping: u8,
    pub passing: u8,
    pub first_touch: u8,
    pub dribbling: u8,
    pub finishing: u8,
    pub long_shots: u8,
    pub crossing: u8,
    pub heading: u8,
    pub tackling: u8,
    pub marking: u8,
    pub vision: u8,
    pub positioning: u8,
    pub decisions: u8,
    pub composure: u8,
    pub aggression: u8,
    pub work_rate: u8,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub balance: Option<u8>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub goalkeeping: Option<GoalkeeperAttributes>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct GoalkeeperAttributes {
    pub reflexes: u8,
    pub handling: u8,
    pub aerial_reach: u8,
    pub one_on_one: u8,
    pub kicking: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Condition {
    pub fatigue: f32,
    pub morale: u8,
    pub sharpness: u8,
    pub niggle: f32,
    /// Left out when neutral, so a neutral match is the same input, byte for byte, as before.
    #[serde(skip_serializing_if = "is_neutral")]
    pub mindset: i8,
}

fn is_neutral(mindset: &i8) -> bool {
    *mindset == 0
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct PlayerInstructions {
    pub positional_freedom: u8,
    pub forward_runs: u8,
    pub risk_taking: u8,
    pub pressing: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Tactics {
    pub mentality: u8,
    pub pressing: u8,
    pub line_height: u8,
    pub width: u8,
    pub tempo: u8,
    pub directness: u8,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AdaptationError {
    EmptyId { kind: &'static str },
    IdTooLong { kind: &'static str, id: String },
    SameTeams,
    UnsupportedFormation(String),
    WrongStarterCount { team_id: String, found: usize },
    DuplicatePlayerId(String),
    PlayerOnBothTeams(String),
    TeamDoesNotMatchFixture { expected: String, found: String },
    PlayerMissingFromTeam { player_id: String, team_id: String },
    InvalidCaptainOrTaker { team_id: String, player_id: String },
    NoGoalkeeper { team_id: String },
    RatingOutOfBounds { player_id: String },
}

impl std::fmt::Display for AdaptationError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{self:?}")
    }
}
impl std::error::Error for AdaptationError {}

/// Converts one final OFM fixture selection to the unlicensed-engine-neutral
/// JSON contract.  It never mutates the game, a player, or a fixture.
pub fn adapt(selection: MatchSelection<'_>) -> Result<AdaptedMatch, AdaptationError> {
    validate_id("fixture", &selection.fixture.id)?;
    validate_id("team", &selection.fixture.home_team_id)?;
    validate_id("team", &selection.fixture.away_team_id)?;
    if selection.fixture.home_team_id == selection.fixture.away_team_id {
        return Err(AdaptationError::SameTeams);
    }
    if selection.home.team.id != selection.fixture.home_team_id {
        return Err(AdaptationError::TeamDoesNotMatchFixture {
            expected: selection.fixture.home_team_id.clone(),
            found: selection.home.team.id.clone(),
        });
    }
    if selection.away.team.id != selection.fixture.away_team_id {
        return Err(AdaptationError::TeamDoesNotMatchFixture {
            expected: selection.fixture.away_team_id.clone(),
            found: selection.away.team.id.clone(),
        });
    }
    let unrepresented_tactics = unrepresented_tactics(&selection);
    let mut defaults = Vec::new();
    let home = adapt_team(selection.home, &selection.mindsets, &mut defaults)?;
    let away = adapt_team(selection.away, &selection.mindsets, &mut defaults)?;
    let mut all_players = HashSet::new();
    for id in home.players.iter().chain(&away.players).map(|p| &p.id) {
        if !all_players.insert(id) {
            return Err(AdaptationError::PlayerOnBothTeams(id.clone()));
        }
    }
    let input = MatchInput {
        schema_version: INPUT_SCHEMA_VERSION,
        match_id: selection.fixture.id.clone(),
        config: MatchConfig {
            seed: spatial_seed(selection.game_seed, &selection.fixture.id),
            pitch_length_m: PITCH_LENGTH_M,
            pitch_width_m: PITCH_WIDTH_M,
            half_length_minutes: 45,
            tick_ms: 100,
            frame_interval_ms: 500,
            max_substitutions: 5,
            allow_extra_time: selection.allow_extra_time,
            competition: selection.allow_extra_time.then(|| TieRules {
                prior_leg_goals: selection.prior_leg_goals.filter(|goals| *goals != (0, 0)),
                ..TieRules::KNOCKOUT
            }),
            home_advantage: if selection.neutral_venue {
                NEUTRAL_VENUE
            } else {
                HOME_VENUE
            },
            record_frames: true,
            record_events: true,
        },
        home,
        away,
    };
    let metadata = AdaptationMetadata {
        version: ADAPTATION_VERSION.to_string(),
        unrepresented_tactics,
        defaults,
    };
    let bytes = serde_json::to_vec(&input).map_err(|_| AdaptationError::EmptyId {
        kind: "serialization",
    })?;
    let input_digest = hex::encode(Sha256::digest(bytes));
    Ok(AdaptedMatch {
        input,
        metadata,
        input_digest,
    })
}

/// A bench longer than the engine accepts is the *available* squad, not a sheet: the best-covering
/// twelve are named and the others are reported as left out (they stay in the squad). The match is
/// never refused for having more fit players than places.
fn limit_bench<'a>(
    bench: Vec<&'a Player>,
    team_id: &str,
    defaults: &mut Vec<AppliedDefault>,
) -> Vec<&'a Player> {
    if bench.len() <= crate::matchday_bench::M12_MAX_BENCH {
        return bench;
    }
    let mut ranked = bench;
    crate::matchday_bench::rank_for_bench(&mut ranked);
    let named =
        crate::matchday_bench::select_matchday_bench(&ranked, crate::matchday_bench::M12_MAX_BENCH);
    for left_out in ranked
        .iter()
        .filter(|player| !named.iter().any(|kept| kept.id == player.id))
    {
        defaults.push(AppliedDefault {
            field: "bench",
            subject_id: Some(left_out.id.clone()),
            provenance: "matchday bench limited to the engine maximum; the player stays in the squad",
            value: format!("omitted from the {team_id} bench"),
        });
    }
    named
}

fn adapt_team(
    mut selection: TeamSelection<'_>,
    mindsets: &std::collections::BTreeMap<String, i8>,
    defaults: &mut Vec<AppliedDefault>,
) -> Result<SpatialTeam, AdaptationError> {
    let team = selection.team;
    selection.bench = limit_bench(std::mem::take(&mut selection.bench), &team.id, defaults);
    validate_id("team", &team.id)?;
    let layout = formation_geometry(&team.formation)?;
    let defensive_formation = (!team.out_of_possession_formation.trim().is_empty())
        .then(|| team.out_of_possession_formation.trim().to_string());
    let defensive_layout = defensive_formation
        .as_deref()
        .and_then(|formation| formation_geometry(formation).ok());
    if selection.starters.len() != 11 {
        return Err(AdaptationError::WrongStarterCount {
            team_id: team.id.clone(),
            found: selection.starters.len(),
        });
    }
    let mut ids = HashSet::new();
    for player in selection.starters.iter().chain(&selection.bench) {
        validate_id("player", &player.id)?;
        if player.team_id.as_deref() != Some(team.id.as_str()) {
            return Err(AdaptationError::PlayerMissingFromTeam {
                player_id: player.id.clone(),
                team_id: team.id.clone(),
            });
        }
        if !ids.insert(&player.id) {
            return Err(AdaptationError::DuplicatePlayerId(player.id.clone()));
        }
    }
    let shirts = shirt_numbers(&selection.starters, &selection.bench, defaults);
    // The eleven is slot-aligned to the five-zone engine's list of seats for the formation, which
    // is not the order M12's geometry lists them in: seat each starter on the slot of his own seat.
    let seats = crate::player_rating::formation_slots(&team.formation);
    let layout = seat_in_geometry(&seats, layout);
    let mut lineup = Vec::with_capacity(11);
    for ((player, slot), shirt) in selection.starters.iter().zip(layout).zip(shirts.iter()) {
        let role = map_position(&slot.position)?;
        lineup.push(LineupSlot {
            player: player.id.clone(),
            role,
            base: slot.base,
            instructions: role_instructions(
                team.player_roles
                    .get(&player.id)
                    .unwrap_or(&PlayerRole::Standard),
            ),
        });
        let _ = shirt;
    }
    let out_of_possession_lineup = match defensive_layout {
        Some(defensive_layout) => {
            let mut defensive_lineup = Vec::with_capacity(defensive_layout.len());
            let defensive_layout = seat_in_geometry(&seats, defensive_layout);
            for (player, slot) in selection.starters.iter().zip(defensive_layout) {
                defensive_lineup.push(LineupSlot {
                    player: player.id.clone(),
                    role: map_position(&slot.position)?,
                    base: slot.base,
                    instructions: role_instructions(
                        team.player_roles
                            .get(&player.id)
                            .unwrap_or(&PlayerRole::Standard),
                    ),
                });
            }
            Some(defensive_lineup)
        }
        None => None,
    };
    if lineup
        .iter()
        .filter(|slot| slot.role == SpatialPosition::Gk)
        .count()
        != 1
    {
        return Err(AdaptationError::NoGoalkeeper {
            team_id: team.id.clone(),
        });
    }
    let mut players = Vec::with_capacity(ids.len());
    for (index, player) in selection
        .starters
        .iter()
        .chain(&selection.bench)
        .enumerate()
    {
        players.push(adapt_player(
            player,
            mindsets.get(&player.id).copied().unwrap_or(0),
            shirts[index],
            lineup
                .iter()
                .find(|slot| slot.player == player.id)
                .is_some_and(|slot| slot.role == SpatialPosition::Gk),
            defaults,
        )?);
    }
    let starter_ids: Vec<String> = selection.starters.iter().map(|p| p.id.clone()).collect();
    let (auto_captain, auto_penalty, auto_free_kick, _) =
        set_piece_takers_among(&selection.starters);
    let choose =
        |saved: &Option<String>, fallback: Option<String>| -> Result<String, AdaptationError> {
            let id = saved
                .as_ref()
                .filter(|id| starter_ids.contains(id))
                .cloned()
                .or(fallback)
                .ok_or_else(|| AdaptationError::InvalidCaptainOrTaker {
                    team_id: team.id.clone(),
                    player_id: String::new(),
                })?;
            Ok(id)
        };
    Ok(SpatialTeam {
        id: team.id.clone(),
        name: team.name.clone(),
        formation: team.formation.clone(),
        out_of_possession_formation: defensive_formation,
        tactics: tactics(&team.play_style, &team.tactics_phase),
        lineup,
        out_of_possession_lineup,
        players,
        bench: selection.bench.iter().map(|p| p.id.clone()).collect(),
        captain: choose(&team.match_roles.captain, auto_captain)?,
        penalty_taker: choose(&team.match_roles.penalty_taker, auto_penalty)?,
        free_kick_taker: choose(&team.match_roles.free_kick_taker, auto_free_kick)?,
        substitution_plan: Vec::new(),
    })
}

fn adapt_player(
    player: &Player,
    mindset: i8,
    shirt_number: u8,
    is_goalkeeper: bool,
    defaults: &mut Vec<AppliedDefault>,
) -> Result<SpatialPlayer, AdaptationError> {
    if player.condition > 100
        || player.morale > 100
        || player.fitness > 100
        || attribute_values(&player.attributes)
            .iter()
            .any(|value| *value > 100)
    {
        return Err(AdaptationError::RatingOutOfBounds {
            player_id: player.id.clone(),
        });
    }
    let natural_position = map_position(&player.natural_position)?;
    let a = &player.attributes;
    // A natural goalkeeper on the bench must be a goalkeeper to the engine too: M12 lets only a
    // player with goalkeeping attributes replace an injured or dismissed keeper.
    let is_goalkeeper = is_goalkeeper || natural_position == SpatialPosition::Gk;
    let goalkeeping = if is_goalkeeper {
        defaults.push(AppliedDefault {
            field: "goalkeeping.one_on_one",
            subject_id: Some(player.id.clone()),
            provenance: "OFM has no source",
            value: "50 (OFM has no source)".into(),
        });
        defaults.push(AppliedDefault {
            field: "goalkeeping.kicking",
            subject_id: Some(player.id.clone()),
            provenance: "OFM has no source",
            value: "50 (OFM has no source)".into(),
        });
        Some(GoalkeeperAttributes {
            reflexes: a.reflexes,
            handling: a.handling,
            aerial_reach: a.aerial,
            one_on_one: 50,
            kicking: 50,
        })
    } else {
        None
    };
    defaults.push(AppliedDefault {
        field: "height_cm",
        subject_id: Some(player.id.clone()),
        provenance: "OFM has no source",
        value: "180".into(),
    });
    defaults.push(AppliedDefault {
        field: "attributes.balance",
        subject_id: Some(player.id.clone()),
        provenance: "M12 applies its neutral default because the field is omitted",
        value: "absent (M12 neutral default 50)".into(),
    });
    Ok(SpatialPlayer {
        id: player.id.clone(),
        name: player.match_name.clone(),
        shirt_number,
        natural_position,
        preferred_foot: match player.footedness {
            Footedness::Left => Foot::Left,
            Footedness::Right => Foot::Right,
            Footedness::Both => Foot::Both,
        },
        height_cm: 180,
        attributes: Attributes {
            pace: a.pace,
            acceleration: a.pace,
            stamina: a.stamina,
            strength: a.strength,
            agility: a.agility,
            jumping: a.aerial,
            passing: a.passing,
            first_touch: weighted(a.dribbling, 65, a.composure, 35),
            dribbling: a.dribbling,
            finishing: a.shooting,
            long_shots: a.shooting,
            crossing: a.passing,
            heading: a.aerial,
            tackling: a.tackling,
            marking: weighted(a.defending, 65, a.positioning, 35),
            vision: a.vision,
            positioning: a.positioning,
            decisions: a.decisions,
            composure: a.composure,
            aggression: a.aggression,
            work_rate: weighted(a.stamina, 70, a.teamwork, 30),
            balance: None,
            goalkeeping,
        },
        condition: Condition {
            fatigue: f32::from(100_u8.saturating_sub(player.condition)) / 100.0,
            morale: player.morale,
            sharpness: player.fitness,
            niggle: 0.0,
            mindset,
        },
    })
}

fn weighted(left: u8, left_weight: u16, right: u8, right_weight: u16) -> u8 {
    ((u16::from(left) * left_weight + u16::from(right) * right_weight + 50) / 100) as u8
}

fn attribute_values(attributes: &domain::player::PlayerAttributes) -> [u8; 19] {
    [
        attributes.pace,
        attributes.stamina,
        attributes.strength,
        attributes.agility,
        attributes.passing,
        attributes.shooting,
        attributes.tackling,
        attributes.dribbling,
        attributes.defending,
        attributes.positioning,
        attributes.vision,
        attributes.decisions,
        attributes.composure,
        attributes.aggression,
        attributes.teamwork,
        attributes.leadership,
        attributes.handling,
        attributes.reflexes,
        attributes.aerial,
    ]
}

fn validate_id(kind: &'static str, id: &str) -> Result<(), AdaptationError> {
    if id.is_empty() {
        Err(AdaptationError::EmptyId { kind })
    } else if id.len() > MAX_ID_LEN {
        Err(AdaptationError::IdTooLong {
            kind,
            id: id.to_string(),
        })
    } else {
        Ok(())
    }
}
fn spatial_seed(game_seed: u64, fixture_id: &str) -> u64 {
    stable_hash(fixture_id.as_bytes(), game_seed) % (MAX_SEED + 1)
}

/// One shirt per player, starters first.
///
/// Numbers the game assigned are honoured first, and only then are free numbers handed out. The
/// reverse order broke on real squads: a world imported without shirts gives a signing the lowest
/// free number (1), and handing out defaults in squad order took that number for an earlier player
/// before the signing was reached, so the whole match failed as a "duplicate shirt". A number held
/// by two players is the game's data being wrong, not a reason to refuse the match: the first
/// holder keeps it, the other is renumbered, and every number made up is reported in `defaults`.
fn shirt_numbers(
    starters: &[&Player],
    bench: &[&Player],
    defaults: &mut Vec<AppliedDefault>,
) -> Vec<u8> {
    let squad: Vec<&Player> = starters.iter().chain(bench).copied().collect();
    let mut used = HashSet::new();
    let mut shirts: Vec<Option<u8>> = Vec::with_capacity(squad.len());
    let mut duplicated = HashSet::new();
    for (index, player) in squad.iter().enumerate() {
        match player.jersey_number {
            Some(number) if used.insert(number) => shirts.push(Some(number)),
            Some(_) => {
                duplicated.insert(index);
                shirts.push(None);
            }
            None => shirts.push(None),
        }
    }
    let mut next = 1_u8;
    let mut result = Vec::with_capacity(squad.len());
    for (index, (player, shirt)) in squad.iter().zip(shirts).enumerate() {
        if let Some(number) = shirt {
            result.push(number);
            continue;
        }
        while used.contains(&next) {
            next = next.saturating_add(1);
        }
        used.insert(next);
        defaults.push(AppliedDefault {
            field: "shirt_number",
            subject_id: Some(player.id.clone()),
            provenance: if duplicated.contains(&index) {
                "OFM jersey_number held by another player of the squad"
            } else {
                "OFM jersey_number missing"
            },
            value: format!("{next} (deterministic generated number)"),
        });
        result.push(next);
    }
    result
}

/// How far across the pitch a seat sits, on the team frame's width (right touchline at 0): the
/// flank a player of that position keeps to, or the middle for any other.
fn seat_flank_y(seat: &OfmPosition) -> f32 {
    match seat {
        OfmPosition::RightBack
        | OfmPosition::RightWingBack
        | OfmPosition::RightMidfielder
        | OfmPosition::RightWinger => 10.0,
        OfmPosition::LeftBack
        | OfmPosition::LeftWingBack
        | OfmPosition::LeftMidfielder
        | OfmPosition::LeftWinger => 58.0,
        _ => 34.0,
    }
}

/// `layout` reordered so that slot `i` is the one of the player picked for `seats[i]`.
///
/// A seat takes the slot of its own name; when the formation has none (a five-zone left midfielder
/// where M12 lays out a left wing back) a flank seat takes the nearest slot on its own flank and a
/// central one the nearest of its group to the middle.
/// Exact matches go first, in layout order, so that a seat without a slot of its name can never
/// take one that belongs to another. Deterministic for a given formation.
fn seat_in_geometry(seats: &[OfmPosition], layout: Vec<GeometrySlot>) -> Vec<GeometrySlot> {
    if seats.len() != layout.len() {
        return layout;
    }
    let mut free: Vec<Option<GeometrySlot>> = layout.into_iter().map(Some).collect();
    let mut seated: Vec<Option<GeometrySlot>> = vec![None; seats.len()];
    for (index, seat) in seats.iter().enumerate() {
        if let Some(slot) = free
            .iter()
            .position(|slot| slot.as_ref().is_some_and(|slot| slot.position == *seat))
        {
            seated[index] = free[slot].take();
        }
    }
    let unseated: Vec<usize> = (0..seats.len()).filter(|i| seated[*i].is_none()).collect();
    for index in unseated {
        let seat = &seats[index];
        let wanted_y = seat_flank_y(seat);
        // A flank seat looks along its touchline, whatever line the formation draws it on.
        let is_flank = (wanted_y - 34.0).abs() > f32::EPSILON;
        let nearest = |same_group: bool| {
            free.iter()
                .enumerate()
                .filter_map(|(at, slot)| slot.as_ref().map(|slot| (at, slot)))
                .filter(|(_, slot)| {
                    slot.position != OfmPosition::Goalkeeper
                        && (!same_group
                            || is_flank
                            || slot.position.to_group_position() == seat.to_group_position())
                })
                .min_by(|(_, a), (_, b)| {
                    (a.base.y - wanted_y)
                        .abs()
                        .total_cmp(&(b.base.y - wanted_y).abs())
                })
                .map(|(at, _)| at)
        };
        if let Some(at) = nearest(true).or_else(|| nearest(false)) {
            seated[index] = free[at].take();
        }
    }
    seated.into_iter().flatten().collect()
}

fn map_position(position: &OfmPosition) -> Result<SpatialPosition, AdaptationError> {
    Ok(match position {
        OfmPosition::Goalkeeper => SpatialPosition::Gk,
        OfmPosition::RightBack => SpatialPosition::Rb,
        OfmPosition::CenterBack | OfmPosition::Defender => SpatialPosition::Cb,
        OfmPosition::LeftBack => SpatialPosition::Lb,
        OfmPosition::RightWingBack => SpatialPosition::Rwb,
        OfmPosition::LeftWingBack => SpatialPosition::Lwb,
        OfmPosition::DefensiveMidfielder => SpatialPosition::Dm,
        OfmPosition::CentralMidfielder | OfmPosition::Midfielder => SpatialPosition::Cm,
        OfmPosition::AttackingMidfielder => SpatialPosition::Am,
        OfmPosition::RightMidfielder => SpatialPosition::Rm,
        OfmPosition::LeftMidfielder => SpatialPosition::Lm,
        OfmPosition::RightWinger => SpatialPosition::Rw,
        OfmPosition::LeftWinger => SpatialPosition::Lw,
        OfmPosition::Striker | OfmPosition::Forward => SpatialPosition::St,
    })
}

/// The I1 role-preset matrix.  M12 v1 does not natively model these roles;
/// the values are input presets, not claims of equivalent engine behaviours.
pub fn role_instructions(role: &PlayerRole) -> PlayerInstructions {
    let (positional_freedom, forward_runs, risk_taking, pressing) = match role {
        PlayerRole::Standard => (50, 50, 50, 50),
        PlayerRole::BallPlayingKeeper => (45, 0, 60, 30),
        PlayerRole::SweeperKeeper => (65, 0, 55, 35),
        PlayerRole::Stopper => (35, 10, 30, 70),
        PlayerRole::CoverCB => (35, 15, 35, 35),
        PlayerRole::BallPlayingCB => (50, 15, 65, 35),
        PlayerRole::AttackingFB => (65, 75, 55, 65),
        PlayerRole::DefensiveFB => (25, 20, 30, 55),
        PlayerRole::InvertedFB => (70, 55, 60, 55),
        PlayerRole::WingBack => (75, 85, 55, 65),
        PlayerRole::AnchorMan => (20, 10, 35, 55),
        PlayerRole::BallWinner => (55, 30, 40, 85),
        PlayerRole::DeepLyingPlaymaker => (60, 25, 75, 50),
        PlayerRole::BoxToBox => (70, 70, 60, 70),
        PlayerRole::Carrilero => (65, 55, 45, 60),
        PlayerRole::Mezzala => (75, 75, 70, 60),
        PlayerRole::AdvancedPlaymaker => (80, 50, 85, 45),
        PlayerRole::ShadowStriker => (80, 85, 75, 65),
        PlayerRole::WideForward => (70, 75, 70, 65),
        PlayerRole::InsideForward => (75, 85, 75, 65),
        PlayerRole::InvertedWinger => (80, 70, 85, 50),
        PlayerRole::Poacher => (55, 95, 60, 40),
        PlayerRole::TargetMan => (45, 60, 50, 55),
        PlayerRole::DeepLyingForward => (75, 60, 75, 55),
        PlayerRole::False9 => (90, 50, 85, 55),
        PlayerRole::PressingForward => (65, 85, 60, 90),
        PlayerRole::CompleteForward => (75, 80, 75, 75),
    };
    PlayerInstructions {
        positional_freedom,
        forward_runs,
        risk_taking,
        pressing,
    }
}

pub fn tactics(style: &PlayStyle, phase: &TacticsPhaseSettings) -> Tactics {
    let bounded = |value: i16| value.clamp(0, 100) as u8;
    let transition_pressing = match phase.counter_press_duration {
        CounterPressDuration::None => -8,
        CounterPressDuration::Short => 0,
        CounterPressDuration::Long => 8,
    };
    let marking_pressing = match phase.marking_style {
        MarkingStyle::Zonal => 0,
        MarkingStyle::Mixed => 3,
        MarkingStyle::ManToMan => 6,
    };
    let shape_width = match phase.defensive_shape {
        DefensiveShape::Stretched => 8,
        DefensiveShape::Normal => 0,
        DefensiveShape::Compact => -8,
    };
    let break_speed = match phase.break_speed {
        BreakSpeed::Slow => -10,
        BreakSpeed::Medium => 0,
        BreakSpeed::Fast => 10,
    };
    Tactics {
        mentality: match style {
            PlayStyle::Defensive => 30,
            PlayStyle::Counter => 45,
            PlayStyle::Balanced => 50,
            PlayStyle::Possession => 55,
            PlayStyle::HighPress => 60,
            PlayStyle::Attacking => 70,
        },
        pressing: bounded(
            match phase.pressing_intensity {
                PressingIntensity::Passive => 25,
                PressingIntensity::Medium => 55,
                PressingIntensity::Aggressive => 85,
            } + transition_pressing
                + marking_pressing,
        ),
        line_height: match phase.defensive_line {
            DefensiveLine::VeryLow => 10,
            DefensiveLine::Low => 35,
            DefensiveLine::Medium => 60,
            DefensiveLine::High => 85,
        },
        width: bounded(
            match phase.width {
                PitchWidth::Narrow => 25,
                PitchWidth::Normal => 50,
                PitchWidth::Wide => 75,
            } + shape_width,
        ),
        tempo: bounded(
            match phase.tempo {
                Tempo::Patient => 30,
                Tempo::Direct => 70,
            } + break_speed,
        ),
        directness: bounded(
            match phase.build_up_style {
                BuildUpStyle::Short => 25,
                BuildUpStyle::Mixed => 50,
                BuildUpStyle::Long => 75,
            } + break_speed,
        ),
    }
}

fn unrepresented_tactics(selection: &MatchSelection<'_>) -> Vec<UnrepresentedTactic> {
    let _ = selection;
    Vec::new()
}

#[derive(Debug, Clone, PartialEq)]
pub struct GeometrySlot {
    pub position: OfmPosition,
    pub base: Point,
}

/// Deterministic 105×68m team-frame layouts for every formation exposed by OFM.
pub fn formation_geometry(formation: &str) -> Result<Vec<GeometrySlot>, AdaptationError> {
    let (lines, positions): (&[usize], &[&[OfmPosition]]) = match formation {
        "4-4-2" => (
            &[4, 4, 2],
            &[
                &[
                    OfmPosition::RightBack,
                    OfmPosition::CenterBack,
                    OfmPosition::CenterBack,
                    OfmPosition::LeftBack,
                ],
                &[
                    OfmPosition::RightMidfielder,
                    OfmPosition::CentralMidfielder,
                    OfmPosition::CentralMidfielder,
                    OfmPosition::LeftMidfielder,
                ],
                &[OfmPosition::Striker, OfmPosition::Striker],
            ],
        ),
        "4-3-3" => (
            &[4, 3, 3],
            &[
                &[
                    OfmPosition::RightBack,
                    OfmPosition::CenterBack,
                    OfmPosition::CenterBack,
                    OfmPosition::LeftBack,
                ],
                &[
                    OfmPosition::CentralMidfielder,
                    OfmPosition::CentralMidfielder,
                    OfmPosition::CentralMidfielder,
                ],
                &[
                    OfmPosition::RightWinger,
                    OfmPosition::Striker,
                    OfmPosition::LeftWinger,
                ],
            ],
        ),
        "3-5-2" => (
            &[3, 5, 2],
            &[
                &[
                    OfmPosition::CenterBack,
                    OfmPosition::CenterBack,
                    OfmPosition::CenterBack,
                ],
                &[
                    OfmPosition::RightWingBack,
                    OfmPosition::CentralMidfielder,
                    OfmPosition::CentralMidfielder,
                    OfmPosition::CentralMidfielder,
                    OfmPosition::LeftWingBack,
                ],
                &[OfmPosition::Striker, OfmPosition::Striker],
            ],
        ),
        "4-5-1" => (
            &[4, 5, 1],
            &[
                &[
                    OfmPosition::RightBack,
                    OfmPosition::CenterBack,
                    OfmPosition::CenterBack,
                    OfmPosition::LeftBack,
                ],
                &[
                    OfmPosition::RightMidfielder,
                    OfmPosition::CentralMidfielder,
                    OfmPosition::CentralMidfielder,
                    OfmPosition::CentralMidfielder,
                    OfmPosition::LeftMidfielder,
                ],
                &[OfmPosition::Striker],
            ],
        ),
        "4-2-3-1" => (
            &[4, 2, 3, 1],
            &[
                &[
                    OfmPosition::RightBack,
                    OfmPosition::CenterBack,
                    OfmPosition::CenterBack,
                    OfmPosition::LeftBack,
                ],
                &[
                    OfmPosition::DefensiveMidfielder,
                    OfmPosition::DefensiveMidfielder,
                ],
                &[
                    OfmPosition::RightWinger,
                    OfmPosition::AttackingMidfielder,
                    OfmPosition::LeftWinger,
                ],
                &[OfmPosition::Striker],
            ],
        ),
        "3-4-3" => (
            &[3, 4, 3],
            &[
                &[
                    OfmPosition::CenterBack,
                    OfmPosition::CenterBack,
                    OfmPosition::CenterBack,
                ],
                &[
                    OfmPosition::RightMidfielder,
                    OfmPosition::CentralMidfielder,
                    OfmPosition::CentralMidfielder,
                    OfmPosition::LeftMidfielder,
                ],
                &[
                    OfmPosition::RightWinger,
                    OfmPosition::Striker,
                    OfmPosition::LeftWinger,
                ],
            ],
        ),
        "5-3-2" => (
            &[5, 3, 2],
            &[
                &[
                    OfmPosition::RightWingBack,
                    OfmPosition::CenterBack,
                    OfmPosition::CenterBack,
                    OfmPosition::CenterBack,
                    OfmPosition::LeftWingBack,
                ],
                &[
                    OfmPosition::CentralMidfielder,
                    OfmPosition::CentralMidfielder,
                    OfmPosition::CentralMidfielder,
                ],
                &[OfmPosition::Striker, OfmPosition::Striker],
            ],
        ),
        "4-1-4-1" => (
            &[4, 1, 4, 1],
            &[
                &[
                    OfmPosition::RightBack,
                    OfmPosition::CenterBack,
                    OfmPosition::CenterBack,
                    OfmPosition::LeftBack,
                ],
                &[OfmPosition::DefensiveMidfielder],
                &[
                    OfmPosition::RightMidfielder,
                    OfmPosition::CentralMidfielder,
                    OfmPosition::CentralMidfielder,
                    OfmPosition::LeftMidfielder,
                ],
                &[OfmPosition::Striker],
            ],
        ),
        _ => return Err(AdaptationError::UnsupportedFormation(formation.to_string())),
    };
    let mut slots = vec![GeometrySlot {
        position: OfmPosition::Goalkeeper,
        base: Point { x: 5.0, y: 34.0 },
    }];
    // The depths M12's reference 4-4-2 was calibrated with (defence 24-28 m, midfield 46-50 m, attack
    // 70 m from the own goal line). A formation laid out shallower than the reference changes how
    // much space the engine's block leaves behind it, so these are not cosmetic.
    let x_rows: Vec<f32> = if lines.len() == 3 {
        vec![26.0, 48.0, 70.0]
    } else {
        vec![26.0, 40.0, 54.0, 70.0]
    };
    for ((count, row), x) in lines.iter().zip(positions).zip(x_rows) {
        for (index, position) in row.iter().enumerate().take(*count) {
            slots.push(GeometrySlot {
                position: position.clone(),
                base: Point {
                    x,
                    y: spread_y(*count, index),
                },
            });
        }
    }
    Ok(slots)
}
/// Lateral position of `index` among `count` players of one line: evenly spaced about the pitch centre,
/// at most 16 m apart, so a pair of strikers stands at y = 26 and 42 and only a line of five or more
/// reaches the flanks (y = 8 and 60).
fn spread_y(count: usize, index: usize) -> f32 {
    if count == 1 {
        return 34.0;
    }
    let pitch = (52.0 / (count - 1) as f32).min(16.0);
    34.0 + (index as f32 - (count - 1) as f32 / 2.0) * pitch
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::uniform_attributes;
    use domain::{
        league::{FixtureCompetition, FixtureStatus},
        player::Position,
        team::{BreakSpeed, CounterPressDuration, DefensiveShape, MarkingStyle, Team},
    };

    fn player(id: &str, position: Position, value: u8) -> Player {
        let mut player = Player::new(
            id.into(),
            id.into(),
            id.into(),
            "2000-01-01".into(),
            "GB".into(),
            position,
            uniform_attributes(value),
        );
        player.team_id = Some("home".into());
        player.jersey_number = Some(id.trim_start_matches('p').parse().unwrap_or(99));
        player
    }
    fn fixture() -> Fixture {
        Fixture {
            id: "fixture-1".into(),
            competition_id: "league".into(),
            matchday: 1,
            date: "2030-01-01".into(),
            home_team_id: "home".into(),
            away_team_id: "away".into(),
            competition: FixtureCompetition::League,
            status: FixtureStatus::Scheduled,
            result: None,
            postponement: None,
        }
    }
    fn selection() -> (Fixture, Team, Team, Vec<Player>, Vec<Player>) {
        let fixture = fixture();
        let home = Team::new(
            "home".into(),
            "Home".into(),
            "H".into(),
            "GB".into(),
            "H".into(),
            "H".into(),
            1,
        );
        let away = Team::new(
            "away".into(),
            "Away".into(),
            "A".into(),
            "GB".into(),
            "A".into(),
            "A".into(),
            1,
        );
        let mut home_players: Vec<Player> = formation_geometry("4-4-2")
            .unwrap()
            .iter()
            .enumerate()
            .map(|(i, slot)| player(&format!("p{i}"), slot.position.clone(), 60))
            .collect();
        let mut away_players: Vec<Player> = formation_geometry("4-4-2")
            .unwrap()
            .iter()
            .enumerate()
            .map(|(i, slot)| {
                let mut p = player(&format!("a{i}"), slot.position.clone(), 60);
                p.team_id = Some("away".into());
                p.jersey_number = Some((i + 20) as u8);
                p
            })
            .collect();
        home_players.push(player("p11", Position::Forward, 61));
        away_players.push({
            let mut p = player("a11", Position::Forward, 61);
            p.team_id = Some("away".into());
            p.jersey_number = Some(31);
            p
        });
        (fixture, home, away, home_players, away_players)
    }
    fn adapted<'a>(
        fixture: &'a Fixture,
        home: &'a Team,
        away: &'a Team,
        home_players: &'a [Player],
        away_players: &'a [Player],
    ) -> Result<AdaptedMatch, AdaptationError> {
        adapted_at(fixture, home, away, home_players, away_players, false)
    }

    fn adapted_at<'a>(
        fixture: &'a Fixture,
        home: &'a Team,
        away: &'a Team,
        home_players: &'a [Player],
        away_players: &'a [Player],
        neutral_venue: bool,
    ) -> Result<AdaptedMatch, AdaptationError> {
        adapt(MatchSelection {
            prior_leg_goals: None,
            mindsets: Default::default(),
            fixture,
            game_seed: 42,
            neutral_venue,
            allow_extra_time: false,
            home: TeamSelection {
                team: home,
                starters: home_players[..11].iter().collect(),
                bench: home_players[11..].iter().collect(),
            },
            away: TeamSelection {
                team: away,
                starters: away_players[..11].iter().collect(),
                bench: away_players[11..].iter().collect(),
            },
        })
    }

    /// Given a normal home match and the same fixture played at a neutral venue (a final)
    /// When each is adapted
    /// Then the home match tells M12 there is a home ground (0.5, as every match always did) and
    ///   the neutral one tells it there is none (0.0): a final's "home" side is a bracket label.
    #[test]
    fn a_neutral_venue_tells_the_engine_there_is_no_home_ground() {
        let (fixture, home, away, hp, ap) = selection();
        let normal = adapted_at(&fixture, &home, &away, &hp, &ap, false).unwrap();
        let neutral = adapted_at(&fixture, &home, &away, &hp, &ap, true).unwrap();
        assert_eq!(normal.input.config.home_advantage, 0.5);
        assert_eq!(neutral.input.config.home_advantage, 0.0);
        assert_ne!(normal.input_digest, neutral.input_digest);
    }

    /// Given a final OFM lineup, when adapted, then every identity and composition is retained.
    #[test]
    fn the_adapter_keeps_fixture_team_player_xi_bench_and_set_piece_ids() {
        let (fixture, home, away, hp, ap) = selection();
        let result = adapted(&fixture, &home, &away, &hp, &ap).unwrap();
        assert_eq!(result.input.match_id, "fixture-1");
        assert_eq!(result.input.home.lineup.len(), 11);
        assert_eq!(result.input.home.bench, ["p11"]);
        assert_eq!(result.input.home.players[0].id, "p0");
        assert!(result.input.config.seed <= MAX_SEED);
    }

    /// Given a bench that holds a natural goalkeeper and an outfield player,
    /// When the match is adapted for M12,
    /// Then the spare goalkeeper carries goalkeeping attributes (so the engine can bring him on
    /// for an injured or dismissed keeper) and the outfield player does not.
    #[test]
    fn a_goalkeeper_on_the_bench_is_adapted_as_a_goalkeeper() {
        let (fixture, home, away, mut hp, ap) = selection();
        hp.push(player("p12", Position::Goalkeeper, 60));
        let result = adapted(&fixture, &home, &away, &hp, &ap).unwrap();
        let attributes = |id: &str| {
            result
                .input
                .home
                .players
                .iter()
                .find(|p| p.id == id)
                .map(|p| p.attributes.goalkeeping.is_some())
        };
        assert_eq!(attributes("p0"), Some(true), "the starting keeper");
        assert_eq!(
            attributes("p12"),
            Some(true),
            "the spare keeper on the bench"
        );
        assert_eq!(attributes("p11"), Some(false), "an outfield substitute");
    }

    /// Given a club with distinct possession and defensive formations
    /// When its final XI is adapted for M12
    /// Then both shapes retain the same player order and expose different anchors.
    #[test]
    fn the_adapter_sends_a_slot_aligned_defensive_shape_to_m12() {
        let (fixture, mut home, away, hp, ap) = selection();
        home.out_of_possession_formation = "5-3-2".into();

        let result = adapted(&fixture, &home, &away, &hp, &ap).unwrap();
        let defensive_lineup = result.input.home.out_of_possession_lineup.as_ref().unwrap();

        assert_eq!(
            result.input.home.out_of_possession_formation.as_deref(),
            Some("5-3-2")
        );
        assert_eq!(defensive_lineup.len(), 11);
        assert_eq!(
            defensive_lineup
                .iter()
                .map(|slot| &slot.player)
                .collect::<Vec<_>>(),
            result
                .input
                .home
                .lineup
                .iter()
                .map(|slot| &slot.player)
                .collect::<Vec<_>>()
        );
        assert_ne!(defensive_lineup[4].base, result.input.home.lineup[4].base);
    }
    /// Given I1 proxy inputs, when attributes are adapted, then the documented rounded formula is used.
    #[test]
    fn every_direct_and_proxy_attribute_is_bounded_and_uses_the_i1_formula() {
        let (fixture, home, away, mut hp, ap) = selection();
        hp[0].attributes.dribbling = 60;
        hp[0].attributes.composure = 80;
        hp[0].attributes.defending = 20;
        hp[0].attributes.positioning = 80;
        hp[0].attributes.stamina = 70;
        hp[0].attributes.teamwork = 40;
        let attributes = &adapted(&fixture, &home, &away, &hp, &ap)
            .unwrap()
            .input
            .home
            .players[0]
            .attributes;
        assert_eq!(attributes.first_touch, 67);
        assert_eq!(attributes.marking, 41);
        assert_eq!(attributes.work_rate, 61);
        assert_eq!(attributes.acceleration, hp[0].attributes.pace);
        assert!(
            attributes_values(attributes)
                .iter()
                .all(|value| *value <= 100)
        );
    }
    fn attributes_values(a: &Attributes) -> [u8; 21] {
        [
            a.pace,
            a.acceleration,
            a.stamina,
            a.strength,
            a.agility,
            a.jumping,
            a.passing,
            a.first_touch,
            a.dribbling,
            a.finishing,
            a.long_shots,
            a.crossing,
            a.heading,
            a.tackling,
            a.marking,
            a.vision,
            a.positioning,
            a.decisions,
            a.composure,
            a.aggression,
            a.work_rate,
        ]
    }
    /// Given every OFM role, when projected, then each has a bounded deterministic preset.
    #[test]
    fn all_twenty_seven_roles_have_bounded_presets() {
        let roles = [
            PlayerRole::Standard,
            PlayerRole::BallPlayingKeeper,
            PlayerRole::SweeperKeeper,
            PlayerRole::Stopper,
            PlayerRole::CoverCB,
            PlayerRole::BallPlayingCB,
            PlayerRole::AttackingFB,
            PlayerRole::DefensiveFB,
            PlayerRole::InvertedFB,
            PlayerRole::WingBack,
            PlayerRole::AnchorMan,
            PlayerRole::BallWinner,
            PlayerRole::DeepLyingPlaymaker,
            PlayerRole::BoxToBox,
            PlayerRole::Carrilero,
            PlayerRole::Mezzala,
            PlayerRole::AdvancedPlaymaker,
            PlayerRole::ShadowStriker,
            PlayerRole::WideForward,
            PlayerRole::InsideForward,
            PlayerRole::InvertedWinger,
            PlayerRole::Poacher,
            PlayerRole::TargetMan,
            PlayerRole::DeepLyingForward,
            PlayerRole::False9,
            PlayerRole::PressingForward,
            PlayerRole::CompleteForward,
        ];
        assert_eq!(roles.len(), 27);
        for role in roles {
            let i = role_instructions(&role);
            assert!(
                [
                    i.positional_freedom,
                    i.forward_runs,
                    i.risk_taking,
                    i.pressing
                ]
                .iter()
                .all(|value| *value <= 100)
            );
        }
    }
    /// Given every represented tactical option, when projected, then it is stable; absent concepts are metadata.
    #[test]
    fn all_nine_tactical_settings_are_projected_or_reported() {
        let (fixture, mut home, away, hp, ap) = selection();
        home.tactics_phase.build_up_style = BuildUpStyle::Long;
        home.tactics_phase.width = PitchWidth::Wide;
        home.tactics_phase.tempo = Tempo::Patient;
        home.tactics_phase.defensive_line = DefensiveLine::High;
        home.tactics_phase.pressing_intensity = PressingIntensity::Aggressive;
        home.tactics_phase.defensive_shape = DefensiveShape::Compact;
        home.tactics_phase.marking_style = MarkingStyle::ManToMan;
        home.tactics_phase.counter_press_duration = CounterPressDuration::Long;
        home.tactics_phase.break_speed = BreakSpeed::Fast;
        let result = adapted(&fixture, &home, &away, &hp, &ap).unwrap();
        assert_eq!(
            result.input.home.tactics,
            Tactics {
                mentality: 50,
                pressing: 99,
                line_height: 85,
                width: 67,
                tempo: 40,
                directness: 85
            }
        );
        assert!(result.metadata.unrepresented_tactics.is_empty());
    }
    /// Given every value of each tactical setting, when adapted, then every
    /// setting changes a bounded M12 team-tactics input.
    #[test]
    fn every_tactical_setting_variant_is_covered() {
        let phase = TacticsPhaseSettings::default();
        for (value, expected) in [
            (BuildUpStyle::Short, 25),
            (BuildUpStyle::Mixed, 50),
            (BuildUpStyle::Long, 75),
        ] {
            let mut phase = phase.clone();
            phase.build_up_style = value;
            assert_eq!(tactics(&PlayStyle::Balanced, &phase).directness, expected);
        }
        for (value, expected) in [
            (PitchWidth::Narrow, 25),
            (PitchWidth::Normal, 50),
            (PitchWidth::Wide, 75),
        ] {
            let mut phase = phase.clone();
            phase.width = value;
            assert_eq!(tactics(&PlayStyle::Balanced, &phase).width, expected);
        }
        for (value, expected) in [(Tempo::Patient, 30), (Tempo::Direct, 70)] {
            let mut phase = phase.clone();
            phase.tempo = value;
            assert_eq!(tactics(&PlayStyle::Balanced, &phase).tempo, expected);
        }
        for (value, expected) in [
            (DefensiveLine::VeryLow, 10),
            (DefensiveLine::Low, 35),
            (DefensiveLine::Medium, 60),
            (DefensiveLine::High, 85),
        ] {
            let mut phase = phase.clone();
            phase.defensive_line = value;
            assert_eq!(tactics(&PlayStyle::Balanced, &phase).line_height, expected);
        }
        for (value, expected) in [
            (PressingIntensity::Passive, 17),
            (PressingIntensity::Medium, 47),
            (PressingIntensity::Aggressive, 77),
        ] {
            let mut phase = phase.clone();
            phase.pressing_intensity = value;
            assert_eq!(tactics(&PlayStyle::Balanced, &phase).pressing, expected);
        }
        for (style, expected) in [
            (PlayStyle::Defensive, 30),
            (PlayStyle::Counter, 45),
            (PlayStyle::Balanced, 50),
            (PlayStyle::Possession, 55),
            (PlayStyle::HighPress, 60),
            (PlayStyle::Attacking, 70),
        ] {
            assert_eq!(tactics(&style, &phase).mentality, expected);
        }
        for (value, expected) in [
            (DefensiveShape::Stretched, 58),
            (DefensiveShape::Normal, 50),
            (DefensiveShape::Compact, 42),
        ] {
            let mut phase = phase.clone();
            phase.defensive_shape = value;
            assert_eq!(tactics(&PlayStyle::Balanced, &phase).width, expected);
        }
        for (value, expected) in [
            (MarkingStyle::Zonal, 47),
            (MarkingStyle::Mixed, 50),
            (MarkingStyle::ManToMan, 53),
        ] {
            let mut phase = phase.clone();
            phase.marking_style = value;
            assert_eq!(tactics(&PlayStyle::Balanced, &phase).pressing, expected);
        }
        for (value, expected) in [
            (CounterPressDuration::None, 47),
            (CounterPressDuration::Short, 55),
            (CounterPressDuration::Long, 63),
        ] {
            let mut phase = phase.clone();
            phase.counter_press_duration = value;
            assert_eq!(tactics(&PlayStyle::Balanced, &phase).pressing, expected);
        }
        for (value, expected) in [
            (BreakSpeed::Slow, (60, 40)),
            (BreakSpeed::Medium, (70, 50)),
            (BreakSpeed::Fast, (80, 60)),
        ] {
            let mut phase = phase.clone();
            phase.break_speed = value;
            let projected = tactics(&PlayStyle::Balanced, &phase);
            assert_eq!((projected.tempo, projected.directness), expected);
        }
    }

    /// Given two contrasting saved tactical blueprints, when adapted for M12,
    /// then their bounded team-tactics inputs are materially distinct.
    #[test]
    fn contrasting_preset_blueprints_produce_distinct_bounded_m12_inputs() {
        let park_the_bus = TacticsPhaseSettings {
            width: PitchWidth::Narrow,
            defensive_line: DefensiveLine::VeryLow,
            pressing_intensity: PressingIntensity::Passive,
            defensive_shape: DefensiveShape::Compact,
            ..TacticsPhaseSettings::default()
        };
        let fast_transition = TacticsPhaseSettings {
            pressing_intensity: PressingIntensity::Aggressive,
            counter_press_duration: CounterPressDuration::Short,
            break_speed: BreakSpeed::Fast,
            ..TacticsPhaseSettings::default()
        };

        let defensive = tactics(&PlayStyle::Defensive, &park_the_bus);
        let transition = tactics(&PlayStyle::Counter, &fast_transition);

        assert_ne!(defensive, transition);
        assert!(defensive.line_height < transition.line_height);
        assert!(defensive.width < transition.width);
        assert!(defensive.pressing < transition.pressing);
        assert!(defensive.tempo < transition.tempo);
        for value in [
            defensive.mentality,
            defensive.pressing,
            defensive.line_height,
            defensive.width,
            defensive.tempo,
            defensive.directness,
            transition.mentality,
            transition.pressing,
            transition.line_height,
            transition.width,
            transition.tempo,
            transition.directness,
        ] {
            assert!(value <= 100);
        }
    }
    /// Given generated adapter values, when defaults are reported, then every
    /// imputation names both its recipient and its source limitation.
    #[test]
    fn all_imputed_values_have_explicit_player_provenance() {
        let (fixture, home, away, hp, ap) = selection();
        let result = adapted(&fixture, &home, &away, &hp, &ap).unwrap();
        assert!(
            result
                .metadata
                .defaults
                .iter()
                .all(|default| { default.subject_id.is_some() && !default.provenance.is_empty() })
        );
        assert!(result.metadata.defaults.iter().any(|default| {
            default.field == "height_cm" && default.subject_id.as_deref() == Some("p0")
        }));
    }
    /// Given every formation exposed by OFM, when laid out, then it has eleven in-bounds positions and one goalkeeper.
    #[test]
    fn every_supported_formation_has_valid_deterministic_geometry() {
        for formation in [
            "4-4-2", "4-3-3", "3-5-2", "4-5-1", "4-2-3-1", "3-4-3", "5-3-2", "4-1-4-1",
        ] {
            let slots = formation_geometry(formation).unwrap();
            assert_eq!(slots.len(), 11);
            assert_eq!(
                slots
                    .iter()
                    .filter(|slot| slot.position == Position::Goalkeeper)
                    .count(),
                1
            );
            assert!(
                slots.iter().all(|slot| (0.0..=105.0).contains(&slot.base.x)
                    && (0.0..=68.0).contains(&slot.base.y))
            );
            assert_eq!(slots, formation_geometry(formation).unwrap());
        }
    }
    fn slots_of(formation: &str, position: Position) -> Vec<Point> {
        formation_geometry(formation)
            .unwrap()
            .into_iter()
            .filter(|slot| slot.position == position)
            .map(|slot| slot.base)
            .collect()
    }

    /// Given the 4-4-2, when laid out, then the pair of strikers stands centrally, not on the touchlines.
    /// Run F4.4: the spread used to put two strikers at y = 8 and 60, which with the line depths below
    /// moved a career match from 3.3 to about 5.9 goals.
    #[test]
    fn the_two_strikers_of_a_four_four_two_stand_centrally() {
        let strikers = slots_of("4-4-2", Position::Striker);
        assert_eq!(
            strikers.iter().map(|p| (p.x, p.y)).collect::<Vec<_>>(),
            vec![(70.0, 26.0), (70.0, 42.0)]
        );
    }

    /// Given the 4-4-2, when laid out, then the lines sit at the depths M12's reference 4-4-2 was
    /// calibrated with (defence 26 m, midfield 48 m) and the back four at y = 10, 26, 42, 58.
    #[test]
    fn a_four_four_two_has_the_reference_line_depths() {
        let slots = formation_geometry("4-4-2").unwrap();
        let back: Vec<_> = slots
            .iter()
            .filter(|slot| {
                matches!(
                    slot.position,
                    Position::RightBack | Position::CenterBack | Position::LeftBack
                )
            })
            .collect();
        assert_eq!(
            back.iter()
                .map(|s| (s.base.x, s.base.y))
                .collect::<Vec<_>>(),
            vec![(26.0, 10.0), (26.0, 26.0), (26.0, 42.0), (26.0, 58.0)]
        );
        let mids = slots_of("4-4-2", Position::CentralMidfielder);
        assert_eq!(
            mids.iter().map(|p| (p.x, p.y)).collect::<Vec<_>>(),
            vec![(48.0, 26.0), (48.0, 42.0)]
        );
    }

    /// Given formations with a line of three and of five, and one with four lines, when laid out, then
    /// three stand at y = 18, 34, 50, five reach the flanks (8 and 60), and the four-line formations use
    /// the depths 26 / 40 / 54 / 70.
    #[test]
    fn lines_of_three_and_five_and_four_line_formations_are_laid_out_symmetrically() {
        let centre_backs = slots_of("3-5-2", Position::CenterBack);
        assert_eq!(
            centre_backs.iter().map(|p| p.y).collect::<Vec<_>>(),
            vec![18.0, 34.0, 50.0]
        );
        let mids = formation_geometry("3-5-2").unwrap();
        let midfield_y: Vec<f32> = mids[4..9].iter().map(|slot| slot.base.y).collect();
        assert_eq!(midfield_y.first().copied(), Some(8.0));
        assert_eq!(midfield_y.last().copied(), Some(60.0));
        let slots = formation_geometry("4-2-3-1").unwrap();
        let xs: Vec<f32> = [1usize, 5, 7, 10]
            .iter()
            .map(|&i| slots[i].base.x)
            .collect();
        assert_eq!(xs, vec![26.0, 40.0, 54.0, 70.0]);
        for formation in ["3-4-3", "4-3-3"] {
            let attack = formation_geometry(formation).unwrap();
            assert_eq!(attack.last().map(|slot| slot.base.x), Some(70.0));
        }
    }

    /// Given identical OFM inputs, when adapted twice, then JSON and digest are reproducible.
    #[test]
    fn adaptation_json_and_digest_are_reproducible() {
        let (fixture, home, away, hp, ap) = selection();
        let first = adapted(&fixture, &home, &away, &hp, &ap).unwrap();
        let second = adapted(&fixture, &home, &away, &hp, &ap).unwrap();
        assert_eq!(
            serde_json::to_string(&first.input).unwrap(),
            serde_json::to_string(&second.input).unwrap()
        );
        assert_eq!(first.input_digest, second.input_digest);
    }
    /// Given invalid final compositions, when adapted, then no partial input is produced.
    #[test]
    fn invalid_or_missing_ofm_data_is_rejected() {
        let (fixture, home, away, hp, ap) = selection();
        assert!(matches!(
            adapt(MatchSelection {
                prior_leg_goals: None,
                mindsets: Default::default(),
                fixture: &fixture,
                game_seed: 1,
                neutral_venue: false,
                allow_extra_time: false,
                home: TeamSelection {
                    team: &home,
                    starters: hp[..10].iter().collect(),
                    bench: vec![]
                },
                away: TeamSelection {
                    team: &away,
                    starters: ap[..11].iter().collect(),
                    bench: vec![]
                }
            }),
            Err(AdaptationError::WrongStarterCount { .. })
        ));
        let mut bad = fixture.clone();
        bad.id.clear();
        assert!(matches!(
            adapted(&bad, &home, &away, &hp, &ap),
            Err(AdaptationError::EmptyId { .. })
        ));
        let mut invalid_players = hp.clone();
        invalid_players[0].condition = 101;
        assert!(matches!(
            adapted(&fixture, &home, &away, &invalid_players, &ap),
            Err(AdaptationError::RatingOutOfBounds { .. })
        ));
    }
    fn shirts_of(team: &SpatialTeam) -> Vec<u8> {
        team.players
            .iter()
            .map(|player| player.shirt_number)
            .collect()
    }

    /// Given a squad imported without shirt numbers in which one player, signed later, was given
    /// number 3 (the lowest free number of a squad that had none)
    /// When the match is adapted
    /// Then the unnumbered players are numbered around him instead of the whole match failing
    /// with a duplicate number, and he keeps number 3.
    #[test]
    fn a_player_with_a_shirt_among_unnumbered_players_does_not_abort_the_match() {
        let (fixture, home, away, mut hp, ap) = selection();
        for player in &mut hp {
            player.jersey_number = None;
        }
        hp[11].jersey_number = Some(3);

        let result = adapted(&fixture, &home, &away, &hp, &ap)
            .expect("explicit shirt numbers are reserved before defaults are handed out");

        let shirts = shirts_of(&result.input.home);
        assert_eq!(shirts[11], 3, "the explicit number is kept");
        let unique: HashSet<_> = shirts.iter().collect();
        assert_eq!(
            unique.len(),
            shirts.len(),
            "every shirt is distinct: {shirts:?}"
        );
        assert!(
            result
                .metadata
                .defaults
                .iter()
                .any(|default| default.field == "shirt_number"),
            "the numbers made up are reported, not hidden"
        );
    }

    /// Given two players of one squad holding the same shirt number
    /// When the match is adapted
    /// Then the first keeps it, the second is renumbered and the change is reported.
    #[test]
    fn two_players_with_the_same_shirt_are_renumbered_not_fatal() {
        let (fixture, home, away, mut hp, ap) = selection();
        hp[5].jersey_number = Some(7);
        hp[6].jersey_number = Some(7);

        let result = adapted(&fixture, &home, &away, &hp, &ap)
            .expect("a duplicated shirt is repaired for the match, not fatal");

        let shirts = shirts_of(&result.input.home);
        assert_eq!(shirts[5], 7, "the first holder keeps the number");
        assert_ne!(shirts[6], 7);
        let unique: HashSet<_> = shirts.iter().collect();
        assert_eq!(unique.len(), shirts.len(), "{shirts:?}");
        assert!(result.metadata.defaults.iter().any(|default| {
            default.field == "shirt_number" && default.subject_id.as_deref() == Some("p6")
        }));
    }

    /// A home eleven seated by the five-zone engine's own list of slots for `formation` (entry `i`
    /// is the player picked for slot `i`, with that slot's natural position), adapted for M12.
    fn adapted_in(formation: &str) -> AdaptedMatch {
        let (fixture, mut home, away, _, away_players) = selection();
        home.formation = formation.to_string();
        let seats = crate::player_rating::formation_slots(formation);
        let mut home_players: Vec<Player> = seats
            .iter()
            .enumerate()
            .map(|(i, seat)| player(&format!("p{i}"), seat.clone(), 60))
            .collect();
        home_players.push(player("p11", Position::Forward, 61));
        adapted(&fixture, &home, &away, &home_players, &away_players).unwrap()
    }

    /// Given every formation the game offers, with a player picked for each slot of the list the
    ///   five-zone engine and the squad model read
    /// When the eleven is adapted for M12, whose geometry lists the same slots in its own order
    /// Then each player stands on the slot of his own seat: a left back is not put on the right
    ///      because M12 lays the right flank out first. The slots were once paired by index.
    #[test]
    fn every_starter_stands_on_the_geometry_slot_of_his_own_seat() {
        for formation in crate::player_rating::FORMATIONS {
            let geometry = formation_geometry(formation).unwrap();
            let seats = crate::player_rating::formation_slots(formation);
            let result = adapted_in(formation);
            for (i, seat) in seats.iter().enumerate() {
                let same_seat: Vec<&GeometrySlot> = geometry
                    .iter()
                    .filter(|slot| slot.position == *seat)
                    .collect();
                let lineup = &result.input.home.lineup[i];
                assert_eq!(
                    lineup.player,
                    format!("p{i}"),
                    "{formation} keeps the order named"
                );
                if let [only] = same_seat.as_slice() {
                    assert_eq!(
                        lineup.base, only.base,
                        "{formation}: the player picked for {seat:?} is not on the {seat:?} slot"
                    );
                    assert_eq!(
                        lineup.role,
                        map_position(seat).unwrap(),
                        "{formation} {seat:?}"
                    );
                }
            }
        }
    }

    /// Given a 3-5-2, whose five-zone seats name a left and a right midfielder where M12 lays out
    ///   a left and a right wing back
    /// When the eleven is adapted
    /// Then the left midfielder takes the left wing back's slot and the right midfielder the
    ///      right's: with no slot of his own name, a player takes the nearest of his group on his
    ///      own flank.
    #[test]
    fn a_seat_with_no_slot_of_its_name_takes_the_nearest_on_its_own_flank() {
        let geometry = formation_geometry("3-5-2").unwrap();
        let slot_of = |position: Position| {
            geometry
                .iter()
                .find(|slot| slot.position == position)
                .unwrap()
        };
        let seats = crate::player_rating::formation_slots("3-5-2");
        let result = adapted_in("3-5-2");
        let seat_of = |wanted: Position| seats.iter().position(|seat| *seat == wanted).unwrap();

        let left = &result.input.home.lineup[seat_of(Position::LeftMidfielder)];
        let right = &result.input.home.lineup[seat_of(Position::RightMidfielder)];
        assert_eq!(left.base, slot_of(Position::LeftWingBack).base);
        assert_eq!(right.base, slot_of(Position::RightWingBack).base);
    }
}
