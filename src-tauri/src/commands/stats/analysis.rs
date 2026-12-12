use domain::stats::StatsState;
use ofm_core::analysis::identity::CompetitionIndex;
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

#[cfg(test)]
mod tests {
    use domain::league::FixtureCompetition;
    use domain::stats::{StatsState, TeamMatchStatsRecord};
    use ofm_core::analysis::team::AnalysisQuery;
    use ofm_core::analysis::CompetitionScope;

    use super::get_team_analysis_internal;
    use crate::commands::season::tests::completed_checkpoint;

    fn line(team: &str, day: u32, goals: (u8, u8)) -> TeamMatchStatsRecord {
        TeamMatchStatsRecord {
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
}
