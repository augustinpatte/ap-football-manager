use rand::Rng;

use crate::event::{DangerBand, FoulSeverity, GoalContext, SaveQuality};
use crate::shared::{
    PlayStylePhase, PlayerSnap, home_mod, play_style_modifier, tactics_pressing_fatigue,
    tactics_pressing_press,
};
use crate::types::{PlayerData, Position, Side, TeamData};

use super::{LiveMatchState, SetPieceTakers};

// ---------------------------------------------------------------------------
// Stamina system
// ---------------------------------------------------------------------------

impl LiveMatchState {
    pub(super) fn deplete_stamina_tick(&mut self) {
        let base_rate = self.config.fatigue_per_minute;
        // Aggressive pressing tires a side faster; neutral (Medium) is ×1.0.
        let home_rate = base_rate * tactics_pressing_fatigue(&self.home.tactics);
        let away_rate = base_rate * tactics_pressing_fatigue(&self.away.tactics);
        // Iterate over all on-pitch players, each with their team's fatigue rate.
        let players = self
            .home
            .players
            .iter()
            .map(|p| (p, home_rate))
            .chain(self.away.players.iter().map(|p| (p, away_rate)));
        for (p, fatigue_rate) in players {
            if self.sent_off.contains(&p.id) {
                continue;
            }
            let stamina_factor = p.stamina as f64 / 100.0;
            let fitness_factor = p.fitness as f64 / 100.0;
            // Higher stamina → less depletion; higher fitness → less depletion.
            // Fitness scales the base depletion more aggressively (unfit players tire much faster).
            let depletion =
                fatigue_rate * (1.0 - stamina_factor * 0.5) * (1.3 - fitness_factor * 0.6);
            if let Some(cond) = self.player_conditions.get_mut(&p.id) {
                *cond = (*cond - depletion).max(5.0);
            }
        }
    }

    /// How well `side` defends a shot right now: its defenders on the pitch, as good as their
    /// condition lets them be. See [`crate::shared::defensive_quality`].
    pub(super) fn defensive_quality(&self, side: Side) -> f64 {
        crate::shared::defensive_quality(
            self.team_ref(side)
                .players
                .iter()
                .filter(|player| !self.sent_off.contains(&player.id))
                .map(|player| (player, self.condition_factor(&player.id))),
            self.config.group_depth_weight,
        )
    }

    /// How much of his skill a player has in him right now.
    /// At 100% condition: all of it. At 50%: ~80%. At 0%: ~60%.
    fn condition_factor(&self, player_id: &str) -> f64 {
        let condition = self
            .player_conditions
            .get(player_id)
            .copied()
            .unwrap_or(50.0);
        0.6 + 0.4 * (condition / 100.0)
    }

    /// Adjust a skill value based on the player's current in-match condition.
    pub(super) fn condition_adjusted_skill(&self, player_id: &str, base_skill: f64) -> f64 {
        base_skill * self.condition_factor(player_id)
    }

    // -----------------------------------------------------------------------
    // Player selection helpers
    // -----------------------------------------------------------------------

    pub(super) fn snap_player<R: Rng>(
        &self,
        side: Side,
        preferred: Position,
        rng: &mut R,
    ) -> PlayerSnap {
        let team = self.team_ref(side);
        crate::shared::snap_from_squad(&team.players, &self.sent_off, preferred, rng)
            .unwrap_or_else(PlayerSnap::nobody)
    }

    pub(super) fn snap_player_by_id(&self, player_id: &str, side: Side) -> PlayerSnap {
        let team = self.team_ref(side);
        team.players
            .iter()
            .find(|player| player.id == player_id)
            .or_else(|| team.players.first())
            .map(PlayerSnap::from)
            .unwrap_or_else(PlayerSnap::nobody)
    }

