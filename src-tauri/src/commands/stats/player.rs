use std::collections::HashSet;

use domain::player::{Player, PlayerSeasonStats};
use domain::stats::{PlayerMatchStatsRecord, PlayerStatsTotals, StatsState};
use ofm_core::analysis::players::{self, PassFigures, PlayerRow, Standing};
use ofm_core::game::Game;
use ofm_core::state::StateManager;

use super::analysis::{competition_index, read_records};
use super::dto::{
    NoPercentile, PeerGroupDto, PlayerAdvancedMetricDto, PlayerAdvancedPassMetricDto,
    PlayerCareerTotalsDto, PlayerMatchHistoryEntryDto, PlayerStatsOverviewDto,
    PlayerStatsOverviewMetricsDto,
};
use super::shared::{competition_label, opponent_name};

/// A player on the roster, or a retiree kept in the archive: both have a history page. A
/// retiree has no club, so he has totals and rates but no peer group and no percentiles.
fn find_player_or_retiree(game: &Game, player_id: &str) -> Option<Player> {
    game.players
        .iter()
        .find(|candidate| candidate.id == player_id)
        .cloned()
        .or_else(|| ofm_core::retirees::find_retiree(game, player_id))
}

/// What the history holds of a player: the totals folded from seasons whose lines are no longer
/// kept, plus every line still kept (see `domain::stats::StatsState::player_history_totals`).
fn totals_from_history(
    totals: &PlayerStatsTotals,
    pass_split: Vec<PassFigures>,
) -> PlayerCareerTotalsDto {
    PlayerCareerTotalsDto {
        minutes: totals.minutes_played,
        shots: totals.shots,
        shots_on_target: totals.shots_on_target,
        passes_unattributed_attempted: totals
            .passes_attempted
            .saturating_sub(pass_split.iter().map(|figures| figures.attempted).sum()),
        pass_split,
        tackles_won: totals.tackles_won,
        interceptions: totals.interceptions,
        fouls_committed: totals.fouls_committed,
    }
}

/// The minutes counted are the detailed ones: the season's shots, passes and tackles cover only
/// those, so a rate over all minutes would credit a dormant club's players with zeros they did not
/// earn. A save from before the count existed is backfilled here as it is on load.
fn totals_from_season_stats(stats: &PlayerSeasonStats) -> PlayerCareerTotalsDto {
    let mut stats = stats.clone();
    stats.backfill_detail_minutes();
    PlayerCareerTotalsDto {
        minutes: stats.detail_minutes_played,
        shots: stats.shots,
        shots_on_target: stats.shots_on_target,
        // Season totals carry no engine: no definition can claim them.
        pass_split: Vec::new(),
        passes_unattributed_attempted: stats.passes_attempted,
        tackles_won: stats.tackles_won,
        interceptions: stats.interceptions,
        fouls_committed: stats.fouls_committed,
    }
}

fn unranked(total: u32, minutes: u32) -> PlayerAdvancedMetricDto {
    PlayerAdvancedMetricDto {
        total,
        per90: players::per_90(total, minutes),
        percentile: None,
    }
}

fn unranked_metrics(totals: &PlayerCareerTotalsDto) -> PlayerStatsOverviewMetricsDto {
    let per = |total| unranked(total, totals.minutes);
    PlayerStatsOverviewMetricsDto {
        shots: per(totals.shots),
        shots_on_target: per(totals.shots_on_target),
        passes: career_pass_metric(totals),
        tackles_won: per(totals.tackles_won),
        interceptions: per(totals.interceptions),
        fouls_committed: per(totals.fouls_committed),
    }
}

