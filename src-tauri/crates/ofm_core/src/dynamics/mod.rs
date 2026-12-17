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
#[cfg(test)]
mod trust_tests;

/// A manager who leaves a club takes his promises with him: whoever manages it next made none, so
/// they lapse without penalty. The trust the players had in him stays with them, and says whose it
/// was ([`domain::player::PlayerMoraleCore::trust_with`]): a player whose trust nobody had claimed
/// is recorded as his, since the club's players knew nobody else.
///
/// Only what the manager himself promised lapses. What the club owes (the stepping-stone promise
/// made to land him, the contract and its renewal talks) is the club's, and goes on.
pub(crate) fn manager_left(game: &mut crate::game::Game, club_id: &str) {
    let leaving = game.manager.id.clone();
    for player in &mut game.players {
        if player.team_id.as_deref() == Some(club_id) {
            player.morale_core.pending_promise = None;
            if player.morale_core.trust_with.is_none() {
                player.morale_core.trust_with = Some(leaving.clone());
            }
        }
    }
}

/// A manager takes charge of a club. Players whose trust was built with him keep it: he is
/// returning, and the history is his own. Everyone else's starts neutral for him: trust built with
/// a predecessor, or recorded by nobody, is not his to inherit, and neither is a grievance
/// or a talk's cooldown that belonged to a relationship he was not in. The club's own
/// commitments (stepping-stone promises, contracts, renewal talks) are not touched.
pub(crate) fn manager_arrived(game: &mut crate::game::Game, club_id: &str, manager_id: &str) {
    for player in &mut game.players {
        if player.team_id.as_deref() != Some(club_id) {
            continue;
        }
        let core = &mut player.morale_core;
        if core.trust_with.as_deref() == Some(manager_id) {
            continue;
        }
        core.manager_trust = domain::player::PlayerMoraleCore::default().manager_trust;
        core.unresolved_issue = None;
        core.recent_treatment = None;
        core.pending_promise = None;
        core.talk_cooldown_until = None;
        core.trust_with = Some(manager_id.to_string());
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
