//! The season's registered moves in and out of the club, from the players' movement ledgers.
//!
//! A movement entry is the one record of a move that was completed, never a rumour or a deal still
//! pending. Active players and retired ones are both read: a player who retired after leaving (or
//! after arriving) is still a move of the season. Each entry is counted once however many lists
//! it is found in.

use std::collections::BTreeSet;

use domain::player::{PlayerMovementEntry, PlayerMovementKind};
use domain::season_review::{MoveLine, Transfers};

use crate::game::Game;
use crate::movement_role::{TransferKind, transfer_kind};

struct Found {
    line: MoveLine,
    arrival: bool,
    /// A permanent move whose entry carries no fee, as opposed to a free one.
    fee_unrecorded: bool,
}

fn classify(
    club: &str,
    player_id: &str,
    name: &str,
    retired: bool,
    movement: &PlayerMovementEntry,
) -> Option<Found> {
    let (arrival, loan) = match transfer_kind(movement, club)? {
        TransferKind::Purchase | TransferKind::FreeSigning => (true, false),
        TransferKind::Sale => (false, false),
        TransferKind::LoanIn => (true, true),
        TransferKind::LoanOut => (false, true),
        // Coming back from a loan is not a move the season made.
        TransferKind::LoanReturned | TransferKind::LoanEnded => return None,
    };
    let other = if arrival {
        &movement.from_team_id
    } else {
        &movement.to_team_id
    };
    let conversion = movement.kind == PlayerMovementKind::LoanToBuy;
    Some(Found {
        line: MoveLine {
            player_id: player_id.to_string(),
            name: name.to_string(),
            date: movement.date.clone(),
            other_club_id: other.clone().unwrap_or_default(),
            fee: movement.fee,
            loan,
            conversion,
            retired,
        },
        arrival,
        fee_unrecorded: movement.fee.is_none()
            && matches!(
                movement.kind,
                PlayerMovementKind::PermanentTransfer | PlayerMovementKind::LoanToBuy
            ),
    })
}

fn sum_of_fees(lines: &[MoveLine], loans: bool) -> i64 {
    lines
        .iter()
        .filter(|l| l.loan == loans)
        .filter_map(|l| l.fee)
        .map(|f| i64::try_from(f).unwrap_or(i64::MAX))
        .sum()
}

/// Whether the previous season's review already lists this move. Only a move of the day the two
/// windows share can be in both; the name and the retirement note may have changed since.
fn listed_in(held: &Transfers, found: &Found) -> bool {
    let lines = if found.arrival {
        &held.arrivals
    } else {
        &held.departures
    };
    lines.iter().any(|l| {
        l.player_id == found.line.player_id
            && l.date == found.line.date
            && l.loan == found.line.loan
            && l.conversion == found.line.conversion
            && l.other_club_id == found.line.other_club_id
    })
}

/// The club's moves dated `from..=to` (ISO dates, both inclusive), less those `counted` in the
/// previous season's review.
pub(super) fn collect(
    game: &Game,
    club: &str,
    (from, to): (&str, &str),
    counted: Option<&Transfers>,
) -> Transfers {
    let in_window = |m: &&PlayerMovementEntry| m.date.as_str() >= from && m.date.as_str() <= to;
    let mut found: Vec<Found> = Vec::new();
    for player in &game.players {
        found.extend(
            player
                .movement_history
                .iter()
                .filter(in_window)
                .filter_map(|m| classify(club, &player.id, &player.match_name, false, m)),
        );
    }
    for player in &game.retired_players {
        found.extend(
            player
                .movements
                .iter()
                .filter(in_window)
                .filter_map(|m| classify(club, &player.id, &player.match_name, true, m)),
        );
    }
    // One entry, one line: the same move found twice (a record in both lists) counts once.
    let mut seen = BTreeSet::new();
    found.retain(|f| {
        seen.insert((
            f.line.player_id.clone(),
            f.line.date.clone(),
            f.line.loan,
            f.line.conversion,
            f.arrival,
            f.line.other_club_id.clone(),
        ))
    });
    if let Some(held) = counted {
        found.retain(|f| !listed_in(held, f));
    }
    let permanent_moves_without_fee = found.iter().filter(|f| f.fee_unrecorded).count() as u32;
    let (arrivals, departures): (Vec<Found>, Vec<Found>) =
        found.into_iter().partition(|f| f.arrival);
    let by_date = |a: &MoveLine, b: &MoveLine| {
        (&a.date, &a.player_id, a.conversion).cmp(&(&b.date, &b.player_id, b.conversion))
    };
    let mut arrivals: Vec<MoveLine> = arrivals.into_iter().map(|f| f.line).collect();
    let mut departures: Vec<MoveLine> = departures.into_iter().map(|f| f.line).collect();
    arrivals.sort_by(by_date);
    departures.sort_by(by_date);
    Transfers {
        net_fees_received: sum_of_fees(&departures, false) - sum_of_fees(&arrivals, false),
        net_loan_fees_received: sum_of_fees(&departures, true) - sum_of_fees(&arrivals, true),
        permanent_moves_without_fee,
        arrivals,
        departures,
    }
}

/// People who came or went: a loanee later bought is one arrival, not two.
pub(super) fn head_count(lines: &[MoveLine]) -> u32 {
    lines.iter().filter(|l| !l.conversion).count() as u32
}
