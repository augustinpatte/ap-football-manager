//! What a finished match adds to the memory.

use domain::career_memory::{
    APPEARANCE_LANDMARKS, CareerMemory, ClubTally, DatePrecision, EXCEPTIONAL_RATING,
    EXCEPTIONAL_RATING_MINUTES, GOAL_LANDMARKS, MANAGER_MATCH_LANDMARKS, MANAGER_WIN_LANDMARKS,
    MilestoneKind, SubjectKind, edition_key, tally_key,
};
use domain::league::{Fixture, League};
use domain::player::Player;

use super::{
    Occasion, UNOBSERVED_INJURY, ensure_baseline, milestone, recorded_before, today_of, with_memory,
};
use crate::game::Game;

/// Where a fixture was played and whether it counts.
struct Played {
    competition_id: String,
    season: u32,
    date: String,
    competitive: bool,
    home_team_id: String,
    away_team_id: String,
}

fn played(league: &League, fixture: &Fixture) -> Played {
    Played {
        competition_id: fixture.competition_id.clone(),
        season: league.season,
        date: fixture.date.clone(),
        competitive: fixture.is_competitive(),
        home_team_id: fixture.home_team_id.clone(),
        away_team_id: fixture.away_team_id.clone(),
    }
}

/// The fixture by id, in the competition being played or any other.
fn on_fixture<'a>(
    played: &'a Played,
    fixture_id: &'a str,
    club_id: &'a str,
    value: u32,
) -> Occasion<'a> {
    Occasion {
        season: played.season,
        date: &played.date,
        precision: DatePrecision::Day,
        club_id,
        competition_id: &played.competition_id,
        fixture_id,
        value,
        detail: "",
    }
}

fn find_played(game: &Game, fixture_id: &str) -> Option<Played> {
    let in_league = |league: &League| {
        league
            .fixtures
            .iter()
            .find(|f| f.id == fixture_id)
            .map(|f| played(league, f))
    };
    game.league
        .as_ref()
        .and_then(in_league)
        .or_else(|| game.competitions.iter().find_map(in_league))
}

/// Undoes this match's share of a baseline taken from statistics that already include it.
fn take_match_out_of_baseline(
    game: &Game,
    memory: &mut CareerMemory,
    report: &engine::MatchReport,
) {
    for (player_id, ps) in &report.player_stats {
        let Some(playing_at) = game
            .players
            .iter()
            .find(|p| &p.id == player_id)
            .and_then(|p| p.team_id.as_deref())
        else {
            continue;
        };
        if let Some(tally) = memory.tallies.get_mut(&tally_key(player_id, playing_at)) {
            tally.appearances = tally.appearances.saturating_sub(1);
            tally.goals = tally.goals.saturating_sub(u32::from(ps.goals));
        }
    }
}

/// The match being observed, as the player-level steps need it.
struct ThisMatch<'a> {
    played: &'a Played,
    fixture_id: &'a str,
    /// The match's identity in a milestone key (competition, season and fixture).
    match_ref: &'a str,
}

/// Adds the match to the player's tally at the club he played for, and to his edition's count;
/// returns the tally before and after.
fn count_appearance(
    memory: &mut CareerMemory,
    player: &Player,
    goals: u8,
    playing_at: &str,
    this_match: &ThisMatch<'_>,
) -> (ClubTally, ClubTally) {
    let played = this_match.played;
    let key = tally_key(&player.id, playing_at);
    let before = memory
        .tallies
        .get(&key)
        .cloned()
        .unwrap_or_else(|| recorded_before(player, playing_at));
    let after = ClubTally {
        appearances: before.appearances + 1,
        goals: before.goals + u32::from(goals),
    };
    memory.tallies.insert(key, after.clone());
    *memory
        .edition_matches
        .entry(edition_key(
            &player.id,
            &played.competition_id,
            played.season,
            playing_at,
        ))
        .or_default() += 1;
    (before, after)
}

