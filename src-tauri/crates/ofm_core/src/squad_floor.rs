//! A club never runs out of players.
//!
//! The floor is what a club needs to keep itself sound: at least
//! [`MIN_SENIOR_PLAYERS`] senior players registered, injured or not, and
//! within them [`MIN_PLAYERS_PER_GROUP`] of each position group — an eleven and
//! a keeper to spare. It is one rule with one home: the generator builds clubs
//! above it, every path that can take a player away from a club answers to it,
//! and an AI club's ordinary squad planning keeps it clear of it.
//!
//! When a club is short anyway, it is filled only from players who exist: its
//! own academy first, then the free-agent market. The game never creates a
//! player, or money, for a club. When neither source has anyone, the gap is
//! reported, not papered over.

use crate::game::Game;
use domain::message::{InboxMessage, MessageCategory, MessagePriority};
use domain::player::{Player, Position, SquadRole};
use domain::team::Team;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Players a club must keep registered in each position group, in
/// `[GK, DEF, MID, FWD]` order: an eleven and a second keeper, because a club
/// whose only keeper is injured still has to put one in goal.
pub const MIN_PLAYERS_PER_GROUP: [(Position, usize); 4] = [
    (Position::Goalkeeper, 2),
    (Position::Defender, 4),
    (Position::Midfielder, 4),
    (Position::Forward, 2),
];

/// Senior players a club must keep registered in all. The maintainer's rule: a
/// club cannot keep itself sound with fewer than fifteen — an eleven, a keeper
/// to spare and enough cover for a normal run of injuries and suspensions.
pub const MIN_SENIOR_PLAYERS: usize = 15;

/// What an AI club's ordinary squad planning keeps above the floor: one more
/// than the minimum in each group, and this many seniors in all. Three over
/// [`MIN_SENIOR_PLAYERS`] because a season's end can retire two or three of a
/// club's players at once, and planning only acts on the club's review day —
/// a margin of one would put clubs below the floor every summer.
pub(crate) const PLANNING_MARGIN_PER_GROUP: usize = 1;

/// Players of each group, `[GK, DEF, MID, FWD]`, who start: the shape the rest of the game plans
/// around (a back four, a midfield four and a front two).
pub(crate) const STARTERS_PER_GROUP: [usize; 4] = [1, 4, 4, 2];
pub(crate) const PLANNING_TARGET_SENIORS: usize = 18;

/// The floor for one position group, or 0 for a group with none.
pub(crate) fn group_floor(group: &Position) -> usize {
    MIN_PLAYERS_PER_GROUP
        .iter()
        .find(|(position, _)| position == group)
        .map(|(_, floor)| *floor)
        .unwrap_or(0)
}

/// Where a position's group sits in [`MIN_PLAYERS_PER_GROUP`]: 0 GK, 1 DEF,
/// 2 MID, 3 FWD. The one place that order is written down.
pub fn group_index(position: &Position) -> usize {
    let group = position.to_group_position();
    MIN_PLAYERS_PER_GROUP
        .iter()
        .position(|(floor_group, _)| *floor_group == group)
        .expect("every position belongs to one of the four groups")
}

/// One way a club can fall short of the floor.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Shortage {
    /// Fewer than the minimum in this position group.
    Group(Position),
    /// Fewer than [`MIN_SENIOR_PLAYERS`] in all, beyond what the groups need.
    Seniors,
}

/// Whether this player counts toward `team_id`'s floor: a senior player
/// registered to it. Injured players count, since they are still the club's to
/// field in a crisis. Players out on loan count for their borrower, where they
/// are registered. Academy players do not: they are what a short club promotes.
fn holds_up_the_floor(player: &Player, team_id: &str) -> bool {
    player.team_id.as_deref() == Some(team_id) && player.squad_role == SquadRole::Senior
}

/// Senior players registered to `team_id`, per group, in
/// [`MIN_PLAYERS_PER_GROUP`] order.
pub(crate) fn senior_counts(game: &Game, team_id: &str) -> [usize; 4] {
    let mut seniors = [0; 4];
    for player in &game.players {
        if holds_up_the_floor(player, team_id) {
            seniors[group_index(&player.position)] += 1;
        }
    }
    seniors
}

/// [`senior_counts`] for the two clubs of a fixture, in one pass over the world's players.
pub(crate) fn senior_counts_of_two(
    game: &Game,
    first_team_id: &str,
    second_team_id: &str,
) -> ([usize; 4], [usize; 4]) {
    let mut first = [0; 4];
    let mut second = [0; 4];
    for player in &game.players {
        if holds_up_the_floor(player, first_team_id) {
            first[group_index(&player.position)] += 1;
        }
        if holds_up_the_floor(player, second_team_id) {
            second[group_index(&player.position)] += 1;
        }
    }
    (first, second)
}

/// [`senior_counts`] for a club whose players are already found: `club` is where they stand in
/// `game.players`.
pub(crate) fn senior_counts_among(game: &Game, team_id: &str, club: &[usize]) -> [usize; 4] {
    let mut seniors = [0; 4];
    for &position in club {
        let player = &game.players[position];
        if holds_up_the_floor(player, team_id) {
            seniors[group_index(&player.position)] += 1;
        }
    }
    seniors
}

/// Every way this club is short of the floor, and by how many players. Group
/// shortages come first; [`Shortage::Seniors`] counts only the players still
/// needed once every group is at its minimum. Empty when the club is sound.
pub fn squad_shortfall(game: &Game, team_id: &str) -> Vec<(Shortage, usize)> {
    shortfall_of(senior_counts(game, team_id))
}

/// The shortfall for a club with `seniors` per group.
fn shortfall_of(seniors: [usize; 4]) -> Vec<(Shortage, usize)> {
    let mut shortfall: Vec<(Shortage, usize)> = MIN_PLAYERS_PER_GROUP
        .iter()
        .zip(seniors)
        .filter(|((_, floor), have)| have < floor)
        .map(|((group, floor), have)| (Shortage::Group(group.clone()), floor - have))
        .collect();
    let after_groups: usize =
        seniors.iter().sum::<usize>() + shortfall.iter().map(|(_, missing)| missing).sum::<usize>();
    if after_groups < MIN_SENIOR_PLAYERS {
        shortfall.push((Shortage::Seniors, MIN_SENIOR_PLAYERS - after_groups));
    }
    shortfall
}

/// Senior players per club and group, for every club, in one pass over the
/// world's players — the floor's count. A club with nobody is absent.
pub(crate) fn registered_by_club(game: &Game) -> HashMap<&str, [usize; 4]> {
    let mut by_club: HashMap<&str, [usize; 4]> = HashMap::new();
    for player in &game.players {
        if let Some(team_id) = player.team_id.as_deref()
            && holds_up_the_floor(player, team_id)
        {
            by_club.entry(team_id).or_default()[group_index(&player.position)] += 1;
        }
    }
    by_club
}

/// Whether a club with `seniors` per group could do without one senior of
/// `position`'s group and stay at the floor — in the group and in all. The one
/// statement of that rule: the refusals, the wage waiver and the AI market all
/// ask it.
pub(crate) fn can_spare_one(seniors: [usize; 4], position: &Position) -> bool {
    shortage_without_one(seniors, position).is_none()
}

/// What losing one senior of `position`'s group would leave the club short of,
/// the group first.
fn shortage_without_one(seniors: [usize; 4], position: &Position) -> Option<Shortage> {
    let group = group_index(position);
    if seniors[group] <= MIN_PLAYERS_PER_GROUP[group].1 {
        Some(Shortage::Group(position.to_group_position()))
    } else if seniors.iter().sum::<usize>() <= MIN_SENIOR_PLAYERS {
        Some(Shortage::Seniors)
    } else {
        None
    }
}

/// What this player's departure would leave his club short of, if anything.
///
/// Answers for the club he is registered to, which is the club that loses him:
/// the buyer or borrower only gains. A club already short cannot let him go
/// either — the floor is not a line a club may cross further. An academy
/// player holds up no floor, so his departure never does.
pub(crate) fn departure_would_leave_short(game: &Game, player_id: &str) -> Option<Shortage> {
    let player = game.players.iter().find(|player| player.id == player_id)?;
    let team_id = player.team_id.as_deref()?;
    if !holds_up_the_floor(player, team_id) {
        return None;
    }
    shortage_without_one(senior_counts(game, team_id), &player.position)
}

/// Whether `team_id` would be below the floor without this player: he is one
/// of its seniors now and might leave (a renewal), or he is not at the club yet
/// and it is short where he would play (a signing). An academy player of the
/// club holds up no floor, so the answer for him is no.
///
/// This is also the one case in which the board's wage policy yields — see
/// [`crate::contract_wage_policy::wage_policy_verdict`].
pub(crate) fn club_needs_him_for_the_floor(game: &Game, team_id: &str, player: &Player) -> bool {
    club_needs_him_given(senior_counts(game, team_id), team_id, player)
}

/// [`club_needs_him_for_the_floor`] for a caller that already has the club's senior
/// counts (a sweep over many players for one club), so it need not scan the world again.
pub(crate) fn club_needs_him_given(
    mut seniors: [usize; 4],
    team_id: &str,
    player: &Player,
) -> bool {
    if player.team_id.as_deref() == Some(team_id) {
        if player.squad_role != SquadRole::Senior {
            return false;
        }
    } else {
        // Count him in, then ask whether the club could spare him.
        seniors[group_index(&player.position)] += 1;
    }
    !can_spare_one(seniors, &player.position)
}

/// [`departure_would_leave_short`] as the refusal a sale, loan or release
/// returns, naming what it would leave the club short of.
pub fn ensure_departure_keeps_floor(game: &Game, player_id: &str) -> Result<(), String> {
    match departure_would_leave_short(game, player_id) {
        Some(shortage) => Err(refusal_for(&shortage)),
        None => Ok(()),
    }
}

/// The refusal text for a shortage: one sentence per cause, shared by every route that refuses a
/// departure and by [`departure_blockers`], so what the screen warns of is what the command says.
fn refusal_for(shortage: &Shortage) -> String {
    match shortage {
        Shortage::Group(group) => crate::contracts::backend_text_with_param(
            WOULD_LEAVE_GROUP_SHORT_ERROR,
            "group",
            &position_group_key(group),
        ),
        Shortage::Seniors => crate::contracts::backend_text_with_param(
            WOULD_LEAVE_SENIORS_SHORT_ERROR,
            "floor",
            &MIN_SENIOR_PLAYERS.to_string(),
        ),
    }
}

/// Every senior of `team_id` who could not leave today without leaving the club short, with the
/// refusal his sale, loan or release would get. One pass over the world: the screen asks it once to
/// tell the manager, before he answers an offer or counters it, that a sale is not possible.
pub fn departure_blockers(game: &Game, team_id: &str) -> Vec<(String, String)> {
    let seniors = senior_counts(game, team_id);
    game.players
        .iter()
        .filter(|player| holds_up_the_floor(player, team_id))
        .filter_map(|player| {
            shortage_without_one(seniors, &player.position)
                .map(|shortage| (player.id.clone(), refusal_for(&shortage)))
        })
        .collect()
}

/// The frontend key naming a position group, resolved there as a param value.
fn position_group_key(group: &Position) -> String {
    format!("common.positionGroups.{group:?}")
}

pub(crate) const WOULD_LEAVE_GROUP_SHORT_ERROR: &str = "be.error.squadFloor.wouldLeaveShort";
pub(crate) const WOULD_LEAVE_SENIORS_SHORT_ERROR: &str =
    "be.error.squadFloor.wouldLeaveSeniorsShort";

