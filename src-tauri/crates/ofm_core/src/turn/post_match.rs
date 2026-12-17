use crate::game::Game;
use crate::messages;
use domain::league::{
    CompactMatchEvent, CompactMatchReport, CompactTeamMatchStats, FixtureStatus, GoalEvent,
    MatchResult,
};
use domain::player::{
    PlayerIssue, PlayerIssueCategory, PlayerPromiseKind, Position as DomainPosition,
};
use domain::stats::{
    MatchCoverage, PlayerMatchStatsRecord, StatsState, TeamMatchStatsRecord, dismissal_total,
    is_dismissal,
};

/// The players a side had sent off, by the timeline and the engine's own total (which leaves a
/// second yellow out in the classic engine).
fn dismissals_of(report: &engine::MatchReport, side: engine::Side) -> u8 {
    let reported = match side {
        engine::Side::Home => report.home_stats.red_cards,
        engine::Side::Away => report.away_stats.red_cards,
    };
    let sent_off = report
        .events
        .iter()
        .filter(|event| {
            event.side == side
                && matches!(
                    event.event_type,
                    engine::EventType::RedCard | engine::EventType::SecondYellow
                )
        })
        .map(|event| event.player_id.as_deref());
    dismissal_total(reported, sent_off)
}

fn compact_team_stats(
    stats: &engine::TeamStats,
    possession_pct: u8,
    dismissals: u8,
) -> CompactTeamMatchStats {
    CompactTeamMatchStats {
        possession_pct,
        shots: stats.shots,
        shots_on_target: stats.shots_on_target,
        fouls: stats.fouls,
        corners: stats.corners,
        yellow_cards: stats.yellow_cards,
        red_cards: dismissals,
    }
}

fn compact_match_report(report: &engine::MatchReport, keep_ratings: bool) -> CompactMatchReport {
    let home_possession_pct = report.home_possession.round().clamp(0.0, 100.0) as u8;
    let away_possession_pct = (100.0 - report.home_possession).round().clamp(0.0, 100.0) as u8;

    let events = report
        .events
        .iter()
        .filter(|event| {
            matches!(
                event.event_type,
                engine::EventType::Goal
                    | engine::EventType::PenaltyGoal
                    | engine::EventType::PenaltyMiss
                    | engine::EventType::YellowCard
                    | engine::EventType::RedCard
                    | engine::EventType::SecondYellow
                    | engine::EventType::Injury
                    | engine::EventType::Substitution
            )
        })
        .map(|event| CompactMatchEvent {
            minute: event.minute,
            event_type: format!("{:?}", event.event_type),
            side: format!("{:?}", event.side),
            player_id: event.player_id.clone(),
            secondary_player_id: event.secondary_player_id.clone(),
            own_goal_by: match &event.detail {
                Some(engine::EventDetail::OwnGoal { by }) => Some(by.clone()),
                _ => None,
            },
        })
        .collect();

    CompactMatchReport {
        total_minutes: report.total_minutes,
        extra_time_played: Some(report.extra_time_played),
        home_stats: compact_team_stats(
            &report.home_stats,
            home_possession_pct,
            dismissals_of(report, engine::Side::Home),
        ),
        away_stats: compact_team_stats(
            &report.away_stats,
            away_possession_pct,
            dismissals_of(report, engine::Side::Away),
        ),
        events,
        player_ratings: if keep_ratings {
            report
                .player_stats
                .iter()
                .filter(|(_, stats)| crate::match_rating::is_rated(stats.rating))
                .map(|(id, stats)| (id.clone(), stats.rating))
                .collect()
        } else {
            Default::default()
        },
    }
}

/// Whether the user's club is one of the two sides.
fn involves_user_club(game: &Game, home_team_id: &str, away_team_id: &str) -> bool {
    game.manager
        .team_id
        .as_deref()
        .is_some_and(|club| club == home_team_id || club == away_team_id)
}

/// Whether the fixture exists and has not been finalised yet.
fn fixture_is_open(game: &Game, fixture_index: usize) -> bool {
    game.league
        .as_ref()
        .and_then(|league| league.fixtures.get(fixture_index))
        .is_some_and(|fixture| fixture.status != FixtureStatus::Completed)
}

/// The goals of a report as the scorers each side's result keeps.
pub(super) fn scorers_by_side(report: &engine::MatchReport) -> (Vec<GoalEvent>, Vec<GoalEvent>) {
    let side = |side: engine::Side| {
        report
            .goals
            .iter()
            .filter(|goal| goal.side == side)
            .map(|goal| GoalEvent {
                player_id: goal.scorer_id.clone(),
                minute: goal.minute,
            })
            .collect()
    };
    (side(engine::Side::Home), side(engine::Side::Away))
}

/// Apply a completed match report to the game state: update fixture, standings,
/// player stats, stamina, and generate messages. Public so Tauri can call it
/// after a live match finishes.
pub fn apply_match_report(
    game: &mut Game,
    fixture_index: usize,
    home_team_id: &str,
    away_team_id: &str,
    report: &engine::MatchReport,
) {
    apply_match_report_with_capture(
        game,
        fixture_index,
        home_team_id,
        away_team_id,
        report,
        &mut |_| {},
    );
}

pub fn apply_match_report_with_capture<F>(
    game: &mut Game,
    fixture_index: usize,
    home_team_id: &str,
    away_team_id: &str,
    report: &engine::MatchReport,
    on_capture: &mut F,
) where
    F: FnMut(StatsState),
{
    apply_match_report_measured(
        game,
        fixture_index,
        (home_team_id, away_team_id),
        report,
        MatchCoverage::CLASSIC,
        on_capture,
    );
}

/// [`apply_match_report_with_capture`] for a report whose engine is named: its `coverage` is what
/// the recorded team lines say was measured. The classic engine is the default of the two
/// functions above; the managed spatial engine, which has no tackle event, says so here.
pub fn apply_match_report_measured<F>(
    game: &mut Game,
    fixture_index: usize,
    (home_team_id, away_team_id): (&str, &str),
    report: &engine::MatchReport,
    coverage: MatchCoverage,
    on_capture: &mut F,
) where
    F: FnMut(StatsState),
{
    apply_match_report_in(
        game,
        fixture_index,
        (home_team_id, away_team_id),
        report,
        (None, coverage),
        on_capture,
    );
}

