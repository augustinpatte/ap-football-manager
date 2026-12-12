//! Whether a player off a club's senior list ever plays for it (GAMEPLAY9 A3.4).
//!
//! An unregistered professional is under contract and trains, but he is in no part of the matchday
//! squad: not the eleven, not the bench, not an emergency recall. Unit tests cover the selection
//! functions one by one; this watches the matches the game actually played. Each day it remembers
//! who was unregistered at a club when the day ended, and the next day's match lines are held
//! against that: a player who was off his club's list the night before and played for that same
//! club is a violation. (A player bought or loaned out in between plays for another club and is not
//! one; one registered during the day, which no routine does before the matches, would have to
//! have changed role at the start of the day, which the end-of-day snapshot would show.)

use std::collections::HashMap;

use domain::player::SquadRole;
use domain::stats::StatsState;
use ofm_core::game::Game;

use crate::driver::SeasonObserver;

/// One appearance by a player who was off the list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Violation {
    pub player_id: String,
    pub team_id: String,
    pub fixture_id: String,
    pub date: String,
}

#[derive(Default)]
pub struct UnregisteredNeverPlay {
    /// player id -> club, for everyone unregistered when the previous day ended.
    unregistered: HashMap<String, String>,
    /// Appearances captured today, checked when the day ends.
    appearances: Vec<(String, String, String, String)>,
    violations: Vec<Violation>,
    /// How many appearances were checked, so a run that saw none cannot pass for a clean one.
    checked: usize,
    /// How many unregistered players there were at the end of the last day.
    watched: usize,
}

impl UnregisteredNeverPlay {
    pub fn new(game: &Game) -> Self {
        let mut watch = Self::default();
        watch.snapshot(game);
        watch
    }

    fn snapshot(&mut self, game: &Game) {
        self.unregistered = game
            .players
            .iter()
            .filter(|player| player.squad_role == SquadRole::Unregistered && !player.retired)
            .filter_map(|player| Some((player.id.clone(), player.team_id.clone()?)))
            .collect();
        self.watched = self.unregistered.len();
    }

    pub fn violations(&self) -> &[Violation] {
        &self.violations
    }

    pub fn appearances_checked(&self) -> usize {
        self.checked
    }

    /// Unregistered players the watch held appearances against on its last day.
    pub fn unregistered_watched(&self) -> usize {
        self.watched
    }

    pub fn is_clean(&self) -> bool {
        self.violations.is_empty()
    }
}

impl SeasonObserver for UnregisteredNeverPlay {
    fn on_stats_captured(&mut self, stats: &StatsState) {
        for line in stats
            .player_matches
            .iter()
            .filter(|line| line.minutes_played > 0)
        {
            self.appearances.push((
                line.player_id.clone(),
                line.team_id.clone(),
                line.fixture_id.clone(),
                line.date.clone(),
            ));
        }
    }

    fn on_day_end(&mut self, game: &Game, _season: u32, _day: u32) {
        for (player_id, team_id, fixture_id, date) in std::mem::take(&mut self.appearances) {
            self.checked += 1;
            if self.unregistered.get(&player_id) == Some(&team_id) {
                self.violations.push(Violation {
                    player_id,
                    team_id,
                    fixture_id,
                    date,
                });
            }
        }
        self.snapshot(game);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use domain::stats::PlayerMatchStatsRecord;

    fn line(player: &str, club: &str, minutes: u8) -> PlayerMatchStatsRecord {
        PlayerMatchStatsRecord {
            fixture_id: "fx".to_string(),
            season: 2033,
            matchday: 1,
            date: "2033-08-20".to_string(),
            competition: domain::league::FixtureCompetition::League,
            competition_id: String::new(),
            player_id: player.to_string(),
            team_id: club.to_string(),
            opponent_team_id: "other".to_string(),
            home_team_id: club.to_string(),
            away_team_id: "other".to_string(),
            home_goals: 0,
            away_goals: 0,
            minutes_played: minutes,
            goals: 0,
            assists: 0,
            shots: 0,
            shots_on_target: 0,
            passes_completed: 0,
            passes_attempted: 0,
            tackles_won: 0,
            interceptions: 0,
            fouls_committed: 0,
            yellow_cards: 0,
            red_cards: 0,
            rating: 6.0,
        }
    }

    fn captured(lines: Vec<PlayerMatchStatsRecord>) -> StatsState {
        StatsState {
            player_matches: lines,
            ..Default::default()
        }
    }

    /// Given a player who was unregistered at a club the night before
    /// When a match line shows him playing for that club
    /// Then the watch reports a violation; for another club, or without minutes, it does not.
    #[test]
    fn an_appearance_by_a_player_off_the_list_is_a_violation() {
        let mut watch = UnregisteredNeverPlay::default();
        watch
            .unregistered
            .insert("p1".to_string(), "club-a".to_string());
        watch.on_stats_captured(&captured(vec![
            line("p1", "club-a", 90),
            line("p1", "club-b", 90),
            line("p1", "club-a", 0),
        ]));
        let game = Game::new(
            ofm_core::clock::GameClock::new(chrono::Utc::now()),
            domain::manager::Manager::new(
                "m".into(),
                "A".into(),
                "B".into(),
                "1980-01-01".into(),
                "ENG".into(),
            ),
            vec![],
            vec![],
            vec![],
            vec![],
        );
        watch.on_day_end(&game, 1, 1);
        assert_eq!(watch.violations().len(), 1);
        assert_eq!(watch.violations()[0].team_id, "club-a");
        assert_eq!(watch.appearances_checked(), 2);
    }
}
