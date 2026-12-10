//! MCP tool implementations: live match and match interaction tools.

use std::sync::Arc;

use crate::application::interactions;
use mcp_results::live_match::{
    CommandApplied, LiveMatchStarted, MatchAdvanced, MatchEventLine, MatchFinished, MatchSnapshot,
    MoraleChange, PressConferenceComplete, RoundScore, TeamTalkApplied,
};

use crate::mcp_server::context::McpContext;

fn event_line(event: &engine::MatchEvent) -> MatchEventLine {
    MatchEventLine {
        minute: event.minute,
        side: match event.side {
            engine::Side::Home => "Home",
            engine::Side::Away => "Away",
        }
        .to_string(),
        event: format!("{:?}", event.event_type),
        player_id: event.player_id.clone(),
    }
}

/// Start a live match for a given fixture index.
/// mode: "live" | "spectator" | "instant"
pub fn match_start(
    ctx: Arc<McpContext>,
    fixture_index: u32,
    mode: String,
    allows_extra_time: Option<bool>,
    competition_id: Option<String>,
    fixture_id: Option<String>,
) -> Result<LiveMatchStarted, String> {
    let fixture_idx = fixture_index as usize;
    let allows_et = allows_extra_time.unwrap_or(false);

    let snapshot = crate::commands::live_match::start_live_match_internal(
        &ctx.state_manager,
        fixture_idx,
        &mode,
        allows_et,
        competition_id.as_deref(),
        fixture_id.as_deref(),
    )?;

    {
        use tauri::Emitter;
        let _ = ctx.app_handle.emit("game-state-changed", ());
    }

    let fixture_label = match (competition_id.as_deref(), fixture_id.as_deref()) {
        (Some(competition), Some(fixture)) => format!("{competition}/{fixture}"),
        _ => format!("Index {fixture_index}"),
    };

    Ok(LiveMatchStarted {
        fixture: fixture_label,
        mode,
        minute: snapshot.current_minute,
        home_score: snapshot.home_score,
        away_score: snapshot.away_score,
    })
}

/// Step the live match forward by N minutes.
pub fn match_step(ctx: Arc<McpContext>, minutes: u16) -> Result<MatchAdvanced, String> {
    let results = crate::application::live_match::step_live_match(&ctx.state_manager, minutes)?;

    let events: Vec<MatchEventLine> = results
        .iter()
        .flat_map(|result| &result.events)
        .map(event_line)
        .collect();

    // Get the latest snapshot for score
    let snapshot = crate::application::live_match::get_match_snapshot(&ctx.state_manager)?;

    {
        use tauri::Emitter;
        let _ = ctx.app_handle.emit("game-state-changed", ());
    }

    // No minute count in the header. It reported the *requested* minutes, which a step that stops
    // early at half time or full time does not deliver; counting the returned results is no better,
    // because a MinuteResult is also produced for phase transitions that play no minute (kick-off,
    // the restart after an interval). Both numbers contradicted the `Minute:` line directly below.
    //
    // The snapshot's own minute is the truth an agent needs, and the phase tells it why the step
    // stopped — which is the actionable part, since a stop means the match is waiting on a decision.
    Ok(MatchAdvanced {
        minute: snapshot.current_minute,
        phase: format!("{:?}", snapshot.phase),
        home_score: snapshot.home_score,
        away_score: snapshot.away_score,
        events,
    })
}

/// Apply a match command (substitution, tactic change, set piece taker, etc.)
pub fn match_command(ctx: Arc<McpContext>, command_json: String) -> Result<CommandApplied, String> {
    let command: engine::MatchCommand = serde_json::from_str(&command_json)
        .map_err(|e| format!("Invalid match command JSON: {}", e))?;

    let snapshot =
        crate::application::live_match::apply_match_command(&ctx.state_manager, command)?;

    {
        use tauri::Emitter;
        let _ = ctx.app_handle.emit("game-state-changed", ());
    }

    Ok(CommandApplied {
        minute: snapshot.current_minute,
        home_score: snapshot.home_score,
        away_score: snapshot.away_score,
    })
}

/// Get current match snapshot without advancing time.
pub fn match_snapshot(ctx: Arc<McpContext>) -> Result<MatchSnapshot, String> {
    let snapshot = crate::application::live_match::get_match_snapshot(&ctx.state_manager)?;

    Ok(MatchSnapshot {
        minute: snapshot.current_minute,
        home_score: snapshot.home_score,
        away_score: snapshot.away_score,
        phase: format!("{:?}", snapshot.phase),
        home_possession: snapshot.home_possession_pct,
        away_possession: snapshot.away_possession_pct,
    })
}

