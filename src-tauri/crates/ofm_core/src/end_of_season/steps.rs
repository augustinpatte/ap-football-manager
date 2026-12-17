//! The rollover's own steps, in the order `process_end_of_season` runs them: the season's summary,
//! the prizes, each player's record, the manager's, and the board's messages.

use super::*;

/// What the season's final table and awards say about the user's division, before anything the
/// rollover changes.
pub(super) fn opening_summary(
    game: &Game,
    (season, league_name): (u32, String),
    final_standings: &[StandingEntry],
    (user_position, user_standing): (u32, Option<&StandingEntry>),
    awards: &SeasonAwards,
) -> EndOfSeasonSummary {
    let champion_id = final_standings
        .first()
        .map(|s| s.team_id.clone())
        .unwrap_or_default();
    let champion_name = game
        .teams
        .iter()
        .find(|t| t.id == champion_id)
        .map(|t| t.name.clone())
        .unwrap_or_default();

    EndOfSeasonSummary {
        season,
        league_name,
        champion_id,
        champion_name,
        user_position,
        user_points: user_standing.map(|s| s.points).unwrap_or(0),
        user_won: user_standing.map(|s| s.won).unwrap_or(0),
        user_drawn: user_standing.map(|s| s.drawn).unwrap_or(0),
        user_lost: user_standing.map(|s| s.lost).unwrap_or(0),
        user_goals_for: user_standing.map(|s| s.goals_for).unwrap_or(0),
        user_goals_against: user_standing.map(|s| s.goals_against).unwrap_or(0),
        golden_boot_player: awards
            .golden_boot
            .first()
            .map(|e| e.player_name.clone())
            .unwrap_or_default(),
        golden_boot_goals: awards
            .golden_boot
            .first()
            .map(|e| e.value as u32)
            .unwrap_or(0),
        poty_player: awards
            .player_of_year
            .first()
            .map(|e| e.player_name.clone())
            .unwrap_or_default(),
        poty_rating: awards
            .player_of_year
            .first()
            .map(|e| e.value)
            .unwrap_or(0.0),
        total_teams: final_standings.len() as u32,
        season_awards: awards.clone(),
        ..EndOfSeasonSummary::default()
    }
}

/// Each player's season goes on his record, the squads turn over, and the season's counters
/// start again.
pub(super) fn record_player_season(game: &mut Game, season: u32) {
    for player in game.players.iter_mut() {
        if player.stats.appearances > 0 {
            let team_name = player
                .team_id
                .as_ref()
                .and_then(|tid| game.teams.iter().find(|t| &t.id == tid))
                .map(|t| t.name.clone())
                .unwrap_or_else(free_agent_team_name);
            let team_id = player.team_id.clone().unwrap_or_default();

            player.career.push(domain::player::CareerEntry {
                season,
                team_id,
                team_name,
                appearances: player.stats.appearances,
                goals: player.stats.goals,
                assists: player.stats.assists,
                synthetic: false,
            });
        }
    }

    apply_season_end_squad_turnover(game, game.clock.current_date.date_naive(), season);

    for player in game.players.iter_mut() {
        // Reset stats for next season
        player.stats = PlayerSeasonStats::default();
    }
}

/// The season's matches and finish go on the manager's career, in the open spell at this club.
pub(super) fn record_manager_season(
    game: &mut Game,
    user_standing: Option<&StandingEntry>,
    user_position: u32,
    user_team_id: &str,
) {
    let Some(standing) = user_standing else {
        return;
    };
    let total_matches = standing.won + standing.drawn + standing.lost;
    game.manager.career_stats.matches_managed += total_matches;
    game.manager.career_stats.wins += standing.won;
    game.manager.career_stats.draws += standing.drawn;
    game.manager.career_stats.losses += standing.lost;
    if user_position == 1 {
        game.manager.career_stats.trophies += 1;
    }
    let best = game.manager.career_stats.best_finish;
    if best.is_none() || best.unwrap() > user_position {
        game.manager.career_stats.best_finish = Some(user_position);
    }
    // Update or create career history entry for current team
    let team_name = game
        .teams
        .iter()
        .find(|t| t.id == user_team_id)
        .map(|t| t.name.clone())
        .unwrap_or_default();
    let today_str = game.clock.current_date.format("%Y-%m-%d").to_string();
    // Check if there's an existing open entry for this team
    let existing = game
        .manager
        .career_history
        .iter_mut()
        .find(|e| e.team_id == user_team_id && e.end_date.is_none());
    if let Some(entry) = existing {
        entry.matches += total_matches;
        entry.wins += standing.won;
        entry.draws += standing.drawn;
        entry.losses += standing.lost;
        let prev_best = entry.best_league_position;
        if prev_best.is_none() || prev_best.unwrap() > user_position {
            entry.best_league_position = Some(user_position);
        }
    } else {
        game.manager
            .career_history
            .push(domain::manager::ManagerCareerEntry {
                origin: domain::record_origin::RecordOrigin::Recorded,
                team_id: user_team_id.to_string(),
                team_name,
                start_date: today_str,
                end_date: None,
                matches: total_matches,
                wins: standing.won,
                draws: standing.drawn,
                losses: standing.lost,
                best_league_position: Some(user_position),
            });
    }
}

/// What paying the finished divisions settled, as far as the rest of the rollover needs it.
pub(super) struct SettledDivisions {
    pub(super) user_tier: u32,
    pub(super) user_prize_posted: bool,
    /// Every club of the divisions settled.
    pub(super) club_ids: Vec<String>,
}

