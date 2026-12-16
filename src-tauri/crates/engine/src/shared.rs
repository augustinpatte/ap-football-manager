use rand::{Rng, RngExt};

use crate::types::{
    BreakSpeed, CounterPressDuration, DefensiveLine, DefensiveShape, MarkingStyle, MatchConfig,
    PlayStyle, PlayerData, PlayerRole, Position, PressingIntensity, Side, TacticsBuildUpStyle,
    TacticsConfig, TacticsPitchWidth, Tempo, with_mindset,
};

// ---------------------------------------------------------------------------
// PlayerSnap — lightweight snapshot of a player to avoid borrow conflicts
// ---------------------------------------------------------------------------

#[derive(Clone)]
#[allow(dead_code)]
pub(crate) struct PlayerSnap {
    pub id: String,
    pub pace: u8,
    pub stamina: u8,
    pub strength: u8,
    pub agility: u8,
    pub passing: u8,
    pub shooting: u8,
    pub tackling: u8,
    pub dribbling: u8,
    pub defending: u8,
    pub positioning: u8,
    pub vision: u8,
    pub decisions: u8,
    pub composure: u8,
    pub aggression: u8,
    pub teamwork: u8,
    pub leadership: u8,
    pub handling: u8,
    pub reflexes: u8,
    pub aerial: u8,
    pub traits: Vec<String>,
    pub role: PlayerRole,
}

impl PlayerSnap {
    /// Nobody — every attribute at zero and no id.
    ///
    /// A side with no players cannot play, and `simulate` refuses such a match
    /// before a single minute runs, so this should never reach a match report.
    /// It exists so that the picker has something to return instead of indexing
    /// an empty squad: a blank name in an event is a bug worth reporting, a
    /// panic in a Tauri command is a window that stops responding.
    pub fn nobody() -> Self {
        Self {
            id: String::new(),
            pace: 0,
            stamina: 0,
            strength: 0,
            agility: 0,
            passing: 0,
            shooting: 0,
            tackling: 0,
            dribbling: 0,
            defending: 0,
            positioning: 0,
            vision: 0,
            decisions: 0,
            composure: 0,
            aggression: 0,
            teamwork: 0,
            leadership: 0,
            handling: 0,
            reflexes: 0,
            aerial: 0,
            traits: Vec::new(),
            role: PlayerRole::Standard,
        }
    }

    pub fn from(p: &PlayerData) -> Self {
        Self {
            id: p.id.clone(),
            pace: p.pace,
            stamina: p.stamina,
            strength: p.strength,
            agility: p.agility,
            passing: p.passing,
            shooting: p.shooting,
            tackling: p.tackling,
            dribbling: p.dribbling,
            defending: p.defending,
            positioning: p.positioning,
            vision: p.vision,
            decisions: with_mindset(p.decisions, p.mindset),
            composure: with_mindset(p.composure, p.mindset),
            aggression: p.aggression,
            teamwork: with_mindset(p.teamwork, p.mindset),
            leadership: p.leadership,
            handling: p.handling,
            reflexes: p.reflexes,
            aerial: p.aerial,
            traits: p.traits.clone(),
            role: p.role,
        }
    }

    pub fn has_trait(&self, name: &str) -> bool {
        self.traits.iter().any(|t| t == name)
    }
}

// ---------------------------------------------------------------------------
// Shot accuracy
// ---------------------------------------------------------------------------

/// The chance a shot from the box is on target: the base rate, moved by how much better the
/// shooter is than the side defending the shot.
///
/// Both ratings are on the scale players are rated on, so the difference is the same whether the
/// world's players are rated 50 or 80: a shot is as likely to be on target in a world where
/// everybody is twenty points better. It was measured from a fixed 50 instead, which made the
/// football calibrated on one generation of ratings score 40 % more on the next.
pub(crate) fn shot_accuracy(base: f64, shoot_rating: f64, defence_rating: f64) -> f64 {
    (base + (shoot_rating - defence_rating) / 200.0).clamp(0.15, 0.85)
}

/// How well a side defends a shot: the mean of its defenders' defending and positioning, each as
/// good as his condition lets him be, on the scale a shooter is rated on. Falls back to the whole
/// outfield and then to the midpoint of the scale, so a side with no defender left on the pitch
/// is defended by whoever is there.
///
/// A back line short of four is read at [`depth_weight`](crate::group_depth): three outstanding
/// centre backs are not the mean of three, because the fourth slot is filled by an average outfield
/// player of the same side. At weight 0 this is the plain mean, as it always was.
pub(crate) fn defensive_quality<'a>(
    outfield: impl Iterator<Item = (&'a PlayerData, f64)> + Clone,
    depth_weight: f64,
) -> f64 {
    const MIDPOINT: f64 = 50.0;
    let skill_of =
        |player: &PlayerData| (f64::from(player.defending) + f64::from(player.positioning)) / 2.0;
    let mean_skill = |pick: &dyn Fn(&PlayerData) -> bool| {
        let (sum, count) = outfield.clone().filter(|(player, _)| pick(player)).fold(
            (0.0, 0u32),
            |(sum, count), (player, condition_factor)| {
                (sum + skill_of(player) * condition_factor, count + 1)
            },
        );
        (count > 0).then(|| sum / f64::from(count))
    };
    // The standard the missing slots are filled at: this side's whole outfield, on the same scale.
    let baseline =
        mean_skill(&|player| player.position != Position::Goalkeeper).unwrap_or(MIDPOINT);
    let defenders: Vec<f64> = outfield
        .filter(|(player, _)| player.position == Position::Defender)
        .map(|(player, condition_factor)| skill_of(player) * condition_factor)
        .collect();
    crate::group_depth::depth_filled_mean(
        &defenders,
        crate::group_depth::FULL_GROUP_DEFENDERS,
        baseline,
        depth_weight,
    )
}

// ---------------------------------------------------------------------------
// Numbers in a contest
// ---------------------------------------------------------------------------

/// The ratio of numbers beyond which more bodies stop counting: a side twice as numerous in a
/// zone is not twice as likely to win it, and a side with nobody there is not certain to lose it.
const NUMBERS_RATIO_BOUNDS: (f64, f64) = (0.5, 2.0);

/// The edge a side's numbers give it in a contest: its players there per player facing them, against
/// what is level (`level_ratio`), raised to `weight`. Exactly 1.0 when the weight is 0, so a
/// football that prices no numbers stays the football it was.
pub(crate) fn numbers_edge(own: usize, opposing: usize, level_ratio: f64, weight: f64) -> f64 {
    let ratio = own as f64 / opposing.max(1) as f64 / level_ratio;
    ratio
        .clamp(NUMBERS_RATIO_BOUNDS.0, NUMBERS_RATIO_BOUNDS.1)
        .powf(weight)
}

