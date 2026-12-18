use domain::dynamics::Band;
use domain::player::{PlayerIssue, PlayerIssueCategory};

use super::*;
use crate::dynamics::testkit::{arrived, game, played, player};

/// Given a squad with a grievance, a newcomer and a partnership at the manager's club
/// When the dressing room is read
/// Then each shows with its facts, and reading it changes nothing.
#[test]
fn the_room_shows_recorded_facts_and_changes_nothing() {
    let mut aggrieved = played(player("a", 40), 6);
    aggrieved.morale_core.unresolved_issue = Some(PlayerIssue {
        category: PlayerIssueCategory::PlayingTime,
        severity: 75,
    });
    let mut game = game(vec![
        aggrieved,
        played(player("b", 60), 6),
        arrived(player("n", 60), "2027-02-01"),
    ]);
    game.dynamics.follow("club");
    for _ in 0..3 {
        game.dynamics.record_eleven(&["a".into(), "b".into()]);
    }
    let before = serde_json::to_string(&game).unwrap();

    let room = dressing_room(&game).expect("a room");

    assert_eq!(serde_json::to_string(&game).unwrap(), before);
    assert_eq!(room.members.len(), 3);
    assert!(!room.partial_evidence);
    assert_eq!(room.matches_recorded, 6);
    assert_eq!(room.concerns.len(), 1);
    assert!(room.concerns[0].serious);
    assert_eq!(room.newcomers[0].player_id, "n");
    assert_eq!(room.partnerships.len(), 1);
    assert_eq!(room.partnerships[0].starts, 3);
}

/// Given a career just begun
/// Then the evidence is partial and nothing is invented: neutral cohesion, no partnerships.
#[test]
fn a_new_career_reads_as_partial_evidence() {
    let game = game(vec![player("a", 60), player("b", 60)]);
    let room = dressing_room(&game).expect("a room");
    assert!(room.partial_evidence);
    assert_eq!((room.mood, room.cohesion), (Band::Middle, Band::Middle));
    assert!(room.partnerships.is_empty() && room.newcomers.is_empty());
}

/// Given no club
/// Then there is no room to read.
#[test]
fn an_unemployed_manager_has_no_room() {
    let mut game = game(vec![player("a", 60)]);
    game.manager.fire("2027-02-22");
    assert!(dressing_room(&game).is_none());
}

/// Given a grievance of middling weight
/// Then it is shown as a concern and not as a serious one.
#[test]
fn a_middling_grievance_is_not_called_serious() {
    let mut aggrieved = player("a", 60);
    aggrieved.morale_core.unresolved_issue = Some(PlayerIssue {
        category: PlayerIssueCategory::PlayingTime,
        severity: 60,
    });
    let room = dressing_room(&game(vec![aggrieved])).expect("a room");
    assert_eq!(room.concerns.len(), 1);
    assert!(!room.concerns[0].serious);
}

/// Given two recent arrivals too weak to be picked
/// Then cohesion is that of the likely eleven, which they are not part of.
#[test]
fn cohesion_is_read_from_the_likely_eleven_not_the_whole_squad() {
    let mut players: Vec<_> = (0..16)
        .map(|i| played(player(&format!("p{i:02}"), 60), 6))
        .collect();
    for id in ["new1", "new2"] {
        let mut arrival = arrived(player(id, 60), "2027-02-01");
        arrival.attributes = crate::test_support::uniform_attributes(20);
        arrival.ovr = 20;
        players.push(arrival);
    }
    let room = dressing_room(&game(players)).expect("a room");
    assert_eq!(room.newcomers.len(), 2);
    assert_eq!(room.cohesion, Band::Middle);
}

/// Given a retired senior still on the books
/// Then the room does not count him among its members.
#[test]
fn a_retired_player_is_not_in_the_room() {
    let mut gone = player("gone", 60);
    gone.retired = true;
    let room = dressing_room(&game(vec![player("a", 60), gone])).expect("a room");
    assert_eq!(room.members.len(), 1);
}

