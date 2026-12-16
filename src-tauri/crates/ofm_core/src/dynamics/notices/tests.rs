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