// ---------------------------------------------------------------------------
// TraitContext — which game action context we're computing a bonus for
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy)]
pub(crate) enum TraitContext {
    Shooting,
    Dribbling,
    Passing,
    Tackling,
    Goalkeeping,
    Foul,
    Midfield,
}

/// Compute a multiplicative trait bonus for a specific action context.
/// Returns a modifier >= 1.0 (bonus) based on relevant traits.
/// Pick a player from `players`, preferring `preferred` and skipping anyone
/// already sent off. `None` only when the side has nobody at all.
///
/// One definition on purpose. `engine` and `live_match` each carried a
/// byte-identical copy of this, and both ended with `players[0]` when the pool
/// came up empty — which is an index out of bounds on a club with no players.
/// That panic unwound out of the engine, through the day loop, and out of the
/// Tauri command running it, which then never returned a response at all.
pub(crate) fn snap_from_squad<R: Rng>(
    players: &[PlayerData],
    sent_off: &std::collections::HashSet<String>,
    preferred: Position,
    rng: &mut R,
) -> Option<PlayerSnap> {
    let available: Vec<&PlayerData> = players
        .iter()
        .filter(|player| !sent_off.contains(&player.id))
        .collect();
    let candidates: Vec<&PlayerData> = available
        .iter()
        .filter(|player| player.position == preferred)
        .copied()
        .collect();

    let pool = if candidates.is_empty() {
        &available
    } else {
        &candidates
    };
    if !pool.is_empty() {
        return Some(PlayerSnap::from(pool[rng.random_range(0..pool.len())]));
    }
    // Everyone available has been sent off: anyone on the teamsheet will do.
    players.first().map(PlayerSnap::from)
}

pub(crate) fn trait_bonus(snap: &PlayerSnap, context: TraitContext) -> f64 {
    let mut bonus = 1.0;
    match context {
        TraitContext::Shooting => {
            if snap.has_trait("Sharpshooter") {
                bonus *= 1.08;
            }
            if snap.has_trait("CoolHead") {
                bonus *= 1.04;
            }
            if snap.has_trait("CompleteForward") {
                bonus *= 1.05;
            }
        }
        TraitContext::Dribbling => {
            if snap.has_trait("Dribbler") {
                bonus *= 1.08;
            }
            if snap.has_trait("Speedster") {
                bonus *= 1.04;
            }
            if snap.has_trait("Agile") {
                bonus *= 1.04;
            }
        }
        TraitContext::Passing => {
            if snap.has_trait("Playmaker") {
                bonus *= 1.08;
            }
            if snap.has_trait("Visionary") {
                bonus *= 1.05;
            }
            if snap.has_trait("SetPieceSpecialist") {
                bonus *= 1.03;
            }
        }
        TraitContext::Tackling => {
            if snap.has_trait("BallWinner") {
                bonus *= 1.08;
            }
            if snap.has_trait("Rock") {
                bonus *= 1.05;
            }
            if snap.has_trait("Tank") {
                bonus *= 1.04;
            }
        }
        TraitContext::Goalkeeping => {
            if snap.has_trait("SafeHands") {
                bonus *= 1.08;
            }
            if snap.has_trait("CatReflexes") {
                bonus *= 1.06;
            }
            if snap.has_trait("AerialDominance") {
                bonus *= 1.04;
            }
        }
        TraitContext::Foul => {
            if snap.has_trait("HotHead") {
                bonus *= 1.25;
            }
            if snap.has_trait("CoolHead") {
                bonus *= 0.70;
            }
        }
        TraitContext::Midfield => {
            if snap.has_trait("Engine") {
                bonus *= 1.06;
            }
            if snap.has_trait("TeamPlayer") {
                bonus *= 1.04;
            }
            if snap.has_trait("Tireless") {
                bonus *= 1.03;
            }
        }
    }
    bonus
}

// ---------------------------------------------------------------------------
// Play-style modifiers
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PlayStylePhase {
    Midfield,
    Attack,
    Defense,
    Press,
}

pub(crate) fn play_style_modifier(
    style: PlayStyle,
    phase: PlayStylePhase,
    is_own_phase: bool,
) -> f64 {
    if !is_own_phase {
        return 1.0;
    }
    match (style, phase) {
        (PlayStyle::Attacking, PlayStylePhase::Attack) => 1.10,
        (PlayStyle::Attacking, PlayStylePhase::Defense) => 0.93,
        (PlayStyle::Defensive, PlayStylePhase::Defense) => 1.12,
        (PlayStyle::Defensive, PlayStylePhase::Attack) => 0.93,
        (PlayStyle::Possession, PlayStylePhase::Midfield) => 1.12,
        (PlayStyle::Possession, PlayStylePhase::Attack) => 0.93,
        (PlayStyle::Counter, PlayStylePhase::Attack) => 1.18,
        (PlayStyle::Counter, PlayStylePhase::Midfield) => 0.92,
        (PlayStyle::HighPress, PlayStylePhase::Press) => 1.20,
        (PlayStyle::HighPress, PlayStylePhase::Defense) => 0.95,
        _ => 1.0,
    }
}

// ---------------------------------------------------------------------------
// Role attribute modifier — applied per-player during zone resolution
// ---------------------------------------------------------------------------

/// The phases the resolvers ask a player of this position about. A table entry
/// for any other phase can never fire.
pub(crate) fn consulted_phases(position: Position) -> &'static [PlayStylePhase] {
    match position {
        Position::Goalkeeper => &[],
        Position::Defender => &[PlayStylePhase::Defense],
        Position::Midfielder => &[PlayStylePhase::Midfield, PlayStylePhase::Defense],
        Position::Forward => &[PlayStylePhase::Attack],
    }
}

/// What the resolvers call: the table, but only for a phase the position is
/// actually consulted on, so an entry nobody asks about stays inert.
/// `position` is the position the resolver asked for in this phase, not the picked
/// player's own: `snap_from_squad` can fall back to any available player.
pub(crate) fn role_modifier(position: Position, role: PlayerRole, phase: PlayStylePhase) -> f64 {
    if consulted_phases(position).contains(&phase) {
        role_attribute_modifier(role, phase)
    } else {
        1.0
    }
}

