use chrono::{NaiveDate, TimeZone, Utc};
use domain::contract_ledger::MovementLedger;
use domain::interactions::{InteractionKind, InteractionRecord, Reaction, ReactionBand};
use domain::manager::Manager;
use domain::player::{Player, PlayerMovementEntry, PlayerMovementKind, Position};

use super::*;
use crate::clock::GameClock;
use crate::dynamics::familiarity::{familiarity_mut, record_appearance};
use crate::test_support::uniform_attributes;

fn date() -> NaiveDate {
    NaiveDate::from_ymd_opt(2027, 2, 20).unwrap()
}

fn since() -> NaiveDate {
    NaiveDate::from_ymd_opt(2026, 7, 1).unwrap()
}

fn occasion() -> MatchOccasion<'static> {
    MatchOccasion {
        competition_id: "league",
        fixture_id: "fx",
        date: date(),
    }
}

fn player(id: &str, morale: u8) -> Player {
    let mut player = Player::new(
        id.into(),
        id.into(),
        id.into(),
        "1998-01-01".into(),
        "England".into(),
        Position::CentralMidfielder,
        uniform_attributes(65),
    );
    player.team_id = Some("club".into());
    player.morale = morale;
    player
}

fn arrived(mut player: Player, on: &str) -> Player {
    let entry = PlayerMovementEntry {
        date: on.into(),
        kind: PlayerMovementKind::PermanentTransfer,
        from_team_id: Some("old".into()),
        from_team_name: None,
        to_team_id: Some("club".into()),
        to_team_name: None,
        fee: None,
        loan_end_date: None,
        contract: None,
        release_reason: None,
    };
    player.movement_history = MovementLedger::restore(vec![entry], None, None, 0);
    player
}

fn game(manager_club: &str) -> Game {
    let mut manager = Manager::new(
        "m".into(),
        "A".into(),
        "B".into(),
        "1980-01-01".into(),
        "England".into(),
    );
    manager.hire(manager_club.into());
    let clock = GameClock::new(Utc.with_ymd_and_hms(2027, 2, 20, 12, 0, 0).unwrap());
    let mut game = Game::new(clock, manager, vec![], vec![], vec![], vec![]);
    game.dynamics.tracking_since = "2026-07-01".into();
    game
}

fn talk(game: &mut Game, kind: InteractionKind, heard: &[(&str, ReactionBand)]) {
    game.interactions.record(InteractionRecord {
        key: format!("{}:league:fx", kind.tag()),
        club_id: "club".into(),
        kind,
        date: "2027-02-20".into(),
        trigger: String::new(),
        choices: vec![],
        skipped: false,
        reactions: heard
            .iter()
            .map(|(id, band)| Reaction {
                player_id: (*id).into(),
                player_name: (*id).into(),
                band: *band,
            })
            .collect(),
        mood: 0,
        match_effect: None,
    });
}

fn mindsets(game: &Game, squad: &[&Player], second_half: bool) -> BTreeMap<String, i8> {
    side_mindsets(game, "club", squad, squad, &occasion(), second_half)
}

/// Given an ordinary side that has heard nothing
/// Then every player is named and exactly neutral, so the match is the match it always was.
#[test]
fn an_ordinary_side_is_neutral() {
    let players = [player("a", 60), player("b", 75)];
    let squad: Vec<&Player> = players.iter().collect();
    let map = mindsets(&game("club"), &squad, false);
    assert_eq!(map.len(), 2);
    assert!(map.values().all(|m| *m == 0), "{map:?}");
}

/// Given a talk heard well by one and badly by another before the match
/// Then only they move, by half a mindset each way, at the manager's club.
#[test]
fn a_talk_moves_only_those_who_heard_it() {
    let players = [player("a", 60), player("b", 60), player("c", 60)];
    let squad: Vec<&Player> = players.iter().collect();
    let mut game = game("club");
    talk(
        &mut game,
        InteractionKind::PreMatchTalk,
        &[("a", ReactionBand::Positive), ("b", ReactionBand::Negative)],
    );
    let map = mindsets(&game, &squad, false);
    assert_eq!((map["a"], map["b"], map["c"]), (35, -70, 0));
}

