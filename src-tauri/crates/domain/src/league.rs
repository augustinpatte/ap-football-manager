use crate::competition_rules::{CupRules, LadderRules, ReserveSide, Tiebreaker, WithdrawnSide};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
pub enum CompetitionType {
    #[default]
    League,
    Cup,
    ContinentalClub,
    InternationalClub,
    InternationalNation,
    FriendlyCup,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
pub enum CompetitionScope {
    #[default]
    Domestic,
    Regional,
    Continental,
    International,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
pub enum CompetitionFormat {
    #[default]
    LeagueTable,
    Knockout,
    GroupAndKnockout,
    /// A UEFA-style league phase (one shared ranking, each club meeting only some of the others)
    /// followed by two-legged knockout rounds. Its rules and state live in
    /// [`crate::league_phase`]; it is neither a round-robin nor a set of groups.
    LeaguePhaseAndKnockout,
}

/// Smallest supported group; authored values below this are rejected.
pub const MIN_GROUP_SIZE: u32 = 2;

/// Legacy and built-in group size when no authored override is supplied.
pub const DEFAULT_GROUP_SIZE: u32 = 4;

fn default_group_size() -> u32 {
    DEFAULT_GROUP_SIZE
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct CompetitionRules {
    pub format: CompetitionFormat,
    pub counts_in_season_flow: bool,
    /// Maximum clubs per snake-seeded group; uneven fields are balanced.
    #[serde(default = "default_group_size")]
    pub group_size: u32,
    /// Group-and-knockout only: clubs advancing from each group.
    pub group_qualifiers_per_group: u32,
    /// Group-and-knockout only: additional best next-placed finishers across
    /// all groups that also advance (the 2026 World Cup's "best thirds").
    pub group_best_third_qualifiers: u32,
    /// Round-robin legs played inside each group.
    pub group_stage_legs: u8,
    /// Days between group-stage matchdays.
    pub group_matchday_gap_days: u32,
    /// Days between knockout rounds.
    pub knockout_round_gap_days: u32,
    /// Maximum fixtures scheduled on the same day within a single knockout round.
    /// Defaults to 1 (each match on its own day). Set higher for large tournaments
    /// like the World Cup where multiple matches happen on the same day.
    #[serde(default = "default_knockout_matches_per_day")]
    pub knockout_matches_per_day: u32,
    /// Order in which a league table is settled between clubs level on points. Empty: the
    /// generic order (points, goal difference, goals scored).
    #[serde(default)]
    pub tiebreakers: Vec<Tiebreaker>,
    /// League tables: what moves between this division and the one below it, season by season.
    #[serde(default)]
    pub ladder: LadderRules,
    /// Domestic competitions: the reserve sides (B teams) of the country and their parent clubs.
    #[serde(default)]
    pub reserve_sides: Vec<ReserveSide>,
    /// League tables: reserve sides sent out of this division by their parent club.
    #[serde(default)]
    pub withdrawn_sides: Vec<WithdrawnSide>,
    /// Knockout cups: feeding, draw and dates.
    #[serde(default)]
    pub cup: CupRules,
    /// League-phase competitions only. Absent in every other format, and not written when absent,
    /// so existing competitions serialize exactly as they did.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub league_phase: Option<crate::league_phase::LeaguePhaseRules>,
}

fn default_knockout_matches_per_day() -> u32 {
    1
}

impl Default for CompetitionRules {
    fn default() -> Self {
        Self {
            format: CompetitionFormat::LeagueTable,
            counts_in_season_flow: true,
            group_size: DEFAULT_GROUP_SIZE,
            group_qualifiers_per_group: 2,
            group_best_third_qualifiers: 0,
            group_stage_legs: 2,
            group_matchday_gap_days: 7,
            knockout_round_gap_days: 14,
            knockout_matches_per_day: 1,
            tiebreakers: Vec::new(),
            ladder: LadderRules::default(),
            reserve_sides: Vec::new(),
            withdrawn_sides: Vec::new(),
            cup: CupRules::default(),
            league_phase: None,
        }
    }
}

/// One group of a group-and-knockout competition: a mini league table whose
/// top finishers advance to the knockout rounds.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct GroupState {
    pub id: String,
    /// Short label ("A", "B", …); the UI renders it as "Group A".
    pub name: String,
    pub team_ids: Vec<String>,
    pub standings: Vec<StandingEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(default)]
pub struct KnockoutRoundState {
    pub id: String,
    pub name: String,
    pub fixture_ids: Vec<String>,
    /// Teams that advance from this round without playing (byes), used when the
    /// entrant count is not a power of two.
    pub bye_team_ids: Vec<String>,
    pub completed: bool,
}

/// One qualification berth a competition awards into another, based on this
/// season's results (e.g. "league finishers 1–4 enter the Champions Cup").
/// Authored on competition definitions; carried on the runtime competition so
/// it can be evaluated at season rollover.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Berth {
    /// Competition id the qualifying club(s) enter.
    pub target: String,
    /// How the qualifying club(s) are chosen from this competition's results.
    pub rule: BerthRule,
    /// Optional cascade: when a chosen club has already taken a higher-priority
    /// berth, its place passes to this competition instead (e.g. cup winner
    /// already in the Champions Cup → their cup berth drops to the Europa Cup).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fallback_to: Option<String>,
}

/// How a [`Berth`] selects qualifying clubs from the source competition.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum BerthRule {
    /// League finishers in the inclusive 1-based range `[from, to]`.
    PositionRange { from: u32, to: u32 },
    /// The winner of this (knockout/group-and-knockout) competition.
    CupWinner,
    /// The winner of a playoff contested by league finishers in the inclusive
    /// 1-based range `[from, to]`.
    PlayoffWinner { from: u32, to: u32 },
    /// Set on a league-phase competition, targeting itself: the clubs of its current edition that
    /// no domestic league of the world carries keep their place. Their association's league is not
    /// simulated, so there is no domestic result to requalify them by; the place stays with the
    /// club until a European result (a titleholder, a vacancy) moves it. Synthetic by design.
    Incumbent,
    /// Set on a league-phase competition: the winner of its finished edition qualifies for the
    /// berth's target (the Champions League titleholder keeps its place, the Europa League's
    /// takes one in the Champions League, the Conference League's one in the Europa League).
    Titleholder,
    /// Set on a league table: the club finishing `position` qualifies when the league's association
    /// is one of the `places` best performers in the previous European editions, by the
    /// coefficient points its clubs earned per club (UEFA's European performance spots).
    EuropeanPerformance { position: u32, places: u32 },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct League {
    pub id: String,
    pub name: String,
    pub kind: CompetitionType,
    pub scope: CompetitionScope,
    pub season: u32,
    pub region_id: Option<String>,
    pub country_id: Option<String>,
    #[serde(default)]
    pub required_region_ids: Vec<String>,
    pub participant_ids: Vec<String>,
    pub rules: CompetitionRules,
    pub fixtures: Vec<Fixture>,
    pub standings: Vec<StandingEntry>,
    #[serde(default)]
    pub groups: Vec<GroupState>,
    pub knockout_rounds: Vec<KnockoutRoundState>,
    #[serde(default)]
    pub transfer_log: Vec<CompletedTransfer>,
    #[serde(default)]
    pub transfer_rumours: Vec<TransferRumour>,
    #[serde(default)]
    pub priority: u32,
    /// Qualification berths this competition awards, evaluated at rollover.
    #[serde(default)]
    pub berths: Vec<Berth>,
    /// Calendar month the season starts (1–12). Stored so rollover can compute
    /// the correct next-season start date without re-reading the definition.
    #[serde(default = "default_season_start_month")]
    pub season_start_month: u8,
    /// Day of month the season starts (1–31).
    #[serde(default = "default_season_start_day")]
    pub season_start_day: u8,
    /// Optional i18n key for the competition name. When set, the frontend
    /// translates via `t(name_key, { year })` instead of displaying `name` raw.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name_key: Option<String>,
    /// Durable authoring identity and edition provenance. Absent in legacy saves.
    #[serde(default)]
    pub calendar: Option<crate::competition_calendar::CalendarMetadata>,
    /// League-phase competitions only: pots, draw, ranking inputs, stage and knockout ties. Not
    /// written when absent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub league_phase: Option<crate::league_phase::LeaguePhaseState>,
}

fn default_season_start_month() -> u8 {
    8
}
fn default_season_start_day() -> u8 {
    1
}

impl Default for League {
    fn default() -> Self {
        Self {
            id: String::new(),
            name: String::new(),
            kind: CompetitionType::League,
            scope: CompetitionScope::Domestic,
            season: 0,
            region_id: None,
            country_id: None,
            required_region_ids: Vec::new(),
            participant_ids: Vec::new(),
            rules: CompetitionRules::default(),
            fixtures: Vec::new(),
            standings: Vec::new(),
            groups: Vec::new(),
            knockout_rounds: Vec::new(),
            transfer_log: Vec::new(),
            transfer_rumours: Vec::new(),
            priority: 0,
            berths: Vec::new(),
            season_start_month: default_season_start_month(),
            season_start_day: default_season_start_day(),
            name_key: None,
            calendar: None,
            league_phase: None,
        }
    }
}

pub type CompetitionState = League;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct CompletedTransfer {
    pub date: String,
    pub from_team_id: String,
    pub to_team_id: String,
    pub player_id: String,
    pub fee: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct TransferRumour {
    pub id: String,
    pub date: String,
    pub player_id: String,
    pub player_name: String,
    pub team_id: String,
    pub team_name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
pub enum FixtureCompetition {
    #[default]
    League,
    Cup,
    ContinentalClub,
    InternationalClub,
    InternationalNation,
    Friendly,
    FriendlyCup,
    PreseasonTournament,
}

impl FixtureCompetition {
    /// Whether a match of this kind is played for something: not a friendly, a friendly cup or a
    /// preseason tournament. The one statement of it, for fixtures and recorded lines alike.
    pub fn is_competitive(&self) -> bool {
        !matches!(
            self,
            Self::Friendly | Self::FriendlyCup | Self::PreseasonTournament
        )
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct Fixture {
    pub id: String,
    pub competition_id: String,
    pub matchday: u32,
    pub date: String, // ISO 8601 date
    pub home_team_id: String,
    pub away_team_id: String,
    pub competition: FixtureCompetition,
    pub status: FixtureStatus,
    pub result: Option<MatchResult>,
    /// Set when the match was moved off a date the player had already been shown.
    #[serde(default)]
    pub postponement: Option<Postponement>,
}

/// Written by hand, not derived, to add `competitive` and `advancing_team_id` to what the screens
/// receive. Both are computed (from `competition`, from `result`), not fields; but every serializer
/// of a fixture, including the save's JSON, writes them, and `Deserialize` ignores them on the way
/// back in (a saved fixture loads with or without them). `advancing_team_id` is the side a knockout
/// tie sends on, so a screen reads it for knockout fixtures only. The destructuring below makes a new `Fixture` field a compile error here,
/// so it cannot be dropped from every save unnoticed.
impl Serialize for Fixture {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeStruct;
        let Fixture {
            id,
            competition_id,
            matchday,
            date,
            home_team_id,
            away_team_id,
            competition,
            status,
            result,
            postponement,
        } = self;
        let mut fixture = serializer.serialize_struct("Fixture", 12)?;
        fixture.serialize_field("id", id)?;
        fixture.serialize_field("competition_id", competition_id)?;
        fixture.serialize_field("matchday", matchday)?;
        fixture.serialize_field("date", date)?;
        fixture.serialize_field("home_team_id", home_team_id)?;
        fixture.serialize_field("away_team_id", away_team_id)?;
        fixture.serialize_field("competition", competition)?;
        fixture.serialize_field("status", status)?;
        fixture.serialize_field("result", result)?;
        fixture.serialize_field("postponement", postponement)?;
        fixture.serialize_field("competitive", &self.is_competitive())?;
        fixture.serialize_field("advancing_team_id", &self.advancing_team_id())?;
        fixture.end()
    }
}

/// Where a moved match was first scheduled and why it moved.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Postponement {
    pub original_date: String,
    pub reason: RescheduleReason,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum RescheduleReason {
    InternationalWindow,
    CupTie,
    ContinentalTie,
    LeagueClash,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum FixtureStatus {
    Scheduled,
    InProgress,
    Completed,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct MatchResult {
    pub home_goals: u8,
    pub away_goals: u8,
    pub home_scorers: Vec<GoalEvent>,
    pub away_scorers: Vec<GoalEvent>,
    #[serde(default)]
    pub report: Option<CompactMatchReport>,
    /// Penalty-shootout score when a knockout tie is level after extra time.
    /// `None` for matches that never went to a shootout (the default). When set,
    /// it — not the regulation goals — decides who advances.
    #[serde(default)]
    pub home_penalties: Option<u8>,
    #[serde(default)]
    pub away_penalties: Option<u8>,
}

impl MatchResult {
    /// Whether the home side advances from a knockout tie: the penalty
    /// shootout decides it when the tie went to one, otherwise the goals do
    /// (a level result with no shootout still favours home, as before).
    pub fn advancing_is_home(&self) -> bool {
        match (self.home_penalties, self.away_penalties) {
            // A shootout only decides a tie that was level after regulation (and
            // extra time). Guarding on equal goals keeps a malformed or
            // mis-deserialized result — penalties set on a non-level score — from
            // flipping the rightful winner.
            (Some(home), Some(away)) if self.home_goals == self.away_goals => home >= away,
            _ => self.home_goals >= self.away_goals,
        }
    }
}

#[cfg(test)]
mod match_result_tests {
    use super::MatchResult;

    fn result(home: u8, away: u8, pens: Option<(u8, u8)>) -> MatchResult {
        MatchResult {
            home_goals: home,
            away_goals: away,
            home_penalties: pens.map(|(h, _)| h),
            away_penalties: pens.map(|(_, a)| a),
            ..Default::default()
        }
    }

    #[test]
    fn shootout_decides_a_level_knockout_not_the_home_side() {
        // 1-1, away wins the shootout 4-2 → away advances, not home.
        assert!(!result(1, 1, Some((2, 4))).advancing_is_home());
        // 1-1, home wins the shootout → home advances.
        assert!(result(1, 1, Some((5, 4))).advancing_is_home());
        // Decisive in regulation: goals decide, shootout untouched.
        assert!(result(2, 1, None).advancing_is_home());
        assert!(!result(0, 2, None).advancing_is_home());
    }

    #[test]
    fn penalties_only_decide_a_level_score() {
        // Malformed data: penalties present on a decisive 2-1. The goals must
        // win — the (lower) penalty tally cannot flip the rightful winner.
        assert!(result(2, 1, Some((1, 5))).advancing_is_home());
        assert!(!result(1, 2, Some((5, 1))).advancing_is_home());
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GoalEvent {
    pub player_id: String,
    pub minute: u8,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct CompactMatchReport {
    pub total_minutes: u8,
    /// Whether the match went to extra time, as the engine recorded it. `None` for a report saved
    /// before the engine said so: unknown, never guessed from the clock (see
    /// [`Self::went_to_extra_time`]).
    #[serde(default)]
    pub extra_time_played: Option<bool>,
    pub home_stats: CompactTeamMatchStats,
    pub away_stats: CompactTeamMatchStats,
    pub events: Vec<CompactMatchEvent>,
    /// The marks out of ten of the players the engine rated, by player id. Kept only for a match
    /// the user's club played (the post-match page is the one reader), so a save does not carry
    /// 22 numbers for every fixture of the world. Absent from reports saved before marks were kept.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub player_ratings: std::collections::BTreeMap<String, f32>,
}

impl CompactMatchReport {
    /// Whether extra time was played. The recorded flag decides; a report saved before it existed
    /// has none, and only the one thing the clock can prove is read from it: extra time adds 30
    /// minutes to a match that has already run at least 90, so a clock of 120 or more cannot be
    /// stoppage time. A shorter legacy clock says nothing, and is read as no extra time.
    pub fn went_to_extra_time(&self) -> bool {
        self.extra_time_played
            .unwrap_or(self.total_minutes >= EXTRA_TIME_MINIMUM_CLOCK)
    }
}

/// The shortest clock a match can show after extra time (90 minutes plus two 15-minute periods).
const EXTRA_TIME_MINIMUM_CLOCK: u8 = 120;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct CompactTeamMatchStats {
    pub possession_pct: u8,
    pub shots: u16,
    pub shots_on_target: u16,
    pub fouls: u16,
    pub corners: u16,
    pub yellow_cards: u8,
    pub red_cards: u8,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct CompactMatchEvent {
    pub minute: u8,
    pub event_type: String,
    pub side: String,
    pub player_id: Option<String>,
    pub secondary_player_id: Option<String>,
    /// For a goal that is an own goal: the player who put it into his own net (`player_id` is empty,
    /// nobody is credited with the goal). Absent in records from before Run F4.2.
    #[serde(default)]
    pub own_goal_by: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StandingEntry {
    pub team_id: String,
    pub played: u32,
    pub won: u32,
    pub drawn: u32,
    pub lost: u32,
    pub goals_for: u32,
    pub goals_against: u32,
    pub points: u32,
}

impl StandingEntry {
    pub fn new(team_id: String) -> Self {
        Self {
            team_id,
            played: 0,
            won: 0,
            drawn: 0,
            lost: 0,
            goals_for: 0,
            goals_against: 0,
            points: 0,
        }
    }

    pub fn goal_difference(&self) -> i32 {
        self.goals_for as i32 - self.goals_against as i32
    }

    pub fn record_result(&mut self, goals_for: u8, goals_against: u8) {
        self.played += 1;
        self.goals_for += goals_for as u32;
        self.goals_against += goals_against as u32;
        if goals_for > goals_against {
            self.won += 1;
            self.points += 3;
        } else if goals_for == goals_against {
            self.drawn += 1;
            self.points += 1;
        } else {
            self.lost += 1;
        }
    }
}

impl Fixture {
    pub fn counts_for_league_standings(&self) -> bool {
        matches!(self.competition, FixtureCompetition::League)
    }

    /// Whether the match is played for something: everything but a friendly, a friendly cup and a
    /// preseason tournament. The one statement of it (the cup summaries, the completion proof and
    /// the screens all ask it).
    pub fn is_competitive(&self) -> bool {
        self.competition.is_competitive()
    }

    /// The team advancing from this knockout fixture once a result is
    /// recorded: the winner on goals, or on penalties after a drawn tie.
    pub fn advancing_team_id(&self) -> Option<&str> {
        let result = self.result.as_ref()?;
        Some(if result.advancing_is_home() {
            self.home_team_id.as_str()
        } else {
            self.away_team_id.as_str()
        })
    }

    pub fn generates_match_report_news(&self) -> bool {
        matches!(
            self.competition,
            FixtureCompetition::League
                | FixtureCompetition::Cup
                | FixtureCompetition::ContinentalClub
                | FixtureCompetition::InternationalClub
                | FixtureCompetition::InternationalNation
                | FixtureCompetition::Friendly
                | FixtureCompetition::FriendlyCup
                | FixtureCompetition::PreseasonTournament
        )
    }
}

impl League {
    pub fn new(id: String, name: String, season: u32, team_ids: &[String]) -> Self {
        let standings = team_ids
            .iter()
            .map(|tid| StandingEntry::new(tid.clone()))
            .collect();

        Self {
            id,
            name,
            kind: CompetitionType::League,
            scope: CompetitionScope::Domestic,
            season,
            region_id: None,
            country_id: None,
            required_region_ids: Vec::new(),
            participant_ids: team_ids.to_vec(),
            rules: CompetitionRules::default(),
            fixtures: Vec::new(),
            standings,
            groups: Vec::new(),
            knockout_rounds: Vec::new(),
            transfer_log: Vec::new(),
            transfer_rumours: Vec::new(),
            priority: 0,
            berths: Vec::new(),
            season_start_month: default_season_start_month(),
            season_start_day: default_season_start_day(),
            name_key: None,
            calendar: None,
            league_phase: None,
        }
    }

    /// Whether `fixture_id` belongs to one of this competition's knockout
    /// rounds — a tie that must produce a winner. Knockout pairings are
    /// single-leg (the schedule generator never creates two-legged ties).
    pub fn is_knockout_fixture(&self, fixture_id: &str) -> bool {
        self.knockout_rounds
            .iter()
            .any(|round| round.fixture_ids.iter().any(|id| id == fixture_id))
    }

    /// The table in finishing order. A competition with authored `tiebreakers` settles level
    /// clubs by them (head-to-head included, read from this competition's own results);
    /// otherwise by points, goal difference and goals scored.
    pub fn sorted_standings(&self) -> Vec<StandingEntry> {
        // A league phase is ranked by Article 18, which the generic order cannot reproduce: its
        // own table is already in finishing order.
        if let Some(state) = self
            .league_phase
            .as_ref()
            .filter(|state| !state.table.is_empty())
        {
            return state.table.iter().map(|row| row.standing()).collect();
        }
        if self.rules.tiebreakers.is_empty() {
            return sort_standings(self.standings.clone());
        }
        crate::table_order::order_table(
            self.standings.clone(),
            &self.rules.tiebreakers,
            &self.fixtures,
            &self.id,
            self.season,
        )
    }
}

/// Orders a table: points, then goal difference, then goals scored. The one ordering of a league
/// table, for a live table and for a snapshot of one alike.
pub fn sort_standings(mut standings: Vec<StandingEntry>) -> Vec<StandingEntry> {
    standings.sort_by(|a, b| {
        b.points
            .cmp(&a.points)
            .then(b.goal_difference().cmp(&a.goal_difference()))
            .then(b.goals_for.cmp(&a.goals_for))
    });
    standings
}

impl Default for Fixture {
    fn default() -> Self {
        Self {
            id: String::new(),
            competition_id: String::new(),
            matchday: 0,
            date: String::new(),
            home_team_id: String::new(),
            away_team_id: String::new(),
            competition: FixtureCompetition::League,
            status: FixtureStatus::Scheduled,
            result: None,
            postponement: None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Given a fixture of each competition kind
    /// When it is asked whether it is competitive
    /// Then a friendly, a friendly cup and a preseason tournament are not, and every other kind is.
    #[test]
    fn only_friendlies_and_preseason_tournaments_are_not_competitive() {
        let kinds = [
            (FixtureCompetition::League, true),
            (FixtureCompetition::Cup, true),
            (FixtureCompetition::ContinentalClub, true),
            (FixtureCompetition::InternationalClub, true),
            (FixtureCompetition::InternationalNation, true),
            (FixtureCompetition::Friendly, false),
            (FixtureCompetition::FriendlyCup, false),
            (FixtureCompetition::PreseasonTournament, false),
        ];
        for (competition, expected) in kinds {
            let kind = format!("{competition:?}");
            let fixture = Fixture {
                competition,
                ..Default::default()
            };
            assert_eq!(fixture.is_competitive(), expected, "{kind}");
        }
    }

    /// Given a friendly cup fixture and a league fixture
    /// When they are serialised for the screens
    /// Then each carries `competitive`, the backend's answer, so no screen decides it again.
    #[test]
    fn a_serialised_fixture_says_whether_it_is_competitive() {
        let friendly_cup = Fixture {
            competition: FixtureCompetition::FriendlyCup,
            ..Default::default()
        };

        assert_eq!(
            serde_json::to_value(&friendly_cup).unwrap()["competitive"],
            false
        );
        assert_eq!(
            serde_json::to_value(Fixture::default()).unwrap()["competitive"],
            true
        );
    }

    fn knockout_fixture(home_goals: u8, away_goals: u8, penalties: Option<(u8, u8)>) -> Fixture {
        Fixture {
            home_team_id: "home".to_string(),
            away_team_id: "away".to_string(),
            competition: FixtureCompetition::Cup,
            result: Some(MatchResult {
                home_goals,
                away_goals,
                home_penalties: penalties.map(|(home, _)| home),
                away_penalties: penalties.map(|(_, away)| away),
                ..Default::default()
            }),
            ..Default::default()
        }
    }

    /// Given a knockout tie level after extra time that the away side wins on penalties, a tie the
    ///       home side wins on goals, and a fixture with no result yet
    /// When they are serialised for the screens
    /// Then each carries `advancing_team_id`: the shootout winner, the goals winner, and null.
    #[test]
    fn a_serialised_fixture_names_the_side_that_advances() {
        let on_penalties = knockout_fixture(1, 1, Some((3, 4)));
        let on_goals = knockout_fixture(2, 1, None);
        let unplayed = Fixture::default();

        assert_eq!(
            serde_json::to_value(&on_penalties).unwrap()["advancing_team_id"],
            "away"
        );
        assert_eq!(
            serde_json::to_value(&on_goals).unwrap()["advancing_team_id"],
            "home"
        );
        assert!(serde_json::to_value(&unplayed).unwrap()["advancing_team_id"].is_null());
    }

    /// Given a fixture saved before the field existed, or carrying it
    /// When it is read back
    /// Then it loads either way: the answers are computed, never stored.
    #[test]
    fn a_fixture_loads_with_or_without_the_competitive_field() {
        let written = serde_json::to_string(&Fixture::default()).unwrap();
        let mut old: serde_json::Value = serde_json::from_str(&written).unwrap();
        old.as_object_mut().unwrap().remove("competitive");
        old.as_object_mut().unwrap().remove("advancing_team_id");

        assert!(serde_json::from_str::<Fixture>(&written).is_ok());
        assert!(serde_json::from_value::<Fixture>(old).is_ok());
    }

    #[test]
    fn old_competition_rules_default_to_four_clubs_per_group() {
        let rules: CompetitionRules = serde_json::from_str(
            r#"{"format":"GroupAndKnockout","group_qualifiers_per_group":2,"group_stage_legs":1}"#,
        )
        .unwrap();
        let json = serde_json::to_value(&rules).unwrap();
        assert_eq!(json["group_size"], 4);
        assert_eq!(rules.group_stage_legs, 1);
        assert_eq!(
            serde_json::to_value(CompetitionRules::default()).unwrap()["group_size"],
            4
        );
    }

    fn entry(team: &str, wins: u32, goals_for: u8, goals_against: u8) -> StandingEntry {
        let mut entry = StandingEntry::new(team.to_string());
        for _ in 0..wins {
            entry.record_result(goals_for, goals_against);
        }
        entry
    }

    /// Given a table in no order, when it is sorted, then points decide first, then goal
    /// difference, then goals scored.
    #[test]
    fn a_table_is_ordered_by_points_then_goal_difference_then_goals_scored() {
        let unsorted = vec![
            entry("lowest", 1, 1, 0),
            entry("more_goals", 2, 3, 1),
            entry("best_difference", 2, 4, 1),
            entry("fewer_goals", 2, 2, 0),
        ];

        let sorted: Vec<_> = sort_standings(unsorted)
            .into_iter()
            .map(|e| e.team_id)
            .collect();

        assert_eq!(
            sorted,
            ["best_difference", "more_goals", "fewer_goals", "lowest"]
        );
    }
}

#[cfg(test)]
mod postponement_tests {
    use super::*;
    use serde_json::json;

    /// Given a fixture saved before postponements existed, when it is loaded, then it has none.
    #[test]
    fn a_fixture_saved_before_postponements_loads_without_one() {
        let fixture: Fixture = serde_json::from_value(json!({
            "id": "f1", "competition_id": "c1", "matchday": 3, "date": "2033-03-01",
            "home_team_id": "a", "away_team_id": "b", "competition": "League",
            "status": "Scheduled", "result": null
        }))
        .unwrap();
        assert_eq!(fixture.postponement, None);
    }

    /// Given a postponed fixture, when serialized and loaded, then the original date and reason survive.
    #[test]
    fn a_postponement_round_trips_with_its_original_date_and_reason() {
        let fixture = Fixture {
            postponement: Some(Postponement {
                original_date: "2033-03-01".into(),
                reason: RescheduleReason::CupTie,
            }),
            ..Default::default()
        };
        let loaded: Fixture =
            serde_json::from_value(serde_json::to_value(&fixture).unwrap()).unwrap();
        assert_eq!(loaded.postponement, fixture.postponement);
    }

    /// Given a reason without an original date, when loaded, then it is rejected: the two travel together.
    #[test]
    fn a_reason_without_an_original_date_is_rejected() {
        let loaded = serde_json::from_value::<Fixture>(json!({
            "postponement": { "reason": "CupTie" }
        }));
        assert!(loaded.is_err());
    }

    /// Given the shared cases the frontend mirror is also tested against
    /// When each stored report is asked whether it went to extra time
    /// Then the answer is the case's, so the Rust rule and its TypeScript mirror (threshold and
    ///      precedence of the recorded flag) cannot drift apart silently.
    #[test]
    fn extra_time_follows_the_contract_the_frontend_mirror_is_tested_against() {
        let contract: serde_json::Value = serde_json::from_str(include_str!(
            "../../../../src/components/match/extraTime.contract.json"
        ))
        .unwrap();
        let side = CompactTeamMatchStats {
            possession_pct: 50,
            shots: 0,
            shots_on_target: 0,
            fouls: 0,
            corners: 0,
            yellow_cards: 0,
            red_cards: 0,
        };
        for case in contract["cases"].as_array().unwrap() {
            let report = CompactMatchReport {
                total_minutes: case["total_minutes"].as_u64().unwrap() as u8,
                extra_time_played: case["extra_time_played"].as_bool(),
                home_stats: side.clone(),
                away_stats: side.clone(),
                events: Vec::new(),
                player_ratings: Default::default(),
            };
            assert_eq!(
                report.went_to_extra_time(),
                case["expected"].as_bool().unwrap(),
                "{case}"
            );
        }
    }
}