/// What a role gives up in a phase its holder's position *is* consulted on. It is charged only
/// alongside the benefit it pays for: AttackingFB, WingBack and ShadowStriker earn their attacking
/// bonus through [`role_support_entry`], so a football that prices no support (a
/// `role_support_weight` of 0) also charges no cost, which is what keeps them from being strictly
/// worse than Standard (see `role_attribute_modifier`).
fn role_cost(role: PlayerRole, phase: PlayStylePhase) -> f64 {
    match (role, phase) {
        (PlayerRole::AttackingFB, PlayStylePhase::Defense) => 0.93,
        (PlayerRole::WingBack, PlayStylePhase::Defense) => 0.97,
        (PlayerRole::ShadowStriker, PlayStylePhase::Defense) => 0.92,
        _ => 1.0,
    }
}

/// [`role_modifier`] for the live engine: the same table, plus the cost of a role whose benefit
/// the engine credits through support (`support_weight` above 0).
pub(crate) fn live_role_modifier(
    position: Position,
    role: PlayerRole,
    phase: PlayStylePhase,
    support_weight: f64,
) -> f64 {
    let native = role_modifier(position, role, phase);
    if support_weight > 0.0 && consulted_phases(position).contains(&phase) {
        native * role_cost(role, phase)
    } else {
        native
    }
}

/// What a role adds to a contest whose players are drawn from another group, as the table's own
/// bonus (0.08 for ×1.08): a full back's attacking role in the attacking third, a ball-playing
/// centre back's or keeper's in the midfield, a sweeper keeper's in the defence, a pressing
/// forward's in the press. Zero for a phase the holder's position is drawn on, which
/// [`role_modifier`] already prices when he is.
///
/// Only a bonus is credited. A penalty is charged where the holder is drawn and nowhere else: an
/// anchor man's attacking penalty, charged to the whole side's attack as well, outweighs a
/// defensive bonus that is only paid when he is the man drawn, and turned a role that is slightly
/// useful today into a net cost in every match measured.
pub(crate) fn role_support_entry(
    position: Position,
    role: PlayerRole,
    phase: PlayStylePhase,
) -> f64 {
    if consulted_phases(position).contains(&phase) {
        0.0
    } else {
        (role_attribute_modifier(role, phase) - 1.0).max(0.0)
    }
}

/// The most a side's roles can move a contest through support, either way. A safety stop: with a
/// holder's share already diluted by the players the resolver draws from, it binds only on a side
/// that gave every outfielder a role.
const ROLE_SUPPORT_LIMIT: f64 = 0.15;

/// The multiplier a side's roles put on one contest through support. Each holder outside the group
/// the resolver draws from joins its pool with one ticket, so his share of the contest is his
/// entry over the pool's size plus his own: what he would be worth if he were drawn like the rest.
/// 1.0 when nobody holds a role that reaches the contest or when `weight` is 0; `weight` scales every
/// share together (1.0 is the full share).
pub(crate) fn role_support_multiplier<'a>(
    holders: impl Iterator<Item = &'a PlayerData>,
    phase: PlayStylePhase,
    weight: f64,
    drawn_group_size: usize,
) -> f64 {
    if weight == 0.0 {
        return 1.0;
    }
    let entries: f64 = holders
        .map(|player| role_support_entry(player.position, player.role, phase))
        .sum();
    let share = weight * entries / (drawn_group_size as f64 + 1.0);
    (1.0 + share).clamp(1.0 - ROLE_SUPPORT_LIMIT, 1.0 + ROLE_SUPPORT_LIMIT)
}

/// Returns a multiplier (0.88–1.20) applied to the player's effective skill
/// calculation based on their assigned tactical role. Values reflect the
/// attribute biases described in domain::team::PlayerRole documentation.
//
// The penalty half of AttackingFB, WingBack and ShadowStriker is kept out of this table (see
// `role_cost`): their boost is on a phase the resolvers never ask their position about, so, with
// the penalty here, only it fired and they played strictly worse than Standard.
fn role_attribute_modifier(role: PlayerRole, phase: PlayStylePhase) -> f64 {
    match (role, phase) {
        // Goalkeepers
        (PlayerRole::SweeperKeeper, PlayStylePhase::Defense) => 1.06,
        (PlayerRole::BallPlayingKeeper, PlayStylePhase::Midfield) => 1.06,
        // Center Backs
        (PlayerRole::Stopper, PlayStylePhase::Defense) => 1.08,
        (PlayerRole::BallPlayingCB, PlayStylePhase::Midfield) => 1.05,
        (PlayerRole::CoverCB, PlayStylePhase::Defense) => 1.05,
        // Full Backs
        (PlayerRole::AttackingFB, PlayStylePhase::Attack) => 1.08,
        (PlayerRole::DefensiveFB, PlayStylePhase::Defense) => 1.08,
        (PlayerRole::DefensiveFB, PlayStylePhase::Attack) => 0.93,
        (PlayerRole::WingBack, PlayStylePhase::Attack) => 1.10,
        (PlayerRole::InvertedFB, PlayStylePhase::Midfield) => 1.06,
        // Defensive Midfielders
        (PlayerRole::AnchorMan, PlayStylePhase::Defense) => 1.10,
        (PlayerRole::AnchorMan, PlayStylePhase::Attack) => 0.90,
        (PlayerRole::BallWinner, PlayStylePhase::Defense) => 1.08,
        (PlayerRole::DeepLyingPlaymaker, PlayStylePhase::Midfield) => 1.10,
        (PlayerRole::DeepLyingPlaymaker, PlayStylePhase::Attack) => 0.93,
        // Central Midfielders
        (PlayerRole::BoxToBox, PlayStylePhase::Midfield) => 1.06,
        (PlayerRole::BoxToBox, PlayStylePhase::Attack) => 1.05,
        (PlayerRole::Mezzala, PlayStylePhase::Attack) => 1.08,
        (PlayerRole::Carrilero, PlayStylePhase::Defense) => 1.06,
        // Attacking Midfielders
        (PlayerRole::AdvancedPlaymaker, PlayStylePhase::Attack) => 1.10,
        (PlayerRole::ShadowStriker, PlayStylePhase::Attack) => 1.08,
        // Wide
        (PlayerRole::WideForward, PlayStylePhase::Attack) => 1.08,
        (PlayerRole::InsideForward, PlayStylePhase::Attack) => 1.10,
        (PlayerRole::InvertedWinger, PlayStylePhase::Midfield) => 1.08,
        // Strikers
        (PlayerRole::Poacher, PlayStylePhase::Attack) => 1.12,
        (PlayerRole::Poacher, PlayStylePhase::Defense) => 0.85,
        (PlayerRole::TargetMan, PlayStylePhase::Attack) => 1.08,
        (PlayerRole::DeepLyingForward, PlayStylePhase::Midfield) => 1.06,
        (PlayerRole::False9, PlayStylePhase::Midfield) => 1.08,
        (PlayerRole::False9, PlayStylePhase::Attack) => 1.05,
        (PlayerRole::PressingForward, PlayStylePhase::Press) => 1.15,
        (PlayerRole::CompleteForward, PlayStylePhase::Attack) => 1.10,
        (PlayerRole::CompleteForward, PlayStylePhase::Defense) => 1.03,
        _ => 1.0,
    }
}