/// Given the same ledger read for a club the manager does not manage
/// Then nobody hears anything: an AI club has no words to hear.
#[test]
fn only_the_managers_club_hears_words() {
    let players = [player("a", 60)];
    let squad: Vec<&Player> = players.iter().collect();
    let mut game = game("elsewhere");
    talk(
        &mut game,
        InteractionKind::PreMatchTalk,
        &[("a", ReactionBand::Positive)],
    );
    assert_eq!(mindsets(&game, &squad, false)["a"], 0);
}

/// Given different words at half time
/// Then the second half takes the half-time words for those who heard them and keeps the
///   pre-match ones for the others, and the first half is read without them.
#[test]
fn half_time_words_replace_the_earlier_ones_for_the_second_half() {
    let players = [player("a", 60), player("b", 60)];
    let squad: Vec<&Player> = players.iter().collect();
    let mut game = game("club");
    talk(
        &mut game,
        InteractionKind::PreMatchTalk,
        &[("a", ReactionBand::Positive), ("b", ReactionBand::Positive)],
    );
    talk(
        &mut game,
        InteractionKind::HalfTimeTalk,
        &[("a", ReactionBand::Negative)],
    );
    let first = mindsets(&game, &squad, false);
    let second = mindsets(&game, &squad, true);
    assert_eq!((first["a"], first["b"]), (35, 35));
    assert_eq!((second["a"], second["b"]), (-70, 35));
}

/// Given two recent arrivals in the eleven and nine others
/// Then the whole side loses one step of cohesion; welcoming one halves his share.
#[test]
fn unsettled_arrivals_cost_the_side_and_a_welcome_helps() {
    let mut players: Vec<Player> = (0..9).map(|i| player(&format!("p{i}"), 60)).collect();
    players.push(arrived(player("n1", 60), "2027-01-10"));
    players.push(arrived(player("n2", 60), "2027-01-10"));
    let squad: Vec<&Player> = players.iter().collect();
    assert_eq!(mindsets(&game("club"), &squad, false)["p0"], -15);

    familiarity_mut(&mut players[9], "club").welcomed_on = Some("2027-01-11".into());
    let squad: Vec<&Player> = players.iter().collect();
    let map = mindsets(&game("club"), &squad, false);
    assert_eq!(map["p0"], -8, "{map:?}");
}

/// Given an arrival who has since played eight matches, and one who arrived long ago
/// Then neither is unsettled.
#[test]
fn matches_and_time_settle_an_arrival() {
    let mut played = arrived(player("a", 60), "2027-01-10");
    for _ in 0..8 {
        record_appearance(&mut played, "club");
    }
    let old = arrived(player("b", 60), "2026-07-01");
    let fresh = arrived(player("c", 60), "2027-01-10");
    let fresher = arrived(player("d", 60), "2027-01-10");
    let squad = [&played, &old, &fresh, &fresher];
    assert_eq!(side_cohesion("club", &squad, date(), Some(since())), -0.15);
}

/// Given eleven starters long at the club
/// Then they are settled, and that costs and gives nothing.
#[test]
fn a_settled_eleven_gives_no_bonus() {
    let mut players: Vec<Player> = (0..11).map(|i| player(&format!("p{i}"), 60)).collect();
    for p in &mut players {
        for _ in 0..30 {
            record_appearance(p, "club");
        }
    }
    let squad: Vec<&Player> = players.iter().collect();
    assert_eq!(side_cohesion("club", &squad, date(), Some(since())), 0.0);
}

/// Given a save from before appearances were counted, stamped the day it was read, with arrivals
/// months earlier who have since played unrecorded matches
/// Then none of them is read as new: the side is neutral.
#[test]
fn arrivals_from_before_counting_began_are_not_new() {
    let players = [
        arrived(player("a", 60), "2027-01-05"),
        arrived(player("b", 60), "2027-01-05"),
        arrived(player("c", 60), "2027-01-05"),
    ];
    let squad: Vec<&Player> = players.iter().collect();
    let mut game = game("club");
    assert_eq!(mindsets(&game, &squad, false)["a"], -30);
    game.dynamics.tracking_since = "2027-02-20".into();
    assert_eq!(mindsets(&game, &squad, false)["a"], 0);
}