/// The headline passes of an unranked card, which reads the career: the figures of the one
/// definition the whole career follows, or none. Two definitions, or passes no definition can claim
/// beside them, are not one quantity: the counts and rate are withheld and `split` and
/// `unattributed_attempted` say what there is. (The same rule as a season's row.)
fn career_pass_metric(totals: &PlayerCareerTotalsDto) -> PlayerAdvancedPassMetricDto {
    let single = match totals.pass_split.as_slice() {
        [only] if totals.passes_unattributed_attempted == 0 => Some(only),
        _ => None,
    };
    PlayerAdvancedPassMetricDto {
        completed: single.map_or(0, |figures| figures.completed),
        attempted: single.map_or(0, |figures| figures.attempted),
        accuracy: single.and_then(|figures| figures.accuracy),
        percentile: None,
        family: single.map(|figures| figures.family.clone()),
        split: totals.pass_split.clone(),
        unattributed_attempted: totals.passes_unattributed_attempted,
    }
}

fn ranked_metrics(row: &PlayerRow) -> PlayerStatsOverviewMetricsDto {
    let percentile = |metric: &str| {
        row.percentiles
            .iter()
            .find(|p| p.metric == metric)
            .map(|p| u32::from(p.percentile))
    };
    let metric = |total: Option<u32>, per90: Option<f32>, name: &str| PlayerAdvancedMetricDto {
        total: total.unwrap_or(0),
        per90,
        percentile: percentile(name),
    };
    PlayerStatsOverviewMetricsDto {
        shots: metric(row.shots, row.shots_per_90, "shotsPer90"),
        shots_on_target: metric(
            row.shots_on_target,
            row.shots_on_target_per_90,
            "shotsOnTargetPer90",
        ),
        passes: PlayerAdvancedPassMetricDto {
            completed: row.passes_completed.unwrap_or(0),
            attempted: row.passes_attempted.unwrap_or(0),
            accuracy: row.pass_accuracy,
            percentile: percentile("passAccuracy"),
            family: row.pass_family.clone(),
            split: row.pass_split.clone(),
            unattributed_attempted: 0,
        },
        tackles_won: metric(row.tackles_won, row.tackles_per_90, "tacklesPer90"),
        interceptions: metric(
            row.interceptions,
            row.interceptions_per_90,
            "interceptionsPer90",
        ),
        fouls_committed: metric(row.fouls_committed, row.fouls_per_90, "foulsPer90"),
    }
}

/// His season in his club's current league edition, when he has a recorded match in it.
fn league_standing<'a>(
    game: &'a Game,
    stats: &StatsState,
    player: &Player,
) -> Result<(&'a domain::league::League, Standing), NoPercentile> {
    let table = player
        .team_id
        .as_deref()
        .and_then(|club| ofm_core::end_of_season::club_league_table(game, club))
        .ok_or(NoPercentile::NoLeague)?;
    let index = competition_index(game, stats, table.season);
    players::standing_of(
        game,
        &stats.player_matches,
        &stats.team_matches,
        &index,
        &player.id,
        &table.id,
        table.season,
    )
    .map(|standing| (table, standing))
    .ok_or(NoPercentile::NoMatches)
}

fn why_unranked(row: &PlayerRow) -> Option<NoPercentile> {
    if !row.percentiles.is_empty() {
        None
    } else if row.detail_minutes == 0 {
        Some(NoPercentile::NotMeasured)
    } else if row.detail_minutes < players::PERCENTILE_MIN_MINUTES {
        Some(NoPercentile::TooFewMinutes)
    } else {
        Some(NoPercentile::TooFewPeers)
    }
}

fn peer_group_of(table: &domain::league::League, standing: &Standing) -> PeerGroupDto {
    PeerGroupDto {
        competition_id: table.id.clone(),
        competition_name: table.name.clone(),
        competition_name_key: table.name_key.clone(),
        country_id: table.country_id.clone(),
        season: table.season,
        position: standing.row.position,
        peers: standing.peers,
        minutes_required: players::PERCENTILE_MIN_MINUTES,
    }
}