/// [`apply_match_report_with_capture`] for a matchday that has already found where each club's
/// players stand (`lookups`); `None` finds them by asking the world.
pub(super) fn apply_match_report_in<F>(
    game: &mut Game,
    fixture_index: usize,
    (home_team_id, away_team_id): (&str, &str),
    report: &engine::MatchReport,
    (lookups, coverage): (
        Option<&super::matchday_lookups::MatchdayLookups>,
        MatchCoverage,
    ),
    on_capture: &mut F,
) where
    F: FnMut(StatsState),
{
    // One fixture, one finalisation: a retry or a stale command must not apply its consequences
    // (statistics, wear, injuries, bans) a second time.
    if !fixture_is_open(game, fixture_index) {
        log::warn!(
            "[turn] fixture {fixture_index} is already finalised or missing: report ignored"
        );
        return;
    }

    let (home_scorers, away_scorers) = scorers_by_side(report);

    let users_match = involves_user_club(game, home_team_id, away_team_id);
    let result = MatchResult {
        home_goals: report.home_goals,
        away_goals: report.away_goals,
        home_scorers,
        away_scorers,
        report: Some(compact_match_report(report, users_match)),
        home_penalties: report.home_penalties,
        away_penalties: report.away_penalties,
    };
    let mut counts_for_standings = false;
    let mut generates_match_news = false;

    // Update fixture status, standings
    if let Some(league) = game.league.as_mut() {
        let fixture = &mut league.fixtures[fixture_index];
        fixture.status = FixtureStatus::Completed;
        counts_for_standings = fixture.counts_for_league_standings();
        generates_match_news = fixture.generates_match_report_news();

        if counts_for_standings {
            if let Some(entry) = league
                .standings
                .iter_mut()
                .find(|e| e.team_id == home_team_id)
            {
                entry.record_result(result.home_goals, result.away_goals);
            }
            if let Some(entry) = league
                .standings
                .iter_mut()
                .find(|e| e.team_id == away_team_id)
            {
                entry.record_result(result.away_goals, result.home_goals);
            }
        }

        fixture.result = Some(result);
        crate::competition_flow::after_result(league, fixture_index);
    }

    // Where the two clubs' players stand, found once for every step below. None of them moves a
    // player between clubs, so the positions hold from here to the end of the report.
    let club_of = |team_id: &str| match lookups {
        Some(lookups) => lookups.club(game, team_id).to_vec(),
        None => crate::match_day_eligibility::club_positions(&game.players, team_id),
    };
    let (home_club, away_club) = (club_of(home_team_id), club_of(away_team_id));
    let both_clubs = merged_ascending(&home_club, &away_club);

    on_capture(build_stats_state_capture(
        game,
        fixture_index,
        home_team_id,
        away_team_id,
        report,
        &both_clubs,
        coverage,
    ));

    let fixture_id = game
        .league
        .as_ref()
        .and_then(|league| league.fixtures.get(fixture_index))
        .map(|fixture| fixture.id.clone())
        .unwrap_or_default();
    resolve_post_match_promises(game, report, &both_clubs);
    apply_player_consequences(
        game,
        &fixture_id,
        PlayedMatch {
            home: (home_team_id, &home_club),
            away: (away_team_id, &away_club),
            both_clubs: &both_clubs,
            detailed: true,
        },
        report,
    );

    // Update morale based on result and individual performance
    update_post_match_morale(game, report, &both_clubs, home_team_id, away_team_id);

    // Update team form (last 5 results)
    if counts_for_standings {
        update_team_form(
            game,
            report,
            [(home_team_id, &home_club), (away_team_id, &away_club)],
        );
    }

    // Update board satisfaction based on match result
    if counts_for_standings
        && let Some(user_team_id) = &game.manager.team_id
        && (*user_team_id == home_team_id || *user_team_id == away_team_id)
    {
        let user_goals = if *user_team_id == home_team_id {
            report.home_goals
        } else {
            report.away_goals
        };
        let opp_goals = if *user_team_id == home_team_id {
            report.away_goals
        } else {
            report.home_goals
        };
        let sat_delta: i8 = if user_goals > opp_goals {
            2
        }
        // win: +2
        else if user_goals == opp_goals {
            -1
        }
        // draw: -1
        else {
            -3
        }; // loss: -3
        let new_sat = (game.manager.satisfaction as i16 + sat_delta as i16).clamp(0, 100) as u8;
        game.manager.satisfaction = new_sat;

        // Fan approval — fans react more emotionally
        let fan_delta: i8 = if user_goals > opp_goals {
            5
        }
        // win: +5
        else if user_goals == opp_goals {
            -2
        }
        // draw: -2
        else {
            -8
        }; // loss: -8
        // Extra bonus for big wins, extra penalty for heavy losses
        let goal_diff = (user_goals as i8) - (opp_goals as i8);
        let fan_bonus: i8 = if goal_diff >= 3 {
            3
        } else if goal_diff <= -3 {
            -3
        } else {
            0
        };
        let new_fan = (game.manager.fan_approval as i16 + fan_delta as i16 + fan_bonus as i16)
            .clamp(0, 100) as u8;
        game.manager.fan_approval = new_fan;
    }

    // Generate match result message for user's team
    if counts_for_standings
        && let Some(user_team_id) = &game.manager.team_id
        && (*user_team_id == home_team_id || *user_team_id == away_team_id)
    {
        let fixture = &game.league.as_ref().unwrap().fixtures[fixture_index];
        let res = fixture.result.as_ref().unwrap();
        let home_name = game
            .teams
            .iter()
            .find(|t| t.id == home_team_id)
            .map(|t| t.name.as_str())
            .unwrap_or("Home");
        let away_name = game
            .teams
            .iter()
            .find(|t| t.id == away_team_id)
            .map(|t| t.name.as_str())
            .unwrap_or("Away");

        let msg = messages::match_result_message(
            &fixture.id,
            home_name,
            away_name,
            res.home_goals,
            res.away_goals,
            home_team_id,
            away_team_id,
            user_team_id,
            fixture.matchday,
            &game.clock.current_date.to_rfc3339(),
        );
        game.messages.push(msg);
    }

    // Generate match report news article
    if generates_match_news {
        super::news::generate_match_news(game, fixture_index, home_team_id, away_team_id, report);
    }
}

/// The two clubs of a finalised match and where their players stand in `game.players`.
pub(super) struct PlayedMatch<'a> {
    pub home: (&'a str, &'a [usize]),
    pub away: (&'a str, &'a [usize]),
    /// Both clubs' positions, ascending and distinct.
    pub both_clubs: &'a [usize],
    /// Whether the report measured shots, passes, tackles and the like (a match engine did) or
    /// only goals, cards and ninety minutes (the dormant tier's lightweight report). Decides
    /// whether the minutes are detailed ones (`PlayerSeasonStats::detail_minutes_played`).
    pub detailed: bool,
}

/// What a finalised match does to the people who played it: the season's statistics, the
/// condition it cost, the injuries it caused and the bans it earned, in that order (a ban is read
/// off the statistics, and is first served in the next match).
///
/// The one stage every club fixture ends in, whichever simulator produced `report`: the match engine
/// the player watches, M12, the match engine playing an unwatched fixture, and the lightweight tier
/// of the dormant world. A match differs in how much detail its report holds, never in what a
/// yellow card, an injury or ninety minutes then mean.
pub(super) fn apply_player_consequences(
    game: &mut Game,
    fixture_id: &str,
    played: PlayedMatch<'_>,
    report: &engine::MatchReport,
) {
    let (home_team_id, home_club) = played.home;
    let (away_team_id, away_club) = played.away;
    apply_player_stats(
        game,
        report,
        (home_team_id, away_team_id),
        played.both_clubs,
        played.detailed,
    );
    deplete_match_stamina(game, home_club, home_team_id, report);
    deplete_match_stamina(game, away_club, away_team_id, report);
    // The engine's injury events become real injuries, and the user's physio reports theirs.
    super::match_injuries::apply_match_injuries(game, fixture_id, report);
    crate::suspension::settle(game, played.both_clubs, report);
    // Last, and read-only: what the followed club's people did is remembered once per fixture.
    crate::dynamics::record::record_match(
        game,
        fixture_id,
        (home_team_id, home_club),
        (away_team_id, away_club),
        report,
    );
    crate::career_memory::observe_match(game, fixture_id, report);
}

/// Two ascending position lists as one ascending list, each position once.
pub(super) fn merged_ascending(first: &[usize], second: &[usize]) -> Vec<usize> {
    let mut merged = [first, second].concat();
    merged.sort_unstable();
    merged.dedup();
    merged
}

