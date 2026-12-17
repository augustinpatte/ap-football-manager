use domain::stats::StatsState;
use ofm_core::analysis::comparison::{compare, ComparedPlayer};
use ofm_core::analysis::identity::CompetitionIndex;
use ofm_core::analysis::match_review::{review_of, MatchReview};
use ofm_core::analysis::players::{self, PlayerStatistics, PlayerStatsQuery};
use ofm_core::analysis::preview::{next_fixture, report_on, OpponentReport};
use ofm_core::analysis::team::{analyse, season_for, AnalysisQuery, TeamAnalysis};
use ofm_core::game::Game;
use ofm_core::state::StateManager;

use super::shared::ensure_team_exists;

/// The records needed to name the competition of `season`'s lines, read only when some line of the
/// season was written before lines named it.
pub(super) fn competition_index(game: &Game, stats: &StatsState, season: u32) -> CompetitionIndex {
    let unnamed = stats
        .team_matches
        .iter()
        .any(|l| l.season == season && l.competition_id.is_empty());
    if unnamed {
        CompetitionIndex::of_season(game, season)
    } else {
        CompetitionIndex::default()
    }
}

/// Reads the game and the recorded lines in place, without copying either. The game lock is taken
/// before the statistics lock, the order every reader of both keeps.
pub(super) fn read_records<T>(
    state: &StateManager,
    read: impl FnOnce(&Game, &StatsState) -> T,
) -> Result<T, String> {
    state
        .get_game(|game| {
            let empty = StatsState::default();
            let mut read = Some(read);
            state
                .get_stats_state(|stats| read.take().map(|read| read(game, stats)))
                .flatten()
                .or_else(|| read.take().map(|read| read(game, &empty)))
        })
        .flatten()
        .ok_or_else(|| "be.error.noActiveGameSession".to_string())
}

/// The analysis of one team, read from the recorded lines in place. `None` when the team has no
/// recorded match, which is not an error: a new club has none.
pub fn get_team_analysis_internal(
    state: &StateManager,
    query: &AnalysisQuery,
) -> Result<Option<TeamAnalysis>, String> {
    ensure_team_exists(state, &query.team_id)?;
    read_records(state, |game, stats| {
        let season = season_for(&stats.team_matches, &query.team_id, query.season)?;
        let index = competition_index(game, stats, season);
        analyse(&stats.team_matches, &index, query)
    })
}

/// The players' table of a club or a competition. `None` when nobody of it has a recorded match.
pub fn get_player_statistics_internal(
    state: &StateManager,
    query: &PlayerStatsQuery,
) -> Result<Option<PlayerStatistics>, String> {
    ensure_team_exists(state, &query.team_id)?;
    read_records(state, |game, stats| {
        let season = players::season_for(&stats.player_matches, query)?;
        let index = competition_index(game, stats, season);
        players::analyse(
            game,
            &stats.player_matches,
            &stats.team_matches,
            &index,
            query,
        )
    })
}

/// What is known of a club before a match; without one named, of the manager's next opponent.
/// `None` when there is no such opponent.
pub fn get_opponent_report_internal(
    state: &StateManager,
    team_id: Option<&str>,
) -> Result<Option<OpponentReport>, String> {
    if let Some(team_id) = team_id {
        ensure_team_exists(state, team_id)?;
    }
    read_records(state, |game, stats| {
        let manager = game.manager.team_id.as_deref();
        let club = match team_id {
            Some(club) => club.to_string(),
            None => {
                let next = next_fixture(game)?;
                if Some(next.home_team_id.as_str()) == manager {
                    next.away_team_id.clone()
                } else {
                    next.home_team_id.clone()
                }
            }
        };
        let season = season_for(&stats.team_matches, &club, None).unwrap_or_default();
        let index = competition_index(game, stats, season);
        report_on(
            game,
            &stats.team_matches,
            &stats.player_matches,
            &index,
            &club,
        )
    })
}

/// One finished match explained from its record. `None` when nothing holds a result for it.
pub fn get_match_analysis_internal(
    state: &StateManager,
    fixture_id: &str,
) -> Result<Option<MatchReview>, String> {
    read_records(state, |game, stats| {
        review_of(game, &stats.team_matches, &stats.player_matches, fixture_id)
    })
}

/// The players asked for, side by side, each as far as the manager may read him.
pub fn compare_players_internal(
    state: &StateManager,
    player_ids: &[String],
) -> Result<Vec<ComparedPlayer>, String> {
    read_records(state, |game, stats| {
        compare(game, &stats.player_matches, &stats.team_matches, player_ids)
    })
}

#[cfg(test)]
mod tests {
    use domain::league::FixtureCompetition;
    use domain::stats::{StatsState, TeamMatchStatsRecord};
    use ofm_core::analysis::team::AnalysisQuery;
    use ofm_core::analysis::CompetitionScope;