// ---------------------------------------------------------------------------
// Tactics modifiers — translate TacticsConfig settings to simulation multipliers
// ---------------------------------------------------------------------------

/// Foul rate multiplier from the defensive team's pressing + marking style.
pub(crate) fn tactics_foul_modifier(tactics: &TacticsConfig) -> f64 {
    let press = match tactics.pressing_intensity {
        PressingIntensity::Aggressive => 1.25,
        PressingIntensity::Passive => 0.80,
        PressingIntensity::Medium => 1.0,
    };
    let marking = match tactics.marking_style {
        MarkingStyle::ManToMan => 1.15,
        MarkingStyle::Mixed => 1.05,
        MarkingStyle::Zonal => 1.0,
    };
    press * marking
}

/// Cross attempt probability based on the attacking team's pitch width setting.
pub(crate) fn tactics_cross_probability(tactics: &TacticsConfig) -> f64 {
    match tactics.width {
        TacticsPitchWidth::Wide => 0.72,
        TacticsPitchWidth::Narrow => 0.45,
        TacticsPitchWidth::Normal => 0.60,
    }
}

/// Shot conversion multiplier from the defending team's defensive line depth.
/// High line = more space in behind = easier for attackers to score.
pub(crate) fn tactics_defensive_conversion_mod(tactics: &TacticsConfig) -> f64 {
    match tactics.defensive_line {
        DefensiveLine::High => 1.05,
        DefensiveLine::Low => 0.975,
        DefensiveLine::VeryLow => 0.95,
        DefensiveLine::Medium => 1.0,
    }
}

/// Build-up pass success modifier based on the attacking team's build-up style.
/// Short passing = safer in own half; Long ball = riskier.
pub(crate) fn tactics_buildup_mod(tactics: &TacticsConfig) -> f64 {
    match tactics.build_up_style {
        TacticsBuildUpStyle::Short => 1.08,
        TacticsBuildUpStyle::Long => 0.88,
        TacticsBuildUpStyle::Mixed => 1.0,
    }
}

// --- Extended phase dials (tempo / shape / pressing-possession / transitions) ---
//
// These cover dimensions the original five dials don't touch. Each neutral
// (#[default]) option returns ×1.0 — and the transition rolls return 0.0 — so a
// team on its defaults leaves the simulation (and the RNG stream) unchanged.
// build_up / width / def_line / marking are intentionally NOT re-hooked here:
// they already have live effects above, and re-hooking would double-count.

/// Tempo's progression side: Direct breaks through midfield faster, Patient is
/// more measured. Applied to the attacker's midfield contest.
pub(crate) fn tactics_tempo_progression(tactics: &TacticsConfig) -> f64 {
    match tactics.tempo {
        Tempo::Direct => 1.0,
        Tempo::Patient => 0.92,
    }
}

/// Tempo's retention side: Patient circulates and holds possession longer.
/// Applied to the possessing side's weight in the per-minute possession contest.
pub(crate) fn tactics_tempo_retention(tactics: &TacticsConfig) -> f64 {
    match tactics.tempo {
        Tempo::Patient => 1.03,
        Tempo::Direct => 1.0,
    }
}

/// Pressing's ball-winning side in the per-minute possession contest: harder
/// pressing recovers the ball more often. Applied to the defending side's weight.
pub(crate) fn tactics_pressing_contest(tactics: &TacticsConfig) -> f64 {
    match tactics.pressing_intensity {
        PressingIntensity::Passive => 0.97,
        PressingIntensity::Medium => 1.0,
        PressingIntensity::Aggressive => 1.05,
    }
}

/// Pressing scales the effectiveness of the press that opposes the opponent's
/// build-up (a higher press forces more build-up turnovers).
pub(crate) fn tactics_pressing_press(tactics: &TacticsConfig) -> f64 {
    match tactics.pressing_intensity {
        PressingIntensity::Passive => 0.96,
        PressingIntensity::Medium => 1.0,
        PressingIntensity::Aggressive => 1.06,
    }
}

/// Pressing's energy cost: aggressive pressing tires a side faster. Applies only
/// to the live engine, which tracks in-match condition.
pub(crate) fn tactics_pressing_fatigue(tactics: &TacticsConfig) -> f64 {
    match tactics.pressing_intensity {
        PressingIntensity::Passive => 0.96,
        PressingIntensity::Medium => 1.0,
        PressingIntensity::Aggressive => 1.08,
    }
}

/// Defensive shape scales how hard it is to create chances against the team.
/// Applied to the defender's rating in the attacking third.
pub(crate) fn tactics_shape_modifier(tactics: &TacticsConfig) -> f64 {
    match tactics.defensive_shape {
        DefensiveShape::Stretched => 0.93,
        DefensiveShape::Normal => 1.0,
        DefensiveShape::Compact => 1.07,
    }
}

/// Counter-press duration: chance for the side that just lost the ball to win it
/// straight back at the possession flip. None ⇒ no roll (neutral, RNG-safe).
pub(crate) fn tactics_counter_press_rewin(tactics: &TacticsConfig) -> f64 {
    match tactics.counter_press_duration {
        CounterPressDuration::None => 0.0,
        CounterPressDuration::Short => 0.06,
        CounterPressDuration::Long => 0.12,
    }
}

/// Break speed: chance for the side that just won the ball to spring a fast
/// counter into its attacking third instead of resetting to midfield. Neutral
/// (Medium/Slow) ⇒ no roll; only Fast enables counters.
pub(crate) fn tactics_break_speed_counter(tactics: &TacticsConfig) -> f64 {
    match tactics.break_speed {
        BreakSpeed::Slow => 0.0,
        BreakSpeed::Medium => 0.0,
        BreakSpeed::Fast => 0.10,
    }
}

// --- What the defensive dials cost ---
//
// Three of the dials above used to only ever help the side that set them, which
// made them free wins rather than choices. Measured between equal squads, a
// club that sat deep and countered took about eight more league points a season
// than one that attacked — off a play style the world generator assigns at
// random and shows to nobody. The three functions below are the other half of
// those trades. Each is neutral (×1.0, or 0.0 for a roll) on a default config,
// so a side that has set nothing still simulates exactly as before.