    pub(super) fn pick_penalty_taker<R: Rng>(&self, side: Side, rng: &mut R) -> PlayerSnap {
        // Use designated taker if set
        if let Some(ref id) = self.set_pieces_ref(side).penalty_taker {
            let team = self.team_ref(side);
            if let Some(p) = team
                .players
                .iter()
                .find(|p| p.id == *id && !self.sent_off.contains(&p.id))
            {
                return PlayerSnap::from(p);
            }
        }
        // Fallback: pick the forward with highest shooting
        let team = self.team_ref(side);
        let mut candidates: Vec<&PlayerData> = team
            .players
            .iter()
            .filter(|p| !self.sent_off.contains(&p.id))
            .collect();
        candidates.sort_by_key(|p| std::cmp::Reverse(p.shooting));
        if let Some(p) = candidates.first() {
            PlayerSnap::from(p)
        } else {
            self.snap_player(side, Position::Forward, rng)
        }
    }

    pub(super) fn pick_goalkeeper(&self, side: Side) -> PlayerSnap {
        if let Some(keeper) = self.keeper_on_the_pitch(side) {
            return PlayerSnap::from(keeper);
        }
        let team = self.team_ref(side);
        // No goalkeeper available — pick first available
        for p in &team.players {
            if !self.sent_off.contains(&p.id) {
                return PlayerSnap::from(p);
            }
        }
        // Everyone is sent off, or there is nobody at all. `create_live_match`
        // refuses a side with no players, so the latter should not reach here —
        // but a blank name in an event is a bug worth reporting, and indexing
        // an empty squad is a window that stops responding.
        team.players
            .first()
            .map(PlayerSnap::from)
            .unwrap_or_else(PlayerSnap::nobody)
    }

    // -----------------------------------------------------------------------
    // Rating helpers
    // -----------------------------------------------------------------------

    /// Players of `position` `side` has on the pitch: a player sent off is gone, an injured one plays
    /// on (the engine has no rule for a hurt player's reduced play).
    pub(super) fn on_the_pitch(&self, side: Side, position: Position) -> usize {
        self.team_ref(side)
            .players
            .iter()
            .filter(|player| player.position == position && !self.sent_off.contains(&player.id))
            .count()
    }

    /// How many of `side`'s players are still on the pitch, all positions.
    pub(super) fn men_on_pitch(&self, side: Side) -> usize {
        self.team_ref(side)
            .players
            .iter()
            .filter(|player| !self.sent_off.contains(&player.id))
            .count()
    }

    /// What `side`'s midfielders on the pitch, against the other side's, are worth in a contest in
    /// the middle of the park: 1.0 when level or when the football prices no numbers.
    pub(super) fn midfield_numbers_edge(&self, side: Side) -> f64 {
        crate::shared::numbers_edge(
            self.on_the_pitch(side, Position::Midfielder),
            self.on_the_pitch(side.opposite(), Position::Midfielder),
            1.0,
            self.config.midfield_numbers_weight,
        )
    }

    /// What `side`'s forwards per defender facing them are worth in the attacking third, against the
    /// two forwards to four defenders of a 4-4-2: 1.0 there or when the football prices no numbers.
    pub(super) fn attack_numbers_edge(&self, side: Side) -> f64 {
        crate::shared::numbers_edge(
            self.on_the_pitch(side, Position::Forward),
            self.on_the_pitch(side.opposite(), Position::Defender),
            0.5,
            self.config.attack_numbers_weight,
        )
    }

    /// What `side`'s roles that are not drawn into this contest put on it: 1.0 when the football
    /// prices no role support or no one on the pitch holds a role that reaches `phase`. `drawn` is
    /// the group the resolver draws the contest's players from.
    pub(super) fn role_support(&self, side: Side, phase: PlayStylePhase, drawn: Position) -> f64 {
        crate::shared::role_support_multiplier(
            self.team_ref(side)
                .players
                .iter()
                .filter(|player| !self.sent_off.contains(&player.id)),
            phase,
            self.config.role_support_weight,
            self.on_the_pitch(side, drawn),
        )
    }