/// Given partnerships and events recorded at another club
/// Then the room of this one shows neither.
#[test]
fn what_was_recorded_at_another_club_is_not_shown() {
    let mut game = game(vec![player("a", 60), player("b", 60)]);
    game.dynamics.follow("old");
    for _ in 0..3 {
        game.dynamics.record_eleven(&["a".into(), "b".into()]);
    }
    game.dynamics.record(domain::dynamics::DynamicsEvent {
        date: "2027-01-01".into(),
        kind: domain::dynamics::DynamicsEventKind::Welcomed,
        player_id: Some("a".into()),
        player_name: Some("A".into()),
        band: None,
    });
    let room = dressing_room(&game).expect("a room");
    assert!(room.partnerships.is_empty() && room.events.is_empty());
}

/// Given a recorded partnership with its first date, and one of the two outside the likely eleven,
/// Then the view carries the evidence (starts, since when) and an observation, not an instruction.
#[test]
fn a_partnership_shows_its_evidence_and_where_it_stands_in_the_eleven() {
    let mut game = game(vec![played(player("a", 60), 6), played(player("b", 60), 6)]);
    game.dynamics.follow("club");
    for day in ["2027-01-10", "2027-01-17", "2027-01-24"] {
        game.dynamics
            .record_eleven_on(&["a".into(), "b".into()], day);
    }
    let room = dressing_room(&game).expect("a room");
    let pair = &room.partnerships[0];
    assert_eq!(
        (pair.starts, pair.since.as_deref()),
        (3, Some("2027-01-10"))
    );
    assert_eq!(pair.lineup, PartnershipLineup::BothInEleven);
}

/// Given a partnership recorded before dates were kept,
/// Then its start is not claimed.
#[test]
fn an_undated_partnership_claims_no_start() {
    let mut game = game(vec![played(player("a", 60), 6), played(player("b", 60), 6)]);
    game.dynamics.follow("club");
    for _ in 0..3 {
        game.dynamics.record_eleven(&["a".into(), "b".into()]);
    }
    let room = dressing_room(&game).expect("a room");
    assert_eq!(room.partnerships[0].since, None);
}

/// Given a captain with a serious concern who has been answered, and an earlier answer to him,
/// Then the room shows no options for him, the day of the newest answer, and the replies newest first.
#[test]
fn an_answered_concern_shows_no_options_the_newest_day_and_the_replies_newest_first() {
    let mut cap = played(player("cap", 40), 12);
    cap.morale_core.unresolved_issue = Some(PlayerIssue {
        category: PlayerIssueCategory::PlayingTime,
        severity: 80,
    });
    let mut game = game(vec![cap, played(player("b", 60), 12)]);
    game.teams[0].match_roles.captain = Some("cap".into());
    game.dynamics.follow("club");
    let room = dressing_room(&game).expect("a room");
    assert!(room.concerns[0].influential && !room.concerns[0].options.is_empty());
    assert_eq!(room.concerns[0].answered_on, None);

    for day in ["2027-01-05", "2027-02-20"] {
        game.dynamics.record_reply(domain::dynamics::ConcernReply {
            date: day.into(),
            player_id: "cap".into(),
            player_name: "CAP".into(),
            response: domain::dynamics::ConcernResponse::Listen,
            trust_before: 50,
            trust_after: 52,
            still_unresolved: true,
        });
    }
    // What answering writes beside the reply: the lock on that grievance, which is what decides.
    game.dynamics.lock_concern(domain::dynamics::ConcernLock {
        player_id: "cap".into(),
        category: PlayerIssueCategory::PlayingTime,
        answered_on: "2027-02-20".into(),
    });
    let room = dressing_room(&game).expect("a room");
    assert!(room.concerns[0].options.is_empty(), "answered lately");
    assert_eq!(room.concerns[0].answered_on.as_deref(), Some("2027-02-20"));
    let days: Vec<&str> = room.replies.iter().map(|r| r.date.as_str()).collect();
    assert_eq!(days, ["2027-02-20", "2027-01-05"]);
}
