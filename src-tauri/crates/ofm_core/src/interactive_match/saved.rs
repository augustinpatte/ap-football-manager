//! An interactive match inside a saved career.
//!
//! A career can be saved while a match is being played. What is stored is compact and authoritative
//! (never a replay, never a frame): the engine's checkpoint (input, configuration and the journal of
//! accepted commands with the tick each was applied at), the controller's own memory (authority,
//! assistant state, order ledger, computer managers' cursors) and the round baselines the career's
//! finalisation needs and cannot recompute after a reload.
//!
//! # Why the baselines travel
//! Starting a live session plays the rest of the day's fixtures and captures the league table as it
//! stood *before* the round, for the round digest. After a reload those fixtures are already played,
//! so re-deriving the baseline would read every delta as zero. They are saved, not recomputed.
//!
//! # Compatibility
//! * `format_version` guards this envelope; the engine's own `version` and the world digest guard the
//!   replay. A build whose engine plays the recorded commands differently refuses the checkpoint
//!   ([`RestoreProblem::Unusable`]) instead of resuming a different match.
//! * Nothing here changes a career without a stored match: old saves have none.
//! * A match that cannot be restored is discarded, the career loads, and its fixture is still
//!   scheduled, so the match can be played from kick-off.

use domain::league::StandingEntry;
use serde::{Deserialize, Serialize};

use super::{InteractiveCheckpoint, InteractiveError, InteractiveMatch};
use crate::game::Game;
use crate::live_match_manager::LiveMatchSession;
use crate::matchday::LeagueRoundContext;

/// Bumped when this envelope changes in a way an older build cannot read.
pub const FORMAT_VERSION: u32 = 1;

/// The parts of the application's live session that finalisation reads and a reload cannot rebuild.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RoundBaselines {
    pub round_matchday: u32,
    pub round_previous_standings: Vec<StandingEntry>,
    pub league_round_context: Option<LeagueRoundContext>,
}

impl RoundBaselines {
    pub fn of(session: &LiveMatchSession) -> Self {
        Self {
            round_matchday: session.round_matchday,
            round_previous_standings: session.round_previous_standings.clone(),
            league_round_context: session.league_round_context.clone(),
        }
    }

    /// Puts the saved baselines back on a live session rebuilt after a reload.
    pub fn apply(self, session: &mut LiveMatchSession) {
        session.round_matchday = self.round_matchday;
        session.round_previous_standings = self.round_previous_standings;
        session.league_round_context = self.league_round_context;
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct SavedMatch {
    format_version: u32,
    baselines: RoundBaselines,
    checkpoint: InteractiveCheckpoint,
}

/// Why a stored match was not resumed. Every one leaves the career loaded and the fixture
/// scheduled; the player is told once ([`RestoreProblem::translation_key`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RestoreProblem {
    /// The stored text is not an interactive match.
    Unreadable,
    /// Written by a build with another envelope version.
    Incompatible(u32),
    /// The engine rejected the checkpoint, or replaying it does not reproduce the saved world.
    Unusable,
    /// The checkpoint decodes and replays, but was started under other rules than the career now
    /// holds for its fixture: another sides' orientation, extra-time policy or earlier-leg score
    /// (a return leg saved by a build that did not decide a tie on the aggregate).
    RulesChanged,
}

impl RestoreProblem {
    /// One message for all of them: the match starts again from kick-off.
    pub fn translation_key(&self) -> &'static str {
        "be.error.interactive.savedMatchDiscarded"
    }
}

/// The text to store for a match in progress.
pub fn encode(
    interactive: &InteractiveMatch,
    baselines: RoundBaselines,
) -> Result<String, InteractiveError> {
    let saved = SavedMatch {
        format_version: FORMAT_VERSION,
        baselines,
        checkpoint: interactive.checkpoint()?,
    };
    serde_json::to_string(&saved).map_err(|e| InteractiveError::Engine(e.to_string()))
}

/// Rebuilds the match and its baselines from stored text, or says why not.
pub fn decode(text: &str) -> Result<(RoundBaselines, InteractiveMatch), RestoreProblem> {
    let value: serde_json::Value =
        serde_json::from_str(text).map_err(|_| RestoreProblem::Unreadable)?;
    let version = value
        .get("format_version")
        .and_then(serde_json::Value::as_u64)
        .ok_or(RestoreProblem::Unreadable)?;
    if version != u64::from(FORMAT_VERSION) {
        return Err(RestoreProblem::Incompatible(version as u32));
    }
    let saved: SavedMatch =
        serde_json::from_value(value).map_err(|_| RestoreProblem::Unreadable)?;
    let interactive =
        InteractiveMatch::restore(saved.checkpoint).map_err(|_| RestoreProblem::Unusable)?;
    Ok((saved.baselines, interactive))
}

/// Whether a decoded match plays by the rules the career holds for its fixture, read without
/// changing anything: call it before the live session is rebuilt.
///
/// The envelope and the engine's digest prove the match replays as it was saved; neither knows what
/// the competition says now. A return leg saved before the engine decided ties on the aggregate
/// carries no earlier-leg score, and resuming it would finish a level tie with no winner. The rules
/// are compared with the authoritative bracket ([`crate::league_phase::knockout_leg`], oriented to
/// this fixture), treating an absent score and a goalless one as the same.
///
/// A fixture the career no longer schedules is not a disagreement: it is left to the live-session
/// rebuild, which finds nothing to resume and says nothing.
pub fn check_against_career(
    interactive: &InteractiveMatch,
    game: &Game,
) -> Result<(), RestoreProblem> {
    let identity = interactive.identity();
    let Some(league) = game
        .competitions
        .iter()
        .find(|competition| competition.id == identity.competition_id)
        .or_else(|| {
            game.league
                .as_ref()
                .filter(|league| league.id == identity.competition_id)
        })
    else {
        return Ok(());
    };
    let Some(fixture) = league
        .fixtures
        .iter()
        .find(|fixture| fixture.id == identity.fixture_id)
    else {
        return Ok(());
    };
    if fixture.status != domain::league::FixtureStatus::Scheduled {
        return Ok(());
    }
    let (allows_extra_time, prior) = match crate::league_phase::knockout_leg(league, &fixture.id) {
        // A return leg whose first leg is not a played, matching fixture has no authoritative
        // score to compare with: it cannot be kicked off, so a stored match for it is not usable.
        Some(leg) => (
            leg.allows_extra_time,
            leg.first_leg_goals.ok_or(RestoreProblem::Unusable)?,
        ),
        None => (league.is_knockout_fixture(&fixture.id), (0, 0)),
    };
    let stored = interactive.stored_rules();
    let agrees = stored.home_team_id == fixture.home_team_id
        && stored.away_team_id == fixture.away_team_id
        && stored.allows_extra_time == allows_extra_time
        && stored.prior_leg_goals.unwrap_or((0, 0)) == prior;
    if agrees {
        Ok(())
    } else {
        Err(RestoreProblem::RulesChanged)
    }
}