    /// What a group short of a full one is worth as a factor on the player the resolver drew from
    /// it. A side that leaves a slot of its back four or front two empty is read as if an average
    /// outfield player of the same side stood there. Exactly 1.0 for a full group, and exactly 1.0
    /// at a weight of 0. See [`crate::group_depth`].
    pub(super) fn group_depth_factor(
        &self,
        side: Side,
        group: Position,
        read: fn(&PlayerData) -> f64,
    ) -> f64 {
        // A configuration written before this existed (weight 0) does no work at all: the reading is
        // exactly 1.0, and the engine it was calibrated on is unchanged.
        if self.config.group_depth_weight <= 0.0 {
            return 1.0;
        }
        let players = || {
            self.team_ref(side)
                .players
                .iter()
                .filter(|player| !self.sent_off.contains(&player.id))
        };
        let group_values: Vec<f64> = players()
            .filter(|player| player.position == group)
            .map(read)
            .collect();
        let outfield_values: Vec<f64> = players()
            .filter(|player| player.position != Position::Goalkeeper)
            .map(read)
            .collect();
        crate::group_depth::depth_factor(
            &group_values,
            &outfield_values,
            crate::group_depth::full_group(group),
            self.config.group_depth_weight,
        )
    }

    pub(super) fn effective_midfield(&self, side: Side) -> f64 {
        let base = self.team_ref(side).midfield_rating();
        let modifier = play_style_modifier(
            self.team_ref(side).play_style,
            PlayStylePhase::Midfield,
            true,
        );
        base * modifier * home_mod(side, &self.config)
    }

    pub(super) fn effective_press(&self, pressing_side: Side) -> f64 {
        let team = self.team_ref(pressing_side);
        let base = team.position_attr_avg(Position::Midfielder, |p| {
            ((p.stamina as u16 + p.tackling as u16 + p.pace as u16) / 3) as u8
        });
        let modifier = play_style_modifier(team.play_style, PlayStylePhase::Press, true);
        base * modifier
            * tactics_pressing_press(&team.tactics)
            * home_mod(pressing_side, &self.config)
            * self.role_support(pressing_side, PlayStylePhase::Press, Position::Midfielder)
    }

    // -----------------------------------------------------------------------
    // Internal accessors
    // -----------------------------------------------------------------------

    pub(super) fn team_ref(&self, side: Side) -> &TeamData {
        match side {
            Side::Home => &self.home,
            Side::Away => &self.away,
        }
    }

    pub(super) fn team_mut(&mut self, side: Side) -> &mut TeamData {
        match side {
            Side::Home => &mut self.home,
            Side::Away => &mut self.away,
        }
    }

    pub(super) fn set_pieces_ref(&self, side: Side) -> &SetPieceTakers {
        match side {
            Side::Home => &self.home_set_pieces,
            Side::Away => &self.away_set_pieces,
        }
    }

    pub(super) fn set_pieces_mut(&mut self, side: Side) -> &mut SetPieceTakers {
        match side {
            Side::Home => &mut self.home_set_pieces,
            Side::Away => &mut self.away_set_pieces,
        }
    }

    /// Classify a goal about to be scored by `side`, using the CURRENT (pre-increment) score.
    /// This side's goals, then the opponent's.
    pub(crate) fn score_for(&self, side: Side) -> (u8, u8) {
        match side {
            Side::Home => (self.home_score, self.away_score),
            Side::Away => (self.away_score, self.home_score),
        }
    }

    /// The goalkeeper this side still has on the pitch: one who has not been
    /// sent off. The one answer to "is anybody in goal", for choosing who
    /// faces a shot, for putting a keeper on, and for the AI deciding it must.
    pub(crate) fn keeper_on_the_pitch(&self, side: Side) -> Option<&PlayerData> {
        self.team_ref(side)
            .players
            .iter()
            .find(|p| p.position == Position::Goalkeeper && !self.sent_off.contains(&p.id))
    }