fn build_stats_state_capture(
    game: &Game,
    fixture_index: usize,
    home_team_id: &str,
    away_team_id: &str,
    report: &engine::MatchReport,
    both_clubs: &[usize],
    coverage: MatchCoverage,
) -> StatsState {
    let Some(league) = game.league.as_ref() else {
        return StatsState::default();
    };
    let Some(fixture) = league.fixtures.get(fixture_index) else {
        return StatsState::default();
    };

    let home_possession_pct = report.home_possession.round().clamp(0.0, 100.0) as u8;
    let away_possession_pct = (100.0 - report.home_possession).round().clamp(0.0, 100.0) as u8;
    // Only the two clubs' players can be a record's player, so only they are looked up.
    let team_by_player_id: std::collections::HashMap<&str, &str> = both_clubs
        .iter()
        .map(|&position| &game.players[position])
        .filter_map(|player| {
            player
                .team_id
                .as_deref()
                .map(|team_id| (player.id.as_str(), team_id))
        })
        .collect();

    // The fixture names its competition; a friendly names none, and one written before fixtures
    // carried the name belongs to the competition it is being played in.
    let competition_id = if fixture.competition_id.is_empty() && fixture.is_competitive() {
        league.id.clone()
    } else {
        fixture.competition_id.clone()
    };

    let player_matches = report
        .player_stats
        .iter()
        .filter_map(|(player_id, stats)| {
            let team_id = *team_by_player_id.get(player_id.as_str())?;
            if team_id != home_team_id && team_id != away_team_id {
                return None;
            }

            let opponent_team_id = if team_id == home_team_id {
                away_team_id
            } else {
                home_team_id
            };

            Some(PlayerMatchStatsRecord {
                fixture_id: fixture.id.clone(),
                season: league.season,
                matchday: fixture.matchday,
                date: fixture.date.clone(),
                competition: fixture.competition.clone(),
                competition_id: competition_id.clone(),
                player_id: player_id.clone(),
                team_id: team_id.to_string(),
                opponent_team_id: opponent_team_id.to_string(),
                home_team_id: home_team_id.to_string(),
                away_team_id: away_team_id.to_string(),
                home_goals: report.home_goals,
                away_goals: report.away_goals,
                minutes_played: stats.minutes_played,
                goals: stats.goals,
                assists: stats.assists,
                shots: stats.shots,
                shots_on_target: stats.shots_on_target,
                passes_completed: stats.passes_completed,
                passes_attempted: stats.passes_attempted,
                tackles_won: stats.tackles_won,
                interceptions: stats.interceptions,
                fouls_committed: stats.fouls_committed,
                yellow_cards: stats.yellow_cards,
                red_cards: u8::from(is_dismissal(stats.yellow_cards, stats.red_cards)),
                rating: stats.rating,
            })
        })
        .collect();

    let team_matches = vec![
        TeamMatchStatsRecord {
            coverage,
            fixture_id: fixture.id.clone(),
            season: league.season,
            matchday: fixture.matchday,
            date: fixture.date.clone(),
            competition: fixture.competition.clone(),
            competition_id: competition_id.clone(),
            team_id: home_team_id.to_string(),
            opponent_team_id: away_team_id.to_string(),
            home_team_id: home_team_id.to_string(),
            away_team_id: away_team_id.to_string(),
            goals_for: report.home_goals,
            goals_against: report.away_goals,
            possession_pct: home_possession_pct,
            shots: report.home_stats.shots,
            shots_on_target: report.home_stats.shots_on_target,
            passes_completed: report.home_stats.passes_completed,
            passes_attempted: report.home_stats.passes_completed
                + report.home_stats.passes_intercepted,
            tackles_won: report.home_stats.tackles,
            interceptions: report.home_stats.interceptions,
            fouls_committed: report.home_stats.fouls,
            yellow_cards: report.home_stats.yellow_cards,
            red_cards: dismissals_of(report, engine::Side::Home),
        },
        TeamMatchStatsRecord {
            coverage,
            fixture_id: fixture.id.clone(),
            season: league.season,
            matchday: fixture.matchday,
            date: fixture.date.clone(),
            competition: fixture.competition.clone(),
            competition_id,
            team_id: away_team_id.to_string(),
            opponent_team_id: home_team_id.to_string(),
            home_team_id: home_team_id.to_string(),
            away_team_id: away_team_id.to_string(),
            goals_for: report.away_goals,
            goals_against: report.home_goals,
            possession_pct: away_possession_pct,
            shots: report.away_stats.shots,
            shots_on_target: report.away_stats.shots_on_target,
            passes_completed: report.away_stats.passes_completed,
            passes_attempted: report.away_stats.passes_completed
                + report.away_stats.passes_intercepted,
            tackles_won: report.away_stats.tackles,
            interceptions: report.away_stats.interceptions,
            fouls_committed: report.away_stats.fouls,
            yellow_cards: report.away_stats.yellow_cards,
            red_cards: dismissals_of(report, engine::Side::Away),
        },
    ];

    StatsState::with_lines(player_matches, team_matches)
}

// ---------------------------------------------------------------------------
// Post-match: feed engine report stats back into domain Player models
// ---------------------------------------------------------------------------

/// Positions in `game.players` of everyone the report has stats for: found among the two clubs,
/// and by a scan of the world only when the report names someone who has since left both.
fn report_players(game: &Game, report: &engine::MatchReport, both_clubs: &[usize]) -> Vec<usize> {
    let among_clubs: Vec<usize> = both_clubs
        .iter()
        .copied()
        .filter(|&position| report.player_stats.contains_key(&game.players[position].id))
        .collect();
    if among_clubs.len() == report.player_stats.len() {
        return among_clubs;
    }
    (0..game.players.len())
        .filter(|&position| report.player_stats.contains_key(&game.players[position].id))
        .collect()
}

fn apply_player_stats(
    game: &mut Game,
    report: &engine::MatchReport,
    (home_team_id, away_team_id): (&str, &str),
    both_clubs: &[usize],
    detailed: bool,
) {
    for position in report_players(game, report, both_clubs) {
        let player = &mut game.players[position];
        if let Some(ps) = report.player_stats.get(&player.id) {
            player.stats.appearances += 1;
            player.stats.goals += ps.goals as u32;
            player.stats.assists += ps.assists as u32;
            player.stats.yellow_cards += ps.yellow_cards as u32;
            player.stats.red_cards += u32::from(is_dismissal(ps.yellow_cards, ps.red_cards));
            player.stats.minutes_played += ps.minutes_played as u32;
            if detailed {
                player.stats.detail_minutes_played += ps.minutes_played as u32;
            }
            player.stats.shots += ps.shots as u32;
            player.stats.shots_on_target += ps.shots_on_target as u32;
            player.stats.passes_completed += ps.passes_completed as u32;
            player.stats.passes_attempted += ps.passes_attempted as u32;
            player.stats.tackles_won += ps.tackles_won as u32;
            player.stats.interceptions += ps.interceptions as u32;
            player.stats.fouls_committed += ps.fouls_committed as u32;

            crate::match_rating::record_rating(&mut player.stats, ps.rating);

            // Clean sheet for goalkeepers
            if matches!(player.position, DomainPosition::Goalkeeper) {
                let tid = player.team_id.as_deref().unwrap_or("");
                let conceded_zero = if tid == home_team_id {
                    report.away_goals == 0
                } else if tid == away_team_id {
                    report.home_goals == 0
                } else {
                    false
                };
                if conceded_zero {
                    player.stats.clean_sheets += 1;
                }
            }
        }
    }
}

