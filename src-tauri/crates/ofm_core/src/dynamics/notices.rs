//! The weekly look at the manager's dressing room: what has changed is kept as an event, and only a
//! change of mood or cohesion reaches the inbox, once. It draws no random number and moves no
//! figure.

use std::collections::HashMap;

use domain::dynamics::{Band, DynamicsEvent, DynamicsEventKind};
use domain::message::{InboxMessage, MessageCategory, MessagePriority};
use domain::player::SquadRole;

use super::familiarity::{arrival_at, is_unsettled, tracked_since};
use super::room::{cohesion_of, mood_of};
use crate::game::Game;

/// A move of mood or cohesion to another band since the last look: an event, and a note.
fn band_changes(
    game: &Game,
    mood: Band,
    cohesion: Band,
    date: &str,
) -> (Vec<DynamicsEvent>, Vec<InboxMessage>) {
    let mut events = Vec::new();
    let mut messages = Vec::new();
    for (kind, was, now, word) in [
        (
            DynamicsEventKind::MoodChanged,
            game.dynamics.mood,
            mood,
            "mood",
        ),
        (
            DynamicsEventKind::CohesionChanged,
            game.dynamics.cohesion,
            cohesion,
            "cohesion",
        ),
    ] {
        if was.is_some_and(|was| was != now) {
            events.push(DynamicsEvent {
                date: date.to_string(),
                kind,
                player_id: None,
                player_name: None,
                band: Some(now),
            });
            messages.push(change_message(word, now, date));
        }
    }
    (events, messages)
}

/// Reads the dressing room and records what changed since the last look. The first look at a club
/// only takes note: nothing is announced that did not change.
pub fn weekly_look(game: &mut Game) {
    let Some(club) = game.manager.team_id.clone() else {
        return;
    };
    let today = game.clock.current_date.date_naive();
    let date = today.format("%Y-%m-%d").to_string();
    game.dynamics.follow(&club);
    let since = tracked_since(game);
    let mood = mood_of(game, &club);
    let cohesion = cohesion_of(game, &club, today);
    let event = |kind, player: Option<(&str, &str)>, band| DynamicsEvent {
        date: date.clone(),
        kind,
        player_id: player.map(|(id, _)| id.to_string()),
        player_name: player.map(|(_, name)| name.to_string()),
        band,
    };
    let (mut events, messages) = band_changes(game, mood, cohesion, &date);
    let seniors: Vec<(String, String, bool, bool)> = game
        .players
        .iter()
        .filter(|p| {
            p.team_id.as_deref() == Some(club.as_str()) && p.squad_role == SquadRole::Senior
        })
        .map(|p| {
            let arrival = arrival_at(p, &club)
                .filter(|_| is_unsettled(p, &club, today, since))
                .map(|d| format!("{}|{d}", p.id));
            (
                p.id.clone(),
                p.match_name.clone(),
                p.morale_core.unresolved_issue.is_some(),
                arrival.is_some_and(|key| !game.dynamics.announced_arrivals.contains(&key)),
            )
        })
        .collect();
    for (id, name, concerned, arrived) in &seniors {
        let was = game.dynamics.concerned.contains(id);
        if *concerned && !was {
            events.push(event(
                DynamicsEventKind::ConcernRaised,
                Some((id, name)),
                None,
            ));
        } else if !*concerned && was {
            events.push(event(
                DynamicsEventKind::ConcernSettled,
                Some((id, name)),
                None,
            ));
        }
        if *arrived {
            events.push(event(DynamicsEventKind::Arrived, Some((id, name)), None));
        }
    }
    let captain = game
        .teams
        .iter()
        .find(|t| t.id == club)
        .and_then(|t| t.match_roles.captain.clone());
    if let Some(captain_id) = captain.as_deref()
        && game.dynamics.captain_id.is_some()
        && game.dynamics.captain_id.as_deref() != Some(captain_id)
        && let Some((id, name, ..)) = seniors.iter().find(|(id, ..)| id == captain_id)
    {
        events.push(event(
            DynamicsEventKind::CaptainNamed,
            Some((id, name)),
            None,
        ));
    }

    let announced: Vec<String> = game
        .players
        .iter()
        .filter(|p| p.team_id.as_deref() == Some(club.as_str()))
        .filter(|p| is_unsettled(p, &club, today, since))
        .filter_map(|p| arrival_at(p, &club).map(|d| format!("{}|{d}", p.id)))
        .collect();
    game.dynamics.mood = Some(mood);
    game.dynamics.cohesion = Some(cohesion);
    game.dynamics.captain_id = captain;
    game.dynamics.concerned = seniors
        .iter()
        .filter(|(_, _, concerned, _)| *concerned)
        .map(|(id, ..)| id.clone())
        .collect();
    game.dynamics.announced_arrivals = announced;
    for event in events {
        game.dynamics.record(event);
    }
    crate::inbox::emit_all(game, messages);
}

/// The assistant's note that the mood or the cohesion of the squad has moved to another band.
fn change_message(what: &str, band: Band, date: &str) -> InboxMessage {
    let word = match band {
        Band::Low => "low",
        Band::Middle => "middle",
        Band::High => "high",
    };
    InboxMessage::new(
        format!("dynamics_{what}_{date}"),
        String::new(),
        String::new(),
        String::new(),
        date.to_string(),
    )
    .with_category(MessageCategory::PlayerMorale)
    .with_priority(MessagePriority::Low)
    .with_i18n(
        &format!("be.msg.dynamics.{what}.subject"),
        &format!("be.msg.dynamics.{what}.{word}"),
        HashMap::new(),
    )
    .with_sender_i18n("be.sender.assistantManager", "be.role.assistantManager")
}

#[cfg(test)]
mod tests;