/// The daily check, run once every way a club can lose players has had its
/// turn: an AI club short of the floor is filled back toward it; the player's
/// own club is told what it is short of and left to act, because bringing in
/// players on a manager's behalf is his decision until a match cannot go ahead
/// without them ([`ready_for_kick_off`]).
pub(crate) fn keep_squads_at_the_floor(game: &mut Game) {
    let users_club = game.manager.team_id.clone();
    let mut users_shortfall = Vec::new();
    for (team_id, shortfall) in clubs_below_the_floor(game) {
        if Some(&team_id) == users_club.as_ref() {
            users_shortfall = shortfall;
        } else {
            let top_up = restore_minimum_squad(game, &team_id);
            report_unfilled_ai_club(&team_id, &top_up);
        }
    }
    // Every day, short or not: a club that has recovered has to clear what it was warned about.
    if let Some(team_id) = users_club {
        warn_user_club_is_short(game, &team_id, &users_shortfall);
    }
}

pub(crate) fn warn_user_after_rollover(game: &mut Game) {
    let Some(team_id) = game.manager.team_id.clone() else {
        return;
    };
    let shortfall = squad_shortfall(game, &team_id);
    warn_user_when_not_playing(game, &team_id, &shortfall);
}

fn warn_user_when_not_playing(
    game: &mut Game,
    team_id: &str,
    shortfall: &[(Shortage, usize)],
) -> bool {
    let today = game.clock.current_date.format("%Y-%m-%d").to_string();
    let match_still_to_play = game.competitions_in_play().iter().any(|competition| {
        competition.fixtures.iter().any(|fixture| {
            fixture.date == today
                && fixture.status != domain::league::FixtureStatus::Completed
                && (fixture.home_team_id == team_id || fixture.away_team_id == team_id)
        })
    });
    if match_still_to_play {
        return false;
    }
    warn_user_club_is_short(game, team_id, shortfall)
}

/// Bring a loaded or freshly built world up to the floor.
///
/// A save written before the floor was enforced, or a package whose author
/// left a club thin, can open with clubs already short. The same rule as the
/// daily check, with one difference: when the player's club has a match today,
/// the warning would arrive with no time to act on it, so it is left to the
/// kick-off gate and its own message instead. Returns whether anything
/// changed, so a loaded save knows it needs writing back.
pub fn repair_squads_on_load(game: &mut Game) -> bool {
    // Only what changed the game counts: a save whose one short club is the
    // player's, already warned, must not be rewritten on every load.
    let users_club = game.manager.team_id.clone();
    let mut users_shortfall = Vec::new();
    let mut changed = false;
    for (team_id, shortfall) in clubs_below_the_floor(game) {
        if Some(&team_id) == users_club.as_ref() {
            users_shortfall = shortfall;
        } else {
            let top_up = restore_minimum_squad(game, &team_id);
            changed |= !top_up.brought_in().is_empty();
            report_unfilled_ai_club(&team_id, &top_up);
        }
    }
    if let Some(team_id) = users_club {
        changed |= warn_user_when_not_playing(game, &team_id, &users_shortfall);
    }
    changed
}

/// The last line, which normal play should never reach: a club about to kick
/// off without enough players is filled first, so every match is played by the
/// most complete sides the world allows, and the day always finishes.
///
/// The player's club is only topped up when it could not put a side out at all
/// — fewer than eleven seniors, or no senior goalkeeper — because until then
/// who to bring in is the manager's call, and the daily warnings have told
/// them. When it is, it is filled toward the floor, told who was brought in,
/// and told what nobody could fill. An AI club is topped up whenever it is
/// short, and the top-up is logged as the bug it is: ordinary squad planning
/// should have got there first.
///
/// The caller counts the club's `seniors` ([`senior_counts_of_two`] for a fixture's two clubs):
/// a sound club, nearly every club on every matchday, is then left alone without another pass
/// over the players. Returns whether anyone was brought in, so a caller that keeps track of where
/// the clubs' players are knows to look again.
pub(crate) fn ready_for_kick_off(game: &mut Game, team_id: &str, seniors: [usize; 4]) -> bool {
    let is_users_club = Some(team_id) == game.manager.team_id.as_deref();
    if is_users_club && can_field_a_side(seniors) {
        return false;
    }
    if shortfall_of(seniors).is_empty() {
        return false;
    }
    let top_up = restore_minimum_squad(game, team_id);
    if is_users_club {
        if !top_up.brought_in().is_empty() {
            let message = squad_topped_up_message(game, team_id, &top_up.brought_in());
            crate::inbox::emit(game, message);
        }
        tell_user_club_it_cannot_be_filled(game, team_id, &top_up.unfilled);
    } else {
        if !top_up.brought_in().is_empty() {
            log::warn!(
                "[squad_floor] {team_id} reached kick-off short of the floor; brought in {}",
                top_up.brought_in().len()
            );
        }
        report_unfilled_ai_club(team_id, &top_up);
    }
    !top_up.brought_in().is_empty()
}

/// An AI club nobody could fill is a world running out of players, and worth
/// an error in the log: the match still goes ahead with who is left.
fn report_unfilled_ai_club(team_id: &str, top_up: &TopUp) {
    if !top_up.unfilled.is_empty() {
        log::error!(
            "[squad_floor] {team_id} is short {:?} with no academy player or free agent to fill it",
            top_up.unfilled
        );
    }
}

/// Players a side puts on the pitch.
const PLAYERS_ON_THE_PITCH: usize = 11;

/// Whether the club has eleven seniors, a goalkeeper among them — counted as
/// the floor counts. Injured players count: the match builder fields them when
/// it must.
pub fn can_put_a_side_out(game: &Game, team_id: &str) -> bool {
    can_field_a_side(senior_counts(game, team_id))
}

fn can_field_a_side(seniors: [usize; 4]) -> bool {
    seniors.iter().sum::<usize>() >= PLAYERS_ON_THE_PITCH
        && seniors[group_index(&Position::Goalkeeper)] > 0
}

/// Every club short of the floor, with its shortfall, in the order clubs are
/// stored so what a day does does not depend on hashing.
fn clubs_below_the_floor(game: &Game) -> Vec<(String, Vec<(Shortage, usize)>)> {
    let registered = registered_by_club(game);
    game.teams
        .iter()
        .filter_map(|team| {
            let shortfall = shortfall_of(
                registered
                    .get(team.id.as_str())
                    .copied()
                    .unwrap_or_default(),
            );
            (!shortfall.is_empty()).then(|| (team.id.clone(), shortfall))
        })
        .collect()
}

/// The message keys and params that describe one shortage to the manager.
/// `key` is the message family (`be.msg.squadBelowFloor`, ...); a group
/// shortage uses its `subject`/`body`, the overall one `totalSubject`/`totalBody`.
fn shortage_message_parts(
    key: &str,
    team_name: &str,
    shortage: &Shortage,
    have: usize,
) -> (String, String, HashMap<String, String>) {
    let mut params = HashMap::new();
    params.insert("team".to_string(), team_name.to_string());
    params.insert("have".to_string(), have.to_string());
    match shortage {
        Shortage::Group(group) => {
            params.insert("group".to_string(), position_group_key(group));
            params.insert("floor".to_string(), group_floor(group).to_string());
            (format!("{key}.subject"), format!("{key}.body"), params)
        }
        Shortage::Seniors => {
            params.insert("floor".to_string(), MIN_SENIOR_PLAYERS.to_string());
            (
                format!("{key}.totalSubject"),
                format!("{key}.totalBody"),
                params,
            )
        }
    }
}

fn shortage_message(
    id: String,
    date: &str,
    subject_key: &str,
    body_key: &str,
    params: HashMap<String, String>,
) -> InboxMessage {
    InboxMessage::new(
        id,
        String::new(),
        String::new(),
        String::new(),
        date.to_string(),
    )
    .with_category(MessageCategory::Contract)
    .with_priority(MessagePriority::Urgent)
    .with_sender_role("")
    .with_i18n(subject_key, body_key, params)
    .with_sender_i18n("be.sender.assistantManager", "be.role.assistantManager")
}

/// How many seniors the club has where it is short: in the group, or in all.
fn have_for(game: &Game, team_id: &str, shortage: &Shortage) -> usize {
    let seniors = senior_counts(game, team_id);
    match shortage {
        Shortage::Group(group) => seniors[group_index(group)],
        Shortage::Seniors => seniors.iter().sum(),
    }
}

/// Tells the player about each shortage the club has just entered, and keeps note of which
/// are being warned about now.
///
/// The rule (the maintainer's, 12 Oct 2026): warn when the club enters a shortfall, warn again
/// when it changes, never repeat one that has not. So the ledger holds one marker per shortage
/// currently being warned about, `(season, shortage, how many seniors)`: a shortage without a
/// marker is news, a marker whose shortage has gone is cleared. That is what lets a shape
/// warned about before warn again once the club has recovered and fallen back into it, which
/// a permanent per-shape message id could not. A deleted message leaves its marker, so it is
/// not resent. Returns whether the ledger or the inbox changed.
fn warn_user_club_is_short(
    game: &mut Game,
    team_id: &str,
    shortfall: &[(Shortage, usize)],
) -> bool {
    let season = crate::inbox::recurrence_season(game);
    let date = game.clock.current_date.format("%Y-%m-%d").to_string();
    let team_name = game.team_name_or_id(team_id);
    let prefix = format!("squad_floor_state:{team_id}:");

    let now: Vec<(String, &Shortage, usize)> = shortfall
        .iter()
        .map(|(shortage, _)| {
            let have = have_for(game, team_id, shortage);
            (
                format!("{prefix}{season}:{shortage:?}:{have}"),
                shortage,
                have,
            )
        })
        .collect();
    let previous: Vec<String> = game
        .emitted_events
        .range(prefix.clone()..)
        .take_while(|marker| marker.starts_with(&prefix))
        .cloned()
        .collect();

    let mut changed = false;
    for marker in &previous {
        if !now.iter().any(|(current, _, _)| current == marker) {
            game.emitted_events.remove(marker);
            changed = true;
        }
    }
    for (marker, shortage, have) in now {
        if previous.contains(&marker) {
            continue;
        }
        game.emitted_events.insert(marker);
        changed = true;
        let (subject, body, params) =
            shortage_message_parts("be.msg.squadBelowFloor", &team_name, shortage, have);
        let id = format!("squad_below_floor_{team_id}_{date}_{shortage:?}_{have}");
        crate::inbox::emit(game, shortage_message(id, &date, &subject, &body, params));
    }
    changed
}

/// One message per shortage nobody could fill, for the player's club. Keyed on
/// the day and the shortage: it is news every match day it stays true.
fn tell_user_club_it_cannot_be_filled(
    game: &mut Game,
    team_id: &str,
    unfilled: &[(Shortage, usize)],
) {
    let date = game.clock.current_date.format("%Y-%m-%d").to_string();
    let team_name = game.team_name_or_id(team_id);
    for (shortage, _) in unfilled {
        let have = have_for(game, team_id, shortage);
        let (subject, body, params) =
            shortage_message_parts("be.msg.squadCannotBeFilled", &team_name, shortage, have);
        let id = format!("squad_cannot_be_filled_{team_id}_{date}_{shortage:?}");
        let message = shortage_message(id, &date, &subject, &body, params);
        crate::inbox::emit(game, message);
    }
}

