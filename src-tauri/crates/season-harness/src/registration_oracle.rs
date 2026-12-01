//! An independent measurement of senior registration, for DATA8.
//!
//! The registration gate lives in `ofm_core::transfers::registration`. This module restates what a
//! club's commitments to its senior list are from the **raw player fields** alone, and holds its own
//! copy of the limit, so a test or a study that asks "is any club over the limit?" does not depend on
//! the code it is checking. It deliberately imports nothing from `ofm_core`'s transfer code.
//!
//! The concepts are kept apart, because they are not interchangeable (DATA8 §A1):
//!
//! * **contractual ownership** — `Player::contract_club_id` (the parent while on loan);
//! * **current playing club** — `team_id`;
//! * **senior registration** — `team_id` is the club, role `Senior`, not retired;
//! * **academy** — `team_id` is the club, role `Youth`;
//! * **unregistered** — `team_id` is the club, role `Unregistered` (contracted, not on the list);
//! * **active loan** — `active_loan`, with its parent and borrower;
//! * **reserved return place** — a senior of the club out on loan elsewhere whose place the club
//!   still holds (`ActiveLoan::return_place_held`);
//! * **pending registration** — an agreed purchase or loan waiting for its registration date.

use std::collections::{BTreeMap, HashMap, HashSet};

use domain::player::{LoanOfferStatus, Player, TransferOfferStatus};

/// The senior list's limit. A second copy on purpose: an oracle must not read the code under test.
pub const SENIOR_LIMIT: usize = 30;

/// What one club holds, by each concept.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Commitments {
    /// Players whose contract the club holds (own players, on loan or not), not retired.
    pub contracted: usize,
    /// Registered seniors (loanees from other clubs included, the club's own loanees excluded).
    pub registered: usize,
    /// Of `registered`, those who are with the club on loan.
    pub loaned_in: usize,
    /// Academy players.
    pub academy: usize,
    /// Contracted players the club has not registered on its senior list.
    pub unregistered: usize,
    /// The club's own registered seniors out on loan whose return place it holds.
    pub loaned_out_seniors: usize,
    /// The club's own players out on loan with no place held for them: not registered seniors, or
    /// the club gave the place up.
    pub loaned_out_others: usize,
    /// Purchases agreed and waiting to register, for this club.
    pub pending_purchases: usize,
    /// Loans agreed and waiting to register, for this club.
    pub pending_loans: usize,
}

impl Commitments {
    /// Everything the club has promised a place on its senior list to.
    pub fn full_registration_commitments(self) -> usize {
        self.registered + self.loaned_out_seniors + self.pending_purchases + self.pending_loans
    }

    /// Places left for a genuine new signing.
    pub fn recruitment_capacity(self) -> usize {
        SENIOR_LIMIT.saturating_sub(self.full_registration_commitments())
    }

    pub fn is_over_by_registration(self) -> bool {
        self.registered > SENIOR_LIMIT
    }

    pub fn is_over_by_commitments(self) -> bool {
        self.full_registration_commitments() > SENIOR_LIMIT
    }
}

fn role_is(player: &Player, name: &str) -> bool {
    // By name, so this module reads the same whichever roles the build knows.
    format!("{:?}", player.squad_role) == name
}

