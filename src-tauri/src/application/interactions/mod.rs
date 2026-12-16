//! The manager speaks: squad meetings, talks before, during and after a match, and press
//! conferences, through one validated path.
//!
//! The caller says *which occasion* (a kind, and for a match the competition and fixture) and
//! *which authored options it chose*. Everything else is the backend's: whether the occasion
//! exists and is open, what the career's state makes worth saying, who is in the room, and what
//! each player makes of it. A request that fails any check changes nothing; a request that
//! succeeds is written to the ledger in the same step as its effects, so repeating it, reopening
//! the screen or reloading a save cannot draw a second reaction from the same occasion.
//!
//! What it does, and does not: words move a player's morale and, rarely, his trust, on the scale
//! in [`reaction`]. A talk before a match, or at half time, also shapes how those who heard it play
//! it (see [`match_effect`] and `ofm_core::dynamics::mindset`), a small, bounded, match-only
//! effect. Nothing else reaches the pitch, and nothing rewrites a result.

mod catalog;
mod context;
mod live;
mod match_effect;
mod plan;
mod press;
mod reaction;
#[cfg(test)]
mod tests;

use std::collections::BTreeMap;

use chrono::{Duration, NaiveDate};
use domain::interactions::{
    Choice, InteractionKind, InteractionRecord, MatchEffect, Reaction, ReactionBand,
    STACKING_WINDOW_DAYS,
};
use ofm_core::dynamics::influence;
use ofm_core::game::Game;
use ofm_core::state::StateManager;
use serde::{Deserialize, Serialize};

use self::catalog::Stance;
use self::plan::{Occasion, TopicKind, Unavailable};