    use super::{
        compare_players_internal, get_match_analysis_internal, get_opponent_report_internal,
        get_player_statistics_internal, get_team_analysis_internal,
    };
    use crate::commands::season::tests::completed_checkpoint;

    fn line(team: &str, day: u32, goals: (u8, u8)) -> TeamMatchStatsRecord {
        TeamMatchStatsRecord {
            coverage: Default::default(),
            fixture_id: format!("{team}-{day}"),
            season: 2025,
            matchday: day,
            date: format!("2025-09-{day:02}"),
            competition: FixtureCompetition::League,
            competition_id: String::new(),
            team_id: team.into(),
            opponent_team_id: "away".into(),
            home_team_id: team.into(),
            away_team_id: "away".into(),
            goals_for: goals.0,
            goals_against: goals.1,
            possession_pct: 55,
            shots: 12,
            shots_on_target: 6,
            passes_completed: 300,
            passes_attempted: 400,
            tackles_won: 10,
            interceptions: 5,
            fouls_committed: 8,
            yellow_cards: 0,
            red_cards: 0,
        }
    }

    fn state_with_lines(lines: Vec<TeamMatchStatsRecord>) -> ofm_core::state::StateManager {
        let state = ofm_core::state::StateManager::new();
        state.set_game(completed_checkpoint());
        state.set_stats_state(StatsState::with_lines(Vec::new(), lines));
        state
    }

    fn ask(team: &str) -> AnalysisQuery {
        AnalysisQuery {
            team_id: team.into(),
            competition: CompetitionScope::League,
            ..AnalysisQuery::default()
        }
    }

    /// Given recorded lines in the stats state and a loaded game
    /// When the analysis is asked through the shared command body
    /// Then it reads the lines of that team and no other, in place, and says so in its answer.
    #[test]
    fn the_command_reads_the_recorded_lines_of_the_team_asked_for() {
        let state = state_with_lines(vec![
            line("home", 1, (2, 0)),
            line("home", 2, (0, 1)),
            line("away", 1, (9, 9)),
        ]);
        let answer = get_team_analysis_internal(&state, &ask("home"))
            .unwrap()
            .unwrap();
        assert_eq!(answer.team_id, "home");
        assert_eq!((answer.summary.played, answer.summary.goals_for), (2, 2));
        assert_eq!(answer.seasons_available, [2025]);
    }

    /// Given lines recorded before lines named their competition, whose fixtures the loaded game
    /// still holds
    /// When the analysis is asked through the command body
    /// Then the division is found from those records and the club is compared within it.
    #[test]
    fn an_old_line_is_placed_in_its_division_from_the_game_s_own_fixtures() {
        let mut game = completed_checkpoint();
        let mut league = domain::league::League {
            id: "div".into(),
            season: 2025,
            ..Default::default()
        };
        let mut lines = Vec::new();
        for day in 1..=5 {
            for team in ["home", "away"] {
                let record = line(team, day, (1, 0));
                league.fixtures.push(domain::league::Fixture {
                    id: record.fixture_id.clone(),
                    home_team_id: record.home_team_id.clone(),
                    away_team_id: record.away_team_id.clone(),
                    competition: FixtureCompetition::League,
                    ..Default::default()
                });
                lines.push(record);
            }
        }
        game.competitions = vec![league];
        let state = ofm_core::state::StateManager::new();
        state.set_game(game);
        state.set_stats_state(StatsState::with_lines(Vec::new(), lines));

        let answer = get_team_analysis_internal(&state, &ask("home"))
            .unwrap()
            .unwrap();

        let standing = answer.standing.expect("a division standing");
        assert_eq!(standing.cohort.competition_id.as_deref(), Some("div"));
    }

    /// Given a club with no recorded match, an unknown club and no loaded game
    /// Then the first has no analysis (not an error), the second is refused with its key, and the
    ///   third with the session key.
    #[test]
    fn a_new_club_has_none_an_unknown_one_is_refused() {
        let state = state_with_lines(vec![line("home", 1, (1, 0))]);
        assert!(get_team_analysis_internal(&state, &ask("away"))
            .unwrap()
            .is_none());
        assert_eq!(
            get_team_analysis_internal(&state, &ask("ghost")).unwrap_err(),
            "be.error.teamNotFound"
        );
        let empty = ofm_core::state::StateManager::new();
        assert_eq!(
            get_team_analysis_internal(&empty, &ask("home")).unwrap_err(),
            "be.error.noActiveGameSession"
        );
    }

