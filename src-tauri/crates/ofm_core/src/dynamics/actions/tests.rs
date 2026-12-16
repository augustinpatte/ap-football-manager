use domain::player::{PlayerIssue, PlayerIssueCategory};

use super::*;
use crate::dynamics::familiarity::welcomed_since_arrival;
use crate::dynamics::testkit::{arrived, game, player};

/// Given a recent arrival
/// When he is welcomed, then welcomed again
/// Then the first lifts him once and is remembered, and the second is refused unchanged.
#[test]
fn an_arrival_is_welcomed_once() {
    let mut game = game(vec![arrived(player("new", 60), "2027-02-01")]);

    assert_eq!(welcome(&mut game, "new"), Ok(()));
    assert_eq!(welcome(&mut game, "new"), Err(ALREADY_WELCOMED));

    assert_eq!(game.players[0].morale, 62);
    assert!(welcomed_since_arrival(&game.players[0], "club"));
    assert_eq!(game.dynamics.events.len(), 1);
}

/// Given a long-standing player, a player of another club, or nobody
/// Then nothing happens.
#[test]
fn only_a_newcomer_of_the_club_can_be_welcomed() {
    let mut elsewhere = arrived(player("away", 60), "2027-02-01");
    elsewhere.team_id = Some("other".into());
    let mut game = game(vec![arrived(player("old", 60), "2025-07-01"), elsewhere]);
    for id in ["old", "away", "nobody"] {
        assert_eq!(welcome(&mut game, id), Err(NOT_A_NEWCOMER), "{id}");
    }
    assert!(game.players.iter().all(|p| p.morale == 60));
}

/// Given an arrival with a serious grievance
/// Then the welcome is remembered but lifts nothing.
#[test]
fn a_welcome_does_not_cure_a_serious_grievance() {
    let mut new = arrived(player("new", 40), "2027-02-01");
    new.morale_core.unresolved_issue = Some(PlayerIssue {
        category: PlayerIssueCategory::Contract,
        severity: 80,
    });
    let mut game = game(vec![new]);
    assert_eq!(welcome(&mut game, "new"), Ok(()));
    assert_eq!(game.players[0].morale, 40);
}

/// Given an arrival with a grievance of middling weight
/// When he is welcomed
/// Then the welcome lifts him only a little: the grievance stands.
#[test]
fn a_grievance_limits_what_a_welcome_lifts() {
    let mut arrival = arrived(player("new", 60), "2027-02-01");
    arrival.morale_core.unresolved_issue = Some(PlayerIssue {
        category: PlayerIssueCategory::PlayingTime,
        severity: 60,
    });
    let mut game = game(vec![arrival]);

    assert_eq!(welcome(&mut game, "new"), Ok(()));

    assert_eq!(game.players[0].morale, 61);
}

/// Given a player the manager made a promise to
/// When the manager takes another job
/// Then the promise lapses: whoever comes next made none.
#[test]
fn a_promise_lapses_when_its_manager_leaves() {
    let mut promised = player("a", 60);
    promised.morale_core.pending_promise = Some(domain::player::PlayerPromise::default());
    let mut game = game(vec![promised]);
    let mut vacant = game.teams[0].clone();
    vacant.id = "other".into();
    vacant.manager_id = None;
    game.teams.push(vacant);

    crate::job_offers::hire_manager(&mut game, "other", "2027-02-22").expect("hired");

    assert!(game.players[0].morale_core.pending_promise.is_none());
}