/// Which occasion the manager means.
#[derive(Debug, Clone, Deserialize)]
pub struct Request {
    pub kind: InteractionKind,
    /// For an occasion about a match: where it is played.
    #[serde(default)]
    pub competition_id: Option<String>,
    #[serde(default)]
    pub fixture_id: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TopicOffer {
    pub id: String,
    pub variant: String,
    pub params: BTreeMap<String, String>,
    pub options: Vec<String>,
    pub target_player_id: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UnavailableOffer {
    pub key: String,
    pub days: Option<i64>,
}

/// How the room felt, in a word.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Mood {
    Lifted,
    Steady,
    Soured,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Outcome {
    pub key: String,
    pub kind: InteractionKind,
    pub skipped: bool,
    /// The occasion had been used already; this is what was recorded then.
    pub already_held: bool,
    pub positive: usize,
    pub neutral: usize,
    pub negative: usize,
    pub mood: Mood,
    pub choices: Vec<Choice>,
    pub reactions: Vec<Reaction>,
    /// What the words reach on the pitch, if anything.
    pub match_effect: Option<MatchEffect>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Offer {
    pub kind: InteractionKind,
    pub key: String,
    pub available: bool,
    pub unavailable: Option<UnavailableOffer>,
    /// What was recorded, when the occasion has been used.
    pub held: Option<Outcome>,
    pub topics: Vec<TopicOffer>,
    pub opponent_name: String,
    pub score: Option<(u8, u8)>,
    pub audience: usize,
}

fn mood_of(mean_morale_change: i16) -> Mood {
    match mean_morale_change {
        m if m >= 1 => Mood::Lifted,
        m if m <= -1 => Mood::Soured,
        _ => Mood::Steady,
    }
}

fn outcome_of(record: &InteractionRecord, already_held: bool) -> Outcome {
    let count = |band| record.reactions.iter().filter(|r| r.band == band).count();
    Outcome {
        key: record.key.clone(),
        kind: record.kind,
        skipped: record.skipped,
        already_held,
        positive: count(ReactionBand::Positive),
        neutral: count(ReactionBand::Neutral),
        negative: count(ReactionBand::Negative),
        mood: mood_of(i16::from(record.mood)),
        choices: record.choices.clone(),
        reactions: record.reactions.clone(),
        match_effect: record.match_effect,
    }
}

fn refusal(reason: &Unavailable) -> String {
    // The days left of a cooldown travel with the key, as the other keys' figures do.
    match reason.days {
        Some(days) => format!("be.error.interaction.{}?days={days}", reason.key),
        None => format!("be.error.interaction.{}", reason.key),
    }
}

/// The key an occasion would have, for a kind that is not decided by a plan (a meeting's key is
/// the day's), so an occasion already used can be shown even when it can no longer be held.
fn recorded<'a>(game: &'a Game, request: &Request) -> Option<&'a InteractionRecord> {
    let club = game.manager.team_id.as_deref()?;
    let today = plan::today_of(game);
    match request.kind {
        InteractionKind::TeamMeeting => game
            .interactions
            .find_for(&plan::meeting_key(club, &today), club)
            // Held before meetings named a club: its day still stands for the club he is at.
            .or_else(|| {
                game.interactions
                    .find_for(&plan::legacy_meeting_key(&today), club)
            }),
        kind => {
            let key = format!(
                "{}:{}:{}",
                kind.tag(),
                request.competition_id.as_deref()?,
                request.fixture_id.as_deref()?
            );
            game.interactions.find_for(&key, club)
        }
    }
}

/// What the manager is offered for this occasion, or why nothing is.
///
/// The live match is read inside the game's lock (see [`commit`] for the order), so the offer and
/// the manager's club are one consistent reading.
pub fn offer(state: &StateManager, request: &Request) -> Result<Offer, String> {
    state
        .get_game(|game| {
            let live = read_live(state, game);
            offer_in(game, live.as_ref(), request)
        })
        .ok_or_else(|| "be.error.noActiveGameSession".to_string())
}

/// The live match from the side of the club this game's manager is at *now*. Called with the game's
/// lock held: the lock order is game, then live match. Nothing that holds a match session takes
/// the game's lock inside it (checked by `a_match_session_never_waits_for_the_game_lock` and by
/// the scan recorded in the PLAYTEST24 follow-up report), so the order cannot deadlock.
fn read_live(state: &StateManager, game: &Game) -> Option<live::LiveFacts> {
    live::read(state, game.manager.team_id.as_deref()?)
}

fn offer_in(game: &Game, live: Option<&live::LiveFacts>, request: &Request) -> Offer {
    let planned = plan::occasion(game, live, request);
    // The occasion's own key where it can be planned (a half-time talk names no fixture in the
    // request, but the live match does), otherwise the key the request implies.
    let record = match &planned {
        Ok(occasion) => game
            .interactions
            .find_for(
                &occasion.key,
                game.manager.team_id.as_deref().unwrap_or_default(),
            )
            .or_else(|| recorded(game, request)),
        Err(_) => recorded(game, request),
    };
    let held = record.map(|record| outcome_of(record, true));
    match planned {
        Ok(occasion) if held.is_none() => Offer {
            kind: request.kind,
            key: occasion.key.clone(),
            available: !occasion.topics.is_empty(),
            unavailable: occasion.topics.is_empty().then(|| UnavailableOffer {
                key: "nothingToSay".into(),
                days: None,
            }),
            held: None,
            topics: occasion
                .topics
                .iter()
                .map(|t| TopicOffer {
                    id: t.id.clone(),
                    variant: t.variant.clone(),
                    params: t.params.clone(),
                    options: t.options.clone(),
                    target_player_id: t.target_player_id.clone(),
                })
                .collect(),
            opponent_name: occasion.opponent_name.clone(),
            score: occasion.score,
            audience: occasion.audience.len(),
        },
        // Used already: what was recorded, about the same match as when it was held.
        Ok(occasion) => Offer {
            kind: request.kind,
            key: occasion.key.clone(),
            available: false,
            unavailable: Some(UnavailableOffer {
                key: "alreadyHeld".into(),
                days: None,
            }),
            held,
            topics: Vec::new(),
            opponent_name: occasion.opponent_name.clone(),
            score: occasion.score,
            audience: 0,
        },
        Err(reason) => Offer {
            kind: request.kind,
            key: held.as_ref().map(|h| h.key.clone()).unwrap_or_default(),
            available: false,
            unavailable: Some(UnavailableOffer {
                key: reason.key.to_string(),
                days: reason.days,
            }),
            held,
            topics: Vec::new(),
            opponent_name: String::new(),
            score: None,
            audience: 0,
        },
    }
}

/// Holds the occasion, or declines it, in one step. The refusal is returned before anything has
/// been changed.
///
/// What the live match is doing, and which club the manager manages, are read **inside** the same
/// lock that applies the effect. Read before it, a half-time talk could be accepted a moment after
/// play had resumed, and a talk could be heard by the club the manager had just left.
pub fn commit(
    state: &StateManager,
    request: &Request,
    choices: &[Choice],
    skip: bool,
) -> Result<(Outcome, bool), String> {
    commit_after(state, request, choices, skip, || {})
}

/// [`commit`] with a hook that runs after the request has been received and before the game is
/// locked: where another thread (play resuming, a second submission) could get in. Tests use it to
/// make that interleaving deterministic; nothing else passes one.
pub(crate) fn commit_after(
    state: &StateManager,
    request: &Request,
    choices: &[Choice],
    skip: bool,
    before_lock: impl FnOnce(),
) -> Result<(Outcome, bool), String> {
    before_lock();
    state
        .update_game_when(
            |game| {
                let live = read_live(state, game);
                let mut result = commit_in(game, live.as_ref(), request, choices, skip);
                // Inside the same lock as the words: the match takes them now or not at all.
                if let Ok((outcome, true)) = &mut result {
                    match_effect::reach_the_pitch(state, game, outcome);
                }
                result
            },
            |result| matches!(result, Ok((_, true))),
        )
        .ok_or_else(|| "be.error.noActiveGameSession".to_string())?
}

/// The single place an interaction takes effect. Returns the outcome, and whether this call
/// changed anything (a repeated call returns what was recorded and changes nothing).
pub(crate) fn commit_in(
    game: &mut Game,
    live: Option<&live::LiveFacts>,
    request: &Request,
    choices: &[Choice],
    skip: bool,
) -> Result<(Outcome, bool), String> {
    if let Some(record) = recorded(game, request) {
        return Ok((outcome_of(record, true), false));
    }
    let occasion = plan::occasion(game, live, request).map_err(|reason| refusal(&reason))?;
    let team_id = game
        .manager
        .team_id
        .clone()
        .ok_or("be.error.noTeamAssigned")?;
    if let Some(record) = game.interactions.find_for(&occasion.key, &team_id) {
        return Ok((outcome_of(record, true), false));
    }
    // Only an explicit decline closes an occasion: an empty answer is a mistake, not a decision.
    if choices.is_empty() && !skip {
        return Err("be.error.interaction.oneChoice".to_string());
    }
    if skip {
        let record = InteractionRecord {
            key: occasion.key.clone(),
            club_id: team_id.clone(),
            kind: occasion.kind,
            date: occasion.today.clone(),
            trigger: occasion.trigger.clone(),
            choices: Vec::new(),
            skipped: true,
            reactions: Vec::new(),
            mood: 0,
            match_effect: None,
        };
        let outcome = outcome_of(&record, false);
        // Backing out of a meeting uses nothing up: only an occasion of a match is closed by it.
        if occasion.kind.is_match_bound() {
            game.interactions.record(record);
            return Ok((outcome, true));
        }
        return Ok((outcome, false));
    }
    validate(&occasion, choices)?;

    let since = NaiveDate::parse_from_str(&occasion.today, "%Y-%m-%d")
        .ok()
        .and_then(|d| d.checked_sub_signed(Duration::days(STACKING_WINDOW_DAYS)))
        .map_or_else(String::new, |d| d.format("%Y-%m-%d").to_string());
    let stack = reaction::stacking_percent(game.interactions.held_since_for(&since, &team_id));
    let mut rng = game.rng_for(&format!("interaction/{}", occasion.key), &occasion.today);

    let (reactions, mood) = if occasion.kind.is_talk() {
        hold_talk(game, &occasion, &choices[0], stack, &mut rng)
    } else {
        hold_press(game, &occasion, &team_id, choices, stack)
    };
    if occasion.kind == InteractionKind::PostMatchPress {
        press::file_article(game, &occasion, &team_id, choices);
    }
    let record = InteractionRecord {
        key: occasion.key.clone(),
        club_id: team_id.clone(),
        kind: occasion.kind,
        date: occasion.today.clone(),
        trigger: occasion.trigger.clone(),
        choices: choices.to_vec(),
        skipped: false,
        reactions,
        mood,
        match_effect: None,
    };
    let outcome = outcome_of(&record, false);
    game.interactions.record(record);
    Ok((outcome, true))
}

/// Every choice must be an option of a topic this occasion offers, once.
fn validate(occasion: &Occasion, choices: &[Choice]) -> Result<(), String> {
    if occasion.kind.is_talk() && choices.len() != 1 {
        return Err("be.error.interaction.oneChoice".to_string());
    }
    let mut seen: Vec<&str> = Vec::new();
    for choice in choices {
        let topic = occasion
            .topics
            .iter()
            .find(|t| t.id == choice.topic)
            .ok_or("be.error.interaction.topicNotOffered")?;
        if !topic.options.contains(&choice.option) {
            return Err("be.error.interaction.optionNotOffered".to_string());
        }
        if seen.contains(&choice.topic.as_str()) {
            return Err("be.error.interaction.topicRepeated".to_string());
        }
        seen.push(choice.topic.as_str());
    }
    Ok(())
}

fn hold_talk(
    game: &mut Game,
    occasion: &Occasion,
    choice: &Choice,
    stack: i32,
    rng: &mut impl rand::Rng,
) -> (Vec<Reaction>, i8) {
    let Some(TopicKind::Talk(def)) = occasion
        .topics
        .iter()
        .find(|t| t.id == choice.topic)
        .map(|t| t.kind)
    else {
        return (Vec::new(), 0);
    };
    let Some(option) = def.options.iter().find(|o| o.id == choice.option) else {
        return (Vec::new(), 0);
    };
    let mut reactions = Vec::new();
    let mut moved: i32 = 0;
    let leaders = game
        .manager
        .team_id
        .as_deref()
        .map(|club| influence::leaders(game, club, game.clock.current_date.date_naive()))
        .unwrap_or_default();
    // The leaders hear it first; the others lean the way the leaders took it.
    let (first, rest): (Vec<&String>, Vec<&String>) = occasion
        .audience
        .iter()
        .partition(|id| leaders.contains(id));
    let mut leading = Vec::new();
    let mut lean = reaction::Lean::None;
    for (position, id) in first.iter().chain(&rest).enumerate() {
        if position == first.len() {
            lean = reaction::Lean::of(&leading);
        }
        let Some(player) = game.players.iter_mut().find(|p| &&p.id == id) else {
            continue;
        };
        let before = i32::from(player.morale);
        let band = reaction::hear_talk(player, option.tone, def.mood, option.fit, lean, stack, rng);
        if position < first.len() {
            leading.push(band);
        }
        moved += i32::from(player.morale) - before;
        reactions.push(Reaction {
            player_id: player.id.clone(),
            player_name: player.match_name.clone(),
            band,
        });
    }
    let heard = reactions.len();
    (reactions, mean(moved, heard))
}

fn mean(total: i32, count: usize) -> i8 {
    if count == 0 {
        return 0;
    }
    (f64::from(total) / count as f64).round().clamp(-12.0, 12.0) as i8
}

fn hold_press(
    game: &mut Game,
    occasion: &Occasion,
    team_id: &str,
    choices: &[Choice],
    stack: i32,
) -> (Vec<Reaction>, i8) {
    let answers: Vec<(Stance, Option<String>)> = press::stances(occasion, choices)
        .into_iter()
        .map(|(stance, target, _, _)| (stance, target.map(str::to_string)))
        .collect();
    let mut reactions = Vec::new();
    let mut moved: i32 = 0;
    for id in &occasion.audience {
        let Some(player) = game
            .players
            .iter()
            .find(|p| &p.id == id && p.team_id.as_deref() == Some(team_id))
        else {
            continue;
        };
        let total: i16 = answers
            .iter()
            .filter(|(_, target)| target.as_deref() != Some(player.id.as_str()))
            .map(|(stance, _)| reaction::press_answer_delta(player, *stance))
            .sum();
        let Some(player) = game.players.iter_mut().find(|p| &p.id == id) else {
            continue;
        };
        let before = i32::from(player.morale);
        let band = reaction::hear_press(player, total, stack);
        // What was said about him, if he was named, is judged on how he played.
        for (stance, target) in &answers {
            if target.as_deref() == Some(player.id.as_str()) {
                let (morale, trust) = reaction::named_player_delta(
                    player,
                    *stance,
                    occasion.ratings.get(&player.id).copied(),
                );
                reaction::hear_named(player, morale, trust, stack);
            }
        }
        moved += i32::from(player.morale) - before;
        reactions.push(Reaction {
            player_id: player.id.clone(),
            player_name: player.match_name.clone(),
            band,
        });
    }
    let heard = reactions.len();
    (reactions, mean(moved, heard))
}

/// The tones a legacy caller (the MCP tool) names, matched to the authored options of the
/// occasion. A tone that the occasion does not offer is refused.
#[cfg(feature = "mcp")]
pub(crate) fn option_for_tone(offer: &Offer, tone: &str) -> Option<Choice> {
    let topic = offer.topics.first()?;
    let def = catalog::topics(offer.kind)
        .iter()
        .find(|def| def.id == topic.id)?;
    let option = def.options.iter().find(|o| o.tone == tone)?;
    Some(Choice {
        topic: topic.id.clone(),
        option: option.id.to_string(),
    })
}

/// The request for the most recent match the manager's club has played, which is what a caller
/// that cannot name a fixture (an agent after the final whistle) means.
#[cfg(feature = "mcp")]
fn latest_match_request(state: &StateManager, kind: InteractionKind) -> Result<Request, String> {
    state
        .get_game(|game| {
            let team_id = game.manager.team_id.clone()?;
            let today = game.clock.current_date.format("%Y-%m-%d").to_string();
            let latest = context::played_matches(game, &team_id, &today)
                .into_iter()
                .next()?;
            Some(Request {
                kind,
                competition_id: game
                    .competitions
                    .iter()
                    .find(|c| c.fixtures.iter().any(|f| f.id == latest.fixture_id))
                    .map(|c| c.id.clone()),
                fixture_id: Some(latest.fixture_id),
            })
        })
        .ok_or("be.error.noActiveGameSession")?
        .ok_or_else(|| "be.error.interaction.noMatch".to_string())
}

/// A talk chosen by tone, for callers that predate the authored options (the MCP tool). At half
/// time of the manager's match it is the half-time talk; otherwise the talk about the match just
/// played. A tone the occasion does not offer is refused, and everything else is the same path
/// the screens take.
#[cfg(feature = "mcp")]
pub fn talk_by_tone(state: &StateManager, tone: &str) -> Result<Outcome, String> {
    let half = Request {
        kind: InteractionKind::HalfTimeTalk,
        competition_id: None,
        fixture_id: None,
    };
    let half_offer = offer(state, &half)?;
    if let Some(held) = half_offer.held {
        return Ok(held);
    }
    let (request, offered) = if half_offer.available {
        (half, half_offer)
    } else {
        let request = latest_match_request(state, InteractionKind::PostMatchTalk)?;
        let offered = offer(state, &request)?;
        (request, offered)
    };
    // A retry after a lost answer gets what was recorded, as the screens do.
    if let Some(held) = offered.held {
        return Ok(held);
    }
    if !offered.available {
        let key = offered.unavailable.map_or("noMatch".to_string(), |u| u.key);
        return Err(format!("be.error.interaction.{key}"));
    }
    let choice = option_for_tone(&offered, tone).ok_or("be.error.interaction.optionNotOffered")?;
    commit(state, &request, &[choice], false).map(|(outcome, _)| outcome)
}

/// A press conference after the match just played, from `(question, answer)` identifiers. Text a
/// caller may have attached to an answer is not part of this: the article quotes the authored
/// answer, whatever the caller thinks it said.
#[cfg(feature = "mcp")]
pub fn press_by_answers(
    state: &StateManager,
    answers: &[(String, String)],
) -> Result<(Outcome, Offer), String> {
    let request = latest_match_request(state, InteractionKind::PostMatchPress)?;
    let offered = offer(state, &request)?;
    if let Some(held) = offered.held.clone() {
        return Ok((held, offered));
    }
    if !offered.available {
        let key = offered.unavailable.map_or("noMatch".to_string(), |u| u.key);
        return Err(format!("be.error.interaction.{key}"));
    }
    let choices: Vec<Choice> = answers
        .iter()
        .map(|(question, answer)| Choice {
            topic: question.clone(),
            option: answer.clone(),
        })
        .collect();
    let (outcome, _) = commit(state, &request, &choices, false)?;
    Ok((outcome, offered))
}