/// What a deep line concedes: the ball. A side defending on its own box wins it
/// back less often than one squeezing high up the pitch. Applied to the
/// defending side's weight in the possession contest, opposite
/// [`tactics_defensive_conversion_mod`], which is what a deep line buys.
pub(crate) fn tactics_defensive_line_recovery(tactics: &TacticsConfig) -> f64 {
    match tactics.defensive_line {
        DefensiveLine::VeryLow => 0.88,
        DefensiveLine::Low => 0.93,
        DefensiveLine::Medium => 1.0,
        DefensiveLine::High => 1.06,
    }
}

/// How far a break has to travel, from the depth the side was defending at.
///
/// Scales [`tactics_break_speed_counter`]: springing a counter from your own
/// box means eighty yards of open field, and fewer of those arrive than the
/// same break launched from halfway. Without this a deep line was pure profit
/// for a counter-attacking side — the ball-recovery cost above does not touch
/// it, because a side that lives on turnovers is not hurt by conceding
/// possession. This is the cost it actually pays.
pub(crate) fn tactics_break_distance(tactics: &TacticsConfig) -> f64 {
    match tactics.defensive_line {
        DefensiveLine::VeryLow => 0.70,
        DefensiveLine::Low => 0.80,
        DefensiveLine::Medium => 1.0,
        DefensiveLine::High => 1.15,
    }
}

/// What a counter-press costs when it fails: shape. A side that commits bodies
/// to winning the ball back immediately and does not get it is played through,
/// so the opponent breaks away whatever its own break-speed setting says.
/// Added to [`tactics_break_speed_counter`] on the turnover the counter-press
/// lost, and the mirror of [`tactics_counter_press_rewin`], which is what it
/// buys.
pub(crate) fn tactics_counter_press_exposure(tactics: &TacticsConfig) -> f64 {
    match tactics.counter_press_duration {
        CounterPressDuration::None => 0.0,
        CounterPressDuration::Short => 0.06,
        CounterPressDuration::Long => 0.14,
    }
}

/// Width against shape, as a matchup rather than two separate dials.
///
/// A compact block defends the middle and can be pulled apart by width; a
/// narrow attack plays straight into it. Without this, `Compact` was a free
/// defensive gain and `Wide` a pure handicap — the engine charged for the
/// crosses width produces without modelling the space it creates.
///
/// Multiplies the defender's rating in the attacking third, so below 1.0 means
/// the attack has the better of the matchup.
pub(crate) fn tactics_width_versus_shape(
    attacking: &TacticsConfig,
    defending: &TacticsConfig,
) -> f64 {
    match (&attacking.width, &defending.defensive_shape) {
        (TacticsPitchWidth::Wide, DefensiveShape::Compact) => 0.93,
        (TacticsPitchWidth::Wide, DefensiveShape::Normal) => 0.95,
        (TacticsPitchWidth::Narrow, DefensiveShape::Compact) => 1.08,
        (TacticsPitchWidth::Narrow, DefensiveShape::Normal) => 1.08,
        // A stretched block has no middle to overload and no width to exploit,
        // and a normal attack has no shape preference to reward either way.
        _ => 1.0,
    }
}

// ---------------------------------------------------------------------------
// Home advantage modifier
// ---------------------------------------------------------------------------

pub(crate) fn home_mod(side: Side, config: &MatchConfig) -> f64 {
    match side {
        Side::Home => config.home_advantage,
        Side::Away => 1.0,
    }
}

#[cfg(test)]
mod phase_modifier_tests {
    /// Given every role and the phases its position is consulted on,
    /// When the modifiers the engine can actually apply are collected,
    /// Then none is a penalty without a boost: no role is strictly worse than Standard.
    #[test]
    fn no_role_is_strictly_worse_than_standard_where_the_engine_consults_it() {
        for role in PlayerRole::ALL {
            for &group in role.position_groups() {
                let applied: Vec<f64> = consulted_phases(group)
                    .iter()
                    .map(|phase| role_modifier(group, role, *phase))
                    .filter(|modifier| *modifier != 1.0)
                    .collect();
                assert!(
                    applied.is_empty() || applied.iter().any(|modifier| *modifier > 1.0),
                    "{role:?} as a {group:?} only ever gets penalties from the engine: {applied:?}"
                );
            }
        }
    }

    /// Given a table entry for a phase the position is never consulted on,
    /// When the resolvers ask for it, Then it is inert.
    #[test]
    fn an_entry_for_a_phase_nobody_asks_about_never_fires() {
        assert_eq!(
            role_modifier(
                Position::Defender,
                PlayerRole::AttackingFB,
                PlayStylePhase::Attack
            ),
            1.0
        );
        assert_eq!(
            role_modifier(
                Position::Goalkeeper,
                PlayerRole::SweeperKeeper,
                PlayStylePhase::Defense
            ),
            1.0
        );
    }

    /// Given the entries the engine does consult, When asked, Then they still apply.
    #[test]
    fn an_entry_for_a_consulted_phase_still_fires() {
        assert_eq!(
            role_modifier(
                Position::Defender,
                PlayerRole::Stopper,
                PlayStylePhase::Defense
            ),
            1.08
        );
        assert_eq!(
            role_modifier(
                Position::Forward,
                PlayerRole::Poacher,
                PlayStylePhase::Attack
            ),
            1.12
        );
    }

    const EVERY_PHASE: [PlayStylePhase; 4] = [
        PlayStylePhase::Midfield,
        PlayStylePhase::Attack,
        PlayStylePhase::Defense,
        PlayStylePhase::Press,
    ];

    fn holder(role: PlayerRole, position: Position) -> PlayerData {
        PlayerData {
            id: "holder".to_string(),
            name: "holder".to_string(),
            position,
            ovr: 60,
            condition: 100,
            fitness: 80,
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
            aggression: 60,
            teamwork: 60,
            leadership: 60,
            handling: 60,
            reflexes: 60,
            aerial: 60,
            traits: vec![],
            role,
            mindset: 0,
        }
    }