/// Finish the live match: generate report, update game state, clean up.
pub fn match_finish(ctx: Arc<McpContext>) -> Result<MatchFinished, String> {
    let response = crate::application::live_match::finish_live_match(&ctx.state_manager)?;

    {
        use tauri::Emitter;
        let _ = ctx.app_handle.emit("game-state-changed", ());
    }

    Ok(MatchFinished {
        date: response
            .game
            .clock
            .current_date
            .format("%d %B %Y")
            .to_string(),
        round_results: response.round_summary.as_ref().map(|summary| {
            summary
                .completed_results
                .iter()
                .map(|r| RoundScore {
                    home_team: r.home_team_name.clone(),
                    home_goals: r.home_goals,
                    away_goals: r.away_goals,
                    away_team: r.away_team_name.clone(),
                })
                .collect()
        }),
    })
}

/// The direction of a reaction, which is all an agent is told of a player's mood: the squad's
/// figures are not numbers anybody sees.
fn direction(band: domain::interactions::ReactionBand) -> i64 {
    match band {
        domain::interactions::ReactionBand::Positive => 1,
        domain::interactions::ReactionBand::Neutral => 0,
        domain::interactions::ReactionBand::Negative => -1,
    }
}

fn mood_direction(mood: interactions::Mood) -> i16 {
    match mood {
        interactions::Mood::Lifted => 1,
        interactions::Mood::Steady => 0,
        interactions::Mood::Soured => -1,
    }
}

/// Give the squad a talk, at half time of the manager's match or about the match just played.
/// tone: "calm" | "motivational" | "assertive" | "aggressive" | "praise" | "disappointed".
/// Only a tone the occasion offers is accepted; `context` is kept for old callers and ignored,
/// because the backend reads the score and the result itself.
pub fn match_team_talk(
    ctx: Arc<McpContext>,
    tone: String,
    context: String,
) -> Result<TeamTalkApplied, String> {
    let _ = context;
    let outcome = interactions::talk_by_tone(&ctx.state_manager, &tone)?;
    {
        use tauri::Emitter;
        let _ = ctx.app_handle.emit("game-state-changed", ());
    }
    Ok(TeamTalkApplied {
        tone,
        context: outcome.key.clone(),
        reactions: outcome
            .reactions
            .iter()
            .map(|reaction| MoraleChange {
                player_id: reaction.player_id.clone(),
                delta: direction(reaction.band),
            })
            .collect(),
    })
}

/// The most answers one press conference may carry: one per question asked.
const MAX_PRESS_CONFERENCE_ANSWERS: usize = 8;

/// One press conference answer, as the agent submits it: which question, which authored answer.
/// Any other field an older caller sends (the answer's text) is ignored.
#[derive(serde::Deserialize)]
struct PressAnswer {
    question_id: String,
    response_id: String,
}

/// Submit press conference answers after a match. The questions, the squad that hears them and
/// the match they are about come from the game; an answer is an identifier of an authored answer,
/// and the conference is held once.
pub fn match_press_conference(
    ctx: Arc<McpContext>,
    answers_json: String,
) -> Result<PressConferenceComplete, String> {
    let answers: Vec<PressAnswer> =
        serde_json::from_str(&answers_json).map_err(|e| format!("Invalid answers JSON: {}", e))?;
    if answers.len() > MAX_PRESS_CONFERENCE_ANSWERS {
        return Err(format!(
            "Too many answers: {} submitted, at most {} accepted.",
            answers.len(),
            MAX_PRESS_CONFERENCE_ANSWERS
        ));
    }
    let pairs: Vec<(String, String)> = answers
        .into_iter()
        .map(|a| (a.question_id, a.response_id))
        .collect();
    let (outcome, offered) = interactions::press_by_answers(&ctx.state_manager, &pairs)?;
    {
        use tauri::Emitter;
        let _ = ctx.app_handle.emit("game-state-changed", ());
    }
    let (goals_for, goals_against) = offered.score.unwrap_or((0, 0));
    let own_name = ctx
        .state_manager
        .get_game(|game| {
            game.manager
                .team_id
                .as_deref()
                .map(|id| game.team_name_or_id(id))
        })
        .flatten()
        .unwrap_or_default();
    Ok(PressConferenceComplete {
        squad_morale_delta: mood_direction(outcome.mood),
        squad_players_moved: outcome.positive + outcome.negative,
        squad_size: outcome.reactions.len(),
        home_team_name: own_name,
        away_team_name: offered.opponent_name,
        home_score: goals_for,
        away_score: goals_against,
    })
}