/// The milestones this match makes true of the player: debut, first goal, landmarks crossed, a
/// hat-trick, an outstanding rating.
fn note_milestones(
    memory: &mut CareerMemory,
    player_id: &str,
    ps: &engine::PlayerMatchStats,
    playing_at: &str,
    (before, after): (&ClubTally, &ClubTally),
    this_match: &ThisMatch<'_>,
) {
    let (played, fixture_id, match_ref) = (
        this_match.played,
        this_match.fixture_id,
        this_match.match_ref,
    );
    let mut note = |kind: MilestoneKind, key: String, value: u32| {
        memory.record(milestone(
            SubjectKind::Player,
            player_id,
            kind,
            key,
            &on_fixture(played, fixture_id, playing_at, value),
        ));
    };
    if before.appearances == 0 {
        note(
            MilestoneKind::FirstAppearance,
            format!("player:{player_id}:firstApp:{playing_at}"),
            1,
        );
    }
    if before.goals == 0 && ps.goals > 0 {
        note(
            MilestoneKind::FirstGoal,
            format!("player:{player_id}:firstGoal:{playing_at}"),
            1,
        );
    }
    for landmark in APPEARANCE_LANDMARKS
        .iter()
        .filter(|l| before.appearances < **l && **l <= after.appearances)
    {
        note(
            MilestoneKind::AppearanceLandmark,
            format!("player:{player_id}:apps{landmark}:{playing_at}"),
            *landmark,
        );
    }
    for landmark in GOAL_LANDMARKS
        .iter()
        .filter(|l| before.goals < **l && **l <= after.goals)
    {
        note(
            MilestoneKind::GoalLandmark,
            format!("player:{player_id}:goals{landmark}:{playing_at}"),
            *landmark,
        );
    }
    if ps.goals >= 3 {
        note(
            MilestoneKind::HatTrick,
            format!("player:{player_id}:hatTrick:{match_ref}"),
            u32::from(ps.goals),
        );
    }
    if ps.rating >= EXCEPTIONAL_RATING && ps.minutes_played >= EXCEPTIONAL_RATING_MINUTES {
        note(
            MilestoneKind::ExceptionalRating,
            format!("player:{player_id}:rating:{match_ref}"),
            (ps.rating * 10.0).round() as u32,
        );
    }
}

/// A finished match, once: the debuts, the goals, the landmarks, the hat-trick, the return from
/// injury, and the manager's own tally. Called after the statistics were applied.
pub fn observe_match(game: &mut Game, fixture_id: &str, report: &engine::MatchReport) {
    let Some(club) = game.manager.team_id.clone() else {
        return;
    };
    let Some(played) = find_played(game, fixture_id) else {
        return;
    };
    if played.competitive {
        crate::season_review::record_club_match(
            game,
            &club,
            fixture_id,
            (&played.competition_id, played.season, &played.date),
            (&played.home_team_id, &played.away_team_id),
            report,
        );
    }
    let today = today_of(game);
    with_memory(game, |game, memory| {
        // A match nobody followed played in leaves no trace: the set of observed matches would
        // otherwise hold every fixture of the world, in every save.
        let concerns_memory = played.home_team_id == club
            || played.away_team_id == club
            || report
                .player_stats
                .iter()
                .any(|(id, ps)| ps.minutes_played > 0 && memory.tracked_players.contains(id));
        if !concerns_memory {
            return;
        }
        // A match is remembered once, whichever path delivers it and however often.
        if !memory.observe_match_once(played.season, &played.competition_id, fixture_id) {
            return;
        }
        if ensure_baseline(game, memory, &today) {
            // The statistics already hold this match, and the baseline was read from them: take it
            // back out, or the match that started the memory would count twice.
            take_match_out_of_baseline(game, memory, report);
        }
        let match_ref =
            domain::career_memory::match_key(played.season, &played.competition_id, fixture_id);
        // Sorted, so the order of milestones never depends on a hash map's.
        let mut lines: Vec<_> = report
            .player_stats
            .iter()
            .filter(|(id, ps)| ps.minutes_played > 0 && memory.tracked_players.contains(*id))
            .collect();
        lines.sort_by(|a, b| a.0.cmp(b.0));
        let this_match = ThisMatch {
            played: &played,
            fixture_id,
            match_ref: &match_ref,
        };
        for (player_id, ps) in lines {
            let Some(player) = game.players.iter().find(|p| &p.id == player_id) else {
                continue;
            };
            let Some(playing_at) = player.team_id.as_deref() else {
                continue;
            };
            close_injury(memory, player_id, playing_at, &played, fixture_id);
            if !played.competitive {
                continue;
            }
            let (before, after) =
                count_appearance(memory, player, ps.goals, playing_at, &this_match);
            note_milestones(
                memory,
                player_id,
                ps,
                playing_at,
                (&before, &after),
                &this_match,
            );
        }
        if played.competitive {
            observe_manager(game, memory, &club, &played, fixture_id, report);
        }
    });
}