    /// Given the roles the resolvers never asked their holder's position about
    /// When the support entry of each is read
    /// Then a bonus is credited on the phase it is on, and nothing is credited for a phase the
    ///      position is drawn on, for a penalty, or for Standard.
    #[test]
    fn support_credits_an_unconsulted_bonus_and_nothing_else() {
        let entry = role_support_entry;
        assert!(
            (entry(
                Position::Defender,
                PlayerRole::AttackingFB,
                PlayStylePhase::Attack
            ) - 0.08)
                .abs()
                < 1e-12
        );
        assert!(
            (entry(
                Position::Goalkeeper,
                PlayerRole::SweeperKeeper,
                PlayStylePhase::Defense
            ) - 0.06)
                .abs()
                < 1e-12
        );
        assert!(
            (entry(
                Position::Forward,
                PlayerRole::PressingForward,
                PlayStylePhase::Press
            ) - 0.15)
                .abs()
                < 1e-12
        );
        // Drawn on that phase already: the table prices it when he is drawn.
        assert_eq!(
            entry(
                Position::Defender,
                PlayerRole::Stopper,
                PlayStylePhase::Defense
            ),
            0.0
        );
        assert_eq!(
            entry(
                Position::Forward,
                PlayerRole::Poacher,
                PlayStylePhase::Attack
            ),
            0.0
        );
        // A penalty is charged where the holder is drawn and nowhere else.
        assert_eq!(
            entry(
                Position::Midfielder,
                PlayerRole::AnchorMan,
                PlayStylePhase::Attack
            ),
            0.0
        );
        assert_eq!(
            entry(
                Position::Forward,
                PlayerRole::Poacher,
                PlayStylePhase::Defense
            ),
            0.0
        );
        for phase in EVERY_PHASE {
            assert_eq!(
                entry(Position::Midfielder, PlayerRole::Standard, phase),
                0.0
            );
        }
    }

    /// Given an attacking full back among a side with two forwards
    /// When the attacking third's support multiplier is read at several weights
    /// Then it is exactly 1.0 at weight 0, his bonus over the three tickets of two forwards and
    ///      himself at weight 1, and half of that at weight 0.5.
    #[test]
    fn a_holders_share_is_his_bonus_over_the_pool_he_joins() {
        let full_back = holder(PlayerRole::AttackingFB, Position::Defender);
        let attack = |weight| {
            role_support_multiplier([&full_back].into_iter(), PlayStylePhase::Attack, weight, 2)
        };
        assert_eq!(attack(0.0), 1.0);
        assert!((attack(1.0) - (1.0 + 0.08 / 3.0)).abs() < 1e-12);
        assert!((attack(0.5) - (1.0 + 0.04 / 3.0)).abs() < 1e-12);
    }

    /// Given more support roles than any side holds
    /// When the multiplier is read
    /// Then it stops at 15 % either way.
    #[test]
    fn the_support_multiplier_is_capped() {
        let wing_backs: Vec<PlayerData> = (0..40)
            .map(|_| holder(PlayerRole::WingBack, Position::Defender))
            .collect();
        let multiplier = role_support_multiplier(wing_backs.iter(), PlayStylePhase::Attack, 1.0, 0);
        assert!((multiplier - 1.15).abs() < 1e-12, "{multiplier}");
    }

    /// Given the roles whose bonus the engine credits through support
    /// When the cost they are designed with is asked for
    /// Then it is charged only alongside the benefit (a weight above 0) and only on the phase the
    ///      position is drawn on.
    #[test]
    fn a_roles_cost_is_charged_only_with_its_benefit() {
        let defence = |role, weight| {
            live_role_modifier(Position::Defender, role, PlayStylePhase::Defense, weight)
        };
        assert_eq!(defence(PlayerRole::AttackingFB, 0.0), 1.0);
        assert_eq!(defence(PlayerRole::AttackingFB, 1.0), 0.93);
        assert_eq!(defence(PlayerRole::WingBack, 1.0), 0.97);
        assert_eq!(
            live_role_modifier(
                Position::Midfielder,
                PlayerRole::ShadowStriker,
                PlayStylePhase::Defense,
                1.0
            ),
            0.92
        );
        // A phase the position is not drawn on charges nothing.
        assert_eq!(
            live_role_modifier(
                Position::Defender,
                PlayerRole::AttackingFB,
                PlayStylePhase::Attack,
                1.0
            ),
            1.0
        );
    }

    /// Given every role, in every group that may hold it, in the football that credits support
    /// When what the engine can apply is collected (the phases the holder is drawn on, with the
    ///   cost the role is designed with, and the support credited on the others)
    /// Then none is without a benefit: no role is strictly worse than Standard, and none is inert.
    #[test]
    fn with_support_every_role_other_than_standard_has_a_benefit_and_none_is_only_a_cost() {
        for role in PlayerRole::ALL
            .into_iter()
            .filter(|r| *r != PlayerRole::Standard)
        {
            for &group in role.position_groups() {
                let benefits = EVERY_PHASE
                    .iter()
                    .filter(|phase| {
                        live_role_modifier(group, role, **phase, 1.0) > 1.0
                            || role_support_entry(group, role, **phase) > 0.0
                    })
                    .count();
                assert!(
                    benefits > 0,
                    "{role:?} as a {group:?} has no benefit the engine applies"
                );
            }
        }
    }

    use super::*;

    fn cfg(f: impl FnOnce(&mut TacticsConfig)) -> TacticsConfig {
        let mut c = TacticsConfig::default();
        f(&mut c);
        c
    }

    /// The load-bearing invariant: a default TacticsConfig must leave every new
    /// dial neutral (×1.0 for ratings, 0.0 for the probabilistic transitions),
    /// so default teams simulate byte-identically to the pre-dial engine.
    #[test]
    fn default_config_is_fully_neutral() {
        let d = TacticsConfig::default();
        assert_eq!(tactics_tempo_progression(&d), 1.0);
        assert_eq!(tactics_tempo_retention(&d), 1.0);
        assert_eq!(tactics_pressing_contest(&d), 1.0);
        assert_eq!(tactics_pressing_press(&d), 1.0);
        assert_eq!(tactics_pressing_fatigue(&d), 1.0);
        assert_eq!(tactics_shape_modifier(&d), 1.0);
        assert_eq!(tactics_counter_press_rewin(&d), 0.0);
        assert_eq!(tactics_break_speed_counter(&d), 0.0);
    }

    #[test]
    fn tempo_directions() {
        // Direct is neutral; Patient progresses slower but retains more.
        assert!(tactics_tempo_progression(&cfg(|c| c.tempo = Tempo::Patient)) < 1.0);
        assert_eq!(
            tactics_tempo_progression(&cfg(|c| c.tempo = Tempo::Direct)),
            1.0
        );
        assert!(tactics_tempo_retention(&cfg(|c| c.tempo = Tempo::Patient)) > 1.0);
        assert_eq!(
            tactics_tempo_retention(&cfg(|c| c.tempo = Tempo::Direct)),
            1.0
        );
    }

    #[test]
    fn pressing_directions_monotonic() {
        let passive = cfg(|c| c.pressing_intensity = PressingIntensity::Passive);
        let medium = cfg(|c| c.pressing_intensity = PressingIntensity::Medium);
        let aggressive = cfg(|c| c.pressing_intensity = PressingIntensity::Aggressive);
        for f in [
            tactics_pressing_contest,
            tactics_pressing_press,
            tactics_pressing_fatigue,
        ] {
            assert!(f(&passive) < f(&medium), "passive should be < medium");
            assert!(f(&medium) < f(&aggressive), "medium should be < aggressive");
            assert_eq!(f(&medium), 1.0, "medium must be neutral");
        }
    }