fn squad_topped_up_message(game: &Game, team_id: &str, brought_in: &[String]) -> InboxMessage {
    let date = game.clock.current_date.format("%Y-%m-%d").to_string();
    let names = brought_in
        .iter()
        .filter_map(|id| game.players.iter().find(|player| &player.id == id))
        .map(|player| player.full_name.clone())
        .collect::<Vec<_>>()
        .join(", ");
    let mut params = HashMap::new();
    params.insert("team".to_string(), game.team_name_or_id(team_id));
    params.insert("players".to_string(), names);
    shortage_message(
        format!("squad_topped_up_{team_id}_{date}"),
        &date,
        "be.msg.squadToppedUp.subject",
        "be.msg.squadToppedUp.body",
        params,
    )
}

/// What a top-up did: who it brought in from the club's own lists (its academy, or the
/// contracted players it had left off its senior list), who it signed from the free-agent market,
/// and what it could not fill.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct TopUp {
    pub(crate) promoted: Vec<String>,
    pub(crate) signed: Vec<String>,
    pub(crate) unfilled: Vec<(Shortage, usize)>,
}

impl TopUp {
    /// Everyone brought into the senior squad, promotions first.
    pub(crate) fn brought_in(&self) -> Vec<String> {
        self.promoted.iter().chain(&self.signed).cloned().collect()
    }
}

/// One emergency top-up, for the game's runtime record. Not saved: it is a
/// diagnostic of the session being played — a club reaching the emergency
/// means ordinary squad planning did not get there first — for tests and the
/// season harness to read.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SquadFloorTopUp {
    pub date: String,
    pub team_id: String,
    pub short: Vec<(Shortage, usize)>,
    pub unfilled: Vec<(Shortage, usize)>,
}

/// Bring a club back to the floor from the players who exist, and say what was
/// done. A club at the floor is left alone.
///
/// Each missing player is looked for in the club's own academy first, and then
/// on the free-agent market ([`bring_in_one`]). Nobody is created: when no
/// source has anyone, the gap is returned in [`TopUp::unfilled`] for the
/// caller to report. Every top-up that found the club short is added to
/// [`Game::squad_floor_top_ups`].
pub(crate) fn restore_minimum_squad(game: &mut Game, team_id: &str) -> TopUp {
    let shortfall = squad_shortfall(game, team_id);
    if shortfall.is_empty() {
        return TopUp::default();
    }
    let Some(team) = game.teams.iter().find(|team| team.id == team_id).cloned() else {
        log::error!("[squad_floor] cannot restore the squad of unknown club {team_id}");
        return TopUp::default();
    };

    let mut top_up = TopUp::default();
    let mut context = SigningContext::default();
    for (shortage, missing) in &shortfall {
        for filled in 0..*missing {
            let groups = match shortage {
                Shortage::Group(group) => vec![group.clone()],
                Shortage::Seniors => groups_thinnest_first(game, team_id),
            };
            let brought = groups
                .iter()
                .find_map(|group| bring_in_one(game, &team, group, true, &mut context));
            match brought {
                Some(BroughtIn::Promoted(id) | BroughtIn::Registered(id)) => {
                    top_up.promoted.push(id)
                }
                Some(BroughtIn::Signed(id)) => top_up.signed.push(id),
                None => {
                    top_up.unfilled.push((shortage.clone(), missing - filled));
                    break;
                }
            }
        }
    }
    game.squad_floor_top_ups.push(SquadFloorTopUp {
        date: game.clock.current_date.format("%Y-%m-%d").to_string(),
        team_id: team_id.to_string(),
        short: shortfall,
        unfilled: top_up.unfilled.clone(),
    });
    top_up
}

/// The club's position groups by [`thinnest_first`] against the floor: any
/// still below its minimum first, deepest first, then the one with least to
/// spare — where an extra senior helps most.
pub(crate) fn groups_thinnest_first(game: &Game, team_id: &str) -> Vec<Position> {
    thinnest_first(
        senior_counts(game, team_id),
        MIN_PLAYERS_PER_GROUP.map(|(_, floor)| floor),
    )
}

/// The four position groups ordered by how far `have` stands above `target`,
/// per group in [`MIN_PLAYERS_PER_GROUP`] order: the furthest below first,
/// then the least to spare. Ties keep that order. The one statement of
/// "thinnest first" — the floor asks it against its minimum, the youth intake
/// against the academy it aims for.
pub(crate) fn thinnest_first(have: [usize; 4], target: [usize; 4]) -> Vec<Position> {
    let mut groups: Vec<(i64, Position)> = MIN_PLAYERS_PER_GROUP
        .iter()
        .enumerate()
        .map(|(index, (group, _))| (have[index] as i64 - target[index] as i64, group.clone()))
        .collect();
    groups.sort_by_key(|(margin, _)| *margin);
    groups.into_iter().map(|(_, group)| group).collect()
}

/// How one player came into a club's senior squad.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum BroughtIn {
    Promoted(String),
    /// A contracted player the club had left off its senior list, registered again.
    Registered(String),
    Signed(String),
}

/// What a pass of squad planning learns once and reuses for every signing it makes: the free
/// agents of each position group, best first, each with the least he could ask; and how many home
/// league matches each club has this season (for the gate it can count on). Built on first use —
/// a pass that signs nobody builds nothing.
///
/// Players are only ever appended to `game.players`, so the positions it holds stay valid while
/// signings are made; a player signed since is recognised by his club and skipped.
#[derive(Default)]
pub(crate) struct SigningContext {
    free_agents: Option<[Vec<(usize, u32)>; 4]>,
    home_matches: Option<HashMap<String, i64>>,
    club: Option<ClubFacts>,
    /// What each club's own books earn and spend apart from wages, read once when an optional signing
    /// first asks.
    observed: Option<crate::ai_finance_guard::ObservedBooks>,
    /// The squad of the club being planned, as the model reads it: found once, valid until the club
    /// signs or promotes someone (an improving signing is judged by what it adds to this).
    squad: Option<(String, Option<crate::squad_intelligence::ClubSquad>)>,
}

/// What a club's signing decisions need to know about the club, counted once: valid until the club
/// signs or promotes someone.
struct ClubFacts {
    team_id: String,
    weekly_bill: i64,
    seniors: [usize; 4],
}

impl SigningContext {
    fn free_agents(&mut self, game: &Game, group: &Position) -> &[(usize, u32)] {
        let by_group = self.free_agents.get_or_insert_with(|| {
            let mut by_group: [Vec<usize>; 4] = Default::default();
            for (index, player) in game.players.iter().enumerate() {
                if player.is_on_free_market() {
                    by_group[group_index(&player.position)].push(index);
                }
            }
            by_group.map(|mut candidates| {
                candidates.sort_by(|left, right| {
                    let (left, right) = (&game.players[*left], &game.players[*right]);
                    right
                        .injury
                        .is_none()
                        .cmp(&left.injury.is_none())
                        .then(right.ovr.cmp(&left.ovr))
                        .then_with(|| left.id.cmp(&right.id))
                });
                candidates
                    .into_iter()
                    .map(|index| {
                        (
                            index,
                            crate::contracts::reference_player_wage(&game.players[index]),
                        )
                    })
                    .collect()
            })
        });
        &by_group[group_index(group)]
    }

    /// The club's bill, senior counts and median senior wage, counted on the first ask for this
    /// club since it last changed.
    fn club_facts(&mut self, game: &Game, team_id: &str) -> &ClubFacts {
        if self
            .club
            .as_ref()
            .is_none_or(|facts| facts.team_id != team_id)
        {
            self.club = Some(ClubFacts {
                team_id: team_id.to_string(),
                weekly_bill: crate::finances::calc_wages(game, team_id),
                seniors: senior_counts(game, team_id),
            });
        }
        self.club.as_ref().expect("just set")
    }

    /// The club has a new player: what was counted is out of date.
    fn club_changed(&mut self) {
        self.club = None;
        self.squad = None;
    }

    /// The squad of `team_id` as the model reads it today, found once per club between changes.
    fn modelled_squad(
        &mut self,
        game: &Game,
        team_id: &str,
    ) -> Option<crate::squad_intelligence::ClubSquad> {
        if let Some((club, squad)) = &self.squad
            && club == team_id
        {
            return squad.clone();
        }
        let squad = crate::squad_intelligence::ClubSquad::of(
            game,
            team_id,
            crate::squad_intelligence::appetite::Appetite::NEUTRAL,
        );
        self.squad = Some((team_id.to_string(), squad.clone()));
        squad
    }

    fn observed_books(&mut self, game: &Game) -> &crate::ai_finance_guard::ObservedBooks {
        self.observed
            .get_or_insert_with(|| crate::ai_finance_guard::ObservedBooks::of(game))
    }

    fn home_matches(&mut self, game: &Game, team_id: &str) -> i64 {
        self.home_matches
            .get_or_insert_with(|| {
                crate::ai_finance_guard::home_league_matches_by_club(game)
                    .into_iter()
                    .map(|(club, matches)| (club.to_string(), matches))
                    .collect()
            })
            .get(team_id)
            .copied()
            .unwrap_or(0)
    }
}

/// Bring one senior of `group` into `team`'s squad from where the rules allow, or `None` when
/// nowhere has anyone.
///
/// The club's own academy comes first: promotion costs no new wages, and the player is already the
/// club's. Then the free-agent market, by what the club can afford ([`best_signing`]) — the shared
/// source for the emergency top-up and an AI club's ordinary squad planning. A pass that makes
/// many signings shares one `context`, so what it learned about the market is learned once.
///
/// `required` is whether the club needs him to stay at the floor: then, if nobody it can afford
/// is on offer, it takes the cheapest player the board's policy allows.
pub(crate) fn bring_in_one(
    game: &mut Game,
    team: &Team,
    group: &Position,
    required: bool,
    context: &mut SigningContext,
) -> Option<BroughtIn> {
    // A promotion takes a senior place as any signing does. A club with none — at its limit, or
    // with its last places promised to deals waiting to register or to seniors out on loan — keeps
    // the youngster in the academy and looks to the free agents instead (who are refused too when
    // there is no place). Before this guard the depth pass could register a 31st senior.
    if crate::transfers::signing_place_refusal(game, &team.id, "").is_none() {
        // A contracted professional the club left off its list costs it nothing to register: his
        // wage is already paid, and he is the better player of the two as a rule.
        if let Some(index) = best_unregistered_player(game, &team.id, group) {
            game.players[index].squad_role = SquadRole::Senior;
            context.club_changed();
            return Some(BroughtIn::Registered(game.players[index].id.clone()));
        }
        if let Some(index) = best_academy_player(game, &team.id, group) {
            game.players[index].squad_role = SquadRole::Senior;
            context.club_changed();
            return Some(BroughtIn::Promoted(game.players[index].id.clone()));
        }
    }
    sign_free_agent_for(game, team, group, required, None, context)
}

/// The bar a signing made to improve a squad has to clear.
#[derive(Debug, Clone, Copy)]
pub(crate) enum BetterThan {
    /// Rated above this today: the cover the club has behind its starters.
    Today(u8),
    /// Expected to be rated above this a year from now (`squad_outlook`): a successor, who may
    /// be no better than the cover today.
    InAYear(u8),
}

impl BetterThan {
    fn is_cleared_by(self, player: &Player, current_date: chrono::NaiveDate) -> bool {
        match self {
            BetterThan::Today(ovr) => player.ovr > ovr,
            BetterThan::InAYear(ovr) => {
                crate::squad_outlook::expected_ovr_for(player, current_date) > ovr
            }
        }
    }
}

/// Sign a free agent of `group` for `team` if one passes the club's tests ([`best_signing`]),
/// who clears `better_than` when that is given: the signing of a club that wants to improve a
/// squad that already meets the floor, or to plan its succession.
pub(crate) fn sign_free_agent_for(
    game: &mut Game,
    team: &Team,
    group: &Position,
    required: bool,
    better_than: Option<BetterThan>,
    context: &mut SigningContext,
) -> Option<BroughtIn> {
    // A club with no senior place left cannot sign, however badly it wants the player: the places
    // promised to purchases agreed and waiting to register are its players too. Checked before the
    // market scan so a full club does not pay for it.
    if crate::transfers::signing_place_refusal(game, &team.id, "").is_some() {
        return None;
    }
    sign_free_agent_for_with_a_place(game, team, group, required, better_than, context)
}