fn resolve_post_match_promises(
    game: &mut Game,
    report: &engine::MatchReport,
    both_clubs: &[usize],
) {
    for &position in both_clubs {
        let player = &mut game.players[position];
        let Some(promise) = player.morale_core.pending_promise.clone() else {
            continue;
        };

        let played = report.player_stats.contains_key(&player.id);

        match promise.kind {
            PlayerPromiseKind::PlayingTime => {
                if played {
                    player.morale_core.pending_promise = None;
                    player.morale_core.manager_trust =
                        (i16::from(player.morale_core.manager_trust) + 3).clamp(0, 100) as u8;

                    if player
                        .morale_core
                        .unresolved_issue
                        .as_ref()
                        .is_some_and(|issue| issue.category == PlayerIssueCategory::PlayingTime)
                    {
                        player.morale_core.unresolved_issue = None;
                    }
                } else if promise.matches_remaining <= 1 {
                    player.morale_core.pending_promise = None;
                    player.morale_core.manager_trust =
                        (i16::from(player.morale_core.manager_trust) - 12).clamp(0, 100) as u8;
                    player.morale_core.unresolved_issue = Some(PlayerIssue {
                        category: PlayerIssueCategory::PlayingTime,
                        severity: 75,
                    });
                } else {
                    player.morale_core.pending_promise = Some(domain::player::PlayerPromise {
                        kind: PlayerPromiseKind::PlayingTime,
                        matches_remaining: promise.matches_remaining - 1,
                    });
                }
            }
        }
    }
}

fn capped_positive_recovery(delta: i16, player: &domain::player::Player) -> i16 {
    let Some(issue) = player.morale_core.unresolved_issue.as_ref() else {
        return delta;
    };

    if delta <= 0 {
        return delta;
    }

    if issue.severity >= 75 {
        return 0;
    }

    if issue.severity >= 50 {
        return ((delta + 1) / 2).max(1);
    }

    delta
}

/// Update player morale based on match result and individual performance.
fn update_post_match_morale(
    game: &mut Game,
    report: &engine::MatchReport,
    both_clubs: &[usize],
    home_team_id: &str,
    away_team_id: &str,
) {
    use rand::RngExt;
    let mut rng = game.rng_today(&format!("post-match/morale/{home_team_id}/{away_team_id}"));

    let home_won = report.home_goals > report.away_goals;
    let away_won = report.away_goals > report.home_goals;
    let is_draw = report.home_goals == report.away_goals;

    for &position in both_clubs {
        let player = &mut game.players[position];
        let is_home = player.team_id.as_deref() == Some(home_team_id);
        let base_morale = player.morale as i16;

        // Team result effect — scale loss impact by goal difference
        let goal_diff = (report.home_goals as i16 - report.away_goals as i16).abs();
        let result_delta: i16 = if (is_home && home_won) || (!is_home && away_won) {
            rng.random_range(3..=8) // Win boost
        } else if is_draw {
            rng.random_range(-2..=3) // Draw: mild
        } else {
            // Base loss: -5 to -2, plus extra -3 per goal margin beyond 1
            let base_loss = rng.random_range(-5..=-2);
            let margin_penalty = (goal_diff - 1).max(0) * -3;
            base_loss + margin_penalty // e.g. 3-0 loss → -5..-2 + -6 = -11..-8
        };

        // Individual performance effect
        let mut individual_delta: i16 = 0;
        if let Some(ps) = report.player_stats.get(&player.id) {
            // Goals scored boost morale
            individual_delta += ps.goals as i16 * 3;
            // Assists boost morale
            individual_delta += ps.assists as i16 * 2;
            // Red card tanks morale
            // A second yellow is a sending-off too, however the engine counted it.
            if is_dismissal(ps.yellow_cards, ps.red_cards) {
                individual_delta -= 8;
            }
            // Unavailable ratings contribute no morale modifier.
            if crate::match_rating::is_rated(ps.rating) {
                if ps.rating < 5.5 {
                    individual_delta -= 3;
                } else if ps.rating > 7.5 {
                    individual_delta += 2;
                }
            }
        }

        let total_delta = capped_positive_recovery(result_delta + individual_delta, player);
        let new_morale = (base_morale + total_delta).clamp(10, 100) as u8;
        player.morale = new_morale;
    }
}

/// Update team form vectors after a match result. Keeps last 5 results.
/// Also applies streak-based morale bonus/penalty to all players on teams with streaks.
fn update_team_form(
    game: &mut Game,
    report: &engine::MatchReport,
    clubs: [(&str, &Vec<usize>); 2],
) {
    let [(home_team_id, _), (away_team_id, _)] = clubs;
    use rand::RngExt;
    let mut rng = game.rng_today(&format!("post-match/form/{home_team_id}/{away_team_id}"));

    let home_result = if report.home_goals > report.away_goals {
        "W"
    } else if report.home_goals < report.away_goals {
        "L"
    } else {
        "D"
    };
    let away_result = if report.away_goals > report.home_goals {
        "W"
    } else if report.away_goals < report.home_goals {
        "L"
    } else {
        "D"
    };

    // Update form for both teams
    for (team_id_str, result) in [(home_team_id, home_result), (away_team_id, away_result)] {
        if let Some(team) = game.teams.iter_mut().find(|t| t.id == team_id_str) {
            team.form.push(result.to_string());
            if team.form.len() > 5 {
                team.form.remove(0);
            }
        }
    }

    // Apply streak-based morale bonus/penalty
    for (team_id_str, club) in clubs {
        let form = game
            .teams
            .iter()
            .find(|t| t.id == team_id_str)
            .map(|t| t.form.clone())
            .unwrap_or_default();

        if form.len() >= 3 {
            let last3: Vec<&str> = form.iter().rev().take(3).map(|s| s.as_str()).collect();
            let streak_delta: i16 = if last3.iter().all(|r| *r == "W") {
                rng.random_range(2..=5) // 3+ win streak: small global morale boost
            } else if last3.iter().all(|r| *r == "L") {
                rng.random_range(-10..=-5) // 3+ loss streak: significant morale drop
            } else {
                0
            };

            if streak_delta != 0 {
                for &position in club {
                    let player = &mut game.players[position];
                    let base = player.morale as i16;
                    let adjusted_delta = capped_positive_recovery(streak_delta, player);
                    player.morale = (base + adjusted_delta).clamp(10, 100) as u8;
                }
            }
        }
    }
}