    #[test]
    fn shape_directions_monotonic() {
        let stretched = cfg(|c| c.defensive_shape = DefensiveShape::Stretched);
        let normal = cfg(|c| c.defensive_shape = DefensiveShape::Normal);
        let compact = cfg(|c| c.defensive_shape = DefensiveShape::Compact);
        assert!(tactics_shape_modifier(&stretched) < 1.0);
        assert_eq!(tactics_shape_modifier(&normal), 1.0);
        assert!(tactics_shape_modifier(&compact) > 1.0);
    }

    /// A dial that only ever helps is not a tactic, it is a free win. These
    /// three cover the ones that used to be exactly that.
    #[test]
    fn every_advantage_is_paid_for_somewhere() {
        // Sitting deep is safer to defend against and concedes the ball for it.
        let very_low = cfg(|c| c.defensive_line = DefensiveLine::VeryLow);
        let high = cfg(|c| c.defensive_line = DefensiveLine::High);
        assert!(
            tactics_defensive_conversion_mod(&very_low) < tactics_defensive_conversion_mod(&high),
            "a deep line must be the safer one to defend with"
        );
        assert!(
            tactics_defensive_line_recovery(&very_low) < tactics_defensive_line_recovery(&high),
            "and must win the ball back less often, or it costs nothing"
        );
        assert!(
            tactics_break_distance(&very_low) < tactics_break_distance(&high),
            "and must complete fewer breaks, because the ball has further to go — \
             conceding possession is not a cost to a side that lives on turnovers"
        );

        // Counter-pressing wins the ball back and leaves space behind when it
        // does not.
        let long = cfg(|c| c.counter_press_duration = CounterPressDuration::Long);
        let short = cfg(|c| c.counter_press_duration = CounterPressDuration::Short);
        assert!(tactics_counter_press_rewin(&long) > tactics_counter_press_rewin(&short));
        assert!(
            tactics_counter_press_exposure(&long) > tactics_counter_press_exposure(&short),
            "the longer the press, the further out of shape when it is beaten"
        );

        // Width is a matchup, not a handicap: going wide pulls a compact block
        // apart, going narrow plays straight into it.
        let wide = cfg(|c| c.width = TacticsPitchWidth::Wide);
        let narrow = cfg(|c| c.width = TacticsPitchWidth::Narrow);
        let compact = cfg(|c| c.defensive_shape = DefensiveShape::Compact);
        assert!(
            tactics_width_versus_shape(&wide, &compact) < 1.0,
            "a compact block must be vulnerable to width, or Compact is free"
        );
        assert!(
            tactics_width_versus_shape(&narrow, &compact) > 1.0,
            "attacking narrow into a compact block must be the hard way to play"
        );
    }

    /// The neutrality invariant extends to the new dials: nothing new may fire
    /// for a side that has set nothing.
    #[test]
    fn the_new_costs_are_neutral_by_default() {
        let d = TacticsConfig::default();
        assert_eq!(tactics_defensive_line_recovery(&d), 1.0);
        assert_eq!(tactics_break_distance(&d), 1.0);
        assert_eq!(tactics_counter_press_exposure(&d), 0.0);
        assert_eq!(tactics_width_versus_shape(&d, &d), 1.0);
    }

    #[test]
    fn transition_dials_are_probabilities_with_neutral_zero() {
        // Counter-press: None rolls nothing; Long > Short > 0.
        assert_eq!(
            tactics_counter_press_rewin(&cfg(
                |c| c.counter_press_duration = CounterPressDuration::None
            )),
            0.0
        );
        let short = tactics_counter_press_rewin(&cfg(|c| {
            c.counter_press_duration = CounterPressDuration::Short
        }));
        let long = tactics_counter_press_rewin(&cfg(|c| {
            c.counter_press_duration = CounterPressDuration::Long
        }));
        assert!(0.0 < short && short < long && long < 1.0);
        // Break speed: only Fast rolls; Slow and Medium are no-ops.
        assert_eq!(
            tactics_break_speed_counter(&cfg(|c| c.break_speed = BreakSpeed::Slow)),
            0.0
        );
        assert_eq!(
            tactics_break_speed_counter(&cfg(|c| c.break_speed = BreakSpeed::Medium)),
            0.0
        );
        let fast = tactics_break_speed_counter(&cfg(|c| c.break_speed = BreakSpeed::Fast));
        assert!(0.0 < fast && fast < 1.0);
    }
}

#[cfg(test)]
mod shot_accuracy_tests {
    use super::*;
    use crate::types::PlayerRole;

    fn defender(id: &str, position: Position, defending: u8, positioning: u8) -> PlayerData {
        PlayerData {
            id: id.to_string(),
            name: id.to_string(),
            position,
            ovr: 60,
            condition: 100,
            fitness: 80,
            pace: 60,
            stamina: 60,
            strength: 60,
            agility: 60,
            passing: 60,
            shooting: 60,
            tackling: 60,
            dribbling: 60,
            defending,
            positioning,
            vision: 60,
            decisions: 60,
            composure: 60,
            aggression: 60,
            teamwork: 60,
            leadership: 60,
            handling: 60,
            reflexes: 60,
            aerial: 60,
            traits: vec![],
            role: PlayerRole::Standard,
            mindset: 0,
        }
    }

    /// Given a shooter and a defence, and the same two rated twenty points higher each
    /// When the chance a shot is on target is asked
    /// Then it is the same: the scale is a unit.
    #[test]
    fn shot_accuracy_does_not_change_when_everybody_is_rated_higher() {
        let modest = shot_accuracy(0.29, 60.0, 55.0);
        let strong = shot_accuracy(0.29, 80.0, 75.0);

        assert!((modest - strong).abs() < 1e-12, "{modest} against {strong}");
    }

    /// Given a shooter and a defence
    /// When the shooter is better, equal or worse than the defence
    /// Then accuracy is above, at and below the base, and always inside the clamp.
    #[test]
    fn shot_accuracy_follows_the_shooter_against_the_defence_inside_its_clamp() {
        assert!(shot_accuracy(0.29, 70.0, 60.0) > 0.29);
        assert!((shot_accuracy(0.29, 60.0, 60.0) - 0.29).abs() < 1e-12);
        assert!(shot_accuracy(0.29, 50.0, 60.0) < 0.29);
        assert_eq!(shot_accuracy(0.29, 100.0, 0.0), 0.79);
        assert_eq!(shot_accuracy(0.29, 0.0, 100.0), 0.15);
    }

