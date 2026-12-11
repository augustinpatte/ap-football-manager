use ofm_core::state::StateManager;
use ofm_core::team_analysis::{analyse, AnalysisQuery, TeamAnalysis};

use super::shared::ensure_team_exists;

/// The analysis of one team, read from the recorded lines in place (under the lock, no copy of the
/// history). `None` when the team has no recorded match, which is not an error: a new club has none.
pub fn get_team_analysis_internal(
    state: &StateManager,
    query: &AnalysisQuery,
) -> Result<Option<TeamAnalysis>, String> {
    ensure_team_exists(state, &query.team_id)?;
    Ok(state
        .get_stats_state(|stats| analyse(&stats.team_matches, query))
        .flatten())
}

#[cfg(test)]
mod tests {
    use domain::league::FixtureCompetition;
    use domain::stats::{StatsState, TeamMatchStatsRecord};
    use ofm_core::team_analysis::{AnalysisQuery, CompetitionScope};

    use super::get_team_analysis_internal;
    use crate::commands::season::tests::completed_checkpoint;

    fn line(team: &str, day: u32, goals: (u8, u8)) -> TeamMatchStatsRecord {
        TeamMatchStatsRecord {
            fixture_id: format!("{team}-{day}"),
            season: 2025,
            matchday: day,
            date: format!("2025-09-{day:02}"),
            competition: FixtureCompetition::League,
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
