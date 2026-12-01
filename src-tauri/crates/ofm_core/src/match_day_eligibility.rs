//! The club player pool every match-day consumer reads.
use crate::player_rating::natural_ovr;
use domain::player::{Player, Position, SquadRole};
use std::collections::HashMap;

// A healthy eleven plus seven reserves; healthy seniors are never capped.
const MATCH_DAY_POOL_TARGET: usize = 18;

/// Every player on the books of `team_id`, in the order of `players`.
pub(crate) fn club_players<'a>(players: &'a [Player], team_id: &str) -> Vec<&'a Player> {
    players
        .iter()
        .filter(|p| p.team_id.as_deref() == Some(team_id))
        .collect()
}

/// Every club's players, found in one pass, each club's in the order of `players`. Looked up by
/// club, never iterated, so the map's hashing decides nothing.
pub(crate) fn players_by_club(players: &[Player]) -> HashMap<&str, Vec<&Player>> {
    let mut by_club: HashMap<&str, Vec<&Player>> = HashMap::new();
    for player in players {
        if let Some(team_id) = player.team_id.as_deref() {
            by_club.entry(team_id).or_default().push(player);
        }
    }
    by_club
}

/// Where each club's players stand in `players`, found in one pass: owned positions, for work that
/// changes players while it goes (a signing moves a player to a club) and so cannot hold borrows of
/// them. A club's list is in the order of `players`. Looked up by club, never iterated.
pub(crate) fn positions_by_club(players: &[Player]) -> HashMap<String, Vec<usize>> {
    let mut by_club: HashMap<String, Vec<usize>> = HashMap::new();
    for (position, player) in players.iter().enumerate() {
        if let Some(team_id) = player.team_id.as_deref() {
            by_club
                .entry(team_id.to_string())
                .or_default()
                .push(position);
        }
    }
    by_club
}

/// Where the club `team_id`'s players stand in `players`.
pub(crate) fn club_positions(players: &[Player], team_id: &str) -> Vec<usize> {
    players
        .iter()
        .enumerate()
        .filter(|(_, player)| player.team_id.as_deref() == Some(team_id))
        .map(|(position, _)| position)
        .collect()
}

/// In a debug build, panics unless `group` is where the club's players stand in `players` now.
///
/// A group found once and reused (a whole pass's worth of clubs, a matchday's) goes stale the
/// moment a player changes club and nobody finds it again. Every place that reuses one asks this
/// first, so a missed regroup fails the tests that exercise it instead of quietly planning a squad
/// the club no longer has. A release build checks nothing.
pub(crate) fn debug_assert_group_is_current(players: &[Player], team_id: &str, group: &[usize]) {
    debug_assert_eq!(
        group,
        club_positions(players, team_id).as_slice(),
        "the group kept for {team_id} is stale: a player changed club and it was not found again"
    );
}

/// [`eligible_among`] for the club `team_id`, found by scanning `players`.
pub(crate) fn match_day_eligible_players<'a>(
    players: &'a [Player],
    team_id: &str,
) -> Vec<&'a Player> {
    eligible_among(&club_players(players, team_id))
}

