use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
pub enum SeasonPhase {
    #[default]
    Preseason,
    InSeason,
    PostSeason,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
pub enum TransferWindowStatus {
    #[default]
    Closed,
    Open,
    DeadlineDay,
}

/// Which of the two registration periods of a season a window is.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
pub enum TransferWindowKind {
    #[default]
    Summer,
    Winter,
}

/// The transfer window the clock is in, or the next one when none is open.
///
/// `opens_on`/`closes_on`/`kind` always describe the same window: the open one, else the next to
/// open. `following_*` describe the window after that one, so a screen can say both "this window
/// closes on X" and "the next one opens on Y".
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(default)]
pub struct TransferWindowContext {
    pub status: TransferWindowStatus,
    pub opens_on: Option<String>,
    pub closes_on: Option<String>,
    pub days_until_opens: Option<i64>,
    pub days_remaining: Option<i64>,
    /// Which window `opens_on`/`closes_on` describe. `None` only in a context built before windows
    /// had a kind (an old save read before its first refresh).
    pub kind: Option<TransferWindowKind>,
    /// When the window after the one described above opens.
    pub following_opens_on: Option<String>,
    pub following_kind: Option<TransferWindowKind>,
    /// The first day of the registration season the clock is in (the opening of its summer
    /// window), `YYYY-MM-DD`. A season has one summer and one winter window, so this stays put
    /// through both and moves exactly once a year: the boundary every seasonal allowance counts
    /// from. Unlike `opens_on` it does not jump to the winter window in January.
    pub season_started_on: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(default)]
pub struct SeasonContext {
    pub phase: SeasonPhase,
    pub season_start: Option<String>,
    pub season_end: Option<String>,
    pub days_until_season_start: Option<i64>,
    pub transfer_window: TransferWindowContext,
    /// Whether the rollover to next season is available *now*.
    ///
    /// This is the same answer `advance_to_next_season` enforces before it will
    /// do anything, so the screen that offers the rollover and the command that
    /// performs it can never disagree. `phase` is not a substitute: it is
    /// derived from the user's primary league alone, while this accounts for
    /// every division the rollover waits on.
    pub season_complete: bool,
}