    /// Given a side of two defenders, a midfielder and a goalkeeper
    /// When the quality of its defence is read
    /// Then it is the mean of the defenders' defending and positioning, each as good as his
    ///   condition lets him be, and the midfielder and the goalkeeper do not count.
    #[test]
    fn defensive_quality_is_the_defenders_defending_and_positioning_in_condition() {
        let players = [
            defender("cb-1", Position::Defender, 80, 70),
            defender("cb-2", Position::Defender, 60, 50),
            defender("cm", Position::Midfielder, 10, 10),
            defender("gk", Position::Goalkeeper, 99, 99),
        ];

        let rested = defensive_quality(players.iter().map(|p| (p, 1.0)), 0.0);
        let tired = defensive_quality(players.iter().map(|p| (p, 0.8)), 0.0);

        assert!((rested - 65.0).abs() < 1e-12, "{rested}");
        assert!((tired - 52.0).abs() < 1e-12, "{tired}");
    }

    /// Given a side whose back line is three outstanding centre backs and one ordinary midfielder
    /// When the quality of its defence is read with and without the depth-aware reading
    /// Then the depth-aware reading is lower: a back three is not the mean of three internationals,
    ///      because the fourth slot of a back four is filled by the side's own standard.
    #[test]
    fn a_back_three_of_internationals_is_read_lower_than_the_mean_of_three() {
        let players = [
            defender("cb-1", Position::Defender, 88, 88),
            defender("cb-2", Position::Defender, 86, 86),
            defender("cb-3", Position::Defender, 84, 84),
            defender("cm", Position::Midfielder, 60, 60),
            defender("gk", Position::Goalkeeper, 70, 70),
        ];
        let plain = defensive_quality(players.iter().map(|p| (p, 1.0)), 0.0);
        let read = defensive_quality(
            players.iter().map(|p| (p, 1.0)),
            crate::group_depth::SHIPPED_GROUP_DEPTH_WEIGHT,
        );

        assert!((plain - 86.0).abs() < 1e-12, "{plain}");
        // The outfield mean is (88 + 86 + 84 + 60) / 4 = 79.5, so the fourth slot is filled at 79.5.
        assert!(
            (read - (88.0 + 86.0 + 84.0 + 79.5) / 4.0).abs() < 1e-12,
            "{read}"
        );
        assert!(read < plain);
    }

    /// Given a back four
    /// When it is read with the depth-aware reading
    /// Then it is the plain mean: the reading only speaks about the slots a side leaves empty.
    #[test]
    fn a_back_four_is_unaffected_by_the_depth_aware_reading() {
        let players = [
            defender("cb-1", Position::Defender, 88, 88),
            defender("cb-2", Position::Defender, 60, 60),
            defender("cb-3", Position::Defender, 40, 40),
            defender("cb-4", Position::Defender, 30, 30),
            defender("gk", Position::Goalkeeper, 70, 70),
        ];
        assert_eq!(
            defensive_quality(players.iter().map(|p| (p, 1.0)), 0.0),
            defensive_quality(
                players.iter().map(|p| (p, 1.0)),
                crate::group_depth::SHIPPED_GROUP_DEPTH_WEIGHT
            )
        );
    }

    /// Given a side with no defender on the pitch, then one with nobody outfield
    /// When the quality of its defence is read
    /// Then the outfield defends, and with nobody at all it is the midpoint of the scale.
    #[test]
    fn a_side_with_no_defender_is_defended_by_whoever_is_there() {
        let no_defenders = [
            defender("cm", Position::Midfielder, 40, 40),
            defender("gk", Position::Goalkeeper, 99, 99),
        ];
        let only_a_keeper = [defender("gk", Position::Goalkeeper, 99, 99)];

        for weight in [0.0, crate::group_depth::SHIPPED_GROUP_DEPTH_WEIGHT] {
            assert!(
                (defensive_quality(no_defenders.iter().map(|p| (p, 1.0)), weight) - 40.0).abs()
                    < 1e-12
            );
            assert!(
                (defensive_quality(only_a_keeper.iter().map(|p| (p, 1.0)), weight) - 50.0).abs()
                    < 1e-12
            );
        }
    }
}

#[cfg(test)]
mod numbers_edge_tests {
    use super::numbers_edge;

    /// Given any numbers on either side
    /// When the weight is 0
    /// Then the edge is exactly 1.0, so a football that prices no numbers is bit-for-bit the one
    ///      that never counted them.
    #[test]
    fn an_unpriced_number_is_exactly_neutral() {
        for (own, opposing) in [(0, 4), (1, 4), (4, 4), (5, 3), (10, 0)] {
            assert_eq!(numbers_edge(own, opposing, 1.0, 0.0), 1.0);
            assert_eq!(numbers_edge(own, opposing, 0.5, 0.0), 1.0);
        }
    }

    /// Given a contest whose level ratio is 1 (midfield) and one whose is 0.5 (two forwards to four
    ///   defenders)
    /// When the numbers are level in each
    /// Then neither side has an edge.
    #[test]
    fn level_numbers_give_no_edge() {
        assert_eq!(numbers_edge(4, 4, 1.0, 0.4), 1.0);
        assert_eq!(numbers_edge(2, 4, 0.5, 0.4), 1.0);
    }

    /// Given more players than the other side, and fewer
    /// When the weight is positive
    /// Then the edge is above 1.0 for the larger side and below it for the smaller.
    #[test]
    fn more_players_are_an_edge_and_fewer_a_handicap() {
        assert!(numbers_edge(5, 4, 1.0, 0.4) > 1.0);
        assert!(numbers_edge(3, 4, 1.0, 0.4) < 1.0);
        assert!(
            numbers_edge(3, 4, 0.5, 0.4) > 1.0,
            "three forwards to four defenders"
        );
        assert!(numbers_edge(1, 4, 0.5, 0.4) < 1.0, "a lone striker");
    }

    /// Given a side with ten times the players, and a side with nobody there
    /// When the edge is read
    /// Then numbers stop counting at a ratio of two and a side with none is not written off.
    #[test]
    fn the_edge_is_bounded_and_an_empty_zone_is_not_certain_defeat() {
        assert_eq!(numbers_edge(10, 1, 1.0, 0.4), numbers_edge(2, 1, 1.0, 0.4));
        assert_eq!(numbers_edge(0, 4, 1.0, 0.4), 0.5_f64.powf(0.4));
        assert_eq!(numbers_edge(4, 0, 1.0, 0.4), numbers_edge(2, 1, 1.0, 0.4));
    }
}
