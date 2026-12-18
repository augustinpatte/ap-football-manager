use domain::dynamics::DynamicsEventKind;

use super::*;
use crate::dynamics::testkit::{arrived, game, player};

fn kinds(game: &Game) -> Vec<DynamicsEventKind> {
    game.dynamics.events.iter().map(|e| e.kind).collect()
}

/// Given a first look, then a week in which the mood falls
/// Then the first only takes note, and the change is kept and written to the inbox once.
#[test]
fn a_change_of_mood_is_told_once() {
    let mut game = game(vec![player("a", 60), player("b", 60)]);
    weekly_look(&mut game);
    assert!(game.messages.is_empty() && game.dynamics.events.is_empty());

    for p in &mut game.players {
        p.morale = 30;
    }
    weekly_look(&mut game);
    weekly_look(&mut game);

    assert_eq!(kinds(&game), vec![DynamicsEventKind::MoodChanged]);
    assert_eq!(game.messages.len(), 1);
    assert_eq!(
        game.messages[0].body_key.as_deref(),
        Some("be.msg.dynamics.mood.low")
    );
}

/// Given an arrival, then the same week read again
/// Then he is announced in the room once and no inbox message is added for it.
#[test]
fn an_arrival_is_noted_once() {
    let mut game = game(vec![
        player("a", 60),
        arrived(player("n", 60), "2027-02-15"),
    ]);
    weekly_look(&mut game);
    weekly_look(&mut game);
    assert_eq!(kinds(&game), vec![DynamicsEventKind::Arrived]);
    assert!(game.messages.is_empty());
}

/// Given the note deleted from the inbox
/// Then the same day's look does not send it again.
#[test]
fn a_deleted_note_is_not_sent_again() {
    let mut game = game(vec![player("a", 60)]);
    weekly_look(&mut game);
    game.players[0].morale = 30;
    weekly_look(&mut game);
    game.messages.clear();
    game.dynamics.mood = Some(domain::dynamics::Band::Middle);

    weekly_look(&mut game);

    assert!(game.messages.is_empty());
}

/// Given a career with a club
/// When a week of days is played
/// Then the dressing room was looked at: the weekly note is part of the turn.
#[test]
fn a_week_of_play_looks_at_the_dressing_room() {
    let mut game = game(vec![player("a", 60), player("b", 60)]);
    assert!(game.dynamics.club_id.is_empty());

    for _ in 0..7 {
        crate::turn::process_day(&mut game);
    }

    assert_eq!(game.dynamics.club_id, "club");
}

// --- A leader leaving ------------------------------------------------------------------------

fn room_with_a_captain() -> Game {
    let mut game = game(vec![
        crate::dynamics::testkit::played(player("cap", 60), 12),
        crate::dynamics::testkit::played(player("b", 60), 12),
        crate::dynamics::testkit::played(player("c", 60), 12),
    ]);
    game.teams[0].match_roles.captain = Some("cap".into());
    game
}

/// Given a first look at a room with a captain,
/// Then it only takes note: no departure is invented for a leader nobody saw before.
#[test]
fn the_first_look_invents_no_departure() {
    let mut game = room_with_a_captain();
    weekly_look(&mut game);
    assert!(game.dynamics.leaders.contains(&"cap".to_string()));
    assert!(!kinds(&game).contains(&DynamicsEventKind::LeaderLeft));
    assert!(game.messages.is_empty());
}

/// Given the captain is sold after a look,
/// When the room is looked at again, twice,
/// Then the departure is an event and one inbox note naming who still leads, not repeated; and
///      nobody's morale moved because of it.
#[test]
fn a_leader_who_leaves_is_noted_once_and_costs_no_morale() {
    let mut game = room_with_a_captain();
    weekly_look(&mut game);
    let morale: Vec<u8> = game.players.iter().map(|p| p.morale).collect();
    game.players[0].team_id = Some("elsewhere".into());
    game.teams[0].match_roles.captain = None;

    weekly_look(&mut game);
    weekly_look(&mut game);

    let left: Vec<_> = game
        .dynamics
        .events
        .iter()
        .filter(|e| e.kind == DynamicsEventKind::LeaderLeft)
        .collect();
    assert_eq!(left.len(), 1);
    assert_eq!(left[0].player_id.as_deref(), Some("cap"));
    let notes: Vec<_> = game
        .messages
        .iter()
        .filter(|m| m.id.starts_with("dynamics_leader_left_cap_"))
        .collect();
    assert_eq!(notes.len(), 1);
    assert_eq!(
        game.players
            .iter()
            .skip(1)
            .map(|p| p.morale)
            .collect::<Vec<_>>(),
        morale[1..],
        "no morale was changed by the note"
    );
}

