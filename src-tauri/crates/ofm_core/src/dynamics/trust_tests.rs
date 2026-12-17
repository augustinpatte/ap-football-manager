//! Trust is a relationship with a manager: who a player's trust belongs to, what a manager who
//! takes over inherits (nothing of it), what a returning manager recovers (his own), and what the
//! club still owes whoever manages it.

use domain::player::{
    PlayerIssue, PlayerIssueCategory, PlayerPromise, PlayerPromiseKind, SteppingStonePromise,
    SteppingStonePromiseStatus,
};

use super::testkit::{game, player};
use super::{manager_arrived, manager_left};

fn trusting(id: &str, club: &str, trust: u8) -> domain::player::Player {
    let mut p = player(id, 70);
    p.team_id = Some(club.to_string());
    p.morale_core.manager_trust = trust;
    p
}

fn grieving(mut p: domain::player::Player) -> domain::player::Player {
    p.morale_core.unresolved_issue = Some(PlayerIssue {
        category: PlayerIssueCategory::PlayingTime,
        severity: 60,
    });
    p.morale_core.talk_cooldown_until = Some("2027-03-01".to_string());
    p
}

fn stepping_stone() -> SteppingStonePromise {
    SteppingStonePromise {
        club_id: "club".to_string(),
        made_on: "2026-08-01".to_string(),
        protected_from: "2027-01-28".to_string(),
        expires_on: "2029-08-01".to_string(),
        min_buyer_reputation: 700,
        min_fee_pct_of_value: 80,
        status: SteppingStonePromiseStatus::Active,
        resolved_on: None,
    }
}

/// Given a manager whose players trust him, who leaves the club,
/// When a different manager takes charge,
/// Then the successor starts neutral with every player: no inherited trust, grievance, cooldown or
///      personal promise; and what the club itself owes (a stepping-stone promise) is untouched.
#[test]
fn a_successor_inherits_none_of_his_predecessors_trust_or_grievances() {
    let mut loyal = grieving(trusting("a", "club", 90));
    loyal.morale_core.pending_promise = Some(PlayerPromise {
        kind: PlayerPromiseKind::PlayingTime,
        matches_remaining: 3,
    });
    loyal.morale_core.stepping_stone_promise = Some(stepping_stone());
    let mut g = game(vec![loyal, trusting("b", "club", 20)]);

    manager_left(&mut g, "club");
    manager_arrived(&mut g, "club", "someone-else");

    for id in ["a", "b"] {
        let core = &g.players.iter().find(|p| p.id == id).unwrap().morale_core;
        assert_eq!(core.manager_trust, 50, "{id}: neutral for the newcomer");
        assert!(core.unresolved_issue.is_none() && core.talk_cooldown_until.is_none());
        assert!(core.pending_promise.is_none());
        assert_eq!(core.trust_with.as_deref(), Some("someone-else"));
    }
    let promise = g.players[0].morale_core.stepping_stone_promise.as_ref();
    assert_eq!(
        promise,
        Some(&stepping_stone()),
        "the club's own promise stands"
    );
}

/// Given a manager who leaves a club whose players trusted him, and a vacancy with nobody in
///       between,
/// When he takes charge again,
/// Then the trust the players had in him is still there: it is his own recorded history.
#[test]
fn the_manager_who_returns_recovers_the_trust_that_was_his() {
    let mut g = game(vec![trusting("a", "club", 90), trusting("b", "club", 20)]);

    manager_left(&mut g, "club");
    assert_eq!(g.players[0].morale_core.trust_with.as_deref(), Some("m"));
    manager_arrived(&mut g, "club", "m");

    assert_eq!(g.players[0].morale_core.manager_trust, 90);
    assert_eq!(g.players[1].morale_core.manager_trust, 20);
}

/// Given the same club after another manager built his own trust there in between,
/// When the first manager returns,
/// Then he starts neutral: a player keeps one relationship at a time, and the earlier one is not
///      kept beside it (the single-slot rule; nothing of the first manager's trust is stored once
///      the second has replaced it).
#[test]
fn a_returning_manager_does_not_recover_trust_once_someone_else_replaced_it() {
    let mut g = game(vec![trusting("a", "club", 90)]);
    manager_left(&mut g, "club");
    manager_arrived(&mut g, "club", "someone-else");
    g.players[0].morale_core.manager_trust = 70;

    manager_left(&mut g, "club");
    assert_eq!(
        g.players[0].morale_core.trust_with.as_deref(),
        Some("someone-else")
    );
    manager_arrived(&mut g, "club", "m");

    assert_eq!(g.players[0].morale_core.manager_trust, 50);
    assert_eq!(g.players[0].morale_core.trust_with.as_deref(), Some("m"));
}