/// The commitments of every club in `club_ids`, in one pass over `players`.
pub fn commitments_by_club(
    players: &[Player],
    club_ids: &HashSet<String>,
) -> HashMap<String, Commitments> {
    let mut by_club: HashMap<String, Commitments> = club_ids
        .iter()
        .map(|id| (id.clone(), Commitments::default()))
        .collect();
    for player in players.iter().filter(|player| !player.retired) {
        if let Some(owner) = player.contract_club_id()
            && let Some(held) = by_club.get_mut(owner)
        {
            held.contracted += 1;
        }
        if let Some(club) = player.team_id.as_deref()
            && let Some(held) = by_club.get_mut(club)
        {
            if role_is(player, "Senior") {
                held.registered += 1;
                if player.active_loan.is_some() {
                    held.loaned_in += 1;
                }
            } else if role_is(player, "Youth") {
                held.academy += 1;
            } else if role_is(player, "Unregistered") {
                held.unregistered += 1;
            }
        }
        if let Some(loan) = &player.active_loan
            && player.team_id.as_deref() != Some(loan.parent_team_id.as_str())
            && let Some(held) = by_club.get_mut(&loan.parent_team_id)
        {
            // A place is held for him only if he is a registered senior and his owner has not given
            // the place up (`return_place_held`).
            if role_is(player, "Senior") && loan.return_place_held {
                held.loaned_out_seniors += 1;
            } else {
                held.loaned_out_others += 1;
            }
        }
        for offer in &player.transfer_offers {
            if offer.status == TransferOfferStatus::PendingRegistration
                && player.team_id.as_deref() != Some(offer.from_team_id.as_str())
                && let Some(held) = by_club.get_mut(&offer.from_team_id)
            {
                held.pending_purchases += 1;
            }
        }
        for offer in &player.loan_offers {
            if offer.status == LoanOfferStatus::PendingRegistration
                && player.team_id.as_deref() != Some(offer.from_team_id.as_str())
                && let Some(held) = by_club.get_mut(&offer.from_team_id)
            {
                held.pending_loans += 1;
            }
        }
    }
    by_club
}

/// A histogram bucketed the way the DATA8 report states it.
pub fn buckets(values: impl Iterator<Item = usize>) -> BTreeMap<&'static str, usize> {
    let mut out: BTreeMap<&'static str, usize> = BTreeMap::new();
    for value in values {
        let key = match value {
            0 => "00",
            1..=14 => "01-14",
            15..=24 => "15-24",
            25..=29 => "25-29",
            30 => "30",
            31..=35 => "31-35",
            36..=40 => "36-40",
            _ => "41+",
        };
        *out.entry(key).or_default() += 1;
    }
    out
}

/// The clubs over the limit by commitments, as `(club, registered, commitments)`.
pub fn clubs_over_by_commitments(
    held: &HashMap<String, Commitments>,
) -> Vec<(String, usize, usize)> {
    let mut over: Vec<(String, usize, usize)> = held
        .iter()
        .filter(|(_, held)| held.is_over_by_commitments())
        .map(|(club, held)| {
            (
                club.clone(),
                held.registered,
                held.full_registration_commitments(),
            )
        })
        .collect();
    over.sort();
    over
}

/// Where a player whose `team_id` is no club of the world stands (DATA8 §A4).
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct ExternalPlayers {
    /// Distinct team ids that are no club of the world.
    pub ids: usize,
    pub players: usize,
    /// On loan from a club of the world to a club the world does not contain.
    pub on_loan_from_a_world_club: usize,
    /// On loan whose parent is not a club of the world either.
    pub on_loan_from_an_outsider: usize,
    /// Not on loan at all: owned by the outside club.
    pub owned_by_the_outside_club: usize,
    pub retired: usize,
    pub registered_seniors: usize,
    pub academy: usize,
    pub unregistered: usize,
    /// Distinct outside team ids holding exactly one registered senior.
    pub ids_with_one_senior: usize,
}

pub fn external_players(players: &[Player], club_ids: &HashSet<String>) -> ExternalPlayers {
    let mut out = ExternalPlayers::default();
    let mut ids: HashSet<&str> = HashSet::new();
    let mut seniors_per_id: HashMap<&str, usize> = HashMap::new();
    for player in players {
        let Some(team) = player.team_id.as_deref() else {
            continue;
        };
        if club_ids.contains(team) {
            continue;
        }
        ids.insert(team);
        out.players += 1;
        if player.retired {
            out.retired += 1;
            continue;
        }
        match &player.active_loan {
            Some(loan) if club_ids.contains(&loan.parent_team_id) => {
                out.on_loan_from_a_world_club += 1
            }
            Some(_) => out.on_loan_from_an_outsider += 1,
            None => out.owned_by_the_outside_club += 1,
        }
        if role_is(player, "Senior") {
            out.registered_seniors += 1;
            *seniors_per_id.entry(team).or_default() += 1;
        } else if role_is(player, "Youth") {
            out.academy += 1;
        } else if role_is(player, "Unregistered") {
            out.unregistered += 1;
        }
    }
    out.ids = ids.len();
    out.ids_with_one_senior = seniors_per_id.values().filter(|n| **n == 1).count();
    out
}
