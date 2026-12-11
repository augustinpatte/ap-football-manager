//! The career memory's writers: what the game observes and keeps of the people and clubs the
//! manager follows (see `domain::career_memory`).
//!
//! Three observers, none of which touches a random stream, a result, a rating or a contract:
//!
//! * [`observe_match`], called by the one stage every club fixture ends in
//!   (`turn::post_match::apply_player_consequences`), so the classic engine, M12 (quick, replay,
//!   managed), the unattended turn and the dormant tier all write through the same code and a
//!   fixture finalised twice is refused before it gets here.
//! * [`observe_day`], called at the end of every day by `turn::process_day_common`: the facts that
//!   are states rather than events (an academy arrival, a promotion to the senior squad, an
//!   injury, a new club for the manager, a completed edition).
//! * [`observe_retirement`], called where a player moves into the archive.
//!
//! Coverage is stated, not implied: the memory begins on the day it first looks
//! (`tracking_since`), what a player had done before it is never claimed as a first, and a
//! record the game generated rather than played is not counted.

mod announce;
mod awards;
mod days;
mod matches;
mod retirement;
mod timeline;

pub use announce::announce;
pub use awards::observe_awards;
pub use days::observe_day;
pub use matches::observe_match;
pub use retirement::observe_retirement;
pub use timeline::{PlayerTimeline, TimelineEntry, TimelineSource, query_player_timeline};

use domain::career_memory::{
    CareerMemory, ClubTally, DatePrecision, Milestone, MilestoneKind, SubjectKind, tally_key,
};
use domain::player::Player;

use crate::game::Game;

/// Runs `f` with the memory taken out of the game, so it can read the game while writing it.
pub(crate) fn with_memory<R>(game: &mut Game, f: impl FnOnce(&Game, &mut CareerMemory) -> R) -> R {
    let mut memory = std::mem::take(&mut game.career_memory);
    let result = f(game, &mut memory);
    game.career_memory = memory;
    result
}

pub(crate) fn today_of(game: &Game) -> String {
    game.clock.current_date.format("%Y-%m-%d").to_string()
}

/// Whether the manager's club has a claim on this player: he is on its books or on loan from it.
pub(crate) fn belongs_to_followed_club(club_id: &str, player: &Player) -> bool {
    player.team_id.as_deref() == Some(club_id) || player.contract_club_id() == Some(club_id)
}

/// What a player had recorded at `club_id` before the memory looked: his non-generated career
/// rows there. A season the world generator made up is not a record and never counts.
fn recorded_before(player: &Player, club_id: &str) -> ClubTally {
    let mut tally = ClubTally::default();
    for row in player
        .career
        .iter()
        .filter(|row| row.team_id == club_id && !row.synthetic)
    {
        tally.appearances += row.appearances;
        tally.goals += row.goals;
    }
    tally
}

/// What this season's counters hold of his time at `club_id`, when they can be told apart from
/// his time elsewhere. The counters follow a player from club to club, so a player who arrived
/// during the season (or is on loan, whose counters began at his parent club) carries matches that
/// were another club's; those are not claimed. A loan's appearances since it began are known, its
/// goals are not (they were never snapshotted), so none are claimed. Whatever is not claimed is a
/// first recorded at this club, never a first ever.
fn this_season_at(player: &Player, club_id: &str, season_start: Option<&str>) -> ClubTally {
    use domain::player::PlayerMovementKind as Kind;
    if player.team_id.as_deref() != Some(club_id) {
        return ClubTally::default();
    }
    if let Some(loan) = player
        .active_loan
        .as_ref()
        .filter(|loan| loan.loan_team_id == club_id)
    {
        return ClubTally {
            appearances: player
                .stats
                .appearances
                .saturating_sub(loan.loan_start_appearances),
            goals: 0,
        };
    }
    // Not `Player::joined_current_club_on`: that counts the opening contract of a career as an
    // arrival, and a player who was at the club when the career opened has played here all along
    // (the opening contract's date is the career's, not his arrival's).
    let arrived_on = player
        .movement_history
        .iter()
        .rev()
        .find(|entry| {
            matches!(
                entry.kind,
                Kind::PermanentTransfer | Kind::FreeAgentSigning | Kind::LoanToBuy
            ) && entry.to_team_id.as_deref() == Some(club_id)
        })
        .map(|entry| entry.date.as_str());
    let all_his_season_here = match (arrived_on, season_start) {
        (None, _) => true,
        (Some(arrived), Some(start)) => arrived <= start,
        // An arrival the season's start cannot place: not claimed.
        (Some(_), None) => false,
    };
    if all_his_season_here {
        ClubTally {
            appearances: player.stats.appearances,
            goals: player.stats.goals,
        }
    } else {
        ClubTally::default()
    }
}

/// Takes the first look, once: who is followed, in which role, who is injured, which editions are
/// already history. Nothing found now is announced as new.
pub(crate) fn ensure_baseline(game: &Game, memory: &mut CareerMemory, today: &str) -> bool {
    if memory.is_tracking() {
        return false;
    }
    memory.tracking_since = today.to_string();
    let Some(club) = game.manager.team_id.as_deref() else {
        return true;
    };
    memory.manager_club = club.to_string();
    for player in game
        .players
        .iter()
        .filter(|p| belongs_to_followed_club(club, p))
    {
        memory.tracked_players.insert(player.id.clone());
        memory
            .last_role
            .insert(player.id.clone(), format!("{:?}", player.squad_role));
        if let Some(playing_at) = player.team_id.as_deref() {
            let season = this_season_at(
                player,
                playing_at,
                game.season_context.season_start.as_deref(),
            );
            let mut tally = recorded_before(player, playing_at);
            tally.appearances += season.appearances;
            tally.goals += season.goals;
            memory
                .tallies
                .insert(tally_key(&player.id, playing_at), tally);
        }
        if player.injury.is_some() {
            // Out when the memory began: its start is unknown, so it is neither announced nor
            // credited, and the match he comes back in closes it without a story.
            memory
                .open_injuries
                .insert(player.id.clone(), UNOBSERVED_INJURY.to_string());
        }
    }
    for edition in &game.edition_archive {
        let read = memory
            .editions_read
            .entry(edition.competition_id.clone())
            .or_default();
        *read = (*read).max(edition.season);
    }
    true
}

/// The value an injury's key holds when its start was not seen.
pub(crate) const UNOBSERVED_INJURY: &str = "unobserved";

/// When, where and in what a milestone happened.
#[derive(Clone, Copy)]
pub(crate) struct Occasion<'a> {
    pub season: u32,
    pub date: &'a str,
    pub precision: DatePrecision,
    pub club_id: &'a str,
    pub competition_id: &'a str,
    pub fixture_id: &'a str,
    pub value: u32,
    pub detail: &'a str,
}

pub(crate) fn milestone(
    subject: SubjectKind,
    subject_id: &str,
    kind: MilestoneKind,
    key: String,
    on: &Occasion<'_>,
) -> Milestone {
    Milestone {
        key,
        subject,
        subject_id: subject_id.to_string(),
        kind,
        season: on.season,
        date: on.date.to_string(),
        precision: on.precision,
        club_id: on.club_id.to_string(),
        competition_id: on.competition_id.to_string(),
        fixture_id: on.fixture_id.to_string(),
        value: on.value,
        detail: on.detail.to_string(),
        announced: false,
    }
}

#[cfg(test)]
pub(crate) mod tests;