/// [`sign_free_agent_for`] for a caller that has just asked the place question itself and has not
/// signed or moved anyone since. A failed attempt writes nothing to the game, so a caller trying
/// several needs in a row asks once instead of once per need: the question reads every player in
/// the world, and asking it per need was a measured tenth of an AI club's day.
pub(crate) fn sign_free_agent_for_with_a_place(
    game: &mut Game,
    team: &Team,
    group: &Position,
    required: bool,
    better_than: Option<BetterThan>,
    context: &mut SigningContext,
) -> Option<BroughtIn> {
    debug_assert!(
        crate::transfers::signing_place_refusal(game, &team.id, "").is_none(),
        "the caller must have asked the place question and signed no one since"
    );
    let current_date = game.clock.current_date.date_naive();
    let (index, wage) = best_signing(
        game,
        team,
        group,
        required,
        better_than,
        current_date,
        context,
    )?;
    let years = crate::contracts::expected_contract_years(&game.players[index], current_date);
    match crate::contracts::sign_free_agent(game, index, team, wage, years, current_date) {
        Ok(()) => {
            context.club_changed();
            Some(BroughtIn::Signed(game.players[index].id.clone()))
        }
        Err(error) => {
            log::error!(
                "[squad_floor] could not sign {} for {}: {error}",
                game.players[index].id,
                team.id
            );
            None
        }
    }
}

/// A free agent of `group` this club should sign, with the wage he is signed at.
///
/// Highest rated first, among those the club can pay: his asking wage must fit the room the club
/// has under its wage budget — or, where it has none, what a player of its own pay scale earns
/// (half as much again as the club's median) — the board's policy must allow it, and the books
/// must allow it ([`SigningBooks::can_add_wage`]). Taking the best player of the market whatever
/// he cost is how a club paying 700 a week signed a 17 000 a week player from a pool priced on
/// another scale.
///
/// A club that `required` him for its floor (or is below it now) has no such luxury: if nobody
/// passes, it signs the cheapest player the board's policy allows — which for a club below the
/// floor in his group waives the policy, as it always has.
fn best_signing(
    game: &Game,
    team: &Team,
    group: &Position,
    required: bool,
    better_than: Option<BetterThan>,
    current_date: chrono::NaiveDate,
    context: &mut SigningContext,
) -> Option<(usize, u32)> {
    use crate::contract_wage_policy::BuyerWageFacts;

    // Neither changes while candidates are turned down: work them out once. Judging each of up to
    // thousands of free agents with a scan of every player was the daily cost of a world where a
    // club cannot find a goalkeeper.
    let (current_bill, seniors) = {
        let facts = context.club_facts(game, &team.id);
        (facts.weekly_bill, facts.seniors)
    };
    // A free agent is not on the bill, so signing him is judged as a purchase is: his whole wage
    // is new to it.
    let wage_facts = BuyerWageFacts::new(current_bill, seniors);
    let books = crate::ai_finance_guard::SigningBooks::given(
        team,
        current_bill,
        context.home_matches(game, &team.id),
    );
    // What the club can carry: the room under its wage ceiling. It bids that, if the player would
    // not take it as an insult (`free_agent_bid`), instead of passing over everyone who asks more.
    let room = books.room_for_wages();
    // A club short of the floor now needs him whatever it was asked.
    let required = required || !shortfall_of(seniors).is_empty();
    // A signing made to improve the squad has to add something to the side the club fields
    // (Squad Intelligence), not merely be rated above the cover behind the starters: a keeper better
    // than the third keeper adds nothing. The floor's signings are not asked this.
    let squad = if required || better_than.is_none() {
        None
    } else {
        context.modelled_squad(game, &team.id)
    };

    // What the club's own books earn beyond non-wage costs, and the bill with the deals it has
    // agreed and not yet registered: both worked out before the market is walked.
    let margin = (!required)
        .then(|| context.observed_books(game).margin_of(&team.id))
        .flatten();
    let guard_bill = current_bill + crate::transfers::pending_wage_commitments(game, &team.id);
    let mut cheapest_allowed: Option<(usize, u32)> = None;
    for &(index, least_he_asks) in context.free_agents(game, group) {
        let player = &game.players[index];
        if player.team_id.is_some()
            || better_than.is_some_and(|bar| !bar.is_cleared_by(player, current_date))
        {
            continue;
        }
        // A club that has a choice passes over, unjudged, a player it cannot bid enough for.
        if !required && i64::from(crate::contracts::insulting_floor(least_he_asks)) > room {
            continue;
        }
        if squad.as_ref().is_some_and(|squad| {
            squad
                .signing(player, 0.0)
                .is_none_or(|marginal| marginal.gain < crate::squad_intelligence::impact::MIN_GAIN)
        }) {
            continue;
        }
        // And one who would not come: an elite free agent does not drop to a far smaller club
        // because its squad planning happened to look at him first. A club that must fill its
        // floor takes who it can, as it always has.
        if !required && crate::contracts::declines_on_standing(player, team, current_date) {
            continue;
        }
        let ask = crate::contracts::expected_wage(player, team, current_date);
        let wage = crate::contracts::free_agent_bid(ask, least_he_asks, room);
        if !wage_facts.purchase_verdict(team, player, wage).permits() {
            continue;
        }
        // A signing the club makes to improve itself stays within its budget: the room above it, up
        // to the policy's soft cap, is for the contracts it must make.
        let within_ambition =
            better_than.is_none() || current_bill + i64::from(wage) <= team.wage_budget;
        // A signing nobody required also has to be one the club's own books carry: a club that
        // would then spend more than it earns needs a season of the loss in cash, a profitable
        // one does not need cash at all. A required one is the squad floor's, past this test.
        let carried_by_its_books = required
            || crate::ai_finance_guard::margin_carries_the_growth(
                margin,
                team.finance,
                guard_bill,
                i64::from(wage),
            );
        if within_ambition && carried_by_its_books && books.can_add_wage(i64::from(wage)) {
            return Some((index, wage));
        }
        if required && cheapest_allowed.is_none_or(|(_, cheapest)| wage < cheapest) {
            cheapest_allowed = Some((index, wage));
        }
    }
    cheapest_allowed
}

/// Promotes the club's own academy player of `group` who is expected to be rated above `bar` a
/// year from now — the best of them by that expectation, then the oldest, then the lowest id —
/// and returns his id. The succession a club builds at home costs no fee and no free-agent wage.
pub(crate) fn promote_successor(
    game: &mut Game,
    team_id: &str,
    group: &Position,
    bar: u8,
    context: &mut SigningContext,
) -> Option<String> {
    // A promotion takes a senior place as any signing does: a club at its limit, or with its last
    // places promised to deals waiting to register or to seniors out on loan, keeps the youngster
    // in the academy. Checked before the scan so a full club pays for none.
    if crate::transfers::signing_place_refusal(game, team_id, "").is_some() {
        return None;
    }
    let current_date = game.clock.current_date.date_naive();
    let index = game
        .players
        .iter()
        .enumerate()
        .filter(|(_, player)| player.team_id.as_deref() == Some(team_id))
        .filter(|(_, player)| player.squad_role == SquadRole::Youth)
        // A loaned-in youngster belongs to the club that holds his contract: promoting him would
        // make him a senior of this club for the rest of the loan and a senior of the other club
        // when it ends.
        .filter(|(_, player)| player.active_loan.is_none())
        .filter(|(_, player)| player.position.to_group_position() == *group)
        .filter(|(_, player)| BetterThan::InAYear(bar).is_cleared_by(player, current_date))
        .max_by(|(_, left), (_, right)| {
            crate::squad_outlook::expected_ovr_for(left, current_date)
                .cmp(&crate::squad_outlook::expected_ovr_for(right, current_date))
                .then_with(|| right.date_of_birth.cmp(&left.date_of_birth))
                .then_with(|| right.id.cmp(&left.id))
        })
        .map(|(index, _)| index)?;
    game.players[index].squad_role = SquadRole::Senior;
    context.club_changed();
    Some(game.players[index].id.clone())
}

/// The club's own player of this group whom it left off its senior list and would register first:
/// the best rated, then the lowest id, so the answer does not depend on the order players are
/// stored in. Not a loanee, who belongs to the club that holds his contract.
fn best_unregistered_player(game: &Game, team_id: &str, group: &Position) -> Option<usize> {
    game.players
        .iter()
        .enumerate()
        .filter(|(_, player)| player.team_id.as_deref() == Some(team_id))
        .filter(|(_, player)| player.squad_role == SquadRole::Unregistered && !player.retired)
        .filter(|(_, player)| player.active_loan.is_none())
        .filter(|(_, player)| player.position.to_group_position() == *group)
        // Strongest first, as the opening registration ranks them: rating, then ceiling, then id.
        .max_by(|(_, left), (_, right)| {
            left.ovr
                .cmp(&right.ovr)
                .then_with(|| left.potential.cmp(&right.potential))
                .then_with(|| right.id.cmp(&left.id))
        })
        .map(|(index, _)| index)
}