    pub(super) fn goal_context(&self, side: Side) -> GoalContext {
        let (own, opp) = self.score_for(side);
        let own_new = own + 1;
        if own == 0 && opp == 0 {
            GoalContext::Opener
        } else if own_new == opp {
            GoalContext::Equaliser
        } else if own_new > opp {
            GoalContext::Extends
        } else {
            GoalContext::Consolation
        }
    }

    pub(super) fn add_goal(&mut self, side: Side) {
        match side {
            Side::Home => self.home_score += 1,
            Side::Away => self.away_score += 1,
        }
    }
}

// ---------------------------------------------------------------------------
// What each contest reads of a group, for the depth-aware reading
// ---------------------------------------------------------------------------

/// The shot: shooting, composure, decisions — the attributes [`crate::live_match::zone_resolution`]
/// averages for a shooter.
pub(super) fn finishing_read(player: &PlayerData) -> f64 {
    (f64::from(player.shooting) + f64::from(player.composure) + f64::from(player.decisions)) / 3.0
}

/// The attacking third: dribbling, pace, agility, composure — the forward's own contest.
pub(super) fn run_read(player: &PlayerData) -> f64 {
    (f64::from(player.dribbling)
        + f64::from(player.pace)
        + f64::from(player.agility)
        + f64::from(player.composure))
        / 4.0
}

/// The attacking third, defending it: defending, tackling, positioning, aerial.
pub(super) fn defender_hold_read(player: &PlayerData) -> f64 {
    (f64::from(player.defending)
        + f64::from(player.tackling)
        + f64::from(player.positioning)
        + f64::from(player.aerial))
        / 4.0
}

/// The midfield contest, on the ball: dribbling, passing, vision, teamwork.
pub(super) fn midfield_carry_read(player: &PlayerData) -> f64 {
    (f64::from(player.dribbling)
        + f64::from(player.passing)
        + f64::from(player.vision)
        + f64::from(player.teamwork))
        / 4.0
}

/// The midfield contest, winning it back: tackling, positioning, decisions, teamwork.
pub(super) fn midfield_tackle_read(player: &PlayerData) -> f64 {
    (f64::from(player.tackling)
        + f64::from(player.positioning)
        + f64::from(player.decisions)
        + f64::from(player.teamwork))
        / 4.0
}

/// Map a shooter's effective rating to a danger band for shot commentary.
pub(super) fn danger_band(shoot_rating: f64) -> DangerBand {
    if shoot_rating >= 68.0 {
        DangerBand::BigChance
    } else if shoot_rating >= 50.0 {
        DangerBand::Decent
    } else {
        DangerBand::Speculative
    }
}

/// Map a keeper's effective rating to a save-quality band.
pub(super) fn save_quality(gk_rating: f64) -> SaveQuality {
    if gk_rating >= 68.0 {
        SaveQuality::WorldClass
    } else if gk_rating >= 50.0 {
        SaveQuality::Strong
    } else {
        SaveQuality::Routine
    }
}

/// Map a fouler's aggression (0-100) to a foul-severity band.
pub(super) fn foul_severity(aggression: u8) -> FoulSeverity {
    if aggression >= 70 {
        FoulSeverity::Reckless
    } else if aggression >= 40 {
        FoulSeverity::Hard
    } else {
        FoulSeverity::Soft
    }
}

#[cfg(test)]
mod commentary_detail_tests {
    use super::*;
    use crate::event::GoalContext;

    #[test]
    fn danger_band_thresholds() {
        assert_eq!(danger_band(40.0), DangerBand::Speculative);
        assert_eq!(danger_band(49.9), DangerBand::Speculative);
        assert_eq!(danger_band(50.0), DangerBand::Decent);
        assert_eq!(danger_band(55.0), DangerBand::Decent);
        assert_eq!(danger_band(67.9), DangerBand::Decent);
        assert_eq!(danger_band(68.0), DangerBand::BigChance);
        assert_eq!(danger_band(75.0), DangerBand::BigChance);
    }