/// His first match after a major injury closes it: the return is dated by that match, never
/// estimated from the injury's length.
fn close_injury(
    memory: &mut CareerMemory,
    player_id: &str,
    playing_at: &str,
    played: &Played,
    fixture_id: &str,
) {
    let Some(injury_key) = memory.open_injuries.remove(player_id) else {
        return;
    };
    if injury_key == UNOBSERVED_INJURY {
        return;
    }
    memory.record(milestone(
        SubjectKind::Player,
        player_id,
        MilestoneKind::ReturnFromInjury,
        format!("{injury_key}:return"),
        &Occasion {
            season: played.season,
            date: &played.date,
            precision: DatePrecision::Day,
            club_id: playing_at,
            competition_id: &played.competition_id,
            fixture_id,
            value: 0,
            detail: &injury_key,
        },
    ));
}

/// The manager's matches and wins in charge of the club he manages, in competitive fixtures. A
/// win is more goals than the opponent in the match; a shootout after a draw is not one.
fn observe_manager(
    game: &Game,
    memory: &mut CareerMemory,
    club: &str,
    played: &Played,
    fixture_id: &str,
    report: &engine::MatchReport,
) {
    let (mine, theirs) = if played.home_team_id == club {
        (report.home_goals, report.away_goals)
    } else if played.away_team_id == club {
        (report.away_goals, report.home_goals)
    } else {
        return;
    };
    let manager_id = game.manager.id.clone();
    let tenure = memory.tenures.entry(club.to_string()).or_default();
    tenure.matches += 1;
    let won = mine > theirs;
    if won {
        tenure.wins += 1;
    }
    let (matches, wins) = (tenure.matches, tenure.wins);
    let on = Occasion {
        season: played.season,
        date: &played.date,
        precision: DatePrecision::Day,
        club_id: club,
        competition_id: &played.competition_id,
        fixture_id,
        value: 0,
        detail: "",
    };
    let mut note = |kind: MilestoneKind, key: String, value: u32| {
        memory.record(milestone(
            SubjectKind::Manager,
            &manager_id,
            kind,
            key,
            &Occasion { value, ..on },
        ));
    };
    if matches == 1 {
        note(
            MilestoneKind::ManagerFirstMatch,
            format!("manager:{manager_id}:firstMatch:{club}"),
            1,
        );
    }
    if won && wins == 1 {
        note(
            MilestoneKind::ManagerFirstWin,
            format!("manager:{manager_id}:firstWin:{club}"),
            1,
        );
    }
    for landmark in MANAGER_MATCH_LANDMARKS.iter().filter(|l| **l == matches) {
        note(
            MilestoneKind::ManagerMatchLandmark,
            format!("manager:{manager_id}:matches{landmark}:{club}"),
            *landmark,
        );
    }
    if won {
        for landmark in MANAGER_WIN_LANDMARKS.iter().filter(|l| **l == wins) {
            note(
                MilestoneKind::ManagerWinLandmark,
                format!("manager:{manager_id}:wins{landmark}:{club}"),
                *landmark,
            );
        }
    }
}