/// Team season history, prize money and reputation for every league division, not just the
/// user's competition, so the whole pyramid crowns champions and keeps records.
pub(super) fn settle_finished_divisions(game: &mut Game, user_team_id: &str) -> SettledDivisions {
    let divisions = division_standings_with_tiers(game);
    let mut settled = SettledDivisions {
        user_tier: divisions
            .iter()
            .find(|division| {
                division
                    .standings
                    .iter()
                    .any(|entry| entry.team_id == user_team_id)
            })
            .map(|division| division.tier)
            .unwrap_or(0),
        user_prize_posted: false,
        club_ids: Vec::new(),
    };
    for division in divisions {
        settled.club_ids.extend(division.club_ids());
        let paid = record_and_pay_finished_division(game, division);
        if paid.contains(user_team_id) {
            settled.user_prize_posted = true;
        }
    }
    settled
}

/// The board's prize money note and its verdict on the season, each sent once.
pub(super) fn send_season_end_messages(
    game: &mut Game,
    summary: &EndOfSeasonSummary,
    last_fixture_date: &str,
    user_team_id: &str,
    settled: &SettledDivisions,
) {
    let (season, user_position) = (summary.season, summary.user_position);
    let next_season = season + 1;
    let pos_suffix = position_suffix(user_position);

    let user_team_name = game
        .teams
        .iter()
        .find(|t| t.id == user_team_id)
        .map(|t| t.name.clone())
        .unwrap_or_default();

    // Each check reads the live ledger rather than a snapshot: the three emits
    // below are interleaved with the checks, so a snapshot would go stale.
    // A manager with no division of their own has no finish to review and no prize to be paid.
    if summary.without_user_division {
        send_new_season_notice(game, season + 1, last_fixture_date);
        return;
    }
    let payout_msg_id = format!("season_payout_{}", season);
    let user_prize_money = division_prize_money(user_position, settled.user_tier);
    if settled.user_prize_posted && !crate::inbox::already_emitted(game, &payout_msg_id) {
        let payout_message = InboxMessage::new(
            payout_msg_id,
            String::new(),
            String::new(),
            String::new(),
            last_fixture_date.to_string(),
        )
        .with_category(MessageCategory::Finance)
        .with_priority(MessagePriority::High)
        .with_sender_role("")
        .with_i18n("be.msg.seasonPayout.subject", "be.msg.seasonPayout.body", {
            let mut params = std::collections::HashMap::new();
            params.insert("season".to_string(), season.to_string());
            params.insert("amount".to_string(), user_prize_money.to_string());
            params.insert("position".to_string(), user_position.to_string());
            params
        })
        .with_sender_i18n("be.sender.boardOfDirectors", "be.role.chairman");
        crate::inbox::emit(game, payout_message);
    }

    let msg_id = format!("season_end_{}", season);
    if !crate::inbox::already_emitted(game, &msg_id) {
        let (body_key, mut i18n_params) = if user_position == 1 {
            let mut p = std::collections::HashMap::new();
            p.insert("team".to_string(), user_team_name.clone());
            p.insert("points".to_string(), summary.user_points.to_string());
            ("be.msg.seasonReview.body.champion", p)
        } else if user_position <= 4 {
            let mut p = std::collections::HashMap::new();
            p.insert("team".to_string(), user_team_name.clone());
            p.insert("position".to_string(), user_position.to_string());
            p.insert("suffix".to_string(), pos_suffix.to_string());
            p.insert("points".to_string(), summary.user_points.to_string());
            ("be.msg.seasonReview.body.topFour", p)
        } else if user_position <= summary.total_teams / 2 {
            let mut p = std::collections::HashMap::new();
            p.insert("team".to_string(), user_team_name.clone());
            p.insert("position".to_string(), user_position.to_string());
            p.insert("suffix".to_string(), pos_suffix.to_string());
            p.insert("points".to_string(), summary.user_points.to_string());
            ("be.msg.seasonReview.body.midTable", p)
        } else {
            let mut p = std::collections::HashMap::new();
            p.insert("team".to_string(), user_team_name.clone());
            p.insert("position".to_string(), user_position.to_string());
            p.insert("suffix".to_string(), pos_suffix.to_string());
            p.insert("points".to_string(), summary.user_points.to_string());
            ("be.msg.seasonReview.body.lowerHalf", p)
        };
        i18n_params.insert("season".to_string(), season.to_string());

        let msg = InboxMessage::new(
            msg_id,
            String::new(),
            String::new(),
            String::new(),
            last_fixture_date.to_string(),
        )
        .with_category(MessageCategory::BoardDirective)
        .with_priority(MessagePriority::High)
        .with_sender_role("")
        .with_i18n("be.msg.seasonReview.subject", body_key, i18n_params)
        .with_sender_i18n("be.sender.boardOfDirectors", "be.role.chairman");
        crate::inbox::emit(game, msg);
    }

    send_new_season_notice(game, next_season, last_fixture_date);
}

/// The league office's note that the new season's fixtures are out, sent once.
fn send_new_season_notice(game: &mut Game, next_season: u32, last_fixture_date: &str) {
    let sched_msg_id = format!("new_season_{}", next_season);
    if !crate::inbox::already_emitted(game, &sched_msg_id) {
        let mut sched_params = std::collections::HashMap::new();
        sched_params.insert("season".to_string(), next_season.to_string());
        let sched_msg = InboxMessage::new(
            sched_msg_id,
            String::new(),
            String::new(),
            String::new(),
            last_fixture_date.to_string(),
        )
        .with_category(MessageCategory::LeagueInfo)
        .with_priority(MessagePriority::Normal)
        .with_sender_role("")
        .with_i18n(
            "be.msg.newSeasonSchedule.subject",
            "be.msg.newSeasonSchedule.body",
            sched_params,
        )
        .with_sender_i18n("be.sender.leagueOffice", "be.role.competitionSecretary");
        crate::inbox::emit(game, sched_msg);
    }

    crate::season_context::refresh_game_context(game);
}