    #[test]
    fn save_quality_thresholds() {
        assert_eq!(save_quality(40.0), SaveQuality::Routine);
        assert_eq!(save_quality(49.9), SaveQuality::Routine);
        assert_eq!(save_quality(50.0), SaveQuality::Strong);
        assert_eq!(save_quality(55.0), SaveQuality::Strong);
        assert_eq!(save_quality(67.9), SaveQuality::Strong);
        assert_eq!(save_quality(68.0), SaveQuality::WorldClass);
        assert_eq!(save_quality(75.0), SaveQuality::WorldClass);
    }

    #[test]
    fn foul_severity_thresholds() {
        assert_eq!(foul_severity(20), FoulSeverity::Soft);
        assert_eq!(foul_severity(39), FoulSeverity::Soft);
        assert_eq!(foul_severity(40), FoulSeverity::Hard);
        assert_eq!(foul_severity(55), FoulSeverity::Hard);
        assert_eq!(foul_severity(69), FoulSeverity::Hard);
        assert_eq!(foul_severity(70), FoulSeverity::Reckless);
        assert_eq!(foul_severity(85), FoulSeverity::Reckless);
    }

    fn make_test_player(id: &str, pos: crate::types::Position) -> crate::types::PlayerData {
        crate::types::PlayerData {
            id: id.to_string(),
            name: id.to_string(),
            position: pos,
            ovr: 70,
            condition: 90,
            fitness: 75,
            pace: 70,
            stamina: 70,
            strength: 70,
            agility: 70,
            passing: 70,
            shooting: 70,
            tackling: 70,
            dribbling: 70,
            defending: 70,
            positioning: 70,
            vision: 70,
            decisions: 70,
            composure: 70,
            aggression: 70,
            teamwork: 70,
            leadership: 70,
            handling: 70,
            reflexes: 70,
            aerial: 70,
            traits: vec![],
            role: crate::types::PlayerRole::Standard,
            mindset: 0,
        }
    }

    fn make_test_state() -> LiveMatchState {
        use crate::types::{MatchConfig, PlayStyle, Position, TeamData};
        let make_team = |id: &str| TeamData {
            id: id.to_string(),
            name: id.to_string(),
            formation: "4-4-2".to_string(),
            play_style: PlayStyle::Balanced,
            players: vec![
                make_test_player(&format!("{}_gk", id), Position::Goalkeeper),
                make_test_player(&format!("{}_d1", id), Position::Defender),
                make_test_player(&format!("{}_d2", id), Position::Defender),
                make_test_player(&format!("{}_d3", id), Position::Defender),
                make_test_player(&format!("{}_d4", id), Position::Defender),
                make_test_player(&format!("{}_m1", id), Position::Midfielder),
                make_test_player(&format!("{}_m2", id), Position::Midfielder),
                make_test_player(&format!("{}_m3", id), Position::Midfielder),
                make_test_player(&format!("{}_m4", id), Position::Midfielder),
                make_test_player(&format!("{}_f1", id), Position::Forward),
                make_test_player(&format!("{}_f2", id), Position::Forward),
            ],
            tactics: crate::types::TacticsConfig::default(),
        };
        LiveMatchState::new(
            make_team("home"),
            make_team("away"),
            MatchConfig::default(),
            vec![],
            vec![],
            false,
        )
    }

    /// Given a side whose two forwards finish far better than the rest of it
    /// When its forwards are read with both on the pitch, with one sent off, and with the rule
    ///      switched off
    /// Then the full front two is worth its plain mean, the lone forward is worth less than his own
    ///      finishing (the empty slot is an average outfield player of the same side), and a
    ///      configuration that predates the rule reads the plain mean exactly.
    #[test]
    fn a_lone_forward_is_read_at_the_depth_of_his_front_two() {
        use crate::types::PlayerData;
        let mut state = make_test_state();
        for player in state
            .team_mut(Side::Home)
            .players
            .iter_mut()
            .filter(|player| player.position == Position::Forward)
        {
            player.shooting = 90;
        }
        let shooting = |player: &PlayerData| f64::from(player.shooting);

        let full = state.group_depth_factor(Side::Home, Position::Forward, shooting);
        assert_eq!(full, 1.0, "a full front two was priced at {full}");

        state.test_send_off("home_f2");
        let lone = state.group_depth_factor(Side::Home, Position::Forward, shooting);
        assert!(
            lone < 0.95,
            "a lone 90-rated forward was read at {lone} of his own finishing"
        );

        state.config.group_depth_weight = 0.0;
        let plain = state.group_depth_factor(Side::Home, Position::Forward, shooting);
        assert_eq!(plain, 1.0, "weight 0 read the depth rule at {plain}");
    }

