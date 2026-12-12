//! How a movement in a player's ledger reads from one club's side. The season review and the run
//! report both count a club's moves; this is the one place that says which entry is which.

use domain::player::{PlayerMovementEntry, PlayerMovementKind};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum TransferKind {
    /// A player bought, by a transfer or by exercising a loan's purchase option.
    Purchase,
    Sale,
    /// A player borrowed by the club.
    LoanIn,
    /// A player of the club lent out.
    LoanOut,
    /// A player of the club came back from a loan.
    LoanReturned,
    /// A borrowed player went back to his own club.
    LoanEnded,
    /// A free agent signed.
    FreeSigning,
}

/// How a movement reads from the club's side, when it is a transfer of a player.
pub(crate) fn transfer_kind(entry: &PlayerMovementEntry, club_id: &str) -> Option<TransferKind> {
    let arrives = entry.to_team_id.as_deref() == Some(club_id);
    let leaves = entry.from_team_id.as_deref() == Some(club_id);
    match (&entry.kind, arrives, leaves) {
        (PlayerMovementKind::PermanentTransfer | PlayerMovementKind::LoanToBuy, true, false) => {
            Some(TransferKind::Purchase)
        }
        (PlayerMovementKind::PermanentTransfer | PlayerMovementKind::LoanToBuy, false, true) => {
            Some(TransferKind::Sale)
        }
        (PlayerMovementKind::LoanStart, true, false) => Some(TransferKind::LoanIn),
        (PlayerMovementKind::LoanStart, false, true) => Some(TransferKind::LoanOut),
        (PlayerMovementKind::LoanReturn, true, false) => Some(TransferKind::LoanReturned),
        (PlayerMovementKind::LoanReturn, false, true) => Some(TransferKind::LoanEnded),
        (PlayerMovementKind::FreeAgentSigning, true, _) => Some(TransferKind::FreeSigning),
        _ => None,
    }
}
