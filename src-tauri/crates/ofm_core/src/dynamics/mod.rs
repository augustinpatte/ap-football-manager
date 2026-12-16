//! The dressing room: what shapes a side's state of mind, and what the manager can see of his own.
//!
//! * [`mindset`] is the one psychology model the match engines are given.
//! * [`familiarity`] records how long and how much players have played for their club.
//! * [`match_day`] reads a side's mindsets for one match.
//! * [`influence`] and [`room`] are the manager's view of his own dressing room; [`notices`] looks
//!   at it weekly and [`actions`] is what he can do there.
//!
//! Morale (a player's short-term state), trust (in the manager), familiarity (working together),
//! influence (standing in the room) and partnerships (recorded starts together) are different
//! things; nothing here invents a relationship that no match or record shows.

pub mod actions;
pub mod familiarity;
pub mod influence;
pub mod match_day;
pub mod mindset;
pub mod notices;
pub(crate) mod record;
pub mod room;
#[cfg(test)]
mod testkit;

/// A manager who leaves a club takes his promises with him: whoever manages it next made none, so
/// they lapse without penalty. Trust stays with the player, who knows the person.
pub(crate) fn manager_left(game: &mut crate::game::Game, club_id: &str) {
    for player in &mut game.players {
        if player.team_id.as_deref() == Some(club_id) {
            player.morale_core.pending_promise = None;
        }
    }
}

/// The club's registered seniors who have not retired: the squad a dressing room is made of.
pub fn seniors<'a>(
    game: &'a crate::game::Game,
    club_id: &'a str,
) -> impl Iterator<Item = &'a domain::player::Player> {
    game.players.iter().filter(move |p| {
        p.team_id.as_deref() == Some(club_id)
            && p.squad_role == domain::player::SquadRole::Senior
            && !p.retired
    })
}