    #[test]
    fn goal_context_classifies_correctly() {
        let mut state = make_test_state();
        // 0-0, Home about to score -> Opener
        state.home_score = 0;
        state.away_score = 0;
        assert_eq!(state.goal_context(Side::Home), GoalContext::Opener);
        // 0-1, Home about to score -> Equaliser (0+1 == 1)
        state.home_score = 0;
        state.away_score = 1;
        assert_eq!(state.goal_context(Side::Home), GoalContext::Equaliser);
        // 1-0, Home about to score -> Extends (1+1 > 0)
        state.home_score = 1;
        state.away_score = 0;
        assert_eq!(state.goal_context(Side::Home), GoalContext::Extends);
        // 0-2, Home about to score -> Consolation (0+1 < 2)
        state.home_score = 0;
        state.away_score = 2;
        assert_eq!(state.goal_context(Side::Home), GoalContext::Consolation);
        // Away-side flip: 1-0, Away about to score -> Equaliser
        state.home_score = 1;
        state.away_score = 0;
        assert_eq!(state.goal_context(Side::Away), GoalContext::Equaliser);
    }

    /// Once any goal has been scored — including a penalty, which reaches the
    /// scoreboard through `add_goal` exactly like an open-play goal — no later
    /// goal can be an `Opener`. This pins the cross-path invariant that
    /// `first_goal_detail_is_opener` depends on: that test deliberately skips
    /// seeds where a `PenaltyGoal` scores first, so the penalty-before-goal
    /// case is verified here instead.
    #[test]
    fn goal_after_a_prior_goal_is_never_opener() {
        let mut state = make_test_state();
        // Simulate a converted penalty for the home side via the real scoring API.
        state.add_goal(Side::Home);
        assert_eq!(state.home_score, 1);

        // The scoreboard has moved, so neither side's next goal opens the scoring.
        assert_ne!(state.goal_context(Side::Home), GoalContext::Opener);
        assert_ne!(state.goal_context(Side::Away), GoalContext::Opener);
        // Specifically: home extends the lead, away equalises.
        assert_eq!(state.goal_context(Side::Home), GoalContext::Extends);
        assert_eq!(state.goal_context(Side::Away), GoalContext::Equaliser);
    }
}

#[cfg(test)]
mod empty_squad_tests {
    use crate::live_match::LiveMatchState;
    use crate::types::{MatchConfig, PlayStyle, Side, TacticsConfig, TeamData};

    fn empty_team(id: &str) -> TeamData {
        TeamData {
            id: id.to_string(),
            name: id.to_string(),
            formation: "4-4-2".to_string(),
            play_style: PlayStyle::Balanced,
            tactics: TacticsConfig::default(),
            players: vec![],
        }
    }

    /// The batch engine refuses a match with an empty side, but the live,
    /// spectator and delegated paths build `LiveMatchState` directly and never
    /// reach that guard. Goalkeeper selection ended by indexing `players[0]`,
    /// so a shootout with an empty XI panicked out of the Tauri command and
    /// left the window with no response.
    #[test]
    fn picking_a_goalkeeper_from_nobody_does_not_panic() {
        let state = LiveMatchState::new(
            empty_team("home"),
            empty_team("away"),
            MatchConfig::default(),
            vec![],
            vec![],
            true,
        );

        let keeper = state.pick_goalkeeper(Side::Home);

        assert!(keeper.id.is_empty(), "nobody is available to keep goal");
    }
}
