//! Telling the manager. Recording a fact and announcing it are separate: everything is recorded,
//! and only a few things a week are said, the most significant first, each once.

use chrono::{Duration, NaiveDate};
use domain::career_memory::{CareerMemory, Milestone, MilestoneKind, SubjectKind};
use domain::message::{
    ActionType, InboxMessage, MessageAction, MessageCategory, MessageContext, MessagePriority,
};
use std::collections::HashMap;

use crate::game::Game;

/// Most milestones told in one day.
const PER_DAY: usize = 1;
/// Most told in any fortnight, so a good week does not bury the inbox.
const PER_FORTNIGHT: usize = 4;
/// A milestone older than this is no longer news; it is kept and not announced.
const STALE_AFTER_DAYS: i64 = 3;
/// A graduate is a player who came through the academy of the club, or is still a youngster.
const YOUNG_AGE: i32 = 21;

/// The kinds the manager is told about, and the translation stem of each.
fn stem(kind: MilestoneKind) -> Option<&'static str> {
    Some(match kind {
        MilestoneKind::FirstTeamPromotion => "firstTeamPromotion",
        MilestoneKind::FirstAppearance => "firstAppearance",
        MilestoneKind::FirstGoal => "firstGoal",
        MilestoneKind::HatTrick => "hatTrick",
        MilestoneKind::AwardWon => "awardWon",
        MilestoneKind::Retirement => "retirement",
        MilestoneKind::ManagerFirstWin => "managerFirstWin",
        MilestoneKind::ManagerMatchLandmark => "managerMatchLandmark",
        MilestoneKind::ManagerWinLandmark => "managerWinLandmark",
        _ => return None,
    })
}

fn date_of(text: &str) -> Option<NaiveDate> {
    NaiveDate::parse_from_str(text, "%Y-%m-%d").ok()
}

/// Whether a debut or first goal is the story of a graduate or a youngster; one by a signing of
/// thirty is not news.
fn is_a_young_players_first(
    game: &Game,
    memory: &CareerMemory,
    m: &Milestone,
    today: NaiveDate,
) -> bool {
    if !matches!(
        m.kind,
        MilestoneKind::FirstAppearance | MilestoneKind::FirstGoal
    ) {
        return true;
    }
    let came_through = memory
        .find(&format!("player:{}:academy:{}", m.subject_id, m.club_id))
        .is_some()
        || memory
            .find(&format!("player:{}:promoted:{}", m.subject_id, m.club_id))
            .is_some();
    let young = game
        .players
        .iter()
        .find(|p| p.id == m.subject_id)
        .is_some_and(|p| domain::age::age_on_or_unknown(today, &p.date_of_birth) <= YOUNG_AGE);
    came_through || young
}

fn message_of(game: &Game, m: &Milestone, stem: &str) -> InboxMessage {
    let name_of_team = |id: &str| {
        game.teams
            .iter()
            .find(|t| t.id == id)
            .map(|t| t.name.clone())
            .unwrap_or_default()
    };
    let player_name = game
        .players
        .iter()
        .map(|p| (&p.id, &p.match_name))
        .chain(game.retired_players.iter().map(|p| (&p.id, &p.match_name)))
        .find(|(id, _)| **id == m.subject_id)
        .map(|(_, name)| name.clone())
        .unwrap_or_default();
    let mut params = HashMap::new();
    params.insert("player".to_string(), player_name);
    params.insert("club".to_string(), name_of_team(&m.club_id));
    params.insert("value".to_string(), m.value.to_string());
    // A value with a dot is translated by the screen as a key: the labels the awards already have.
    let award_label = match m.detail.as_str() {
        "goldenBoot" => "awardsCeremony.goldenBoot",
        "playerOfYear" => "awardsCeremony.playerOfYear",
        "assistKing" => "tournaments.awards.assistKingTitle",
        "cleanSheetKing" => "tournaments.awards.goldenGloveTitle",
        "youngPlayer" => "tournaments.awards.youngPlayerTitle",
        other => other,
    };
    params.insert("award".to_string(), award_label.to_string());
    let about_a_player = m.subject == SubjectKind::Player;
    let mut context = MessageContext::default();
    if about_a_player {
        context.player_id = Some(m.subject_id.clone());
    }
    InboxMessage::new(
        format!("milestone_{}", m.key),
        String::new(),
        String::new(),
        String::new(),
        m.date.clone(),
    )
    .with_category(MessageCategory::PlayerMorale)
    .with_priority(if m.kind.weight() >= 90 {
        MessagePriority::High
    } else {
        MessagePriority::Normal
    })
    .with_sender_role("")
    .with_action(MessageAction {
        id: "ack".to_string(),
        label: String::new(),
        action_type: ActionType::Acknowledge,
        resolved: false,
        label_key: Some("be.msg.event.ack".to_string()),
    })
    .with_context(context)
    .with_i18n(
        &format!("be.msg.milestone.{stem}.subject"),
        &format!("be.msg.milestone.{stem}.body"),
        params,
    )
    .with_sender_i18n("be.sender.careerHistorian", "be.role.clubHistorian")
}

/// Says the day's most significant new milestone, if the rate limit allows one, and puts the rest
/// aside. Called with the day's observation done.
pub fn announce(game: &mut Game, today: &str) {
    let Some(now) = date_of(today) else { return };
    let fortnight_ago = (now - Duration::days(14)).format("%Y-%m-%d").to_string();
    let mut memory = std::mem::take(&mut game.career_memory);
    memory.announced_on.retain(|d| *d >= fortnight_ago);
    let mut room_today =
        PER_DAY.saturating_sub(memory.announced_on.iter().filter(|d| *d == today).count());
    let mut room_fortnight = PER_FORTNIGHT.saturating_sub(memory.announced_on.len());
    let mut candidates: Vec<usize> = Vec::new();
    for (index, m) in memory
        .milestones
        .iter()
        .enumerate()
        .filter(|(_, m)| !m.announced)
    {
        let fresh = date_of(&m.date).is_some_and(|d| (now - d).num_days() <= STALE_AFTER_DAYS);
        if fresh && stem(m.kind).is_some() && is_a_young_players_first(game, &memory, m, now) {
            candidates.push(index);
        }
    }
    // Most significant first, then oldest, then key, so a busy day always says the same one.
    candidates.sort_by(|a, b| {
        let (a, b) = (&memory.milestones[*a], &memory.milestones[*b]);
        b.kind
            .weight()
            .cmp(&a.kind.weight())
            .then_with(|| a.date.cmp(&b.date))
            .then_with(|| a.key.cmp(&b.key))
    });
    let mut told = Vec::new();
    for index in candidates {
        if room_today == 0 || room_fortnight == 0 {
            break;
        }
        let m = memory.milestones[index].clone();
        let Some(stem) = stem(m.kind) else { continue };
        // The sent-ledger is the memory of what has been told, not the mailbox: a deleted message
        // must not be told again.
        if !crate::inbox::already_emitted(game, &format!("milestone_{}", m.key)) {
            told.push(message_of(game, &m, stem));
            memory.announced_on.push(today.to_string());
            room_today -= 1;
            room_fortnight -= 1;
        }
        memory.milestones[index].announced = true;
    }
    // Everything else seen today is spoken for: it is history now, not news.
    for m in memory.milestones.iter_mut().filter(|m| !m.announced) {
        let fresh = date_of(&m.date).is_some_and(|d| (now - d).num_days() <= STALE_AFTER_DAYS);
        if !fresh || stem(m.kind).is_none() {
            m.announced = true;
        }
    }
    crate::inbox::emit_all(game, told);
    game.career_memory = memory;
}