fn overview_of(
    game: &Game,
    stats: &StatsState,
    player_id: &str,
) -> Result<PlayerStatsOverviewDto, String> {
    let player = find_player_or_retiree(game, player_id)
        .ok_or_else(|| "be.error.playerNotFound".to_string())?;
    let history = stats
        .player_history_totals(&HashSet::from([player.id.clone()]))
        .remove(&player.id)
        .map(|totals| {
            totals_from_history(&totals, players::career_pass_figures(stats, &player.id))
        });
    let season_rating_rated = ofm_core::match_rating::is_rated(player.stats.avg_rating);

    let standing = league_standing(game, stats, &player);
    let career = history.unwrap_or_else(|| totals_from_season_stats(&player.stats));
    Ok(match standing {
        Ok((table, standing)) => PlayerStatsOverviewDto {
            percentile_eligible: !standing.row.percentiles.is_empty(),
            no_percentile: why_unranked(&standing.row),
            peer_group: Some(peer_group_of(table, &standing)),
            season_rating_rated,
            detail_recorded: standing.row.detail_minutes > 0,
            metrics: ranked_metrics(&standing.row),
            career: Some(career),
        },
        Err(why) => PlayerStatsOverviewDto {
            percentile_eligible: false,
            no_percentile: Some(why),
            peer_group: None,
            season_rating_rated,
            detail_recorded: career.minutes > 0,
            metrics: unranked_metrics(&career),
            career: None,
        },
    })
}

fn to_dto(state: &StateManager, record: &PlayerMatchStatsRecord) -> PlayerMatchHistoryEntryDto {
    let team_goals = if record.team_id == record.home_team_id {
        record.home_goals
    } else {
        record.away_goals
    };
    let opponent_goals = if record.team_id == record.home_team_id {
        record.away_goals
    } else {
        record.home_goals
    };

    PlayerMatchHistoryEntryDto {
        fixture_id: record.fixture_id.clone(),
        date: record.date.clone(),
        competition: competition_label(&record.competition),
        matchday: record.matchday,
        opponent_team_id: record.opponent_team_id.clone(),
        opponent_name: opponent_name(state, &record.opponent_team_id),
        team_goals,
        opponent_goals,
        minutes_played: record.minutes_played,
        goals: record.goals,
        assists: record.assists,
        shots: record.shots,
        shots_on_target: record.shots_on_target,
        passes_completed: record.passes_completed,
        passes_attempted: record.passes_attempted,
        tackles_won: record.tackles_won,
        interceptions: record.interceptions,
        fouls_committed: record.fouls_committed,
        yellow_cards: record.yellow_cards,
        red_cards: u8::from(domain::stats::is_dismissal(
            record.yellow_cards,
            record.red_cards,
        )),
        rating: record.rating,
        rated: ofm_core::match_rating::is_rated(record.rating),
    }
}

pub fn get_player_match_history_internal(
    state: &StateManager,
    player_id: &str,
    limit: Option<usize>,
) -> Result<Vec<PlayerMatchHistoryEntryDto>, String> {
    let Some(mut history) = state.get_stats_state(|stats| {
        stats
            .player_matches
            .iter()
            .filter(|record| record.player_id == player_id)
            .cloned()
            .collect::<Vec<_>>()
    }) else {
        return Ok(Vec::new());
    };

    history.sort_by(|left, right| {
        right
            .date
            .cmp(&left.date)
            .then(right.matchday.cmp(&left.matchday))
            .then(right.fixture_id.cmp(&left.fixture_id))
    });

    let limit = limit.unwrap_or(5);
    Ok(history
        .into_iter()
        .take(limit)
        .map(|record| to_dto(state, &record))
        .collect())
}

/// The player's season figures and where they stand among his position in his league, or his
/// career totals without a standing when he has none this season.
pub fn get_player_stats_overview_internal(
    state: &StateManager,
    player_id: &str,
) -> Result<PlayerStatsOverviewDto, String> {
    read_records(state, |game, stats| overview_of(game, stats, player_id))?
}
