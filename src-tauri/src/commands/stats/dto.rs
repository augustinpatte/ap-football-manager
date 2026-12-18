use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PlayerAdvancedMetricDto {
    pub total: u32,
    pub per90: Option<f32>,
    pub percentile: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PlayerAdvancedPassMetricDto {
    pub completed: u32,
    pub attempted: u32,
    pub accuracy: Option<f32>,
    pub percentile: Option<u32>,
    /// The one definition of a pass the figures follow (`chain`, `spatial`, `unknown`). `None`
    /// when the selection mixes definitions (the figures are then withheld and `split` holds each)
    /// or nothing was recorded.
    #[serde(default)]
    pub family: Option<String>,
    /// The passes by definition, one entry per family present.
    #[serde(default)]
    pub split: Vec<ofm_core::analysis::players::PassFigures>,
    /// Passes attempted that no definition can claim (totals folded before definitions were kept,
    /// a match whose team line is gone, season totals that carry none): counted nowhere in the
    /// figures above, and said so rather than added to a definition they may not belong to.
    #[serde(default)]
    pub unattributed_attempted: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PlayerStatsOverviewMetricsDto {
    pub shots: PlayerAdvancedMetricDto,
    pub shots_on_target: PlayerAdvancedMetricDto,
    pub passes: PlayerAdvancedPassMetricDto,
    pub tackles_won: PlayerAdvancedMetricDto,
    pub interceptions: PlayerAdvancedMetricDto,
    pub fouls_committed: PlayerAdvancedMetricDto,
}

/// The competition edition and position the figures and their percentiles are read in.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PeerGroupDto {
    pub competition_id: String,
    pub competition_name: String,
    pub competition_name_key: Option<String>,
    pub country_id: Option<String>,
    pub season: u32,
    /// The broad position group, as the Data Hub groups players.
    pub position: Option<ofm_core::analysis::players::PositionGroup>,
    /// Players of that group with the minutes to be ranked, this one included.
    pub peers: u32,
    pub minutes_required: u32,
}

/// Why no percentile is given, as a key the screen words.
#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum NoPercentile {
    NoLeague,
    NoMatches,
    NotMeasured,
    TooFewMinutes,
    TooFewPeers,
}

/// Every recorded match, at every club: shown beside the season's figures, never ranked.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PlayerCareerTotalsDto {
    pub minutes: u32,
    pub shots: u32,
    pub shots_on_target: u32,
    /// The career's passes by definition of a pass: never one pooled count, because a classic
    /// chain-of-play log and the managed engine's every-pass count are different quantities.
    pub pass_split: Vec<ofm_core::analysis::players::PassFigures>,
    /// Passes attempted that no definition can claim (see `PlayerAdvancedPassMetricDto`).
    pub passes_unattributed_attempted: u32,
    pub tackles_won: u32,
    pub interceptions: u32,
    pub fouls_committed: u32,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PlayerStatsOverviewDto {
    pub percentile_eligible: bool,
    pub no_percentile: Option<NoPercentile>,
    /// `Some` when `metrics` are this season's in that competition; `None` when they are the
    /// career's and no standing is given.
    pub peer_group: Option<PeerGroupDto>,
    pub season_rating_rated: bool,
    /// Whether any minute of the figures had its shots, passes and tackles recorded. False for a
    /// player of a club in the dormant tier, whose lightweight matches record goals, cards and
    /// minutes only: the metrics below are then empty, not zero.
    pub detail_recorded: bool,
    pub metrics: PlayerStatsOverviewMetricsDto,
    /// The career totals, when `metrics` are the season's.
    pub career: Option<PlayerCareerTotalsDto>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct PlayerMatchHistoryEntryDto {
    pub fixture_id: String,
    pub date: String,
    pub competition: String,
    pub matchday: u32,
    pub opponent_team_id: String,
    pub opponent_name: String,
    pub team_goals: u8,
    pub opponent_goals: u8,
    pub minutes_played: u8,
    pub goals: u8,
    pub assists: u8,
    pub shots: u8,
    pub shots_on_target: u8,
    pub passes_completed: u8,
    pub passes_attempted: u8,
    pub tackles_won: u8,
    pub interceptions: u8,
    pub fouls_committed: u8,
    pub yellow_cards: u8,
    pub red_cards: u8,
    pub rating: f32,
    pub rated: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct TeamMatchHistoryEntryDto {
    pub fixture_id: String,
    pub date: String,
    pub competition: String,
    pub matchday: u32,
    pub opponent_team_id: String,
    pub opponent_name: String,
    pub goals_for: u8,
    pub goals_against: u8,
    pub possession_pct: u8,
    pub shots: u16,
    pub shots_on_target: u16,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct TeamAdvancedMetricDto {
    pub total: u32,
    pub per_match: Option<f32>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct TeamAdvancedPassMetricDto {
    pub completed: u32,
    pub attempted: u32,
    pub accuracy: Option<f32>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct TeamStatsOverviewMetricsDto {
    pub shots: TeamAdvancedMetricDto,
    pub shots_on_target: TeamAdvancedMetricDto,
    pub passes: TeamAdvancedPassMetricDto,
    pub tackles_won: TeamAdvancedMetricDto,
    pub interceptions: TeamAdvancedMetricDto,
    pub fouls_committed: TeamAdvancedMetricDto,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct TeamStatsOverviewDto {
    pub matches_played: u32,
    pub goals_for: u32,
    pub goals_against: u32,
    pub goal_difference: i32,
    pub possession_average: Option<f32>,
    pub metrics: TeamStatsOverviewMetricsDto,
}
