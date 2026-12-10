//! What the live match says about the occasion: whether one is under way, whether it has kicked
//! off, whether it is stopped at half time, and who is in the dressing room. Read from the match
//! sessions themselves, never from the interface.

use ofm_core::live_match_manager::MatchMode;
use ofm_core::state::StateManager;

/// The manager's side of a match stopped at half time.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HalfTime {
    pub goals_for: u32,
    pub goals_against: u32,
    /// Players in the dressing room: on the pitch or on the bench, and not sent off.
    pub present: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LiveFacts {
    pub competition_id: String,
    pub fixture_id: String,
    /// The manager watches, or the match is simulated without him: he cannot speak to either side.
    pub spectator: bool,
    /// The match has been selected and has not kicked off.
    pub before_kickoff: bool,
    pub half_time: Option<HalfTime>,
}

/// The live match, if there is one. `user_team_id` says which side of it the manager is on.
pub fn read(state: &StateManager, user_team_id: &str) -> Option<LiveFacts> {
    let managed_started = state.with_interactive_match(|_| ()).is_some();
    let classic = state.with_live_match(|session| {
        let user_is_home = session.home_team_id == user_team_id;
        let user_is_away = session.away_team_id == user_team_id;
        let snapshot = session.snapshot();
        let half_time = (format!("{:?}", snapshot.phase) == "HalfTime"
            && (user_is_home || user_is_away))
            .then(|| {
                let (team, bench, goals_for, goals_against) = if user_is_home {
                    (
                        &snapshot.home_team,
                        &snapshot.home_bench,
                        snapshot.home_score,
                        snapshot.away_score,
                    )
                } else {
                    (
                        &snapshot.away_team,
                        &snapshot.away_bench,
                        snapshot.away_score,
                        snapshot.home_score,
                    )
                };
                HalfTime {
                    goals_for: u32::from(goals_for),
                    goals_against: u32::from(goals_against),
                    present: team
                        .players
                        .iter()
                        .chain(bench.iter())
                        .map(|p| p.id.clone())
                        .collect(),
                }
            });
        LiveFacts {
            competition_id: session.competition_id.clone(),
            fixture_id: session.fixture_id.clone(),
            spectator: session.mode != MatchMode::Live || !(user_is_home || user_is_away),
            before_kickoff: format!("{:?}", snapshot.phase) == "PreKickOff",
            half_time,
        }
    })?;
    let managed = state
        .with_interactive_match(|m| m.half_time_facts())
        .flatten()
        .map(|facts| HalfTime {
            goals_for: facts.goals_for,
            goals_against: facts.goals_against,
            present: facts.present,
        });
    Some(LiveFacts {
        // A managed match is already under way, whatever the classic session says of it.
        before_kickoff: classic.before_kickoff && !managed_started,
        half_time: managed.or(classic.half_time.filter(|_| !managed_started)),
        ..classic
    })
}