/// Given the manager moves from one club to another through the switch path,
/// Then the players he leaves are recorded as having trusted him, and the new club's start neutral.
#[test]
fn a_switch_claims_the_old_clubs_trust_and_starts_the_new_club_neutral() {
    let mut g = game(vec![trusting("a", "club", 90), trusting("z", "next", 33)]);
    g.teams.push(domain::team::Team::new(
        "next".into(),
        "Next".into(),
        "NXT".into(),
        "England".into(),
        "Town".into(),
        "Ground".into(),
        10_000,
    ));
    crate::job_offers::switch_manager_team(&mut g, "next", "2027-02-22").expect("a switch");

    let old = &g.players.iter().find(|p| p.id == "a").unwrap().morale_core;
    assert_eq!(
        (old.manager_trust, old.trust_with.as_deref()),
        (90, Some("m"))
    );
    let new = &g.players.iter().find(|p| p.id == "z").unwrap().morale_core;
    assert_eq!(
        (new.manager_trust, new.trust_with.as_deref()),
        (50, Some("m"))
    );
}

/// Given a save from before ownership was recorded (a player with a non-neutral trust and no owner),
/// When a manager takes charge,
/// Then the trust is honestly neutral for him; and when the manager of that save leaves first,
///      the trust is recorded as his.
#[test]
fn unknown_ownership_starts_neutral_for_a_newcomer_and_is_claimed_by_the_manager_who_leaves() {
    let mut newcomer = game(vec![trusting("a", "club", 85)]);
    assert!(newcomer.players[0].morale_core.trust_with.is_none());
    manager_arrived(&mut newcomer, "club", "m");
    assert_eq!(newcomer.players[0].morale_core.manager_trust, 50);

    let mut leaving = game(vec![trusting("a", "club", 85)]);
    manager_left(&mut leaving, "club");
    assert_eq!(
        leaving.players[0].morale_core.trust_with.as_deref(),
        Some("m")
    );
    manager_arrived(&mut leaving, "club", "m");
    assert_eq!(leaving.players[0].morale_core.manager_trust, 85);
}

/// Given players of another club,
/// When a manager leaves and another arrives elsewhere,
/// Then they are not touched: nothing leaks between clubs.
#[test]
fn nothing_leaks_to_another_club() {
    let mut g = game(vec![
        trusting("a", "club", 90),
        trusting("z", "elsewhere", 12),
    ]);
    manager_left(&mut g, "club");
    manager_arrived(&mut g, "club", "someone-else");
    let other = &g.players.iter().find(|p| p.id == "z").unwrap().morale_core;
    assert_eq!(other.manager_trust, 12);
    assert!(other.trust_with.is_none());
}

/// Given a manager hired through the real appointment path,
/// Then the arrival rule runs there: the game does not rely on a caller to remember it.
#[test]
fn an_appointment_applies_the_rule() {
    let mut g = game(vec![trusting("a", "club", 90)]);
    g.manager.team_id = None;
    g.teams[0].manager_id = None;
    crate::job_offers::hire_manager(&mut g, "club", "2027-02-22").expect("a hire");
    assert_eq!(g.players[0].morale_core.manager_trust, 50);
    assert_eq!(g.players[0].morale_core.trust_with.as_deref(), Some("m"));
}

/// Given trust with an owner,
/// When the player is saved and read back as JSON (the morale column),
/// Then the owner is kept, and a record without one reads as unknown.
#[test]
fn the_owner_of_a_trust_survives_a_save_and_old_records_read_as_unknown() {
    let mut p = trusting("a", "club", 77);
    p.morale_core.trust_with = Some("m".to_string());
    let json = serde_json::to_string(&p.morale_core).unwrap();
    let back: domain::player::PlayerMoraleCore = serde_json::from_str(&json).unwrap();
    assert_eq!(back, p.morale_core);

    let old: domain::player::PlayerMoraleCore =
        serde_json::from_str(r#"{"manager_trust": 63}"#).unwrap();
    assert_eq!((old.manager_trust, old.trust_with), (63, None));
}