    /// Given the query as the screen sends it (camelCase, parts left out)
    /// Then it reads, with the missing parts at their defaults.
    #[test]
    fn the_query_reads_as_the_screen_sends_it() {
        let query: AnalysisQuery = serde_json::from_str(
            r#"{"teamId":"home","competition":"cup","venue":"away","last":10}"#,
        )
        .unwrap();
        assert_eq!(query.team_id, "home");
        assert_eq!(query.season, None);
        assert_eq!(query.last, Some(10));
        let bare: AnalysisQuery = serde_json::from_str(r#"{"teamId":"home"}"#).unwrap();
        assert_eq!(bare.competition, CompetitionScope::Competitive);
    }

    /// Given a loaded career with recorded lines
    /// When the players' table, the opponent report, a match analysis and a comparison are asked
    ///   through the command bodies
    /// Then each answers from those records, and none of them changes the game or its statistics.
    #[test]
    fn the_read_commands_answer_and_change_nothing() {
        use ofm_core::analysis::players::PlayerStatsQuery;
        let state = state_with_lines(vec![line("home", 1, (2, 0)), line("away", 1, (0, 2))]);
        let snapshot = || {
            (
                state
                    .get_game(|g| serde_json::to_string(g).unwrap())
                    .unwrap(),
                state
                    .get_stats_state(|s| serde_json::to_string(s).unwrap())
                    .unwrap(),
                state.get_game(|g| g.state_revision).unwrap(),
            )
        };
        let before = snapshot();

        let table = get_player_statistics_internal(
            &state,
            &PlayerStatsQuery {
                team_id: "home".into(),
                ..PlayerStatsQuery::default()
            },
        )
        .unwrap();
        assert!(table.is_none(), "no player line was recorded");
        let report = get_opponent_report_internal(&state, Some("away"))
            .unwrap()
            .unwrap();
        assert_eq!(report.team_id, "away");
        let review = get_match_analysis_internal(&state, "home-1")
            .unwrap()
            .unwrap();
        assert_eq!((review.home.goals, review.away.goals), (2, 0));
        assert!(get_match_analysis_internal(&state, "nothing")
            .unwrap()
            .is_none());
        let id = state.get_game(|g| g.players[0].id.clone()).unwrap();
        let compared = compare_players_internal(&state, std::slice::from_ref(&id)).unwrap();
        assert_eq!(compared[0].player_id, id);

        assert_eq!(snapshot(), before);
    }

    /// Given a recorded player line of the club
    /// When the players' table is asked through the command body
    /// Then it has that player's row.
    #[test]
    fn the_players_command_returns_the_recorded_rows() {
        use domain::stats::PlayerMatchStatsRecord;
        use ofm_core::analysis::players::PlayerStatsQuery;
        let state = ofm_core::state::StateManager::new();
        state.set_game(completed_checkpoint());
        let id = state.get_game(|g| g.players[0].id.clone()).unwrap();
        let played = PlayerMatchStatsRecord {
            fixture_id: "home-1".into(),
            season: 2025,
            matchday: 1,
            date: "2025-09-01".into(),
            competition: FixtureCompetition::League,
            competition_id: "div".into(),
            player_id: id.clone(),
            team_id: "home".into(),
            opponent_team_id: "away".into(),
            home_team_id: "home".into(),
            away_team_id: "away".into(),
            home_goals: 2,
            away_goals: 0,
            minutes_played: 90,
            goals: 2,
            assists: 0,
            shots: 3,
            shots_on_target: 2,
            passes_completed: 10,
            passes_attempted: 12,
            tackles_won: 1,
            interceptions: 0,
            fouls_committed: 0,
            yellow_cards: 0,
            red_cards: 0,
            rating: 8.0,
        };
        state.set_stats_state(StatsState::with_lines(vec![played], Vec::new()));
        let table = get_player_statistics_internal(
            &state,
            &PlayerStatsQuery {
                team_id: "home".into(),
                ..PlayerStatsQuery::default()
            },
        )
        .unwrap()
        .unwrap();
        assert_eq!(
            (table.rows[0].player_id.as_str(), table.rows[0].goals),
            (id.as_str(), 2)
        );
    }

    /// Given no loaded game
    /// Then each read says so with its key, and an unknown club is refused.
    #[test]
    fn without_a_game_or_a_club_the_reads_are_refused() {
        let empty = ofm_core::state::StateManager::new();
        assert_eq!(
            compare_players_internal(&empty, &[]).unwrap_err(),
            "be.error.noActiveGameSession"
        );
        assert_eq!(
            get_match_analysis_internal(&empty, "x").unwrap_err(),
            "be.error.noActiveGameSession"
        );
        let state = state_with_lines(Vec::new());
        assert_eq!(
            get_opponent_report_internal(&state, Some("ghost")).unwrap_err(),
            "be.error.teamNotFound"
        );
    }
}
