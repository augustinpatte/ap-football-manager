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

/// An answer binds only the grievance it was given to: a lock whose grievance was seen to settle,
/// is now of a different kind, or whose player is no longer a senior here is released.
fn release_settled_locks(game: &mut Game, club: &str) {
    let standing: std::collections::HashMap<String, domain::player::PlayerIssueCategory> = game
        .players
        .iter()
        .filter(|p| p.team_id.as_deref() == Some(club) && p.squad_role == SquadRole::Senior)
        .filter_map(|p| {
            p.morale_core
                .unresolved_issue
                .as_ref()
                .map(|issue| (p.id.clone(), issue.category.clone()))
        })
        .collect();
    game.dynamics
        .release_settled_locks(|id| standing.get(id).cloned());
}

/// The daily part of the look: ends a lock the day its grievance is seen to settle (or change, or
/// its player leave), instead of the next weekly look, so a grievance that settles and returns
/// within the week is a new one. It also starts the day locks are kept from, which separates an
/// answer given before locks existed from one the lock regime has already released. It reads and
/// writes nothing a player can see.
pub fn daily_lock_release(game: &mut Game) {
    let Some(club) = game.manager.team_id.clone() else {
        return;
    };
    game.dynamics.follow(&club);
    if game.dynamics.locks_since.is_empty() {
        game.dynamics.locks_since = game.clock.current_date.format("%Y-%m-%d").to_string();
    }
    release_settled_locks(game, &club);
}

/// Reads the dressing room and records what changed since the last look. The first look at a club
/// only takes note: nothing is announced that did not change.
pub fn weekly_look(game: &mut Game) {
    let Some(club) = game.manager.team_id.clone() else {
        // Nobody is led while there is no club: what was held would be read as departures on return.
        game.dynamics.leaders.clear();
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
    let (mut events, mut messages) = band_changes(game, mood, cohesion, &date);
    let leaders_now = super::influence::leaders(game, &club, today);
    let (departures, notes) = leader_departures(game, &club, &leaders_now, &date);
    events.extend(departures);
    messages.extend(notes);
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
    release_settled_locks(game, &club);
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
    game.dynamics.leaders = leaders_now;
    for event in events {
        game.dynamics.record(event);
    }
    crate::inbox::emit_all(game, messages);
}

/// Leaders of the last look who have since left the club (sold, loaned out or retired). Someone
/// who is still there but no longer leads, or who has moved to the academy or off the senior list,
/// has not departed, and a first look, or a look at a new
/// club, has nothing before it to compare with: neither is an event. The note names who remains.
fn leader_departures(
    game: &Game,
    club: &str,
    leaders_now: &[String],
    date: &str,
) -> (Vec<DynamicsEvent>, Vec<InboxMessage>) {
    let mut events = Vec::new();
    let mut messages = Vec::new();
    let name_of = |id: &str| {
        game.players
            .iter()
            .find(|p| p.id == id)
            .map(|p| p.match_name.clone())
            .or_else(|| {
                game.retired_players
                    .iter()
                    .find(|p| p.id == id)
                    .map(|p| p.match_name.clone())
            })
    };
    for id in &game.dynamics.leaders {
        // At the club, whatever list he is on: a captain sent to the academy or left off the
        // senior list is still the club's player and has not gone anywhere. Only a different
        // playing club (sold, loaned out) or retirement is a departure.
        let still_here = game
            .players
            .iter()
            .any(|p| p.id == *id && p.team_id.as_deref() == Some(club) && !p.retired);
        let Some(name) = name_of(id).filter(|_| !still_here) else {
            continue;
        };
        events.push(DynamicsEvent {
            date: date.to_string(),
            kind: DynamicsEventKind::LeaderLeft,
            player_id: Some(id.clone()),
            player_name: Some(name.clone()),
            band: None,
        });
        let remaining: Vec<String> = leaders_now.iter().filter_map(|l| name_of(l)).collect();
        messages.push(leader_left_message(id, &name, &remaining, date));
    }
    (events, messages)
}

fn leader_left_message(id: &str, name: &str, remaining: &[String], date: &str) -> InboxMessage {
    let mut params = HashMap::new();
    params.insert("player".to_string(), name.to_string());
    params.insert("leaders".to_string(), remaining.join(", "));
    let body = if remaining.is_empty() {
        "be.msg.dynamics.leaderLeft.bodyNone"
    } else {
        "be.msg.dynamics.leaderLeft.body"
    };
    InboxMessage::new(
        format!("dynamics_leader_left_{id}_{date}"),
        String::new(),
        String::new(),
        String::new(),
        date.to_string(),
    )
    .with_category(MessageCategory::PlayerMorale)
    .with_priority(MessagePriority::Low)
    .with_i18n("be.msg.dynamics.leaderLeft.subject", body, params)
    .with_sender_i18n("be.sender.assistantManager", "be.role.assistantManager")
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
