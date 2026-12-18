use chrono::{TimeZone, Utc};
use domain::league::{FixtureCompetition, League, StandingEntry};
use domain::manager::Manager;
use domain::player::{Player, PlayerAttributes, PlayerSeasonStats, Position};
use domain::stats::{PlayerMatchStatsRecord, StatsState, TeamMatchStatsRecord};
use domain::team::Team;
use ofm_core::analysis::players::{PlayerStatsQuery, Population};
use ofm_core::clock::GameClock;
use ofm_core::game::Game;
use ofm_core::state::StateManager;

use super::analysis::get_player_statistics_internal;
use super::dto::NoPercentile;
use super::player::{get_player_match_history_internal, get_player_stats_overview_internal};
use super::team::{get_team_match_history_internal, get_team_stats_overview_internal};

fn default_attrs() -> PlayerAttributes {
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

fn make_player(id: &str, team_id: &str, natural_position: Position) -> Player {
    let mut player = Player::new(
        id.to_string(),
        id.to_string(),
        id.to_string(),
        "2000-01-01".to_string(),
        "England".to_string(),
        natural_position.clone(),
        default_attrs(),
    );
    player.team_id = Some(team_id.to_string());
    player.natural_position = natural_position;
    player
}

fn make_game(players: Vec<Player>) -> Game {
    let clock = GameClock::new(Utc.with_ymd_and_hms(2025, 7, 1, 0, 0, 0).unwrap());
    let mut manager = Manager::new(
        "mgr-1".to_string(),
        "Alex".to_string(),
        "Manager".to_string(),
        "1980-01-01".to_string(),
        "England".to_string(),
    );
    manager.hire("team-1".to_string());

    let mut team = Team::new(
        "team-1".to_string(),
        "Alpha FC".to_string(),
        "ALP".to_string(),
        "England".to_string(),
        "Alpha City".to_string(),
        "Alpha Ground".to_string(),
        20_000,
    );
    team.starting_xi_ids = players.iter().map(|player| player.id.clone()).collect();

    let opponent = Team::new(
        "team-2".to_string(),
        "Bravo FC".to_string(),
        "BRV".to_string(),
        "England".to_string(),
        "Bravo City".to_string(),
        "Bravo Ground".to_string(),
        18_000,
    );

    let mut game = Game::new(
        clock,
        manager,
        vec![team, opponent],
        players,
        vec![],
        vec![],
    );
    game.competitions = vec![league("league-1", &["team-1", "team-2"])];
    game
}

fn league(id: &str, team_ids: &[&str]) -> League {
    League {
        id: id.to_string(),
        name: format!("{id} name"),
        participant_ids: team_ids.iter().map(|team| (*team).to_string()).collect(),
        standings: team_ids
            .iter()
            .map(|team| StandingEntry::new((*team).to_string()))
            .collect(),
        ..Default::default()
    }
}

fn sample_stats_state() -> StatsState {
    StatsState {
        player_matches: vec![
            PlayerMatchStatsRecord {
                fixture_id: "fixture-older".to_string(),
                season: 2025,
                matchday: 1,
                date: "2025-06-10".to_string(),
                competition: FixtureCompetition::League,
                competition_id: String::new(),
                player_id: "player-1".to_string(),
                team_id: "team-1".to_string(),
                opponent_team_id: "team-2".to_string(),
                home_team_id: "team-1".to_string(),
                away_team_id: "team-2".to_string(),
                home_goals: 2,
                away_goals: 1,
                minutes_played: 90,
                goals: 1,
                assists: 0,
                shots: 4,
                shots_on_target: 2,
                passes_completed: 20,
                passes_attempted: 24,
                tackles_won: 1,
                interceptions: 0,
                fouls_committed: 1,
                yellow_cards: 0,
                red_cards: 0,
                rating: 7.2,
            },
            PlayerMatchStatsRecord {
                fixture_id: "fixture-latest".to_string(),
                season: 2025,
                matchday: 2,
                date: "2025-06-17".to_string(),
                competition: FixtureCompetition::League,
                competition_id: String::new(),
                player_id: "player-1".to_string(),
                team_id: "team-1".to_string(),
                opponent_team_id: "team-3".to_string(),
                home_team_id: "team-3".to_string(),
                away_team_id: "team-1".to_string(),
                home_goals: 0,
                away_goals: 3,
                minutes_played: 88,
                goals: 2,
                assists: 1,
                shots: 5,
                shots_on_target: 3,
                passes_completed: 24,
                passes_attempted: 28,
                tackles_won: 2,
                interceptions: 1,
                fouls_committed: 0,
                yellow_cards: 0,
                red_cards: 0,
                rating: 8.4,
            },
            PlayerMatchStatsRecord {
                fixture_id: "fixture-other-player".to_string(),
                season: 2025,
                matchday: 2,
                date: "2025-06-17".to_string(),
                competition: FixtureCompetition::League,
                competition_id: String::new(),
                player_id: "player-2".to_string(),
                team_id: "team-1".to_string(),
                opponent_team_id: "team-3".to_string(),
                home_team_id: "team-3".to_string(),
                away_team_id: "team-1".to_string(),
                home_goals: 0,
                away_goals: 3,
                minutes_played: 90,
                goals: 0,
                assists: 0,
                shots: 1,
                shots_on_target: 0,
                passes_completed: 40,
                passes_attempted: 48,
                tackles_won: 4,
                interceptions: 3,
                fouls_committed: 2,
                yellow_cards: 1,
                red_cards: 0,
                rating: 7.0,
            },
        ],
        team_matches: vec![],
        ..Default::default()
    }
}

fn sample_team_stats_state() -> StatsState {
    StatsState {
        player_matches: vec![],
        team_matches: vec![
            TeamMatchStatsRecord {
                coverage: Default::default(),
                fixture_id: "fixture-1".to_string(),
                season: 2025,
                matchday: 1,
                date: "2025-08-01".to_string(),
                competition: FixtureCompetition::League,
                competition_id: String::new(),
                team_id: "team-1".to_string(),
                opponent_team_id: "team-2".to_string(),
                home_team_id: "team-1".to_string(),
                away_team_id: "team-2".to_string(),
                goals_for: 2,
                goals_against: 0,
                possession_pct: 58,
                shots: 14,
                shots_on_target: 6,
                passes_completed: 420,
                passes_attempted: 500,
                tackles_won: 18,
                interceptions: 11,
                fouls_committed: 9,
                yellow_cards: 1,
                red_cards: 0,
            },
            TeamMatchStatsRecord {
                coverage: Default::default(),
                fixture_id: "fixture-2".to_string(),
                season: 2026,
                matchday: 1,
                date: "2026-08-01".to_string(),
                competition: FixtureCompetition::League,
                competition_id: String::new(),
                team_id: "team-1".to_string(),
                opponent_team_id: "team-2".to_string(),
                home_team_id: "team-2".to_string(),
                away_team_id: "team-1".to_string(),
                goals_for: 3,
                goals_against: 1,
                possession_pct: 62,
                shots: 16,
                shots_on_target: 7,
                passes_completed: 460,
                passes_attempted: 540,
                tackles_won: 20,
                interceptions: 13,
                fouls_committed: 10,
                yellow_cards: 2,
                red_cards: 0,
            },
        ],
        ..Default::default()
    }
}

/// Given a save with no match lines, only the season totals a player carries
/// When his card is read
/// Then his totals and rates are shown and no percentile is offered.
#[test]
fn get_player_stats_overview_falls_back_to_current_season_totals_for_legacy_saves() {
    let mut player = make_player("player-1", "team-1", Position::Striker);
    player.stats = PlayerSeasonStats {
        appearances: 10,
        goals: 4,
        assists: 3,
        clean_sheets: 0,
        yellow_cards: 1,
        red_cards: 0,
        avg_rating: 7.2,
        rated_appearances: 1,
        minutes_played: 450,
        shots: 20,
        shots_on_target: 10,
        passes_completed: 80,
        passes_attempted: 100,
        tackles_won: 9,
        interceptions: 6,
        fouls_committed: 5,
        ..Default::default()
    };
    let state = StateManager::new();
    state.set_game(make_game(vec![player]));

    let overview = get_player_stats_overview_internal(&state, "player-1").unwrap();

    // Totals of every competition together are not a competition's sample: no ranking is made up.
    assert!(!overview.percentile_eligible);
    assert_eq!(overview.no_percentile, Some(NoPercentile::NoMatches));
    assert_eq!(overview.metrics.shots.total, 20);
    assert_eq!(overview.metrics.shots.per90, Some(4.0));
    // Season totals carry no definition of a pass (they may mix two): no rate is made of them, and
    // the passes are said to be unattributed rather than shown or dropped.
    assert_eq!(overview.metrics.passes.accuracy, None);
    assert_eq!(overview.metrics.passes.family, None);
    assert_eq!(overview.metrics.passes.attempted, 0);
    assert_eq!(overview.metrics.passes.unattributed_attempted, 100);
    assert_eq!(overview.metrics.shots.percentile, None);
}

/// Given a player of a club in the dormant tier, whose season is 2,700 minutes, four goals and
/// three cards and no shots, passes or tackles (the lightweight match records none),
/// When the advanced statistics are read,
/// Then no per-90 rate and no percentile is offered and the overview says the detail was not
/// recorded: a rate over minutes that carried no counters would be a measured-looking zero.
#[test]
fn a_dormant_players_advanced_stats_are_not_recorded_rather_than_zero() {
    let mut player = make_player("player-1", "team-1", Position::Striker);
    player.stats = PlayerSeasonStats {
        appearances: 30,
        goals: 4,
        yellow_cards: 3,
        minutes_played: 2_700,
        ..Default::default()
    };
    let state = StateManager::new();
    state.set_game(make_game(vec![player]));

    let overview = get_player_stats_overview_internal(&state, "player-1").unwrap();

    assert!(!overview.detail_recorded);
    assert!(!overview.percentile_eligible);
    assert_eq!(overview.metrics.shots.per90, None);
    assert_eq!(overview.metrics.tackles_won.per90, None);
}

/// The control: a full-engine season with the same minutes has its rates, and the overview says
/// the detail was recorded. Without it the test above would pass for an overview that never
/// reports detail.
#[test]
fn a_full_engine_players_advanced_stats_are_recorded() {
    let mut player = make_player("player-1", "team-1", Position::Striker);
    player.stats = PlayerSeasonStats {
        appearances: 30,
        minutes_played: 2_700,
        detail_minutes_played: 2_700,
        shots: 60,
        ..Default::default()
    };
    let state = StateManager::new();
    state.set_game(make_game(vec![player]));

    let overview = get_player_stats_overview_internal(&state, "player-1").unwrap();

    assert!(overview.detail_recorded);
    assert_eq!(overview.metrics.shots.per90, Some(2.0));
}

#[test]
fn get_player_match_history_returns_latest_matches_first_with_limit() {
    let state = StateManager::new();
    state.set_stats_state(sample_stats_state());

    let history = get_player_match_history_internal(&state, "player-1", Some(1)).unwrap();

    assert_eq!(history.len(), 1);
    assert_eq!(history[0].fixture_id, "fixture-latest");
    assert_eq!(history[0].opponent_team_id, "team-3");
    assert_eq!(history[0].goals, 2);
}

/// Given a stored match rating of 0 (no rating computed) and one real rating
/// When the player's match history is read
/// Then only the real rating is flagged as rated
#[test]
fn match_history_flags_which_ratings_exist() {
    let state = StateManager::new();
    let mut stats = sample_stats_state();
    for record in stats
        .player_matches
        .iter_mut()
        .filter(|r| r.player_id == "player-1")
    {
        record.rating = if record.fixture_id == "fixture-latest" {
            0.0
        } else {
            7.2
        };
    }
    state.set_stats_state(stats);

    let history = get_player_match_history_internal(&state, "player-1", Some(10)).unwrap();

    let latest = history
        .iter()
        .find(|e| e.fixture_id == "fixture-latest")
        .unwrap();
    assert!(!latest.rated);
    assert!(history
        .iter()
        .filter(|e| e.fixture_id != "fixture-latest")
        .all(|e| e.rated));
    assert!(history.len() > 1);
}

/// Given a player whose stored season average is 0 and another whose is 7.2
/// When their stats overviews are read
/// Then only the second's season rating is flagged as rated
#[test]
fn stats_overview_flags_whether_the_season_rating_exists() {
    let mut unrated = make_player("player-1", "team-1", Position::Striker);
    unrated.stats.avg_rating = 0.0;
    let mut rated = make_player("player-2", "team-1", Position::Striker);
    rated.stats.avg_rating = 7.2;
    let state = StateManager::new();
    state.set_game(make_game(vec![unrated, rated]));

    let unrated_overview = get_player_stats_overview_internal(&state, "player-1").unwrap();
    let rated_overview = get_player_stats_overview_internal(&state, "player-2").unwrap();

    assert!(!unrated_overview.season_rating_rated);
    assert!(rated_overview.season_rating_rated);
}

/// Given match history exists for a player whose season average is 0 (a new season)
/// When the overview is read
/// Then the season rating is not flagged, whatever the older history holds
#[test]
fn stats_overview_from_history_follows_the_season_average_not_the_history() {
    let mut player = make_player("player-1", "team-1", Position::Striker);
    player.stats.avg_rating = 0.0;
    let state = StateManager::new();
    state.set_game(make_game(vec![player]));
    state.set_stats_state(sample_stats_state());

    let overview = get_player_stats_overview_internal(&state, "player-1").unwrap();

    assert!(!overview.season_rating_rated);
}

#[test]
fn get_player_match_history_returns_empty_when_stats_state_is_missing() {
    let state = StateManager::new();

    let history = get_player_match_history_internal(&state, "player-1", None).unwrap();

    assert!(history.is_empty());
}

#[test]
fn get_team_stats_overview_aggregates_totals_and_match_averages() {
    let state = StateManager::new();
    state.set_game(make_game(vec![make_player(
        "player-1",
        "team-1",
        Position::Striker,
    )]));
    state.set_stats_state(sample_team_stats_state());

    let overview = get_team_stats_overview_internal(&state, "team-1")
        .unwrap()
        .expect("expected team overview");

    assert_eq!(overview.matches_played, 2);
    assert_eq!(overview.goals_for, 5);
    assert_eq!(overview.goals_against, 1);
    assert_eq!(overview.goal_difference, 4);
    assert_eq!(overview.possession_average, Some(60.0));
    assert_eq!(overview.metrics.shots.total, 30);
    assert_eq!(overview.metrics.shots.per_match, Some(15.0));
    assert_eq!(overview.metrics.shots_on_target.total, 13);
    assert_eq!(overview.metrics.shots_on_target.per_match, Some(6.5));
    assert_eq!(overview.metrics.passes.completed, 880);
    assert_eq!(overview.metrics.passes.attempted, 1040);
    assert_eq!(overview.metrics.passes.accuracy, Some(84.6));
    assert_eq!(overview.metrics.tackles_won.per_match, Some(19.0));
}

#[test]
fn get_team_stats_overview_returns_none_without_history() {
    let state = StateManager::new();
    state.set_game(make_game(vec![make_player(
        "player-1",
        "team-1",
        Position::Striker,
    )]));

    let overview = get_team_stats_overview_internal(&state, "team-1").unwrap();

    assert!(overview.is_none());
}

#[test]
fn get_team_match_history_returns_latest_matches_first_with_limit() {
    let state = StateManager::new();
    state.set_game(make_game(vec![make_player(
        "player-1",
        "team-1",
        Position::Striker,
    )]));
    state.set_stats_state(sample_team_stats_state());

    let history = get_team_match_history_internal(&state, "team-1", Some(1)).unwrap();

    assert_eq!(history.len(), 1);
    assert_eq!(history[0].fixture_id, "fixture-2");
    assert_eq!(history[0].opponent_team_id, "team-2");
    assert_eq!(history[0].goals_for, 3);
    assert_eq!(history[0].goals_against, 1);
}

#[test]
fn get_team_match_history_returns_empty_when_stats_state_is_missing() {
    let state = StateManager::new();
    state.set_game(make_game(vec![make_player(
        "player-1",
        "team-1",
        Position::Striker,
    )]));

    let history = get_team_match_history_internal(&state, "team-1", None).unwrap();

    assert!(history.is_empty());
}

/// One league match of a player: the competition named on the line, as lines written since v078 do.
fn league_line(player: &str, competition: &str, shots: u8, fouls: u8) -> PlayerMatchStatsRecord {
    PlayerMatchStatsRecord {
        fixture_id: format!("{competition}-{player}"),
        season: 2025,
        competition_id: competition.to_string(),
        player_id: player.to_string(),
        minutes_played: 90,
        shots,
        shots_on_target: shots / 2,
        passes_completed: 30 + shots,
        passes_attempted: 50,
        tackles_won: shots % 4,
        interceptions: shots % 3,
        fouls_committed: fouls,
        ..sample_stats_state().player_matches[0].clone()
    }
}

/// Five matches of each `(player, shots, fouls)`, so that everyone has the 450 minutes, with the
/// team lines that mark each match as measured.
fn season_of(competition: &str, players: &[(&str, u8, u8)]) -> StatsState {
    let mut stats = StatsState::default();
    for (id, shots, fouls) in players {
        for matchday in 1..=5u32 {
            let mut line = league_line(id, competition, *shots, *fouls);
            line.matchday = matchday;
            line.fixture_id = format!("{competition}-{id}-{matchday}");
            stats.team_matches.push(TeamMatchStatsRecord {
                coverage: Default::default(),
                fixture_id: line.fixture_id.clone(),
                season: 2025,
                competition_id: competition.to_string(),
                team_id: line.team_id.clone(),
                shots: 12,
                ..sample_team_stats_state().team_matches[0].clone()
            });
            stats.player_matches.push(line);
        }
    }
    stats
}

/// Twelve midfielders of `league-1`, `m-0` shooting least and `m-11` most.
fn midfielders() -> (Vec<Player>, StatsState) {
    let ids: Vec<String> = (0..12).map(|i| format!("m-{i}")).collect();
    let players = ids
        .iter()
        .map(|id| make_player(id, "team-1", Position::CentralMidfielder))
        .collect();
    let season: Vec<(&str, u8, u8)> = ids
        .iter()
        .enumerate()
        .map(|(i, id)| (id.as_str(), i as u8, 11 - i as u8))
        .collect();
    let mut game_season = season_of("league-1", &season);
    for line in &mut game_season.player_matches {
        line.team_id = "team-1".to_string();
    }
    (players, game_season)
}

fn state_of(players: Vec<Player>, stats: StatsState) -> StateManager {
    let mut game = make_game(players);
    game.competitions[0].season = 2025;
    let state = StateManager::new();
    state.set_game(game);
    state.set_stats_state(stats);
    state
}

fn data_hub_percentile(state: &StateManager, player: &str, metric: &str) -> Option<u32> {
    let statistics = get_player_statistics_internal(
        state,
        &PlayerStatsQuery {
            team_id: "team-1".to_string(),
            population: Population::Competition,
            season: Some(2025),
            competition_id: Some("league-1".to_string()),
            ..PlayerStatsQuery::default()
        },
    )
    .expect("statistics")
    .expect("rows");
    let row = statistics.rows.iter().find(|r| r.player_id == player)?;
    row.percentiles
        .iter()
        .find(|p| p.metric == metric)
        .map(|p| u32::from(p.percentile))
}

/// Given a midfielder ranked in his league this season
/// When his profile card and the Data Hub's table of that competition are read
/// Then every figure both show has the same percentile, among the same number of peers.
#[test]
fn the_profile_and_the_data_hub_rank_the_same_sample_alike() {
    let (players, stats) = midfielders();
    let state = state_of(players, stats);

    let overview = get_player_stats_overview_internal(&state, "m-9").unwrap();

    let group = overview.peer_group.expect("a peer group");
    assert_eq!(group.competition_id, "league-1");
    assert_eq!(group.season, 2025);
    assert_eq!(group.peers, 12);
    // Passing is ranked by neither: the two engines count passes differently.
    assert_eq!(overview.metrics.passes.percentile, None);
    assert_eq!(data_hub_percentile(&state, "m-9", "passAccuracy"), None);
    let shared = [
        (overview.metrics.tackles_won.percentile, "tacklesPer90"),
        (
            overview.metrics.interceptions.percentile,
            "interceptionsPer90",
        ),
    ];
    for (profile, metric) in shared {
        assert_eq!(
            profile,
            data_hub_percentile(&state, "m-9", metric),
            "{metric}"
        );
        assert!(profile.is_some(), "{metric}");
    }
}

/// Given matches of his in a cup, in an earlier season and in another league
/// When his card is read
/// Then none of them is in the ranked figures: they are another sample, held in the career totals.
#[test]
fn another_competition_or_season_is_not_the_same_sample() {
    let (players, mut stats) = midfielders();
    let alone =
        get_player_stats_overview_internal(&state_of(players.clone(), stats.clone()), "m-9")
            .unwrap();
    let extra = |change: &dyn Fn(&mut PlayerMatchStatsRecord), id: &str| {
        let mut line = league_line("m-9", "league-1", 40, 0);
        line.fixture_id = id.to_string();
        change(&mut line);
        line
    };
    stats
        .player_matches
        .push(extra(&|l| l.competition = FixtureCompetition::Cup, "cup"));
    stats
        .player_matches
        .push(extra(&|l| l.season = 2024, "past"));
    stats.player_matches.push(extra(
        &|l| l.competition_id = "league-9".to_string(),
        "abroad",
    ));

    let with_others = get_player_stats_overview_internal(&state_of(players, stats), "m-9").unwrap();

    assert_eq!(with_others.metrics, alone.metrics);
    assert_eq!(
        with_others.career.expect("career").shots,
        alone.career.expect("career").shots + 3 * 40
    );
}

/// Given a ranked league, and then one peer who moves abroad and another who retires
/// When the subject's card is read again
/// Then the peers and every percentile are unchanged: the sample is the matches that were played.
#[test]
fn a_transfer_or_a_retirement_changes_no_past_denominator() {
    let (players, stats) = midfielders();
    let before =
        get_player_stats_overview_internal(&state_of(players.clone(), stats.clone()), "m-9")
            .unwrap();

    let mut game = make_game(players);
    game.competitions[0].season = 2025;
    game.players
        .iter_mut()
        .find(|p| p.id == "m-2")
        .unwrap()
        .team_id = Some("elsewhere".to_string());
    let mut retiring = game.players.iter().find(|p| p.id == "m-3").unwrap().clone();
    retiring.retired = true;
    game.players.retain(|p| p.id != "m-3");
    game.retired_players
        .push(domain::retired_player::RetiredPlayer::from_player(
            &retiring,
            "2025-06-30",
            2025,
        ));
    let state = StateManager::new();
    state.set_game(game);
    state.set_stats_state(stats);

    let after = get_player_stats_overview_internal(&state, "m-9").unwrap();

    assert_eq!(after.peer_group.map(|g| g.peers), Some(12));
    assert_eq!(after.metrics, before.metrics);
}

/// Given nine players of his position with the minutes
/// Then there is no percentile and the card says why; the tenth gives it one.
#[test]
fn a_ranking_needs_ten_peers_and_says_when_it_has_too_few() {
    let (mut players, mut stats) = midfielders();
    players.truncate(9);
    stats
        .player_matches
        .retain(|l| players.iter().any(|p| p.id == l.player_id));

    let overview = get_player_stats_overview_internal(&state_of(players, stats), "m-8").unwrap();

    assert!(!overview.percentile_eligible);
    assert_eq!(overview.no_percentile, Some(NoPercentile::TooFewPeers));
    assert_eq!(overview.metrics.shots.percentile, None);
    assert!(overview.metrics.shots.total > 0, "his own figures stay");
}

/// Given a midfielder with the fewest fouls and one with the most
/// Then the cleaner one ranks higher.
#[test]
fn fewer_fouls_rank_higher() {
    let (players, stats) = midfielders();
    let state = state_of(players, stats);

    let clean = get_player_stats_overview_internal(&state, "m-11").unwrap();
    let dirty = get_player_stats_overview_internal(&state, "m-0").unwrap();

    assert_eq!(clean.metrics.fouls_committed.percentile, Some(96));
    assert_eq!(dirty.metrics.fouls_committed.percentile, Some(4));
}

/// Given a player at no club
/// When his overview is read
/// Then there is no peer group and no percentile, rather than a ranking against strangers, and his
/// career totals are shown.
#[test]
fn a_player_without_a_league_has_no_percentiles() {
    let (mut players, stats) = midfielders();
    players[9].team_id = None;

    let overview = get_player_stats_overview_internal(&state_of(players, stats), "m-9").unwrap();

    assert!(overview.peer_group.is_none());
    assert_eq!(overview.no_percentile, Some(NoPercentile::NoLeague));
    assert!(!overview.percentile_eligible);
    assert_eq!(overview.metrics.shots.total, 45);
    assert_eq!(overview.metrics.shots.percentile, None);
}

/// Given lines of a second yellow as each engine records it, and a single booking
/// When the player's match history is read
/// Then each second yellow is a sending-off and the booking is not.
#[test]
fn a_second_yellow_in_the_match_history_is_a_dismissal() {
    let mut stats = StatsState::default();
    for (fixture, yellow, red) in [("classic", 2u8, 0u8), ("m12", 2, 1), ("booked", 1, 0)] {
        let mut line = league_line("player-1", "league-1", 1, 1);
        line.fixture_id = fixture.to_string();
        line.yellow_cards = yellow;
        line.red_cards = red;
        stats.player_matches.push(line);
    }
    let state = StateManager::new();
    state.set_stats_state(stats);

    let history = get_player_match_history_internal(&state, "player-1", None).unwrap();

    let reds = |fixture: &str| {
        history
            .iter()
            .find(|h| h.fixture_id == fixture)
            .map(|h| h.red_cards)
    };
    assert_eq!(reds("classic"), Some(1));
    assert_eq!(reds("m12"), Some(1));
    assert_eq!(reds("booked"), Some(0));
}

fn state_with_player_one_on_the_roster_or_archived(archived: bool) -> StateManager {
    let player = make_player("player-1", "team-1", Position::Striker);
    let peer = make_player("player-2", "team-1", Position::Striker);
    let mut game = make_game(vec![player.clone(), peer]);
    if archived {
        let mut retired = player;
        retired.retired = true;
        retired.team_id = None;
        game.players.retain(|candidate| candidate.id != "player-1");
        game.retired_players
            .push(domain::retired_player::RetiredPlayer::from_player(
                &retired,
                "2025-06-30",
                2025,
            ));
    }
    let state = StateManager::new();
    state.set_game(game);
    state.set_stats_state(sample_stats_state());
    state
}

/// Given a retiree who has left the roster for the archive and whose matches are on record,
/// when his stats overview is requested, then it has his totals and rates but no peer group
/// and no percentiles: he has no club, so there is no league to rank him in.
#[test]
fn an_archived_retiree_has_totals_and_rates_but_no_peer_group() {
    let on_roster = get_player_stats_overview_internal(
        &state_with_player_one_on_the_roster_or_archived(false),
        "player-1",
    )
    .unwrap();

    let archived = get_player_stats_overview_internal(
        &state_with_player_one_on_the_roster_or_archived(true),
        "player-1",
    )
    .unwrap();

    assert!(on_roster.metrics.shots.total > 0);
    assert_eq!(archived.no_percentile, Some(NoPercentile::NoLeague));
    assert_eq!(archived.metrics.shots.total, on_roster.metrics.shots.total);
    assert_eq!(archived.metrics.shots.per90, on_roster.metrics.shots.per90);
    assert!(archived.peer_group.is_none());
    assert_eq!(archived.metrics.shots.percentile, None);
}

/// Given an id that is neither on the roster nor in the archive, when his overview is requested,
/// then the player-not-found key comes back.
#[test]
fn a_stranger_has_no_stats_overview() {
    let error = get_player_stats_overview_internal(
        &state_with_player_one_on_the_roster_or_archived(true),
        "player-nobody",
    )
    .unwrap_err();

    assert_eq!(error, "be.error.playerNotFound");
}

/// One player's line in a match of a season, with numbers that differ from match to match.
fn career_line(player: &str, season: u32, matchday: u32) -> PlayerMatchStatsRecord {
    let wobble = ((season + matchday) % 5) as u8;
    PlayerMatchStatsRecord {
        fixture_id: format!("fixture-{season}-{matchday}"),
        season,
        matchday,
        date: format!("{season}-09-{matchday:02}"),
        player_id: player.to_string(),
        minutes_played: 60 + wobble * 7,
        shots: 1 + wobble,
        shots_on_target: wobble / 2,
        passes_completed: 20 + wobble,
        passes_attempted: 30,
        tackles_won: 1 + wobble % 3,
        interceptions: wobble,
        fouls_committed: wobble % 2,
        ..sample_stats_state().player_matches[0].clone()
    }
}

fn career_team_line(season: u32, matchday: u32) -> TeamMatchStatsRecord {
    let wobble = ((season + matchday) % 4) as u8;
    TeamMatchStatsRecord {
        coverage: Default::default(),
        fixture_id: format!("fixture-{season}-{matchday}"),
        season,
        matchday,
        date: format!("{season}-09-{matchday:02}"),
        team_id: "team-1".to_string(),
        goals_for: wobble,
        goals_against: 3 - wobble,
        possession_pct: 40 + wobble * 5,
        shots: 8 + u16::from(wobble),
        ..sample_team_stats_state().team_matches[0].clone()
    }
}

/// Given ten seasons of lines for a player, his peers and a team,
/// When the statistics are read from a history that kept every line and from the same history
///      played out match by match (which folds seasons beyond the five kept into totals),
/// Then the player overview, the team overview and the recent-matches lists are identical: the
///      fold removed lines, and nothing a screen shows.
#[test]
fn folded_seasons_change_nothing_a_screen_shows() {
    let mut everything = Vec::new();
    let mut teams = Vec::new();
    for season in 2030..2040 {
        for matchday in 1..=6 {
            for player in ["player-1", "player-2", "player-3"] {
                everything.push(career_line(player, season, matchday));
            }
            teams.push(career_team_line(season, matchday));
        }
    }
    let mut played_out = StatsState::default();
    for (index, line) in everything.chunks(3).enumerate() {
        played_out.append(StatsState::with_lines(
            line.to_vec(),
            vec![teams[index].clone()],
        ));
    }
    let kept_all = StatsState::with_lines(everything, teams);
    assert_eq!(
        played_out.player_matches.len(),
        5 * 6 * 3,
        "five of ten seasons are kept"
    );
    assert_eq!(kept_all.player_matches.len(), 10 * 6 * 3);

    let read = |stats: StatsState| {
        let peers = |id| make_player(id, "team-1", Position::Striker);
        let state = StateManager::new();
        state.set_game(make_game(vec![
            peers("player-1"),
            peers("player-2"),
            peers("player-3"),
        ]));
        state.set_stats_state(stats);
        (
            serde_json::to_value(get_player_stats_overview_internal(&state, "player-1").unwrap())
                .unwrap(),
            serde_json::to_value(get_team_stats_overview_internal(&state, "team-1").unwrap())
                .unwrap(),
            serde_json::to_value(
                get_player_match_history_internal(&state, "player-1", Some(5)).unwrap(),
            )
            .unwrap(),
            serde_json::to_value(
                get_team_match_history_internal(&state, "team-1", Some(5)).unwrap(),
            )
            .unwrap(),
        )
    };

    assert_eq!(read(played_out), read(kept_all));
}

/// Given a midfielder one minute short of the 450 the ranking asks
/// When his card and a peer's are read
/// Then he has no percentile, for too few minutes, and is not counted among the peers either.
#[test]
fn a_player_a_minute_short_is_neither_ranked_nor_counted() {
    let (players, mut stats) = midfielders();
    stats
        .player_matches
        .iter_mut()
        .find(|l| l.player_id == "m-0")
        .expect("a line")
        .minutes_played = 89;
    let state = state_of(players, stats);

    let short = get_player_stats_overview_internal(&state, "m-0").unwrap();
    let peer = get_player_stats_overview_internal(&state, "m-9").unwrap();

    assert_eq!(short.no_percentile, Some(NoPercentile::TooFewMinutes));
    assert_eq!(short.metrics.shots.percentile, None);
    assert_eq!(peer.peer_group.map(|g| g.peers), Some(11));
}

/// Given a midfielder none of whose matches had their detail recorded
/// Then his card says it was not measured, not that he played too little.
#[test]
fn an_unmeasured_player_is_told_apart_from_a_short_one() {
    let (players, mut stats) = midfielders();
    let his: Vec<String> = stats
        .player_matches
        .iter()
        .filter(|l| l.player_id == "m-0")
        .map(|l| l.fixture_id.clone())
        .collect();
    for line in stats
        .team_matches
        .iter_mut()
        .filter(|l| his.contains(&l.fixture_id))
    {
        line.shots = 0;
        line.shots_on_target = 0;
        line.passes_completed = 0;
        line.passes_attempted = 0;
        line.tackles_won = 0;
        line.interceptions = 0;
        line.fouls_committed = 0;
    }

    let overview = get_player_stats_overview_internal(&state_of(players, stats), "m-0").unwrap();

    assert_eq!(overview.no_percentile, Some(NoPercentile::NotMeasured));
}

// --- the career's passes: by definition, never pooled -------------------------------------------

/// A match of a season no league table holds (so the card reads the career, unranked) in which
/// `player-1` made `completed` of `attempted` passes, its team line recording `coverage`.
fn career_match(
    stats: &mut StatsState,
    fixture: &str,
    coverage: domain::stats::MatchCoverage,
    completed: u8,
    attempted: u8,
) {
    let template = sample_stats_state().player_matches[0].clone();
    stats.player_matches.push(PlayerMatchStatsRecord {
        fixture_id: fixture.to_string(),
        season: 2024,
        competition_id: String::new(),
        minutes_played: 90,
        passes_completed: completed,
        passes_attempted: attempted,
        ..template
    });
    stats.team_matches.push(TeamMatchStatsRecord {
        fixture_id: fixture.to_string(),
        season: 2024,
        competition_id: String::new(),
        team_id: "team-1".to_string(),
        coverage,
        ..sample_team_stats_state().team_matches[0].clone()
    });
}

fn career_overview(stats: StatsState) -> super::dto::PlayerStatsOverviewDto {
    let state = StateManager::new();
    state.set_game(make_game(vec![make_player(
        "player-1",
        "team-1",
        Position::Striker,
    )]));
    state.set_stats_state(stats);
    get_player_stats_overview_internal(&state, "player-1").unwrap()
}

/// Given a career of two classic matches and one managed match,
/// When the profile is read,
/// Then no pooled count or rate is given: each definition is shown with its own figures.
#[test]
fn a_career_across_both_engines_is_shown_by_definition_and_not_pooled() {
    use domain::stats::MatchCoverage;
    let mut stats = StatsState::default();
    career_match(&mut stats, "a", MatchCoverage::CLASSIC, 20, 25);
    career_match(&mut stats, "b", MatchCoverage::CLASSIC, 18, 24);
    career_match(&mut stats, "c", MatchCoverage::SPATIAL, 180, 230);

    let passes = career_overview(stats).metrics.passes;

    assert_eq!((passes.completed, passes.attempted), (0, 0));
    assert_eq!(passes.accuracy, None);
    assert_eq!(passes.family, None);
    let split: Vec<(&str, u32, u32)> = passes
        .split
        .iter()
        .map(|figures| {
            (
                figures.family.as_str(),
                figures.completed,
                figures.attempted,
            )
        })
        .collect();
    assert_eq!(split, [("chain", 38, 49), ("spatial", 180, 230)]);
    assert_eq!(passes.unattributed_attempted, 0);
}

/// Given a career of one definition, Then its figures are given and the definition named.
#[test]
fn a_career_of_one_definition_keeps_its_figures_and_names_it() {
    use domain::stats::MatchCoverage;
    let mut stats = StatsState::default();
    career_match(&mut stats, "a", MatchCoverage::SPATIAL, 20, 25);
    career_match(&mut stats, "b", MatchCoverage::SPATIAL, 30, 35);

    let passes = career_overview(stats).metrics.passes;

    assert_eq!((passes.completed, passes.attempted), (50, 60));
    assert_eq!(passes.family.as_deref(), Some("spatial"));
    assert!(passes.accuracy.is_some());
}

/// Given the same two matches with their engine tags swapped, Then the figures follow the tags.
#[test]
fn a_careers_definitions_follow_the_tags_not_the_numbers() {
    use domain::stats::MatchCoverage;
    let mut stats = StatsState::default();
    career_match(&mut stats, "a", MatchCoverage::SPATIAL, 20, 25);
    career_match(&mut stats, "b", MatchCoverage::CLASSIC, 180, 230);

    let passes = career_overview(stats).metrics.passes;

    let attempted = |family: &str| {
        passes
            .split
            .iter()
            .find(|figures| figures.family == family)
            .map(|figures| figures.attempted)
    };
    assert_eq!(attempted("spatial"), Some(25));
    assert_eq!(attempted("chain"), Some(230));
}

/// Given passes folded away before definitions were recorded (totals with no definition) beside a
///       classic match still on record,
/// Then the classic figures are not topped up with them: they are counted as unattributed, and the
///      headline figures are withheld because the career is not all of one known definition.
#[test]
fn folded_passes_with_no_definition_are_unattributed_not_added() {
    use domain::stats::{MatchCoverage, PlayerStatsTotals};
    let mut stats = StatsState::default();
    career_match(&mut stats, "a", MatchCoverage::CLASSIC, 20, 25);
    stats.player_totals.push(PlayerStatsTotals {
        player_id: "player-1".to_string(),
        minutes_played: 900,
        passes_completed: 240,
        passes_attempted: 300,
        ..Default::default()
    });

    let passes = career_overview(stats).metrics.passes;

    assert_eq!((passes.completed, passes.attempted), (0, 0));
    assert_eq!(passes.accuracy, None);
    assert_eq!(passes.unattributed_attempted, 300);
    assert_eq!(passes.split.len(), 1);
    assert_eq!(passes.split[0].attempted, 25);
}

/// Given a player who made no pass in a match whose engine recorded passes, Then it is a measured
///       zero: the definition is named with no attempts and no rate.
#[test]
fn a_measured_zero_career_is_named_with_no_rate() {
    use domain::stats::MatchCoverage;
    let mut stats = StatsState::default();
    career_match(&mut stats, "a", MatchCoverage::SPATIAL, 0, 0);

    let passes = career_overview(stats).metrics.passes;

    assert_eq!(passes.family.as_deref(), Some("spatial"));
    assert_eq!((passes.attempted, passes.accuracy), (0, None));
}

/// Given a match whose engine recorded no player passes, Then nothing is claimed for it.
#[test]
fn an_unmeasured_career_names_no_definition() {
    use domain::stats::MatchCoverage;
    let mut stats = StatsState::default();
    let none =
        MatchCoverage::from_bits(MatchCoverage::SPATIAL.bits() & !MatchCoverage::PLAYER_PASSES);
    career_match(&mut stats, "a", none, 0, 0);

    let passes = career_overview(stats).metrics.passes;

    assert_eq!(passes.family, None);
    assert!(passes.split.is_empty());
}
