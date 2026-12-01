#![cfg(test)]

//! A seller that a first sale has taken to its floor is not for sale to a second buyer the same
//! day (DATA8 §A5).
//!
//! The sweep reads every club's depth once, when it opens. A club with exactly one goalkeeper to
//! spare therefore looked able to sell a second one to the next buyer, which chose him, was refused
//! by the executor (`squadFloor.wouldLeaveShort`) and lost its day. The scenario: two clubs short
//! of a keeper, a seller with one keeper to spare and a second seller whose spare keeper is a
//! little weaker. Both buyers can only sign if the second knows the first seller is at its floor.

use super::evaluate_transfer_market;
use super::room_making_tests::{club, squad};
use crate::clock::GameClock;
use crate::game::Game;
use chrono::{TimeZone, Utc};
use domain::league::{League, StandingEntry};
use domain::manager::Manager;
use domain::player::Position;
use domain::season::TransferWindowStatus;

const BUYERS: [&str; 2] = ["buyer-a", "buyer-b"];
const STRONG_SELLER: &str = "strong";
const OTHER_SELLER: &str = "other";

/// A club's keepers, best first.
fn keepers(game: &Game, club_id: &str) -> Vec<(String, u8)> {
    let mut keepers: Vec<(String, u8)> = game
        .players
        .iter()
        .filter(|p| p.team_id.as_deref() == Some(club_id) && p.position == Position::Goalkeeper)
        .map(|p| (p.id.clone(), p.ovr))
        .collect();
    keepers.sort_by_key(|keeper| std::cmp::Reverse(keeper.1));
    keepers
}

fn world() -> Game {
    let mut manager = Manager::new(
        "mgr-user".to_string(),
        "Alex".to_string(),
        "Boss".to_string(),
        "1980-01-01".to_string(),
        "England".to_string(),
    );
    manager.hire("user".to_string());
    let mut players = Vec::new();
    for buyer in BUYERS {
        let mut squad = squad(buyer, 70, &[], 22);
        // Two keepers, the floor, and neither good: a better one is a real need.
        for keeper in squad
            .iter_mut()
            .filter(|p| p.position == Position::Goalkeeper)
        {
            keeper.ovr = 40;
            keeper.potential = 40;
        }
        players.extend(squad);
    }
    // Three keepers: the club can let exactly one go.
    players.extend(squad(STRONG_SELLER, 70, &[70], 22));
    players.extend(squad(OTHER_SELLER, 70, &[60], 22));
    players.extend(squad("user", 70, &[], 20));
    for seller in [STRONG_SELLER, OTHER_SELLER] {
        for player in players
            .iter_mut()
            .filter(|p| p.team_id.as_deref() == Some(seller) && p.position == Position::Goalkeeper)
        {
            // Only the keepers below the first choice are on the list; the first choice is out of
            // every buyer's reach.
            player.transfer_listed = player.ovr < 74;
            if player.ovr >= 74 {
                player.market_value = 40_000_000;
            }
        }
    }
    let date = Utc.with_ymd_and_hms(2026, 8, 3, 12, 0, 0).unwrap();
    let mut game = Game::new(
        GameClock::new(date),
        manager,
        vec![
            club(BUYERS[0], 700, 30_000_000),
            club(BUYERS[1], 700, 30_000_000),
            club(STRONG_SELLER, 600, 5_000_000),
            club(OTHER_SELLER, 600, 5_000_000),
            club("user", 500, 5_000_000),
        ],
        players,
        vec![],
        vec![],
    );
    game.season_context.transfer_window.status = TransferWindowStatus::Open;
    game.season_context.transfer_window.days_remaining = Some(30);
    // The buyers play in the competition the manager simulates, so both shop today; the sellers are
    // dormant and only answer.
    game.competitions = vec![
        League {
            id: "active-league".to_string(),
            standings: vec![
                StandingEntry::new(BUYERS[0].to_string()),
                StandingEntry::new(BUYERS[1].to_string()),
                StandingEntry::new("user".to_string()),
            ],
            ..Default::default()
        },
        League {
            id: "dormant-league".to_string(),
            standings: vec![
                StandingEntry::new(STRONG_SELLER.to_string()),
                StandingEntry::new(OTHER_SELLER.to_string()),
            ],
            ..Default::default()
        },
    ];
    game.active_competition_ids = vec!["active-league".to_string()];
    game
}

/// Given a seller with exactly one keeper to spare and two buyers who both want a keeper, with a
///       second seller whose spare keeper is a little weaker
/// When the market sweeps once
/// Then the first buyer takes the better keeper, the second is not sent to the same seller for a
///      second one, buys the other seller's keeper instead, and no seller goes below its floor.
#[test]
fn a_seller_taken_to_its_floor_is_not_offered_to_the_second_buyer() {
    let mut game = world();
    assert_eq!(keepers(&game, STRONG_SELLER).len(), 3);
    assert_eq!(keepers(&game, OTHER_SELLER).len(), 3);

    evaluate_transfer_market(&mut game);

    for seller in [STRONG_SELLER, OTHER_SELLER] {
        assert!(
            keepers(&game, seller).len() >= 2,
            "{seller} went below its two keepers"
        );
    }
    let bought: Vec<&str> = BUYERS
        .iter()
        .copied()
        .filter(|buyer| keepers(&game, buyer).iter().any(|(_, ovr)| *ovr > 40))
        .collect();
    assert_eq!(
        bought.len(),
        2,
        "both buyers signed a keeper: {bought:?}; strong seller now {:?}, other {:?}",
        keepers(&game, STRONG_SELLER),
        keepers(&game, OTHER_SELLER)
    );
    assert_eq!(
        keepers(&game, OTHER_SELLER).len(),
        2,
        "the second buyer took one of the other seller's spare keepers"
    );
}