/// Healthy seniors, with youth covering a missing keeper before the numeric
/// shortage. In a crisis the treatment room remains available to complete an XI.
/// Call-ups never change the player's squad role. `club` is one club's players.
///
/// A player the club has left off its senior list ([`SquadRole::Unregistered`]) is in no part of
/// this: the emergency call-ups are the academy's and the treatment room's, and an unregistered
/// player is neither. Fielding him would play a man the club has not registered.
pub(crate) fn eligible_among<'a>(club: &[&'a Player]) -> Vec<&'a Player> {
    let (mut eligible, mut youth): (Vec<_>, Vec<_>) = club
        .iter()
        .copied()
        .filter(|p| p.can_play() && p.squad_role != SquadRole::Unregistered)
        .partition(|p| p.squad_role == SquadRole::Senior);
    youth.sort_by(|left, right| {
        natural_ovr(right)
            .total_cmp(&natural_ovr(left))
            .then_with(|| left.id.cmp(&right.id))
    });
    if !eligible
        .iter()
        .any(|p| p.natural_position == Position::Goalkeeper)
        && let Some(index) = youth
            .iter()
            .position(|p| p.natural_position == Position::Goalkeeper)
    {
        eligible.push(youth.remove(index));
    }
    let youth_needed = MATCH_DAY_POOL_TARGET.saturating_sub(eligible.len());
    eligible.extend(youth.into_iter().take(youth_needed));
    // The builder can field injured youth only when a healthy eleven is impossible.
    // Projecting them too ensures that no emergency call-up is invisible in training. A player who
    // is also serving a ban is never one of them: suspension has no emergency exception.
    if eligible.len() < 11 {
        eligible.extend(club.iter().copied().filter(|p| {
            p.injury.is_some()
                && p.suspended_matches == 0
                && p.squad_role != SquadRole::Unregistered
        }));
    }
    eligible
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::test_fixtures::player_at;
    use domain::player::Injury;

    fn ids(players: &[&Player]) -> Vec<String> {
        players.iter().map(|player| player.id.clone()).collect()
    }

    /// Players of three clubs and some free agents, interleaved the way a world stores them.
    fn interleaved_world() -> Vec<Player> {
        let mut players = Vec::new();
        for round in 0..14 {
            for club in ["red", "green", "blue"] {
                players.push(player_at(&format!("{club}-{round}"), club, "2035-06-30"));
            }
            let mut free_agent = player_at(&format!("free-{round}"), "none", "2035-06-30");
            free_agent.team_id = None;
            players.push(free_agent);
        }
        players
    }

    /// Given a world whose clubs' players are interleaved,
    /// When the players are grouped by club in one pass,
    /// Then each club's group is the players a scan for that club finds, in the same order, and
    ///      free agents belong to no group.
    #[test]
    fn grouping_finds_each_clubs_players_in_the_order_scanning_finds_them() {
        let players = interleaved_world();
        let by_club = players_by_club(&players);

        for club in ["red", "green", "blue"] {
            assert_eq!(ids(&by_club[club]), ids(&club_players(&players, club)));
        }
        assert_eq!(by_club.len(), 3);
    }

    /// Given a club short of fit players, with youth and injured players among them,
    /// When its match-day pool is read from the club's group and by scanning the world,
    /// Then the pool is the same players in the same order.
    #[test]
    fn a_pool_built_from_a_clubs_group_is_the_pool_built_by_scanning() {
        let mut players = interleaved_world();
        for (index, player) in players
            .iter_mut()
            .filter(|player| player.team_id.as_deref() == Some("red"))
            .enumerate()
        {
            if index < 9 {
                player.injury = Some(Injury {
                    name: "knock".to_string(),
                    days_remaining: 5,
                });
            } else if index % 2 == 0 {
                player.squad_role = SquadRole::Youth;
            }
        }
        let by_club = players_by_club(&players);

        for club in ["red", "green", "blue"] {
            assert_eq!(
                ids(&eligible_among(&by_club[club])),
                ids(&match_day_eligible_players(&players, club)),
                "{club}"
            );
        }
        // And the pool is the right one, not merely the same one twice. Red is short of fit
        // seniors: its three come first, then its two youngsters cover the shortage, then the
        // nine in the treatment room, in the order they are stored. Green is not short and
        // fields its fit seniors, as they are stored.
        let in_the_pool = |club: &str, rounds: Vec<usize>| -> Vec<String> {
            rounds
                .into_iter()
                .map(|round| format!("{club}-{round}"))
                .collect()
        };
        assert_eq!(
            ids(&eligible_among(&by_club["red"])),
            in_the_pool("red", vec![9, 11, 13, 10, 12, 0, 1, 2, 3, 4, 5, 6, 7, 8])
        );
        assert_eq!(
            ids(&eligible_among(&by_club["green"])),
            in_the_pool("green", (0..14).collect())
        );
        assert!(
            match_day_eligible_players(&players, "red")
                .iter()
                .any(|player| player.injury.is_some()),
            "red is short of fit players, so the pool includes injured ones"
        );
    }

    /// Given a group found before a player left the club and a group found after,
    /// When each is checked against the world,
    /// Then the current group passes.
    #[test]
    fn a_current_group_is_accepted() {
        let mut players = interleaved_world();
        let before = club_positions(&players, "red");
        debug_assert_group_is_current(&players, "red", &before);

        players[before[0]].team_id = Some("blue".to_string());

        debug_assert_group_is_current(&players, "red", &club_positions(&players, "red"));
    }

    /// Given a group found before a player left the club,
    /// When it is reused without being found again,
    /// Then a debug build refuses it.
    #[cfg(debug_assertions)]
    #[test]
    #[should_panic(expected = "the group kept for red is stale")]
    fn a_stale_group_is_refused() {
        let mut players = interleaved_world();
        let before = club_positions(&players, "red");
        players[before[0]].team_id = Some("blue".to_string());

        debug_assert_group_is_current(&players, "red", &before);
    }

    /// A club whose healthy players cannot make an eleven: four are injured, three of the injured
    /// are also serving a ban, and the rest are youth who do not count towards the pool.
    fn a_club_that_cannot_name_a_healthy_eleven() -> Vec<Player> {
        let mut players: Vec<Player> = (0..14)
            .map(|index| player_at(&format!("red-{index}"), "red", "2035-06-30"))
            .collect();
        for (index, player) in players.iter_mut().enumerate() {
            if index < 8 {
                player.injury = Some(Injury {
                    name: "knock".to_string(),
                    days_remaining: 5,
                });
            }
            if index < 3 {
                player.suspended_matches = 1;
            }
        }
        players
    }

    /// Given a club with too few healthy players for an eleven, some injured and some of those
    /// also suspended
    /// When the match-day pool is read
    /// Then the injured are called up to make the numbers, but a player who is also serving a ban
    /// is not: suspension is the one availability rule with no emergency exception.
    #[test]
    fn an_injured_player_who_is_also_suspended_is_not_called_up() {
        let players = a_club_that_cannot_name_a_healthy_eleven();
        let club: Vec<&Player> = players.iter().collect();
        let pool = eligible_among(&club);
        assert!(
            pool.iter().all(|player| player.suspended_matches == 0),
            "a suspended player is in the match-day pool: {:?}",
            ids(&pool)
        );
        assert!(
            pool.iter().any(|player| player.injury.is_some()),
            "the injured were not called up to make the numbers"
        );
    }

    /// Given a club short of healthy seniors with fit unregistered players and unregistered players
    /// in the treatment room
    /// When the match-day pool is read
    /// Then no unregistered player is in it: neither the call-up of youth nor the emergency
    /// recall of the injured is open to a player the club has left off its senior list.
    #[test]
    fn an_unregistered_player_is_never_in_the_match_day_pool() {
        let mut players: Vec<Player> = (0..14)
            .map(|index| player_at(&format!("red-{index}"), "red", "2035-06-30"))
            .collect();
        for (index, player) in players.iter_mut().enumerate() {
            if index < 6 {
                player.squad_role = SquadRole::Senior;
            } else if index < 10 {
                player.squad_role = SquadRole::Unregistered;
            } else {
                player.squad_role = SquadRole::Unregistered;
                player.injury = Some(Injury {
                    name: "knock".to_string(),
                    days_remaining: 5,
                });
            }
        }
        let club: Vec<&Player> = players.iter().collect();
        let pool = eligible_among(&club);
        assert!(
            pool.iter()
                .all(|player| player.squad_role != SquadRole::Unregistered),
            "an unregistered player is in the pool: {:?}",
            ids(&pool)
        );
        assert_eq!(ids(&pool).len(), 6, "the six registered seniors, no more");
    }

    /// Given a club short of healthy seniors with an academy player and an unregistered player of
    /// the same rating
    /// When the match-day pool is read
    /// Then the academy player is called up and the unregistered player is not.
    #[test]
    fn an_academy_player_is_still_called_up_when_the_club_is_short() {
        let mut players: Vec<Player> = (0..4)
            .map(|index| player_at(&format!("red-{index}"), "red", "2035-06-30"))
            .collect();
        players[0].squad_role = SquadRole::Senior;
        players[1].squad_role = SquadRole::Youth;
        players[2].squad_role = SquadRole::Unregistered;
        players[3].squad_role = SquadRole::Unregistered;
        let club: Vec<&Player> = players.iter().collect();
        assert_eq!(ids(&eligible_among(&club)), vec!["red-0", "red-1"]);
    }
}
