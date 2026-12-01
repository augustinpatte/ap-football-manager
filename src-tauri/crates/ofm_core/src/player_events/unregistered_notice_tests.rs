//! The notice a manager gets when he takes a club with players off its senior list (GAMEPLAY9 A3.3).

use super::generate_unregistered_players_notice;
use crate::game::Game;
use crate::squad_intelligence::test_squads::{player, team};
use domain::player::{Position, SquadRole};

const USER_CLUB: &str = "user";

fn notice_count(game: &Game) -> usize {
    game.messages
        .iter()
        .filter(|message| {
            message.subject_key.as_deref() == Some("be.msg.unregisteredPlayers.subject")
        })
        .count()
}

/// The manager's club with `seniors` registered players and `off_the_list` left off, 2026-07-01.
fn game(seniors: usize, off_the_list: usize) -> Game {
    let mut club = team("4-4-2", 10_000_000, 3_000_000);
    club.id = USER_CLUB.to_string();
    let mut players = Vec::new();
    for index in 0..seniors + off_the_list {
        let mut one = player(&format!("p{index}"), Position::Midfielder, 60, 27);
        one.team_id = Some(USER_CLUB.to_string());
        one.full_name = format!("Player {index}");
        one.squad_role = if index < seniors {
            SquadRole::Senior
        } else {
            SquadRole::Unregistered
        };
        players.push(one);
    }
    let manager = domain::manager::Manager::new(
        "mgr".into(),
        "A".into(),
        "B".into(),
        "1980-01-01".into(),
        "ENG".into(),
    );
    let mut game = Game::new(
        crate::clock::GameClock::new(
            chrono::TimeZone::with_ymd_and_hms(&chrono::Utc, 2026, 7, 1, 12, 0, 0).unwrap(),
        ),
        manager,
        vec![club],
        players,
        vec![],
        vec![],
    );
    game.manager.hire(USER_CLUB.to_string());
    game
}

/// Given a club with thirty players registered and three left off the list
/// When the manager takes over
/// Then one notice names them, counts all three and says the list has no free place.
#[test]
fn a_club_with_players_off_its_list_sends_one_notice_that_says_who_and_how_full() {
    let mut game = game(30, 3);

    generate_unregistered_players_notice(&mut game);

    assert_eq!(notice_count(&game), 1);
    let message = game
        .messages
        .iter()
        .find(|m| m.subject_key.as_deref() == Some("be.msg.unregisteredPlayers.subject"))
        .unwrap();
    let params = &message.i18n_params;
    assert_eq!(params.get("count").map(String::as_str), Some("3"));
    assert_eq!(params.get("registered").map(String::as_str), Some("30"));
    assert_eq!(params.get("limit").map(String::as_str), Some("30"));
    assert_eq!(params.get("free").map(String::as_str), Some("0"));
    assert!(params.get("names").unwrap().contains("Player 30"));
}

/// Given the notice has been sent
/// When the career is saved, reloaded (the sent ledger is saved with it) and the takeover step
///      runs again
/// Then no second notice arrives.
#[test]
fn the_notice_is_not_repeated_after_a_reload() {
    let mut game = game(28, 4);
    generate_unregistered_players_notice(&mut game);
    let mut reloaded: Game = serde_json::from_str(&serde_json::to_string(&game).unwrap()).unwrap();

    generate_unregistered_players_notice(&mut reloaded);
    generate_unregistered_players_notice(&mut reloaded);

    assert_eq!(notice_count(&reloaded), 1);
}

/// Given a club whose every player is registered
/// When the manager takes over
/// Then nothing is sent: the notice is for a list that left someone off.
#[test]
fn a_club_with_nobody_off_its_list_sends_nothing() {
    let mut game = game(26, 0);
    generate_unregistered_players_notice(&mut game);
    assert_eq!(notice_count(&game), 0);
}

/// Given a list with free places and players off it
/// When the notice is built
/// Then it counts the free places, so the manager knows he can register someone at once.
#[test]
fn the_notice_counts_the_places_that_are_free() {
    let mut game = game(26, 2);
    generate_unregistered_players_notice(&mut game);
    let message = game
        .messages
        .iter()
        .find(|m| m.subject_key.as_deref() == Some("be.msg.unregisteredPlayers.subject"))
        .unwrap();
    assert_eq!(
        message.i18n_params.get("free").map(String::as_str),
        Some("4")
    );
}

/// Given a legacy career (a save from before the opening registration) with more than thirty
///       players on the list
/// When it is loaded and played
/// Then nothing registers or unregisters anyone behind the manager's back and no notice is sent:
///      a loaded career is never silently normalised.
#[test]
fn a_legacy_overfull_list_is_not_touched_or_announced() {
    let mut game = game(33, 0);
    let before: Vec<SquadRole> = game.players.iter().map(|p| p.squad_role).collect();

    let mut reloaded: Game = serde_json::from_str(&serde_json::to_string(&game).unwrap()).unwrap();
    crate::season_context::refresh_game_context(&mut reloaded);
    generate_unregistered_players_notice(&mut reloaded);
    game.clock.current_date += chrono::Duration::days(1);

    let after: Vec<SquadRole> = reloaded.players.iter().map(|p| p.squad_role).collect();
    assert_eq!(before, after);
    assert_eq!(notice_count(&reloaded), 0);
}