fn deplete_match_stamina(
    game: &mut Game,
    club: &[usize],
    team_id: &str,
    report: &engine::MatchReport,
) {
    let mut rng = game.rng_today(&format!("post-match/wear/{team_id}"));
    for &position in club {
        let player = &mut game.players[position];
        let stats = report.player_stats.get(&player.id);
        let minutes = stats.map(|ps| ps.minutes_played).unwrap_or(0);
        let load = stats.and_then(|ps| ps.physical_load);
        // The one place a match charges condition. Shared with national-team friendlies so call-ups
        // wear players identically to club fixtures; a match engine that measured the load decides
        // whether this match was harder or easier than a neutral one.
        crate::player_wear::apply_match_wear_with_load(player, minutes, load, &mut rng);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{clock::GameClock, test_support::uniform_attributes};
    use chrono::{TimeZone, Utc};
    use domain::{
        league::{Fixture, FixtureCompetition, League, StandingEntry},
        manager::Manager,
        player::Player,
        team::Team,
    };
    use engine::{MatchReport, PlayerMatchStats, TeamStats};
    use std::collections::HashMap;

    fn match_game() -> Game {
        let clock = GameClock::new(Utc.with_ymd_and_hms(2025, 6, 15, 12, 0, 0).unwrap());
        let mut manager = Manager::new(
            "manager".into(),
            "Test".into(),
            "Manager".into(),
            "1980-01-01".into(),
            "ENG".into(),
        );
        manager.hire("home".into());
        let mut teams = Vec::new();
        let mut players = Vec::new();
        for id in ["home", "away"] {
            let mut team = Team::new(
                id.into(),
                format!("{id} FC"),
                id.into(),
                "ENG".into(),
                "London".into(),
                "Ground".into(),
                20_000,
            );
            team.finance = 10_000_000;
            teams.push(team);
            for index in 0..14 {
                let position = match index {
                    0 => DomainPosition::Goalkeeper,
                    1..=4 => DomainPosition::Defender,
                    5..=8 => DomainPosition::Midfielder,
                    9..=10 => DomainPosition::Forward,
                    _ => DomainPosition::Midfielder,
                };
                let mut player = Player::new(
                    format!("{id}-{index}"),
                    "Player".into(),
                    format!("{id} Player {index}"),
                    "1995-01-01".into(),
                    "ENG".into(),
                    position,
                    uniform_attributes(65),
                );
                player.team_id = Some(id.into());
                player.morale = 60;
                player.condition = 100;
                player.stage_contract_end(Some("2028-06-30".into()));
                players.push(player);
            }
        }
        let mut game = Game::new(clock, manager, teams, players, vec![], vec![]);
        game.seed = 123;
        // Exclude unrelated random news morale; the match morale stream stays fixed.
        game.emitted_events.insert("media_2025-06-15".to_string());
        game.league = Some(League {
            id: "league".into(),
            name: "League".into(),
            season: 2025,
            fixtures: vec![Fixture {
                id: "fixture".into(),
                competition_id: "league".into(),
                matchday: 1,
                date: "2025-06-15".into(),
                home_team_id: "home".into(),
                away_team_id: "away".into(),
                competition: FixtureCompetition::League,
                ..Default::default()
            }],
            standings: vec![
                StandingEntry::new("home".into()),
                StandingEntry::new("away".into()),
            ],
            ..Default::default()
        });
        game
    }

    fn settle_morale(game: &mut Game, report: &MatchReport) {
        let home = crate::match_day_eligibility::club_positions(&game.players, "home");
        let away = crate::match_day_eligibility::club_positions(&game.players, "away");
        update_post_match_morale(
            game,
            report,
            &merged_ascending(&home, &away),
            "home",
            "away",
        );
    }

    fn report(player_stats: HashMap<String, PlayerMatchStats>) -> MatchReport {
        MatchReport {
            home_goals: 1,
            away_goals: 1,
            home_stats: TeamStats::default(),
            away_stats: TeamStats::default(),
            events: vec![],
            goals: vec![],
            player_stats,
            home_possession: 50.0,
            total_minutes: 90,
            home_penalties: None,
            away_penalties: None,
            extra_time_played: false,
        }
    }

    fn morales(game: &Game) -> Vec<(String, u8)> {
        game.players
            .iter()
            .map(|player| (player.id.clone(), player.morale))
            .collect()
    }

    fn stored_ratings(game: &Game) -> std::collections::BTreeMap<String, f32> {
        game.league.as_ref().unwrap().fixtures[0]
            .result
            .as_ref()
            .unwrap()
            .report
            .as_ref()
            .unwrap()
            .player_ratings
            .clone()
    }

    /// Given a finished match of the user's club in which two players were rated and one was not,
    /// When the report is applied, Then the stored match report keeps the two marks (so the
    /// post-match page can show them after a reload) and not the unrated player.
    #[test]
    fn the_users_match_keeps_its_marks_in_the_stored_report() {
        let mut game = match_game();
        let stats = HashMap::from([
            (
                "home-0".to_string(),
                PlayerMatchStats {
                    rating: 7.4,
                    ..Default::default()
                },
            ),
            (
                "away-0".to_string(),
                PlayerMatchStats {
                    rating: 5.2,
                    ..Default::default()
                },
            ),
            (
                "home-1".to_string(),
                PlayerMatchStats {
                    rating: 0.0,
                    ..Default::default()
                },
            ),
        ]);
        apply_match_report(&mut game, 0, "home", "away", &report(stats));
        let kept = stored_ratings(&game);
        assert_eq!(kept.len(), 2, "{kept:?}");
        assert_eq!(kept["home-0"], 7.4);
        assert_eq!(kept["away-0"], 5.2);
    }

    /// Given the user's club playing away
    /// When the report is applied
    /// Then its marks are kept too: the user's match is either side of the fixture.
    #[test]
    fn the_users_away_match_keeps_its_marks_too() {
        let mut game = match_game();
        game.manager.team_id = Some("away".into());
        let stats = HashMap::from([(
            "away-0".to_string(),
            PlayerMatchStats {
                rating: 6.9,
                ..Default::default()
            },
        )]);
        apply_match_report(&mut game, 0, "home", "away", &report(stats));
        assert_eq!(stored_ratings(&game).get("away-0"), Some(&6.9));
    }

    /// Given a match between two other clubs, When the report is applied, Then no marks are stored
    /// with it: a save would otherwise carry 22 numbers for every fixture of the world.
    #[test]
    fn another_clubs_match_stores_no_marks() {
        let mut game = match_game();
        game.manager.team_id = Some("elsewhere".into());
        let stats = HashMap::from([(
            "home-0".to_string(),
            PlayerMatchStats {
                rating: 7.4,
                ..Default::default()
            },
        )]);
        apply_match_report(&mut game, 0, "home", "away", &report(stats));
        assert!(stored_ratings(&game).is_empty());
    }

    /// Given a real match day for user and AI squads, when process_day runs,
    /// then every captured player carries an engine rating on the 1-10 scale.
    #[test]
    fn a_real_match_day_rates_both_squads() {
        let mut game = match_game();
        let mut captures = StatsState::default();
        crate::turn::process_day_with_capture(&mut game, &mut |stats| captures.append(stats));
        assert!(captures.player_matches.len() >= 22);
        let rated: Vec<_> = captures
            .player_matches
            .iter()
            .filter(|stats| stats.rating > 0.0)
            .collect();
        assert!(rated.len() >= 22, "only {} players were rated", rated.len());
        assert!(
            rated
                .iter()
                .all(|stats| (1.0..=10.0).contains(&stats.rating))
        );
    }

    /// Given a saved average over two rated matches and a career row, when a rated match is
    /// played, then the average folds in the new rating and the career row survives unchanged.
    #[test]
    fn a_rated_match_extends_the_existing_average_and_keeps_the_career() {
        let mut game = match_game();
        let player = &mut game.players[0];
        player.stats.appearances = 2;
        player.stats.rated_appearances = 2;
        player.stats.avg_rating = 9.0;
        player.career.push(domain::player::CareerEntry {
            season: 2024,
            team_id: "former".into(),
            team_name: "Former FC".into(),
            appearances: 20,
            goals: 3,
            assists: 4,
            synthetic: false,
        });
        let mut game: Game = serde_json::from_str(&serde_json::to_string(&game).unwrap()).unwrap();
        let career = serde_json::to_value(&game.players[0].career).unwrap();
        crate::turn::process_day(&mut game);
        let stats = &game.players[0].stats;
        assert_eq!(stats.appearances, 3);
        assert_eq!(stats.rated_appearances, 3);
        let played_rating = stats.avg_rating * 3.0 - 18.0;
        assert!((1.0..=10.0).contains(&played_rating), "{played_rating}");
        assert_eq!(
            serde_json::to_value(&game.players[0].career).unwrap(),
            career
        );
    }

    /// Given a competitive fixture of the league being played, one that names its own
    /// competition, and a friendly
    /// When their lines are captured
    /// Then they name that competition, the fixture's own, and none.
    #[test]
    fn a_captured_line_names_the_competition_it_was_played_in() {
        let mut game = match_game();
        let captured_as = |game: &Game| {
            let home = crate::match_day_eligibility::club_positions(&game.players, "home");
            let away = crate::match_day_eligibility::club_positions(&game.players, "away");
            let stats = HashMap::from([("home-0".to_string(), PlayerMatchStats::default())]);
            let captured = build_stats_state_capture(
                game,
                0,
                "home",
                "away",
                &report(stats),
                &merged_ascending(&home, &away),
                MatchCoverage::CLASSIC,
            );
            (
                captured.team_matches[0].competition_id.clone(),
                captured.player_matches[0].competition_id.clone(),
            )
        };
        let fixture = |game: &mut Game, id: &str, kind: FixtureCompetition| {
            let fixture = &mut game.league.as_mut().unwrap().fixtures[0];
            fixture.competition_id = id.into();
            fixture.competition = kind;
        };

        fixture(&mut game, "", FixtureCompetition::League);
        assert_eq!(captured_as(&game), ("league".into(), "league".into()));
        fixture(&mut game, "cup-x", FixtureCompetition::Cup);
        assert_eq!(captured_as(&game), ("cup-x".into(), "cup-x".into()));
        fixture(&mut game, "", FixtureCompetition::Friendly);
        assert_eq!(captured_as(&game), (String::new(), String::new()));
    }

    /// Given a report naming a player who has left both clubs since kick-off, When the report is
    /// applied, Then he still gets his appearance, as when the whole world was searched.
    #[test]
    fn a_player_who_left_both_clubs_still_gets_his_appearance() {
        let mut game = match_game();
        game.players[0].team_id = Some("elsewhere".into());
        let stats = HashMap::from([
            ("home-0".to_string(), PlayerMatchStats::default()),
            ("home-1".to_string(), PlayerMatchStats::default()),
        ]);

        apply_match_report(&mut game, 0, "home", "away", &report(stats));

        assert_eq!(game.players[0].stats.appearances, 1);
        assert_eq!(game.players[1].stats.appearances, 1);
        assert_eq!(game.players[2].stats.appearances, 0);
    }

    /// Given a report naming a player who has left both clubs since kick-off, When the stats
    /// records are captured, Then he has none: only the two clubs' players are credited, where a
    /// whole-world lookup would have credited him to his new club.
    #[test]
    fn a_player_who_left_both_clubs_has_no_stats_record() {
        let mut game = match_game();
        game.players[0].team_id = Some("elsewhere".into());
        let stats = HashMap::from([
            ("home-0".to_string(), PlayerMatchStats::default()),
            ("home-1".to_string(), PlayerMatchStats::default()),
        ]);
        let home = crate::match_day_eligibility::club_positions(&game.players, "home");
        let away = crate::match_day_eligibility::club_positions(&game.players, "away");

        let captured = build_stats_state_capture(
            &game,
            0,
            "home",
            "away",
            &report(stats),
            &merged_ascending(&home, &away),
            MatchCoverage::CLASSIC,
        );

        let credited: Vec<&str> = captured
            .player_matches
            .iter()
            .map(|record| record.player_id.as_str())
            .collect();
        assert_eq!(credited, vec!["home-1"]);
    }

    /// Given two ascending lists that share a position, When merged, Then the result is
    /// ascending with each position once.
    #[test]
    fn merging_two_clubs_positions_keeps_them_ascending_and_distinct() {
        assert_eq!(
            merged_ascending(&[1, 4, 6], &[2, 4, 9]),
            vec![1, 2, 4, 6, 9]
        );
    }

    /// Given an unrated substitute with goals, assists and a red card, when morale is applied,
    /// then those contributions survive and only the unavailable rating is ignored.
    #[test]
    fn an_unrated_substitute_keeps_goal_assist_and_card_morale_effects() {
        let game = match_game();
        let mut unrated = game.clone();
        let mut neutral = game;
        let mut match_report = report(HashMap::from([(
            "home-12".into(),
            PlayerMatchStats {
                minutes_played: 45,
                goals: 2,
                assists: 1,
                red_cards: 1,
                ..Default::default()
            },
        )]));
        settle_morale(&mut unrated, &match_report);
        match_report.player_stats.get_mut("home-12").unwrap().rating = 6.8;
        settle_morale(&mut neutral, &match_report);
        assert_eq!(morales(&unrated), morales(&neutral));
    }

    /// Given a finished match of the manager's club
    /// When the report is applied
    /// Then each player who played has one more appearance for the club on record.
    #[test]
    fn a_finalised_match_is_counted_towards_familiarity() {
        let mut game = match_game();
        let stats = HashMap::from([(
            "home-0".to_string(),
            PlayerMatchStats {
                minutes_played: 90,
                ..Default::default()
            },
        )]);

        apply_match_report(&mut game, 0, "home", "away", &report(stats));

        let played = |id: &str| {
            let player = game.players.iter().find(|p| p.id == id).unwrap();
            crate::dynamics::familiarity::appearances_for(player, "home")
        };
        assert_eq!((played("home-0"), played("home-1")), (1, 0));
    }

    /// How much more the same match costs `home-12`'s morale with these cards than with none.
    fn morale_cost_of_cards(yellow_cards: u8, red_cards: u8) -> i16 {
        let game = match_game();
        let morale_with = |yellow_cards, red_cards| {
            let mut played = game.clone();
            let stats = PlayerMatchStats {
                minutes_played: 90,
                yellow_cards,
                red_cards,
                ..Default::default()
            };
            settle_morale(
                &mut played,
                &report(HashMap::from([("home-12".into(), stats)])),
            );
            i16::from(
                played
                    .players
                    .iter()
                    .find(|player| player.id == "home-12")
                    .unwrap()
                    .morale,
            )
        };
        morale_with(0, 0) - morale_with(yellow_cards, red_cards)
    }

    /// Given a player booked twice, whom the classic engine reports with no red card, when morale is
    /// applied, then he loses what any dismissed player loses.
    #[test]
    fn a_second_yellow_costs_the_morale_a_sending_off_does() {
        assert_eq!(morale_cost_of_cards(2, 0), 8);
    }

    /// Given a player booked once, when morale is applied, then the booking costs him nothing.
    #[test]
    fn a_single_booking_costs_no_morale() {
        assert_eq!(morale_cost_of_cards(1, 0), 0);
    }

    /// Given an empty report, when morale is applied, then missing entries are equivalent to unrated entries.
    #[test]
    fn an_empty_report_has_no_unrated_performance_penalty() {
        let game = match_game();
        let mut empty = game.clone();
        let mut unrated = game;
        settle_morale(&mut empty, &report(HashMap::new()));
        let entries = unrated
            .players
            .iter()
            .map(|player| (player.id.clone(), PlayerMatchStats::default()))
            .collect();
        settle_morale(&mut unrated, &report(entries));
        assert_eq!(morales(&empty), morales(&unrated));
    }
    /// Given an available poor or good rating, when morale is applied, then its established modifier survives.
    #[test]
    fn rated_reports_keep_the_existing_poor_and_good_morale_modifiers() {
        let game = match_game();
        let mut neutral = game.clone();
        let mut match_report = report(HashMap::from([
            (
                "home-0".into(),
                PlayerMatchStats {
                    rating: 6.8,
                    ..Default::default()
                },
            ),
            (
                "away-0".into(),
                PlayerMatchStats {
                    rating: 6.8,
                    ..Default::default()
                },
            ),
        ]));
        settle_morale(&mut neutral, &match_report);
        for (rating, delta) in [(5.4, -3), (7.6, 2)] {
            let mut rated = game.clone();
            for stats in match_report.player_stats.values_mut() {
                stats.rating = rating;
            }
            settle_morale(&mut rated, &match_report);
            for id in ["home-0", "away-0"] {
                let actual = rated.players.iter().find(|player| player.id == id).unwrap();
                let baseline = neutral
                    .players
                    .iter()
                    .find(|player| player.id == id)
                    .unwrap();
                assert_eq!(i16::from(actual.morale) - i16::from(baseline.morale), delta);
            }
        }
    }

    fn sending_off(minute: u8, event_type: engine::EventType, player: &str) -> engine::MatchEvent {
        engine::MatchEvent::new(
            minute,
            event_type,
            engine::Side::Home,
            engine::Zone::Midfield,
        )
        .with_player(player)
    }

    /// One more match of the two clubs: the fixture is made due again, so each call is a new
    /// matchday for the finalisation (which refuses a fixture it has already finalised).
    fn play(game: &mut Game, report: &MatchReport) {
        if let Some(league) = game.league.as_mut() {
            league.fixtures[0].status = FixtureStatus::Scheduled;
        }
        apply_match_report(game, 0, "home", "away", report);
    }

    fn with_yellow(player: &str, yellows: u8) -> HashMap<String, PlayerMatchStats> {
        let stats = PlayerMatchStats {
            minutes_played: 90,
            yellow_cards: yellows,
            ..PlayerMatchStats::default()
        };
        HashMap::from([(player.to_string(), stats)])
    }

    fn banned(game: &Game, id: &str) -> u8 {
        game.players
            .iter()
            .find(|p| p.id == id)
            .unwrap()
            .suspended_matches
    }

    /// Given a player on four yellow cards this season,
    /// When he is booked in a match, then the fifth costs him the next match;
    /// a player on two who is booked, and one booked twice on four-to-six, pay nothing / one.
    #[test]
    fn the_fifth_yellow_card_of_a_season_costs_one_match() {
        let mut game = match_game();
        for (id, held) in [("home-3", 4), ("home-4", 2), ("home-5", 9)] {
            game.players
                .iter_mut()
                .find(|p| p.id == id)
                .unwrap()
                .stats
                .yellow_cards = held;
        }
        let mut booked = report(with_yellow("home-3", 1));
        booked.player_stats.extend(with_yellow("home-4", 1));
        booked.player_stats.extend(with_yellow("home-5", 1));
        play(&mut game, &booked);
        assert_eq!(banned(&game, "home-3"), 1, "his fifth yellow");
        assert_eq!(banned(&game, "home-4"), 0, "his third yellow");
        assert_eq!(banned(&game, "home-5"), 1, "his tenth yellow");
    }

    /// Given a player who has served the ban for his fifth yellow card,
    /// When he is booked again, then the sixth to ninth cost nothing: the count is of the season,
    /// and only each fifth card is a ban.
    #[test]
    fn a_yellow_card_between_the_thresholds_costs_nothing() {
        let mut game = match_game();
        game.players
            .iter_mut()
            .find(|p| p.id == "home-3")
            .unwrap()
            .stats
            .yellow_cards = 5;
        play(&mut game, &report(with_yellow("home-3", 1)));
        assert_eq!(banned(&game, "home-3"), 0);
    }

    /// Given a finalised fixture,
    /// When the same report is applied to it again (a retry, a stale command),
    /// Then nothing is applied twice: appearances, the table and the bans are those of one match.
    #[test]
    fn a_fixture_is_finalised_once() {
        let mut game = match_game();
        let mut dismissal = report(with_yellow("home-3", 2));
        dismissal.home_goals = 2;
        dismissal.away_goals = 0;
        dismissal.events = vec![sending_off(34, engine::EventType::RedCard, "home-3")];
        apply_match_report(&mut game, 0, "home", "away", &dismissal);
        apply_match_report(&mut game, 0, "home", "away", &dismissal);
        let home = game.players.iter().find(|p| p.id == "home-3").unwrap();
        assert_eq!(home.stats.appearances, 1);
        assert_eq!(home.stats.yellow_cards, 2);
        assert_eq!(home.suspended_matches, 3, "not served by its own replay");
        let table = &game.league.as_ref().unwrap().standings;
        assert_eq!(
            table.iter().map(|e| e.played).collect::<Vec<_>>(),
            vec![1, 1]
        );
    }

    /// Given a match the full engine reported (shots, passes and tackles are measured),
    /// When it is finalised, Then the minutes count as detailed: a per-90 rate over them is real.
    #[test]
    fn a_full_engine_match_records_detail_minutes() {
        let mut game = match_game();
        apply_match_report(
            &mut game,
            0,
            "home",
            "away",
            &report(with_yellow("home-3", 0)),
        );
        let player = game.players.iter().find(|p| p.id == "home-3").unwrap();
        assert_eq!(player.stats.minutes_played, 90);
        assert_eq!(player.stats.detail_minutes_played, 90);
    }

    /// Given a straight red card in a club match,
    /// When the match is finalised and the club then plays three more matches,
    /// Then the player is suspended for exactly three of them: unavailable for selection for each,
    /// available again for the fourth. A player with no card in the report is never suspended.
    #[test]
    fn a_straight_red_card_costs_three_matches() {
        let mut game = match_game();
        let mut dismissal = report(HashMap::new());
        dismissal.events = vec![sending_off(34, engine::EventType::RedCard, "home-3")];
        play(&mut game, &dismissal);
        let find =
            |game: &Game, id: &str| game.players.iter().find(|p| p.id == id).unwrap().clone();
        assert_eq!(find(&game, "home-3").suspended_matches, 3);
        assert!(!find(&game, "home-3").can_play());
        assert_eq!(
            find(&game, "home-4").suspended_matches,
            0,
            "nobody else is banned"
        );
        assert!(find(&game, "away-3").can_play());

        let quiet = report(HashMap::new());
        for expected in [2, 1, 0] {
            play(&mut game, &quiet);
            assert_eq!(find(&game, "home-3").suspended_matches, expected);
        }
        assert!(find(&game, "home-3").can_play());
    }

    /// Given a second yellow card, Then the ban is one match; and a player already banned for
    /// longer keeps the longer ban.
    #[test]
    fn a_second_yellow_costs_one_match_and_never_shortens_a_longer_ban() {
        let mut game = match_game();
        let mut yellow = report(HashMap::new());
        yellow.events = vec![sending_off(70, engine::EventType::SecondYellow, "home-5")];
        play(&mut game, &yellow);
        let banned = |game: &Game, id: &str| {
            game.players
                .iter()
                .find(|p| p.id == id)
                .unwrap()
                .suspended_matches
        };
        assert_eq!(banned(&game, "home-5"), 1);

        let mut red = report(HashMap::new());
        red.events = vec![sending_off(10, engine::EventType::RedCard, "home-6")];
        play(&mut game, &red);
        // home-5 served his match; home-6 is new
        assert_eq!((banned(&game, "home-5"), banned(&game, "home-6")), (0, 3));
        let mut again = report(HashMap::new());
        again.events = vec![sending_off(80, engine::EventType::SecondYellow, "home-6")];
        play(&mut game, &again);
        assert_eq!(
            banned(&game, "home-6"),
            2,
            "served one, the new one-match ban is shorter"
        );
    }

    /// Given a second yellow as the classic engine records it (two yellows, no red) and a
    /// straight red, with the engine's own team total counting only the red
    /// When the match is finalised, and finalised again
    /// Then both are dismissals once each: in the season totals, the stored lines and the stored
    /// report, with the yellows unchanged.
    #[test]
    fn a_second_yellow_and_a_red_are_both_recorded_as_dismissals_once() {
        let mut game = match_game();
        let mut stats = with_yellow("home-5", 2);
        let red = PlayerMatchStats {
            red_cards: 1,
            minutes_played: 90,
            ..PlayerMatchStats::default()
        };
        stats.insert("home-6".into(), red);
        let mut match_report = report(stats);
        match_report.home_stats.red_cards = 1;
        match_report.events = vec![
            sending_off(70, engine::EventType::SecondYellow, "home-5"),
            sending_off(80, engine::EventType::RedCard, "home-6"),
        ];
        let mut recorded = Vec::new();
        for _ in 0..2 {
            apply_match_report_with_capture(
                &mut game,
                0,
                "home",
                "away",
                &match_report,
                &mut |capture| recorded.push(capture),
            );
        }

        let total = |id: &str| {
            let player = game.players.iter().find(|p| p.id == id).unwrap();
            (player.stats.yellow_cards, player.stats.red_cards)
        };
        assert_eq!(total("home-5"), (2, 1));
        assert_eq!(total("home-6"), (0, 1));
        assert_eq!(
            recorded.len(),
            1,
            "a finalised fixture records nothing again"
        );
        let line = |id: &str| {
            recorded[0]
                .player_matches
                .iter()
                .find(|l| l.player_id == id)
                .map(|l| (l.yellow_cards, l.red_cards))
        };
        assert_eq!(line("home-5"), Some((2, 1)));
        assert_eq!(line("home-6"), Some((0, 1)));
        assert_eq!(recorded[0].team_matches[0].red_cards, 2);
        let stored = game.league.as_ref().unwrap().fixtures[0]
            .result
            .as_ref()
            .and_then(|r| r.report.as_ref())
            .expect("a stored report");
        assert_eq!(
            (stored.home_stats.red_cards, stored.away_stats.red_cards),
            (2, 0)
        );
    }

    /// Given a yellow card, a goal or an injury but no sending-off, and no card count near a
    /// threshold,
    /// Then nobody is suspended: a ban comes from a dismissal or from the fifth yellow of a season.
    #[test]
    fn events_that_are_neither_a_dismissal_nor_a_threshold_suspend_nobody() {
        let mut game = match_game();
        let mut ordinary = report(HashMap::new());
        ordinary.events = vec![
            sending_off(20, engine::EventType::YellowCard, "home-3"),
            sending_off(30, engine::EventType::Goal, "home-4"),
            sending_off(40, engine::EventType::Injury, "home-5"),
        ];
        play(&mut game, &ordinary);
        assert!(game.players.iter().all(|p| p.suspended_matches == 0));
    }

    /// Given a suspended player in a squad of otherwise fit players,
    /// When the club's match-day pool is built,
    /// Then he is not in it, and he is back once the ban is served.
    #[test]
    fn a_suspended_player_is_not_in_the_match_day_pool() {
        let mut game = match_game();
        let pool = |game: &Game| {
            crate::match_day_eligibility::match_day_eligible_players(&game.players, "home")
                .iter()
                .map(|p| p.id.clone())
                .collect::<Vec<_>>()
        };
        assert!(pool(&game).contains(&"home-3".to_string()));
        let position = game.players.iter().position(|p| p.id == "home-3").unwrap();
        game.players[position].suspended_matches = 2;
        assert!(!pool(&game).contains(&"home-3".to_string()));
        game.players[position].suspended_matches = 0;
        assert!(pool(&game).contains(&"home-3".to_string()));
    }

    /// Given a match with an own goal,
    /// When the compact record that stays in the career's match history is built,
    /// Then the goal is there for the side it counts for, with nobody credited as scorer and the
    /// player who put it in named; an ordinary goal carries no such name.
    #[test]
    fn the_stored_match_history_names_the_player_of_an_own_goal() {
        let mut own = report(HashMap::new());
        own.events = vec![
            engine::MatchEvent::new(
                63,
                engine::EventType::Goal,
                engine::Side::Home,
                engine::Zone::Midfield,
            )
            .with_detail(engine::EventDetail::OwnGoal {
                by: "away-4".into(),
            }),
            engine::MatchEvent::new(
                70,
                engine::EventType::Goal,
                engine::Side::Away,
                engine::Zone::Midfield,
            )
            .with_player("away-9"),
        ];
        let compact = compact_match_report(&own, false);
        assert_eq!(compact.events.len(), 2);
        assert_eq!(compact.events[0].side, "Home");
        assert_eq!(compact.events[0].player_id, None);
        assert_eq!(compact.events[0].own_goal_by.as_deref(), Some("away-4"));
        assert_eq!(compact.events[1].own_goal_by, None);
    }

    /// Given a player on four yellow cards this season,
    /// When he is booked twice in one match (a second yellow, so a dismissal),
    /// Then he misses one match, not two: the dismissal and the threshold are one ban.
    #[test]
    fn a_second_yellow_that_crosses_the_threshold_is_one_ban() {
        let mut game = match_game();
        game.players
            .iter_mut()
            .find(|p| p.id == "home-3")
            .unwrap()
            .stats
            .yellow_cards = 4;
        let mut sent_off = report(with_yellow("home-3", 2));
        sent_off.events = vec![sending_off(70, engine::EventType::SecondYellow, "home-3")];
        play(&mut game, &sent_off);
        assert_eq!(banned(&game, "home-3"), 1);
    }

    /// Given a player with four yellow cards at the end of a season,
    /// When the season's record is reset at the rollover and he is booked once the next season,
    /// Then the card does not make a ban: a season starts with no yellow card held.
    #[test]
    fn yellow_cards_do_not_accumulate_across_a_rollover() {
        let mut game = match_game();
        let player = game.players.iter_mut().find(|p| p.id == "home-3").unwrap();
        player.stats.yellow_cards = 4;
        player.stats = domain::player::PlayerSeasonStats::default(); // what the rollover does
        play(&mut game, &report(with_yellow("home-3", 1)));
        assert_eq!(banned(&game, "home-3"), 0);
    }

    /// Given an engine report that records extra time, and one with a long regulation clock that
    ///       does not
    /// When each is compacted for storage
    /// Then the stored report carries the engine's own answer, not one guessed from the clock.
    #[test]
    fn the_stored_report_carries_the_engines_extra_time_flag() {
        let mut after_extra_time = report(HashMap::new());
        after_extra_time.extra_time_played = true;
        after_extra_time.total_minutes = 121;
        let mut long_stoppage = report(HashMap::new());
        long_stoppage.extra_time_played = false;
        long_stoppage.total_minutes = 104;

        assert_eq!(
            compact_match_report(&after_extra_time, false).extra_time_played,
            Some(true)
        );
        assert_eq!(
            compact_match_report(&long_stoppage, false).extra_time_played,
            Some(false)
        );
    }
}
