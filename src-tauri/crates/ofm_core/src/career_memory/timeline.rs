//! A player's timeline: the memory's milestones set among the facts the archive already holds.

use domain::career_memory::{CareerMemory, Milestone, MilestoneKind, SubjectKind};
use domain::player::PlayerMovementEntry;
use serde::Serialize;

use crate::game::Game;

/// Where an entry on a timeline comes from, so the screen can say how sure it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum TimelineSource {
    /// Observed in this career by the memory.
    Milestone,
    /// Read from an immutable record the game already keeps (the movement ledger, a career row).
    Archive,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TimelineEntry {
    pub key: String,
    pub source: TimelineSource,
    /// A [`MilestoneKind`] name, or an archive fact: `transfer`, `loan`, `returnToClub`, `season`.
    pub kind: String,
    pub date: String,
    pub season: u32,
    /// How exactly `date` says when: `day`, `observed` or `season`.
    pub precision: String,
    pub club_id: String,
    pub competition_id: String,
    pub fixture_id: String,
    pub value: u32,
    pub detail: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayerTimeline {
    pub player_id: String,
    /// The day the memory began to watch, empty if it has not. Everything observed is from then.
    pub tracking_since: String,
    /// Whether the memory follows this player. A player it does not follow has only archive facts.
    pub followed: bool,
    pub retired: bool,
    /// Whether a movement ledger was available to read his moves from. When it was not (an archive
    /// record that kept none), the absence of a move on the timeline means nothing: "unknown" is
    /// not "he never moved".
    pub movements_known: bool,
    pub entries: Vec<TimelineEntry>,
}

fn entry_of(m: &Milestone) -> TimelineEntry {
    TimelineEntry {
        key: m.key.clone(),
        source: TimelineSource::Milestone,
        kind: serde_json::to_value(m.kind)
            .ok()
            .and_then(|v| v.as_str().map(str::to_string))
            .unwrap_or_default(),
        date: m.date.clone(),
        season: m.season,
        precision: serde_json::to_value(m.precision)
            .ok()
            .and_then(|v| v.as_str().map(str::to_string))
            .unwrap_or_default(),
        club_id: m.club_id.clone(),
        competition_id: m.competition_id.clone(),
        fixture_id: m.fixture_id.clone(),
        value: m.value,
        detail: m.detail.clone(),
    }
}

/// Whether a milestone kind is one the timeline lists (the manager's and clubs' are not a
/// player's).
fn is_a_players(kind: MilestoneKind) -> bool {
    !matches!(
        kind,
        MilestoneKind::ClubTitle
            | MilestoneKind::Promotion
            | MilestoneKind::Relegation
            | MilestoneKind::ManagerFirstMatch
            | MilestoneKind::ManagerFirstWin
            | MilestoneKind::ManagerMatchLandmark
            | MilestoneKind::ManagerWinLandmark
            | MilestoneKind::ClubChange
    )
}

/// The timeline of a player, active or retired: his milestones and the moves between clubs read
/// from the movement ledger, oldest first, ties by key. Nothing is invented for a player the
/// memory did not follow, and the answer says so.
pub fn query_player_timeline(game: &Game, player_id: &str) -> Option<PlayerTimeline> {
    let memory: &CareerMemory = &game.career_memory;
    let active = game.players.iter().find(|p| p.id == player_id);
    let retired = game.retired_players.iter().find(|p| p.id == player_id);
    if active.is_none() && retired.is_none() {
        return None;
    }
    let mut entries: Vec<TimelineEntry> = memory
        .about(SubjectKind::Player, player_id)
        .into_iter()
        .filter(|m| is_a_players(m.kind))
        .map(entry_of)
        .collect();
    // The archive record keeps the ledger a retiring player had, so his moves read the same way.
    let ledger: Vec<PlayerMovementEntry> = match (active, retired) {
        (Some(player), _) => player.movement_history.iter().cloned().collect(),
        (None, Some(record)) => record.movements.clone(),
        (None, None) => Vec::new(),
    };
    entries.extend(movement_entries(player_id, &ledger));
    entries.sort_by(|a, b| a.date.cmp(&b.date).then_with(|| a.key.cmp(&b.key)));
    Some(PlayerTimeline {
        player_id: player_id.to_string(),
        tracking_since: memory.tracking_since.clone(),
        followed: memory.tracked_players.contains(player_id),
        retired: retired.is_some() && active.is_none(),
        movements_known: !ledger.is_empty(),
        entries,
    })
}

/// Registered moves read from a movement ledger: transfers, loans and a return to a club he has
/// been at before. Only completed moves are in the ledger, so a rumour or an agreed deal that was
/// never registered cannot appear. A key carries the entry's place in the ledger, which only ever
/// grows, so two moves on one day stay two entries.
fn movement_entries(player_id: &str, ledger: &[PlayerMovementEntry]) -> Vec<TimelineEntry> {
    use domain::player::PlayerMovementKind as Kind;
    let mut been_at: Vec<String> = Vec::new();
    let mut entries = Vec::new();
    for (place, movement) in ledger.iter().enumerate() {
        let club = movement.to_team_id.clone().unwrap_or_default();
        if let Some(from) = movement.from_team_id.clone()
            && !from.is_empty()
            && !been_at.contains(&from)
        {
            been_at.push(from);
        }
        let kind = match movement.kind {
            Kind::PermanentTransfer | Kind::FreeAgentSigning | Kind::LoanToBuy => Some("transfer"),
            Kind::LoanStart => Some("loan"),
            Kind::LoanReturn => Some("loanEnd"),
            _ => None,
        };
        let returning = kind == Some("transfer") && !club.is_empty() && been_at.contains(&club);
        if !club.is_empty() && !been_at.contains(&club) {
            been_at.push(club.clone());
        }
        let Some(kind) = kind else { continue };
        entries.push(TimelineEntry {
            key: format!(
                "player:{player_id}:move:{place}:{}:{:?}",
                movement.date, movement.kind
            ),
            source: TimelineSource::Archive,
            kind: if returning {
                "returnToClub".into()
            } else {
                kind.into()
            },
            date: movement.date.clone(),
            season: 0,
            precision: "day".into(),
            club_id: club,
            competition_id: String::new(),
            fixture_id: String::new(),
            value: movement
                .fee
                .map_or(0, |fee| u32::try_from(fee / 1_000).unwrap_or(u32::MAX)),
            detail: movement.from_team_id.clone().unwrap_or_default(),
        });
    }
    entries
}