/// The club's academy player of this group it would promote first: the best
/// rated, then the oldest, then the lowest id, so the answer does not depend
/// on the order players are stored in.
fn best_academy_player(game: &Game, team_id: &str, group: &Position) -> Option<usize> {
    game.players
        .iter()
        .enumerate()
        .filter(|(_, player)| player.team_id.as_deref() == Some(team_id))
        .filter(|(_, player)| player.squad_role == SquadRole::Youth)
        // A youngster on loan at the club is not its to promote: he goes back to the club that
        // holds his contract, and promoting him would leave the club fielding a senior it does not
        // own, then lose the place when the loan ends.
        .filter(|(_, player)| player.active_loan.is_none())
        .filter(|(_, player)| player.position.to_group_position() == *group)
        .max_by(|(_, left), (_, right)| {
            left.ovr
                .cmp(&right.ovr)
                .then_with(|| right.date_of_birth.cmp(&left.date_of_birth))
                .then_with(|| right.id.cmp(&left.id))
        })
        .map(|(index, _)| index)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::clock::GameClock;
    use chrono::{TimeZone, Utc};
    use domain::manager::Manager;
    use domain::player::{Player, PlayerAttributes};
    use domain::team::Team;

    const GK: Shortage = Shortage::Group(Position::Goalkeeper);
    const DEF: Shortage = Shortage::Group(Position::Defender);
    const FWD: Shortage = Shortage::Group(Position::Forward);

    fn attrs() -> PlayerAttributes {
        PlayerAttributes {
            pace: 60,
            stamina: 60,
            strength: 60,
            agility: 60,
            passing: 60,
            shooting: 60,
            tackling: 60,
            dribbling: 60,
            defending: 60,
            positioning: 60,
            vision: 60,
            decisions: 60,
            composure: 60,
            aggression: 60,
            teamwork: 60,
            leadership: 60,
            handling: 60,
            reflexes: 60,
            aerial: 60,
        }
    }

    pub(super) fn player(id: &str, team_id: Option<&str>, position: Position) -> Player {
        let mut player = Player::new(
            id.to_string(),
            id.to_string(),
            id.to_string(),
            "1998-01-01".to_string(),
            "England".to_string(),
            position,
            attrs(),
        );
        player.team_id = team_id.map(str::to_string);
        player
    }

    /// A club with exactly `per_group` seniors in each group, `[GK, DEF, MID, FWD]`.
    pub(super) fn club_with(per_group: [usize; 4]) -> Game {
        let clock = GameClock::new(Utc.with_ymd_and_hms(2026, 8, 1, 12, 0, 0).unwrap());
        let mut manager = Manager::new(
            "mgr".to_string(),
            "Test".to_string(),
            "Manager".to_string(),
            "1980-01-01".to_string(),
            "England".to_string(),
        );
        manager.hire("user".to_string());
        let team = Team::new(
            "club".to_string(),
            "Club".to_string(),
            "CLB".to_string(),
            "England".to_string(),
            "London".to_string(),
            "Ground".to_string(),
            20_000,
        );
        let mut players = Vec::new();
        for ((group, _), count) in MIN_PLAYERS_PER_GROUP.iter().zip(per_group) {
            for i in 0..count {
                players.push(player(
                    &format!("{group:?}{i}"),
                    Some("club"),
                    group.clone(),
                ));
            }
        }
        Game::new(clock, manager, vec![team], players, vec![], vec![])
    }

    /// The same squad, managed by the player.
    fn users_club_with(per_group: [usize; 4]) -> Game {
        let mut game = club_with(per_group);
        game.manager.hire("club".to_string());
        game
    }

    const SOUND: [usize; 4] = [2, 5, 5, 3];

    fn free_agent(id: &str, position: Position, ovr: u8) -> Player {
        let mut agent = player(id, None, position);
        agent.ovr = ovr;
        agent.stage_contract_end(None);
        agent.stage_wage(0);
        agent
    }

    fn academy_player(id: &str, position: Position) -> Player {
        let mut youngster = player(id, Some("club"), position);
        youngster.squad_role = SquadRole::Youth;
        youngster.date_of_birth = "2009-01-01".to_string();
        youngster
    }

    /// Free agents enough to make any club of nobody sound.
    fn free_agent_pool(game: &mut Game) {
        for ((group, _), count) in MIN_PLAYERS_PER_GROUP.iter().zip(SOUND) {
            for i in 0..count {
                game.players
                    .push(free_agent(&format!("fa_{group:?}{i}"), group.clone(), 60));
            }
        }
    }

    fn team_of<'a>(game: &'a Game, id: &str) -> Option<&'a str> {
        game.players
            .iter()
            .find(|p| p.id == id)
            .and_then(|p| p.team_id.as_deref())
    }

    fn role_of(game: &Game, id: &str) -> SquadRole {
        game.players.iter().find(|p| p.id == id).unwrap().squad_role
    }

    fn body_keys(game: &Game) -> Vec<&str> {
        game.messages
            .iter()
            .map(|message| message.body_key.as_deref().unwrap_or(""))
            .collect()
    }

    // --- The floor's count ---------------------------------------------------

    #[test]
    fn a_sound_club_is_short_of_nothing() {
        assert!(squad_shortfall(&club_with(SOUND), "club").is_empty());
    }

    #[test]
    fn a_club_is_short_by_group_and_by_how_many() {
        let game = club_with([0, 3, 7, 5]);
        assert_eq!(squad_shortfall(&game, "club"), vec![(GK, 2), (DEF, 1)]);
    }

    /// Given 2/4/6/2 — every group at its minimum, fourteen in all — the club
    /// is one senior short overall and in no group.
    #[test]
    fn a_club_of_fourteen_seniors_is_short_overall() {
        let game = club_with([2, 4, 6, 2]);
        assert_eq!(squad_shortfall(&game, "club"), vec![(Shortage::Seniors, 1)]);
    }

    #[test]
    fn a_club_with_nobody_is_short_everywhere() {
        let game = club_with([0, 0, 0, 0]);
        assert_eq!(
            squad_shortfall(&game, "club"),
            vec![
                (GK, 2),
                (DEF, 4),
                (Shortage::Group(Position::Midfielder), 4),
                (FWD, 2),
                (Shortage::Seniors, 3),
            ]
        );
    }

    /// A player out on loan is registered to his borrower, and an injured one
    /// is still the club's to field. Granular positions count in their group.
    #[test]
    fn injured_players_count_and_loaned_out_players_do_not() {
        let mut game = club_with([2, 5, 5, 2]);
        let mut injured = player("injured_striker", Some("club"), Position::Striker);
        injured.injury = Some(domain::player::Injury {
            name: "common.injuries.calfStrain".to_string(),
            days_remaining: 30,
        });
        game.players.push(injured);
        game.players
            .push(player("loaned_out", Some("borrower"), Position::Goalkeeper));
        assert!(squad_shortfall(&game, "club").is_empty());
    }

    /// Given a sound club whose second keeper is an academy player, it is one
    /// keeper short: the academy does not hold up the floor.
    #[test]
    fn youth_do_not_count_toward_the_floor() {
        let mut game = club_with([1, 5, 5, 4]);
        game.players
            .push(academy_player("academy_keeper", Position::Goalkeeper));
        assert_eq!(squad_shortfall(&game, "club"), vec![(GK, 1)]);
    }

    // --- Departures ------------------------------------------------------------

    #[test]
    fn a_player_cannot_leave_a_group_that_is_at_its_minimum() {
        let game = club_with([2, 6, 5, 3]);
        assert_eq!(departure_would_leave_short(&game, "Goalkeeper0"), Some(GK));
        assert_eq!(departure_would_leave_short(&game, "Defender0"), None);
        assert!(ensure_departure_keeps_floor(&game, "Defender0").is_ok());
        assert_eq!(
            ensure_departure_keeps_floor(&game, "Goalkeeper1"),
            Err(
                "be.error.squadFloor.wouldLeaveShort?group=common.positionGroups.Goalkeeper"
                    .to_string()
            )
        );
    }

    /// Given a club of exactly fifteen, every group above its minimum, no
    /// senior can leave: the club would be fourteen.
    #[test]
    fn a_player_cannot_leave_a_club_of_fifteen() {
        let game = club_with([3, 5, 4, 3]);
        assert_eq!(
            departure_would_leave_short(&game, "Defender0"),
            Some(Shortage::Seniors)
        );
        assert_eq!(
            ensure_departure_keeps_floor(&game, "Defender0"),
            Err("be.error.squadFloor.wouldLeaveSeniorsShort?floor=15".to_string())
        );
    }

    #[test]
    fn a_youth_player_can_always_be_sold() {
        let mut game = club_with(SOUND);
        game.players
            .push(academy_player("academy_forward", Position::Forward));
        assert_eq!(departure_would_leave_short(&game, "academy_forward"), None);
    }

    /// A player who is not at a club leaves nobody short.
    #[test]
    fn a_free_agent_leaves_nobody_short() {
        let mut game = club_with(SOUND);
        game.players
            .push(free_agent("agent", Position::Goalkeeper, 70));
        assert_eq!(departure_would_leave_short(&game, "agent"), None);
    }

    // --- The wage waiver's question --------------------------------------------

    /// Given a club at the floor in seniors, a senior keeper is needed for it
    /// and an academy player never is — so only the senior can have the board's
    /// wage policy waived for him.
    #[test]
    fn a_youth_renewal_gets_no_floor_waiver() {
        let mut game = club_with(SOUND);
        game.players
            .push(academy_player("academy_keeper", Position::Goalkeeper));
        let keeper = game.players[0].clone();
        let youngster = game.players.last().unwrap().clone();
        assert!(club_needs_him_for_the_floor(&game, "club", &keeper));
        assert!(!club_needs_him_for_the_floor(&game, "club", &youngster));
    }

    /// A free agent is needed when the club is short where he plays, and not
    /// when it is sound.
    #[test]
    fn a_free_agent_is_needed_only_where_the_club_is_short() {
        let game = club_with([1, 5, 5, 4]);
        assert!(club_needs_him_for_the_floor(
            &game,
            "club",
            &free_agent("keeper", Position::Goalkeeper, 60)
        ));
        assert!(!club_needs_him_for_the_floor(
            &game,
            "club",
            &free_agent("forward", Position::Forward, 60)
        ));
    }

    /// Given a club at its senior limit with an academy keeper who would be its successor
    /// When the succession review asks for him
    /// Then nobody is promoted, and with one place free the same call promotes him: a promotion
    ///   takes a senior place like any signing.
    #[test]
    fn a_club_at_its_senior_limit_promotes_no_successor() {
        let mut game = club_with([3, 9, 12, 6]);
        assert_eq!(
            crate::contracts::squad_capacity(&game, "club").registered_seniors,
            30
        );
        game.players
            .push(academy_player("academy_keeper", Position::Goalkeeper));
        let mut context = SigningContext::default();

        assert!(
            promote_successor(&mut game, "club", &Position::Goalkeeper, 0, &mut context).is_none(),
            "the club has no senior place"
        );
        assert_eq!(role_of(&game, "academy_keeper"), SquadRole::Youth);

        game.players.retain(|player| player.id != "Forward5");
        assert_eq!(
            crate::contracts::squad_capacity(&game, "club").registered_seniors,
            29
        );
        assert!(
            promote_successor(&mut game, "club", &Position::Goalkeeper, 0, &mut context).is_some(),
            "the fixture promotes him once a place frees"
        );
    }

    /// Given a club at its senior limit with an academy keeper the depth pass would promote
    /// When the pass asks for a keeper
    /// Then nobody is promoted, and with one place free the same call promotes him: the depth
    ///   pass takes a senior place through the one gate.
    #[test]
    fn a_club_at_its_senior_limit_promotes_no_one_for_depth() {
        let mut game = club_with([3, 9, 12, 6]);
        game.players
            .push(academy_player("academy_keeper", Position::Goalkeeper));
        let team = game.teams[0].clone();
        let mut context = SigningContext::default();

        assert!(
            bring_in_one(&mut game, &team, &Position::Goalkeeper, false, &mut context).is_none(),
            "the club has no senior place"
        );
        assert_eq!(role_of(&game, "academy_keeper"), SquadRole::Youth);

        game.players.retain(|player| player.id != "Forward5");
        assert!(
            bring_in_one(&mut game, &team, &Position::Goalkeeper, false, &mut context).is_some(),
            "the fixture promotes him once a place frees"
        );
        assert_eq!(role_of(&game, "academy_keeper"), SquadRole::Senior);
    }

    /// Given a club at its senior limit with a contracted keeper it left off the list
    /// When the depth pass asks for a keeper
    /// Then nobody is registered; with one place free the same call registers him, and no free
    ///   agent is signed: the club uses the player it already pays before it buys another.
    #[test]
    fn a_club_registers_its_own_unregistered_keeper_before_signing_anyone() {
        let mut game = club_with([3, 9, 12, 6]);
        let mut left_off = academy_player("left_off_keeper", Position::Goalkeeper);
        left_off.squad_role = SquadRole::Unregistered;
        game.players.push(left_off);
        let team = game.teams[0].clone();
        let mut context = SigningContext::default();

        assert!(
            bring_in_one(&mut game, &team, &Position::Goalkeeper, false, &mut context).is_none(),
            "the club has no senior place"
        );
        assert_eq!(role_of(&game, "left_off_keeper"), SquadRole::Unregistered);

        game.players.retain(|player| player.id != "Forward5");
        let players_before = game.players.len();
        let brought = bring_in_one(&mut game, &team, &Position::Goalkeeper, false, &mut context);
        assert!(matches!(brought, Some(BroughtIn::Registered(id)) if id == "left_off_keeper"));
        assert_eq!(role_of(&game, "left_off_keeper"), SquadRole::Senior);
        assert_eq!(game.players.len(), players_before, "nobody was signed");
    }

    /// Given a club with a place free, an unregistered keeper and an academy keeper
    /// When the depth pass asks for a keeper
    /// Then the contracted professional is registered and the academy keeper stays in the academy.
    #[test]
    fn an_unregistered_professional_comes_before_an_academy_player() {
        let mut game = club_with([3, 9, 12, 5]);
        let mut left_off = academy_player("left_off_keeper", Position::Goalkeeper);
        left_off.squad_role = SquadRole::Unregistered;
        game.players.push(left_off);
        game.players
            .push(academy_player("academy_keeper", Position::Goalkeeper));
        let team = game.teams[0].clone();
        let mut context = SigningContext::default();

        bring_in_one(&mut game, &team, &Position::Goalkeeper, false, &mut context)
            .expect("a place is free");
        assert_eq!(role_of(&game, "left_off_keeper"), SquadRole::Senior);
        assert_eq!(role_of(&game, "academy_keeper"), SquadRole::Youth);
    }

    /// Given a club with a place free and a keeper on loan from another club as its only academy
    ///   keeper
    /// When the depth pass asks for a keeper
    /// Then it does not promote him: he is not the club's to graduate, and the place stays free.
    #[test]
    fn a_loaned_in_youngster_is_not_promoted_as_the_clubs_own() {
        let mut game = club_with([3, 9, 12, 5]);
        let mut borrowed = academy_player("borrowed_keeper", Position::Goalkeeper);
        borrowed.active_loan = Some(domain::player::ActiveLoan {
            parent_team_id: "other".to_string(),
            loan_team_id: "club".to_string(),
            loan_team_name: None,
            start_date: "2026-07-01".to_string(),
            end_date: "2027-06-30".to_string(),
            wage_contribution_pct: 100,
            buy_option_fee: None,
            loan_start_minutes: 0,
            loan_start_appearances: 0,
            development_reported_minutes: 0,
            development_reported_appearances: 0,
            terms_source: domain::player::LoanTermsSource::Agreed,
            return_place_held: true,
        });
        game.players.push(borrowed);
        let team = game.teams[0].clone();
        let mut context = SigningContext::default();

        assert!(
            bring_in_one(&mut game, &team, &Position::Goalkeeper, false, &mut context).is_none(),
            "a borrowed youngster is not a promotion the club may make"
        );
        assert_eq!(role_of(&game, "borrowed_keeper"), SquadRole::Youth);
    }

    // --- The emergency top-up ----------------------------------------------------

    /// Given a club one keeper short with an academy keeper and a free-agent
    /// keeper, the academy keeper is promoted and the free agent left alone.
    #[test]
    fn a_short_club_promotes_its_own_youth_first() {
        let mut game = club_with([1, 5, 5, 4]);
        game.players
            .push(academy_player("academy_keeper", Position::Goalkeeper));
        game.players
            .push(free_agent("free_keeper", Position::Goalkeeper, 90));

        let top_up = restore_minimum_squad(&mut game, "club");

        assert_eq!(top_up.promoted, vec!["academy_keeper".to_string()]);
        assert!(top_up.signed.is_empty());
        assert_eq!(role_of(&game, "academy_keeper"), SquadRole::Senior);
        assert_eq!(team_of(&game, "free_keeper"), None);
        assert!(squad_shortfall(&game, "club").is_empty());
    }

    /// Given a club one keeper short, no academy keeper, several free agents
    /// and no money at all, the best keeper is signed on a real contract: the
    /// club pays his wages and its balance may go further negative.
    #[test]
    fn a_short_club_with_no_youth_signs_a_free_agent_even_in_debt() {
        let mut game = club_with([1, 5, 5, 4]);
        game.teams[0].finance = -1_000_000;
        game.players
            .push(free_agent("weak_keeper", Position::Goalkeeper, 55));
        game.players
            .push(free_agent("good_keeper", Position::Goalkeeper, 70));
        game.players
            .push(free_agent("forward", Position::Forward, 80));

        let top_up = restore_minimum_squad(&mut game, "club");

        assert_eq!(top_up.signed, vec!["good_keeper".to_string()]);
        let keeper = game.players.iter().find(|p| p.id == "good_keeper").unwrap();
        assert_eq!(keeper.team_id.as_deref(), Some("club"));
        assert!(keeper.contract_end().is_some(), "signed without a contract");
        assert!(keeper.wage() > 0, "signed on no wage");
        assert_eq!(team_of(&game, "forward"), None);
        assert_eq!(
            game.teams[0].finance, -1_000_000,
            "money appeared from nowhere"
        );
    }

    /// Given a club one forward short whose only free forward was let go by an academy and still
    ///   carries the academy role (the study's seed 2, season 6)
    /// When the floor's top-up signs him
    /// Then he is a senior of the club at once and the shortfall is gone: the signing the top-up
    ///   reported is the one that restored the floor, not one that left the club a day short.
    #[test]
    fn a_signed_ex_academy_free_agent_restores_the_floor_the_same_pass() {
        let mut game = club_with([2, 5, 6, 1]);
        let mut graduate = free_agent("ex_academy_forward", Position::Forward, 64);
        graduate.squad_role = SquadRole::Youth;
        game.players.push(graduate);

        let top_up = restore_minimum_squad(&mut game, "club");

        assert_eq!(top_up.signed, vec!["ex_academy_forward".to_string()]);
        assert_eq!(role_of(&game, "ex_academy_forward"), SquadRole::Senior);
        assert!(
            squad_shortfall(&game, "club").is_empty(),
            "the signing did not count as a senior: {:?}",
            squad_shortfall(&game, "club")
        );
    }

    /// A free agent who asks `wage` a week and is rated `ovr`.
    fn free_agent_asking(id: &str, position: Position, ovr: u8, wage: u32) -> Player {
        let mut agent = free_agent(id, position, ovr);
        agent.stage_wage(wage);
        agent
    }

    /// A club of fifteen seniors paid 1 000 each against a wage budget of 10 000 (a bill of 15 000:
    /// over budget, which the board's policy tolerates a long way), rich enough to carry a loss.
    fn modest_club() -> Game {
        let mut game = club_with(SOUND);
        for player in game.players.iter_mut() {
            player.stage_wage(1_000);
        }
        game.teams[0].wage_budget = 10_000;
        game.teams[0].finance = 5_000_000;
        game
    }

    /// Given a club with one senior place left and an agreed purchase waiting to register
    /// When its squad planning looks for a free agent
    /// Then it signs nobody: the place is promised to the deal, not to a free agent.
    #[test]
    fn a_club_with_a_promised_place_signs_no_free_agent() {
        let mut game = club_with([6, 9, 9, 5]);
        for player in game.players.iter_mut() {
            player.stage_wage(1_000);
        }
        game.teams[0].wage_budget = 100_000;
        game.teams[0].finance = 5_000_000;
        game.players
            .push(free_agent_asking("keeper", Position::Goalkeeper, 60, 1_000));
        game.players.push(promised_purchase("promised", "club"));
        let team = game.teams[0].clone();

        let brought = bring_in_one(
            &mut game,
            &team,
            &Position::Goalkeeper,
            false,
            &mut SigningContext::default(),
        );

        assert_eq!(brought, None);
        assert_eq!(team_of(&game, "keeper"), None);
    }

    /// Given a club already at its 30-senior limit and no promise
    /// When its squad planning looks for a free agent
    /// Then it signs nobody: the list is full with or without a purchase promised to it.
    #[test]
    fn a_full_club_signs_no_free_agent() {
        let mut game = club_with([6, 9, 9, 6]);
        for player in game.players.iter_mut() {
            player.stage_wage(1_000);
        }
        game.teams[0].wage_budget = 100_000;
        game.teams[0].finance = 5_000_000;
        game.players
            .push(free_agent_asking("keeper", Position::Goalkeeper, 60, 1_000));
        let team = game.teams[0].clone();

        let brought = bring_in_one(
            &mut game,
            &team,
            &Position::Goalkeeper,
            false,
            &mut SigningContext::default(),
        );

        assert_eq!(brought, None);
        assert_eq!(team_of(&game, "keeper"), None);
        assert_eq!(
            crate::contracts::squad_capacity(&game, &team.id).registered_seniors,
            30
        );
    }

    /// Given the same club with one senior place left and no promise
    /// When its squad planning looks for a free agent
    /// Then it signs him into the last place.
    #[test]
    fn a_club_with_a_free_place_signs_a_free_agent() {
        let mut game = club_with([6, 9, 9, 5]);
        for player in game.players.iter_mut() {
            player.stage_wage(1_000);
        }
        game.teams[0].wage_budget = 100_000;
        game.teams[0].finance = 5_000_000;
        game.players
            .push(free_agent_asking("keeper", Position::Goalkeeper, 60, 1_000));
        let team = game.teams[0].clone();

        let brought = bring_in_one(
            &mut game,
            &team,
            &Position::Goalkeeper,
            false,
            &mut SigningContext::default(),
        );

        assert_eq!(brought, Some(BroughtIn::Signed("keeper".to_string())));
    }

    /// A club's journal: forty weeks of `income` from the gate and `staff` paid, ending yesterday.
    fn forty_weeks_of_books(game: &mut Game, club: &str, income: i64, staff: i64) {
        use domain::finance::{CashKind, CashPost};
        let today = game.clock.current_date.date_naive();
        let mut posts = Vec::new();
        for week in 1..=40 {
            let date = (today - chrono::Duration::days(7 * week))
                .format("%Y-%m-%d")
                .to_string();
            for (kind, amount) in [(CashKind::Matchday, income), (CashKind::StaffWages, -staff)] {
                posts.push(CashPost {
                    id: format!("{club}-{week}-{kind:?}"),
                    club_id: club.to_string(),
                    amount,
                    kind,
                    date: date.clone(),
                });
            }
        }
        game.cash_journal.extend(posts);
    }

    fn club_for_an_optional_signing(cash: i64) -> Game {
        let mut game = club_with([6, 9, 9, 5]);
        for player in game.players.iter_mut() {
            player.stage_wage(1_000);
        }
        game.teams[0].wage_budget = 100_000;
        game.teams[0].finance = cash;
        game.players
            .push(free_agent_asking("keeper", Position::Goalkeeper, 60, 1_000));
        game
    }

    fn optional_signing(game: &mut Game) -> Option<BroughtIn> {
        let team = game.teams[0].clone();
        bring_in_one(
            game,
            &team,
            &Position::Goalkeeper,
            false,
            &mut SigningContext::default(),
        )
    }

    /// Given a club whose own books show 90,000 a week beyond its non-wage costs against a wage bill
    ///   of about 30,000, with almost no cash
    /// When its squad planning looks for a free agent it does not need for the floor
    /// Then it signs him: a profitable club is not held back by the cash it has today.
    #[test]
    fn a_profitable_club_with_little_cash_signs_an_optional_free_agent() {
        let mut game = club_for_an_optional_signing(500);
        let club = game.teams[0].id.clone();
        forty_weeks_of_books(&mut game, &club, 100_000, 10_000);

        assert_eq!(
            optional_signing(&mut game),
            Some(BroughtIn::Signed("keeper".to_string()))
        );
    }

    /// Given a club whose own books show 10,000 a week beyond its non-wage costs against a wage bill
    ///   of about 30,000 (a structural loss), with 500 in cash
    /// When its squad planning looks for a free agent it does not need for the floor
    /// Then it does not sign him; with a season of the loss in cash it does.
    #[test]
    fn a_club_in_a_structural_loss_with_little_cash_signs_no_optional_free_agent() {
        let mut broke = club_for_an_optional_signing(500);
        let club = broke.teams[0].id.clone();
        forty_weeks_of_books(&mut broke, &club, 20_000, 10_000);
        assert_eq!(optional_signing(&mut broke), None);

        let mut rich = club_for_an_optional_signing(5_000_000);
        forty_weeks_of_books(&mut rich, &club, 20_000, 10_000);
        assert_eq!(
            optional_signing(&mut rich),
            Some(BroughtIn::Signed("keeper".to_string()))
        );
    }

    /// Given the structural-loss club again, but one the floor needs a goalkeeper for
    /// When it looks for one
    /// Then it still signs him: the guard never starves a squad.
    #[test]
    fn the_guard_does_not_stop_a_signing_the_floor_requires() {
        let mut game = club_for_an_optional_signing(500);
        game.players.retain(|p| {
            !(p.team_id.as_deref() == Some(game.teams[0].id.as_str())
                && p.position == Position::Goalkeeper)
        });
        let club = game.teams[0].id.clone();
        forty_weeks_of_books(&mut game, &club, 20_000, 10_000);
        let team = game.teams[0].clone();

        let brought = bring_in_one(
            &mut game,
            &team,
            &Position::Goalkeeper,
            true,
            &mut SigningContext::default(),
        );

        assert_eq!(brought, Some(BroughtIn::Signed("keeper".to_string())));
    }

    /// A player at another club whose transfer to `buyer_id` is agreed and waits to register.
    fn promised_purchase(id: &str, buyer_id: &str) -> Player {
        let mut promised = player(id, Some("elsewhere"), Position::Midfielder);
        promised
            .transfer_offers
            .push(domain::player::TransferOffer {
                id: format!("offer-{id}"),
                from_team_id: buyer_id.to_string(),
                fee: 1_000_000,
                wage_offered: 0,
                last_manager_fee: None,
                negotiation_round: 1,
                suggested_counter_fee: None,
                status: domain::player::TransferOfferStatus::PendingRegistration,
                date: "2026-08-01".to_string(),
                registration_date: Some("2027-01-01".to_string()),
                closed_on: None,
                registration_failure_reason: None,
                terms: Default::default(),
            });
        promised
    }

    /// Given a club that pays 1 000 a week with a little room under its budget, a star asking 17 000
    /// and a decent keeper asking 1 200
    /// When its squad planning needs a keeper
    /// Then it signs the decent keeper: the best player of the market is not the one the club can
    ///      pay.
    #[test]
    fn a_modest_club_signs_the_best_player_it_can_afford_not_the_best_on_the_market() {
        let mut game = modest_club();
        game.teams[0].wage_budget = 16_000;
        game.players
            .push(free_agent_asking("star", Position::Goalkeeper, 80, 17_000));
        game.players
            .push(free_agent_asking("decent", Position::Goalkeeper, 62, 1_200));
        game.players
            .push(free_agent_asking("poor", Position::Goalkeeper, 50, 1_000));
        let team = game.teams[0].clone();

        let brought = bring_in_one(
            &mut game,
            &team,
            &Position::Goalkeeper,
            false,
            &mut SigningContext::default(),
        );

        assert_eq!(brought, Some(BroughtIn::Signed("decent".to_string())));
        assert_eq!(team_of(&game, "star"), None);
    }

    /// Given the same club and a market where every keeper asks far above its pay scale
    /// When it is not below its floor
    /// Then it signs nobody: planning does not buy what the club cannot carry.
    #[test]
    fn a_club_above_its_floor_signs_nobody_it_cannot_afford() {
        let mut game = modest_club();
        game.players
            .push(free_agent_asking("star", Position::Goalkeeper, 80, 17_000));
        let team = game.teams[0].clone();

        assert_eq!(
            bring_in_one(
                &mut game,
                &team,
                &Position::Goalkeeper,
                false,
                &mut SigningContext::default(),
            ),
            None
        );
        assert_eq!(team_of(&game, "star"), None);
    }

    /// Given a club with no keeper at all and two keepers who both ask more than it can afford
    /// When the floor makes it sign one
    /// Then it signs the cheaper, though the other is better: the board waives its policy for the
    ///      floor, not for a luxury.
    #[test]
    fn a_club_below_its_floor_signs_the_cheapest_player_on_offer() {
        let mut game = club_with([0, 5, 5, 3]);
        for player in game.players.iter_mut() {
            player.stage_wage(1_000);
        }
        game.teams[0].wage_budget = 14_000;
        game.teams[0].finance = 5_000_000;
        game.players
            .push(free_agent_asking("star", Position::Goalkeeper, 80, 17_000));
        game.players
            .push(free_agent_asking("dear", Position::Goalkeeper, 70, 12_000));
        game.players.push(free_agent_asking(
            "cheaper",
            Position::Goalkeeper,
            60,
            9_000,
        ));
        let team = game.teams[0].clone();

        let brought = bring_in_one(
            &mut game,
            &team,
            &Position::Goalkeeper,
            false,
            &mut SigningContext::default(),
        );

        assert_eq!(brought, Some(BroughtIn::Signed("cheaper".to_string())));
    }

    #[test]
    fn an_archived_retiree_is_never_signed() {
        let mut game = club_with([1, 5, 5, 4]);
        let mut retired = free_agent("retired_keeper", Position::Goalkeeper, 90);
        retired.retired = true;
        game.retired_players
            .push(domain::retired_player::RetiredPlayer::from_player(
                &retired,
                "2040-06-30",
                2040,
            ));

        let top_up = restore_minimum_squad(&mut game, "club");

        assert!(top_up.brought_in().is_empty());
        assert_eq!(top_up.unfilled, vec![(GK, 1)]);
        assert!(game.players.iter().all(|p| p.id != "retired_keeper"));
    }

    /// Given a club of nobody, no academy and no free agents, nobody is
    /// signed, promoted or created, and the whole gap is returned.
    #[test]
    fn a_short_club_never_gets_a_generated_player() {
        let mut game = club_with([0, 0, 0, 0]);
        let players_before = game.players.len();

        let top_up = restore_minimum_squad(&mut game, "club");

        assert_eq!(game.players.len(), players_before, "a player was created");
        assert!(top_up.brought_in().is_empty());
        assert_eq!(top_up.unfilled, squad_shortfall(&game, "club"));
    }

    /// Given groups below their target by different amounts, and two with the
    /// same room to spare, the ordering puts the deepest shortfall first, then
    /// the least to spare, and keeps group order on a tie.
    #[test]
    fn the_thinnest_group_is_the_one_furthest_below_its_target() {
        assert_eq!(
            thinnest_first([1, 1, 5, 3], [2, 4, 4, 2]),
            vec![
                Position::Defender,
                Position::Goalkeeper,
                Position::Midfielder,
                Position::Forward,
            ]
        );
    }

    /// Given fourteen seniors at 2/4/6/2 and academy players in defence,
    /// midfield and attack, one is promoted from the thinnest group with an
    /// academy player — defence, before midfield's two to spare.
    #[test]
    fn a_club_short_overall_is_filled_from_the_thinnest_group() {
        let mut game = club_with([2, 4, 6, 2]);
        game.players
            .push(academy_player("academy_mid", Position::Midfielder));
        game.players
            .push(academy_player("academy_def", Position::Defender));

        let top_up = restore_minimum_squad(&mut game, "club");

        assert_eq!(top_up.promoted, vec!["academy_def".to_string()]);
        assert!(squad_shortfall(&game, "club").is_empty());
    }

    #[test]
    fn a_sound_club_brings_in_nobody() {
        let mut game = club_with(SOUND);
        game.players
            .push(free_agent("keeper", Position::Goalkeeper, 90));
        assert_eq!(restore_minimum_squad(&mut game, "club"), TopUp::default());
        assert!(game.squad_floor_top_ups.is_empty());
    }

    #[test]
    fn a_top_up_is_recorded() {
        let mut game = club_with([1, 5, 5, 4]);
        restore_minimum_squad(&mut game, "club");
        assert_eq!(
            game.squad_floor_top_ups,
            vec![SquadFloorTopUp {
                date: "2026-08-01".to_string(),
                team_id: "club".to_string(),
                short: vec![(GK, 1)],
                unfilled: vec![(GK, 1)],
            }]
        );
    }

    /// Given two clubs with different squads and a free agent, When both are counted together,
    /// Then each gets the count it would get alone and the free agent counts for neither.
    #[test]
    fn two_clubs_are_counted_in_one_pass_as_each_is_counted_alone() {
        let mut game = club_with([1, 5, 5, 4]);
        for (index, position) in [Position::Goalkeeper, Position::Forward, Position::Forward]
            .into_iter()
            .enumerate()
        {
            game.players
                .push(player(&format!("rival_{index}"), Some("rival"), position));
        }
        game.players
            .push(free_agent("loose", Position::Goalkeeper, 60));

        let (club, rival) = senior_counts_of_two(&game, "club", "rival");

        assert_eq!(club, senior_counts(&game, "club"));
        assert_eq!(club, [1, 5, 5, 4]);
        assert_eq!(rival, senior_counts(&game, "rival"));
        assert_eq!(rival, [1, 0, 0, 2]);
    }

    // --- The daily check -------------------------------------------------------

    #[test]
    fn the_daily_check_tops_up_an_ai_club_and_only_warns_the_player() {
        let mut game = users_club_with([1, 5, 5, 3]);
        game.teams.push(Team::new(
            "rival".to_string(),
            "Rival".to_string(),
            "RIV".to_string(),
            "England".to_string(),
            "Leeds".to_string(),
            "Park".to_string(),
            10_000,
        ));
        free_agent_pool(&mut game);
        game.players
            .push(free_agent("spare_keeper", Position::Goalkeeper, 50));

        keep_squads_at_the_floor(&mut game);

        assert!(
            squad_shortfall(&game, "rival").is_empty(),
            "the AI club was left short"
        );
        assert_eq!(
            squad_shortfall(&game, "club"),
            vec![(GK, 1)],
            "players were brought in for the player's club without asking"
        );
        assert_eq!(body_keys(&game), vec!["be.msg.squadBelowFloor.body"]);
        let warning = &game.messages[0].i18n_params;
        assert_eq!(
            warning.get("group").map(String::as_str),
            Some("common.positionGroups.Goalkeeper")
        );
        assert_eq!(warning.get("have").map(String::as_str), Some("1"));
        assert_eq!(warning.get("floor").map(String::as_str), Some("2"));
    }

    /// Given the player's club at fourteen seniors, every group at its minimum,
    /// the warning is the overall one, naming fourteen of fifteen.
    #[test]
    fn the_player_is_warned_when_the_squad_is_below_fifteen() {
        let mut game = users_club_with([2, 4, 6, 2]);

        keep_squads_at_the_floor(&mut game);

        assert_eq!(body_keys(&game), vec!["be.msg.squadBelowFloor.totalBody"]);
        let warning = &game.messages[0].i18n_params;
        assert_eq!(warning.get("have").map(String::as_str), Some("14"));
        assert_eq!(warning.get("floor").map(String::as_str), Some("15"));
    }

    /// A shortfall that lasts is one warning, not one a day; the same shortage
    /// getting worse is news again.
    #[test]
    fn the_player_is_warned_once_until_the_shortfall_gets_worse() {
        let mut game = users_club_with([1, 5, 5, 4]);
        keep_squads_at_the_floor(&mut game);
        game.clock.advance_days(1);
        keep_squads_at_the_floor(&mut game);
        assert_eq!(game.messages.len(), 1);

        game.messages.clear();
        game.players.retain(|player| player.id != "Goalkeeper0");
        keep_squads_at_the_floor(&mut game);
        assert!(
            game.messages
                .iter()
                .any(|m| m.i18n_params.get("have").map(String::as_str) == Some("0")),
            "a worse shortfall went unreported"
        );
    }

    // --- The warning follows the shortfall (#787) ----------------------------------

    fn bodies_of_warnings(game: &Game) -> usize {
        game.messages
            .iter()
            .filter(|m| m.id.starts_with("squad_below_floor_"))
            .count()
    }

    /// Given the player's club meets the floor, then loses its keeper
    /// When the day runs
    /// Then one warning names the shortfall; before the loss there was none.
    #[test]
    fn entering_the_below_floor_state_warns() {
        let mut game = users_club_with(SOUND);
        keep_squads_at_the_floor(&mut game);
        assert_eq!(bodies_of_warnings(&game), 0);

        game.players
            .retain(|p| p.id != "Goalkeeper0" && p.id != "Goalkeeper1");
        keep_squads_at_the_floor(&mut game);

        assert_eq!(bodies_of_warnings(&game), 1);
    }

    /// Given a club short of a keeper and warned
    /// When its defence also falls short
    /// Then only the new shortage is announced, not the keeper again.
    #[test]
    fn a_changed_shortfall_warns_about_what_changed() {
        let mut game = users_club_with([1, 5, 5, 4]);
        keep_squads_at_the_floor(&mut game);
        game.messages.clear();

        game.players
            .retain(|p| p.id != "Defender0" && p.id != "Defender1");
        keep_squads_at_the_floor(&mut game);

        assert_eq!(game.messages.len(), 1, "{:?}", body_keys(&game));
        assert_eq!(
            game.messages[0]
                .i18n_params
                .get("group")
                .map(String::as_str),
            Some("common.positionGroups.Defender")
        );
    }

    /// Given a club short in a shape it was already warned about, which then recovers
    /// When it falls short in that same shape again within the same season
    /// Then it is warned again: the earlier warning belonged to an earlier shortfall.
    #[test]
    fn returning_to_an_earlier_shape_warns_again() {
        let mut game = users_club_with([1, 5, 5, 4]);
        keep_squads_at_the_floor(&mut game);
        assert_eq!(bodies_of_warnings(&game), 1);

        game.players
            .push(player("keeper_back", Some("club"), Position::Goalkeeper));
        game.clock.advance_days(1);
        keep_squads_at_the_floor(&mut game);
        assert_eq!(bodies_of_warnings(&game), 1, "recovering is not a warning");

        game.players.retain(|p| p.id != "keeper_back");
        game.clock.advance_days(1);
        keep_squads_at_the_floor(&mut game);
        assert_eq!(bodies_of_warnings(&game), 2);
    }

    /// Given a club short and warned
    /// When days pass with the same shortfall
    /// Then nothing more is sent.
    #[test]
    fn an_unchanged_shortfall_is_not_repeated() {
        let mut game = users_club_with([1, 5, 5, 4]);
        for _ in 0..5 {
            keep_squads_at_the_floor(&mut game);
            game.clock.advance_days(1);
        }
        assert_eq!(bodies_of_warnings(&game), 1);
    }

    /// Given a warning the player deleted
    /// When the same shortfall persists
    /// Then it is not sent again.
    #[test]
    fn a_deleted_warning_is_not_resent_for_the_same_shortfall() {
        let mut game = users_club_with([1, 5, 5, 4]);
        keep_squads_at_the_floor(&mut game);
        game.messages.clear();

        game.clock.advance_days(1);
        keep_squads_at_the_floor(&mut game);

        assert!(game.messages.is_empty());
    }

    /// Given a club still short in the same shape when a new season begins
    /// When the day runs
    /// Then the player is reminded once for the new season.
    #[test]
    fn a_new_season_reminds_once() {
        let mut game = users_club_with([1, 5, 5, 4]);
        keep_squads_at_the_floor(&mut game);
        game.clock.advance_days(365);
        keep_squads_at_the_floor(&mut game);
        keep_squads_at_the_floor(&mut game);
        assert_eq!(bodies_of_warnings(&game), 2);
    }

    fn kick_off(game: &mut Game, team_id: &str) {
        let seniors = senior_counts(game, team_id);
        let _ = ready_for_kick_off(game, team_id, seniors);
    }

    // --- Kick-off -----------------------------------------------------------------

    /// Given the player's club with no keeper, one academy keeper and one
    /// free-agent keeper, both come in — the academy keeper first — and the
    /// message names both.
    #[test]
    fn the_players_kick_off_top_up_names_who_was_brought_in() {
        let mut game = users_club_with([0, 5, 5, 5]);
        game.players
            .push(academy_player("academy_keeper", Position::Goalkeeper));
        game.players
            .push(free_agent("free_keeper", Position::Goalkeeper, 70));

        kick_off(&mut game, "club");

        assert!(squad_shortfall(&game, "club").is_empty());
        assert_eq!(body_keys(&game), vec!["be.msg.squadToppedUp.body"]);
        assert_eq!(
            game.messages[0]
                .i18n_params
                .get("players")
                .map(String::as_str),
            Some("academy_keeper, free_keeper")
        );
    }

    /// Eleven seniors and a keeper can play. Short of the floor is a reason to
    /// warn, not to bring someone in on the manager's behalf.
    #[test]
    fn at_kick_off_a_players_club_that_can_field_a_side_is_left_to_its_manager() {
        let mut game = users_club_with([1, 5, 5, 3]);
        game.players
            .push(free_agent("keeper", Position::Goalkeeper, 70));

        kick_off(&mut game, "club");

        assert!(game.messages.is_empty());
        assert_eq!(team_of(&game, "keeper"), None);
    }

    /// Ten seniors, one short of a side, with a market to fill from.
    #[test]
    fn at_kick_off_a_players_club_of_ten_is_topped_up() {
        let mut game = users_club_with([1, 4, 4, 1]);
        free_agent_pool(&mut game);

        kick_off(&mut game, "club");

        assert!(squad_shortfall(&game, "club").is_empty());
        assert_eq!(body_keys(&game), vec!["be.msg.squadToppedUp.body"]);
    }

    /// Given the player's club with no keeper, no academy keeper and no free
    /// agent anywhere, kick-off says, translated, that nobody could be found.
    #[test]
    fn the_players_club_is_told_when_it_cannot_be_filled() {
        let mut game = users_club_with([0, 5, 5, 5]);

        kick_off(&mut game, "club");

        assert_eq!(body_keys(&game), vec!["be.msg.squadCannotBeFilled.body"]);
        assert_eq!(
            game.messages[0]
                .i18n_params
                .get("group")
                .map(String::as_str),
            Some("common.positionGroups.Goalkeeper")
        );
    }

    #[test]
    fn at_kick_off_an_ai_club_is_topped_up_without_a_message() {
        let mut game = club_with([0, 0, 0, 0]);
        free_agent_pool(&mut game);
        kick_off(&mut game, "club");
        assert!(squad_shortfall(&game, "club").is_empty());
        assert!(game.messages.is_empty());
    }

    #[test]
    fn at_kick_off_a_sound_club_is_left_alone() {
        let mut game = users_club_with(SOUND);
        game.players
            .push(free_agent("keeper", Position::Goalkeeper, 70));
        kick_off(&mut game, "club");
        assert!(game.messages.is_empty());
        assert_eq!(team_of(&game, "keeper"), None);
    }

    // --- Load repair -------------------------------------------------------------

    fn with_fixture_on(game: &mut Game, date: &str) {
        let teams = vec!["club".to_string(), "rival".to_string()];
        let mut league =
            domain::league::League::new("league".to_string(), "League".to_string(), 2026, &teams);
        league.fixtures.push(domain::league::Fixture {
            postponement: None,
            id: "fixture".to_string(),
            competition_id: "league".to_string(),
            matchday: 1,
            date: date.to_string(),
            home_team_id: "club".to_string(),
            away_team_id: "rival".to_string(),
            competition: domain::league::FixtureCompetition::League,
            status: domain::league::FixtureStatus::Scheduled,
            result: None,
        });
        game.league = Some(league);
    }

    /// On load, the player hears about a short squad — unless the club plays
    /// today, when the warning would come with no time to act and kick-off
    /// sends its own message instead.
    #[test]
    fn load_repair_warns_the_player_unless_the_club_plays_today() {
        let mut quiet_day = users_club_with([1, 5, 5, 4]);
        with_fixture_on(&mut quiet_day, "2026-08-08");
        assert!(repair_squads_on_load(&mut quiet_day));
        assert_eq!(quiet_day.messages.len(), 1);
        assert!(!squad_shortfall(&quiet_day, "club").is_empty());

        let mut matchday = users_club_with([1, 5, 5, 4]);
        with_fixture_on(&mut matchday, "2026-08-01");
        assert!(!repair_squads_on_load(&mut matchday), "nothing was changed");
        assert!(matchday.messages.is_empty());
        assert!(!squad_shortfall(&matchday, "club").is_empty());
    }

    /// Given a managed club short of its squad floor after rollover
    /// When the rollover warning is emitted before loading the same state
    /// Then load repair does not add a second warning or change the squad.
    #[test]
    fn a_rollover_warning_is_not_repeated_on_load() {
        let mut game = users_club_with([1, 5, 5, 4]);
        warn_user_after_rollover(&mut game);
        assert_eq!(game.messages.len(), 1);
        let players_before = game.players.len();
        assert!(!repair_squads_on_load(&mut game));
        assert_eq!(game.messages.len(), 1);
        assert_eq!(game.players.len(), players_before);
    }

    /// Given a managed club short of its squad floor and playing today
    /// When the rollover warning is checked
    /// Then it waits for the matchday handling instead of sending an early warning.
    #[test]
    fn a_rollover_warning_waits_when_the_club_plays_today() {
        let mut game = users_club_with([1, 5, 5, 4]);
        with_fixture_on(&mut game, "2026-08-01");
        warn_user_after_rollover(&mut game);
        assert!(game.messages.is_empty());
    }

    /// Given a short managed squad whose match today has already finished
    /// When the rollover warning is checked
    /// Then the manager receives the warning rather than waiting for a past match.
    #[test]
    fn a_finished_match_does_not_suppress_a_rollover_warning() {
        let mut game = users_club_with([1, 5, 5, 4]);
        with_fixture_on(&mut game, "2026-08-01");
        game.league.as_mut().unwrap().fixtures[0].status = domain::league::FixtureStatus::Completed;

        warn_user_after_rollover(&mut game);

        assert_eq!(game.messages.len(), 1);
    }

    /// Given a save whose only short club is the player's, already warned,
    /// when it is loaded again, the repair reports no change — so the save is
    /// not rewritten on every load.
    #[test]
    fn load_repair_does_not_rewrite_a_save_it_did_not_change() {
        let mut game = users_club_with([1, 5, 5, 4]);
        assert!(repair_squads_on_load(&mut game), "the first load warns");
        assert!(
            !repair_squads_on_load(&mut game),
            "a second load changed nothing"
        );
    }

    /// Given an AI club with no keeper and nobody anywhere to bring in, loading
    /// changes nothing — so the save is not rewritten for a gap it cannot fill.
    #[test]
    fn load_repair_reports_no_change_when_nobody_could_be_brought_in() {
        let mut game = club_with([0, 5, 5, 5]);
        assert!(!repair_squads_on_load(&mut game));
    }

    #[test]
    fn load_repair_tops_up_ai_clubs_and_reports_nothing_to_do_when_all_are_sound() {
        let mut game = club_with([0, 5, 5, 5]);
        free_agent_pool(&mut game);
        assert!(repair_squads_on_load(&mut game));
        assert!(squad_shortfall(&game, "club").is_empty());
        assert!(
            !repair_squads_on_load(&mut game),
            "a sound world was rewritten"
        );
    }
}