/// Given a leader who loses the armband but stays,
/// Then nothing departed and nothing is recorded.
#[test]
fn losing_the_armband_is_not_a_departure() {
    let mut game = room_with_a_captain();
    weekly_look(&mut game);
    game.teams[0].match_roles.captain = Some("b".into());
    weekly_look(&mut game);
    assert!(!kinds(&game).contains(&DynamicsEventKind::LeaderLeft));
}

/// Given a look at one club, then the manager at another club whose room starts afresh, and the
///       old club's leader gone from the manager's squad by then,
/// Then the old club's leaders are not mourned at the new one: what was held for the first club
///      is not carried over.
#[test]
fn a_new_club_does_not_inherit_departures() {
    let mut game = room_with_a_captain();
    weekly_look(&mut game);
    assert!(game.dynamics.leaders.contains(&"cap".to_string()));
    // The manager moves to another club; the captain is not at it.
    game.players[0].team_id = Some("old-club".into());
    game.teams[0].match_roles.captain = None;
    game.dynamics.follow("another");
    weekly_look(&mut game);
    assert!(!kinds(&game).contains(&DynamicsEventKind::LeaderLeft));
    assert!(!game.dynamics.leaders.contains(&"cap".to_string()));
}

/// Given a manager dismissed after a look, whose old leader leaves while he is away, and who is
///       then appointed to the same club again,
/// Then the first look back records no departure: the leader left while nobody was looking.
#[test]
fn a_departure_while_the_manager_was_away_is_not_announced_on_his_return() {
    let mut game = room_with_a_captain();
    weekly_look(&mut game);
    let club = game.manager.team_id.clone().unwrap();
    game.manager.fire("2027-02-23");
    weekly_look(&mut game);
    game.players[0].team_id = Some("elsewhere".into());
    game.teams[0].match_roles.captain = None;
    game.manager.hire(club);
    weekly_look(&mut game);
    assert!(!kinds(&game).contains(&DynamicsEventKind::LeaderLeft));
}

/// Given a captain who is moved out of the senior list but is still the club's player (to the
///       academy, or to the unregistered group the 30 places leave out),
/// When the room is looked at, repeatedly,
/// Then nobody has left: no departure event and no inbox note. He is still at the club.
#[test]
fn a_leader_moved_out_of_the_senior_list_has_not_left_the_club() {
    for role in [
        domain::player::SquadRole::Youth,
        domain::player::SquadRole::Unregistered,
    ] {
        let mut game = room_with_a_captain();
        weekly_look(&mut game);
        game.players[0].squad_role = role;
        game.teams[0].match_roles.captain = None;

        weekly_look(&mut game);
        weekly_look(&mut game);

        assert!(
            !kinds(&game).contains(&DynamicsEventKind::LeaderLeft),
            "{role:?}: a demotion is not a departure"
        );
        assert!(
            !game
                .messages
                .iter()
                .any(|m| m.id.starts_with("dynamics_leader_left_")),
            "{role:?}: no note about a player who is still here"
        );
    }
}

/// Given a captain who retires after a look,
/// When the room is looked at twice more,
/// Then it is one departure and one note.
#[test]
fn a_leader_who_retires_is_noted_once() {
    let mut game = room_with_a_captain();
    weekly_look(&mut game);
    game.players[0].retired = true;
    game.teams[0].match_roles.captain = None;

    weekly_look(&mut game);
    weekly_look(&mut game);

    let left = game
        .dynamics
        .events
        .iter()
        .filter(|e| e.kind == DynamicsEventKind::LeaderLeft)
        .count();
    assert_eq!(left, 1);
    assert_eq!(
        game.messages
            .iter()
            .filter(|m| m.id.starts_with("dynamics_leader_left_cap_"))
            .count(),
        1
    );
}

/// Given a captain who is loaned out (his playing club is the borrower) after a look,
/// When the room is looked at twice more,
/// Then it is one departure and one note, however often it is looked at.
#[test]
fn a_leader_loaned_out_is_noted_once() {
    let mut game = room_with_a_captain();
    weekly_look(&mut game);
    game.players[0].team_id = Some("borrower".into());
    game.teams[0].match_roles.captain = None;

    weekly_look(&mut game);
    weekly_look(&mut game);

    let left = game
        .dynamics
        .events
        .iter()
        .filter(|e| e.kind == DynamicsEventKind::LeaderLeft)
        .count();
    assert_eq!(left, 1);
}
