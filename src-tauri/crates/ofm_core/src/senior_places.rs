//! Who holds the places of a club's senior list, one by one (PLAYTEST16).
//!
//! The registration gate (`transfers::registration`) answers "is there a place?". A manager who
//! is refused needs the other half: who is on the list, which places are promised and to whom,
//! until when, and which of them he may take back. This module is that one reading, built from the
//! same predicates the gate counts with, so the screen and the refusal cannot disagree.
//!
//! The only place that can be taken back is the one held for a senior of the club who is out on
//! loan: the loan, his registration with the borrower and his contract are untouched, and he comes
//! home registered if a place is free that day and off the list if not (the rule DATA8 introduced
//! for clubs that cannot hold every return place). A purchase or a loan already agreed is a
//! commitment to another party and is never given up here.

use domain::player::{LoanOfferStatus, Player, SquadRole, TransferOfferStatus};
use serde::Serialize;

use crate::game::Game;
use crate::transfers::holds_return_place;

/// The refusals, as translation keys.
const ERR_NOT_ON_LOAN_FROM_US: &str = "be.error.registration.notOurLoanee";
const ERR_NOT_A_SENIOR: &str = "be.error.registration.loaneeNotSenior";

/// Why a place is promised to somebody who is not on the list today.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum PlaceReason {
    /// A senior of the club is out on loan and his place waits for him.
    LoanReturn,
    /// A purchase is agreed and registers on a later day.
    PendingTransfer,
    /// A loan in is agreed and registers on a later day.
    PendingLoan,
}

/// One player and the place that is, or was, promised to him. Carries nothing a scout would have
/// to find out: a name, a club, a date.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PlaceCommitment {
    pub player_id: String,
    pub player_name: String,
    pub reason: PlaceReason,
    /// The borrower for a loan return; the selling or lending club for an arrival.
    pub other_club: String,
    /// The day the loan ends, or the deal registers (`YYYY-MM-DD`).
    pub date: Option<String>,
}

/// A player the club owns and has not registered.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ListedPlayer {
    pub player_id: String,
    pub player_name: String,
}

/// A club's senior list: who holds each place.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SeniorPlaces {
    pub limit: usize,
    /// Senior players registered with the club today, loanees from other clubs included.
    pub registered: usize,
    /// Of `registered`, those here on loan.
    pub loaned_in: usize,
    /// The places promised to others, each with its reason.
    pub held: Vec<PlaceCommitment>,
    /// Seniors out on loan whose place the club has given up: they may be given one again.
    pub given_up: Vec<PlaceCommitment>,
    /// Contracted players off the list.
    pub unregistered: Vec<ListedPlayer>,
    pub youth: usize,
    /// Places a new signing or promotion could take today.
    pub usable: usize,
}

impl SeniorPlaces {
    /// How many of the held places are for this reason.
    pub fn held_for(&self, reason: PlaceReason) -> usize {
        self.held.iter().filter(|c| c.reason == reason).count()
    }
}

fn loan_return(game: &Game, player: &Player) -> Option<PlaceCommitment> {
    let loan = player.active_loan.as_ref()?;
    Some(PlaceCommitment {
        player_id: player.id.clone(),
        player_name: player.match_name.clone(),
        reason: PlaceReason::LoanReturn,
        other_club: loan
            .loan_team_name
            .clone()
            .unwrap_or_else(|| game.team_name_or_id(&loan.loan_team_id)),
        date: Some(loan.end_date.clone()),
    })
}

fn arrivals(game: &Game, player: &Player, team_id: &str) -> Vec<PlaceCommitment> {
    let from = player
        .team_id
        .as_deref()
        .map_or_else(String::new, |club| game.team_name_or_id(club));
    let commitment = |reason, date: Option<String>| PlaceCommitment {
        player_id: player.id.clone(),
        player_name: player.match_name.clone(),
        reason,
        other_club: from.clone(),
        date,
    };
    let purchase = player
        .transfer_offers
        .iter()
        .find(|o| o.status == TransferOfferStatus::PendingRegistration && o.from_team_id == team_id)
        .map(|o| commitment(PlaceReason::PendingTransfer, o.registration_date.clone()));
    let loan = player
        .loan_offers
        .iter()
        .find(|o| o.status == LoanOfferStatus::PendingRegistration && o.from_team_id == team_id)
        .map(|o| commitment(PlaceReason::PendingLoan, Some(o.start_date.clone())));
    purchase.into_iter().chain(loan).collect()
}

/// The senior list of `team_id`, place by place.
pub fn senior_places(game: &Game, team_id: &str) -> SeniorPlaces {
    let capacity = crate::contracts::squad_capacity(game, team_id);
    let mut held = Vec::new();
    let mut given_up = Vec::new();
    let mut unregistered = Vec::new();
    for player in game.players.iter().filter(|p| !p.retired) {
        if player.team_id.as_deref() == Some(team_id) {
            if player.squad_role == SquadRole::Unregistered {
                unregistered.push(ListedPlayer {
                    player_id: player.id.clone(),
                    player_name: player.match_name.clone(),
                });
            }
            continue;
        }
        let ours_on_loan = player.squad_role == SquadRole::Senior
            && player
                .active_loan
                .as_ref()
                .is_some_and(|loan| loan.parent_team_id == team_id);
        if ours_on_loan {
            if holds_return_place(player, team_id) {
                held.extend(loan_return(game, player));
            } else {
                given_up.extend(loan_return(game, player));
            }
        }
        held.extend(arrivals(game, player, team_id));
    }
    let by_date = |a: &PlaceCommitment, b: &PlaceCommitment| {
        a.date
            .cmp(&b.date)
            .then_with(|| a.player_id.cmp(&b.player_id))
    };
    held.sort_by(by_date);
    given_up.sort_by(by_date);
    unregistered.sort_by(|a, b| a.player_id.cmp(&b.player_id));
    SeniorPlaces {
        limit: capacity.senior_limit,
        registered: capacity.registered_seniors,
        loaned_in: capacity.loaned_in,
        usable: capacity
            .senior_limit
            .saturating_sub(capacity.registered_seniors + held.len()),
        youth: capacity.youth,
        held,
        given_up,
        unregistered,
    }
}

/// Gives up, or takes back, the place held for the return of `player_id`, a senior of `team_id`
/// out on loan. Giving it up changes nothing but the promise; taking it back needs a free place.
pub fn set_return_place(
    game: &mut Game,
    team_id: &str,
    player_id: &str,
    held: bool,
) -> Result<(), String> {
    let player = game
        .players
        .iter()
        .find(|p| p.id == player_id && !p.retired)
        .ok_or("be.error.playerNotFound")?;
    let ours = player.team_id.as_deref() != Some(team_id)
        && player
            .active_loan
            .as_ref()
            .is_some_and(|loan| loan.parent_team_id == team_id);
    if !ours {
        return Err(ERR_NOT_ON_LOAN_FROM_US.to_string());
    }
    if player.squad_role != SquadRole::Senior {
        return Err(ERR_NOT_A_SENIOR.to_string());
    }
    if held == holds_return_place(player, team_id) {
        return Ok(());
    }
    if held && let Some(refusal) = crate::transfers::signing_place_refusal(game, team_id, player_id)
    {
        return Err(refusal);
    }
    if let Some(loan) = game
        .players
        .iter_mut()
        .find(|p| p.id == player_id)
        .and_then(|p| p.active_loan.as_mut())
    {
        loan.return_place_held = held;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::squad_intelligence::test_squads::{Squad, team};
    use domain::player::{ActiveLoan, Position, TransferOffer};

    const CLUB: &str = "club";

    /// A club with `seniors` registered midfielders and one of its seniors, "away", on loan.
    fn game(seniors: usize) -> Game {
        let ratings: Vec<u8> = (0..seniors).map(|_| 60).collect();
        let mut players = Squad::new()
            .add(Position::CentralMidfielder, &ratings)
            .players;
        for player in &mut players {
            player.team_id = Some(CLUB.to_string());
        }
        let mut away = players[0].clone();
        away.id = "away".to_string();
        away.match_name = "Away".to_string();
        away.team_id = Some("other".to_string());
        away.active_loan = Some(ActiveLoan {
            parent_team_id: CLUB.to_string(),
            loan_team_id: "other".to_string(),
            loan_team_name: Some("Reserves".to_string()),
            start_date: "2026-07-01".to_string(),
            end_date: "2027-06-30".to_string(),
            wage_contribution_pct: 50,
            buy_option_fee: None,
            loan_start_minutes: 0,
            loan_start_appearances: 0,
            development_reported_minutes: 0,
            development_reported_appearances: 0,
            terms_source: Default::default(),
            return_place_held: true,
        });
        players.push(away);
        let mut club = team("4-4-2", 1_000_000, 500_000);
        club.id = CLUB.to_string();
        let manager = domain::manager::Manager::new(
            "m".into(),
            "A".into(),
            "B".into(),
            "1980-01-01".into(),
            "ENG".into(),
        );
        Game::new(
            crate::clock::GameClock::new(chrono::Utc::now()),
            manager,
            vec![club],
            players,
            Vec::new(),
            Vec::new(),
        )
    }

    /// Given a club with 28 registered seniors, one senior out on loan and a purchase agreed
    /// When its places are read
    /// Then both promises are listed with their reason, and no place is usable: the figure the
    ///      registration gate refuses on.
    #[test]
    fn every_promised_place_is_named_and_matches_the_gate() {
        let mut g = game(28);
        let mut incoming = g.players[0].clone();
        incoming.id = "bought".to_string();
        incoming.team_id = Some("other".to_string());
        incoming.transfer_offers = vec![TransferOffer {
            from_team_id: CLUB.to_string(),
            status: TransferOfferStatus::PendingRegistration,
            registration_date: Some("2027-01-01".to_string()),
            ..serde_json::from_value(serde_json::json!({
                "id": "o", "from_team_id": CLUB, "fee": 1, "wage_offered": 0,
                "last_manager_fee": null, "negotiation_round": 1, "suggested_counter_fee": null,
                "status": "PendingRegistration", "date": "2026-12-01"
            }))
            .unwrap()
        }];
        g.players.push(incoming);

        let places = senior_places(&g, CLUB);

        assert_eq!((places.registered, places.usable), (28, 0));
        assert_eq!(places.held_for(PlaceReason::LoanReturn), 1);
        assert_eq!(places.held_for(PlaceReason::PendingTransfer), 1);
        let away = places.held.iter().find(|c| c.player_id == "away").unwrap();
        assert_eq!(away.other_club, "Reserves");
        assert_eq!(away.date.as_deref(), Some("2027-06-30"));
        assert!(crate::transfers::signing_place_refusal(&g, CLUB, "").is_some());
    }

    /// Given a full list with a place held for a loanee
    /// When the manager gives that place up
    /// Then one place is usable, the loan is untouched, and it is listed among those given up.
    #[test]
    fn giving_up_a_return_place_frees_it_and_keeps_the_loan() {
        let mut g = game(29);
        assert_eq!(senior_places(&g, CLUB).usable, 0);

        set_return_place(&mut g, CLUB, "away", false).unwrap();

        let places = senior_places(&g, CLUB);
        assert_eq!(places.usable, 1);
        assert_eq!(places.given_up.len(), 1);
        let away = g.players.iter().find(|p| p.id == "away").unwrap();
        assert_eq!(away.team_id.as_deref(), Some("other"));
        assert_eq!(away.squad_role, SquadRole::Senior);
        assert_eq!(away.active_loan.as_ref().unwrap().end_date, "2027-06-30");
    }

    /// Given a place given up and the list since filled
    /// When the manager tries to take it back
    /// Then he is refused with the squad-full sentence and nothing changes.
    #[test]
    fn a_return_place_cannot_be_taken_back_from_a_full_list() {
        let mut g = game(30);
        set_return_place(&mut g, CLUB, "away", false).unwrap();

        let refusal = set_return_place(&mut g, CLUB, "away", true).unwrap_err();

        assert!(
            refusal.starts_with("be.error.freeAgents.squadFull"),
            "{refusal}"
        );
        assert_eq!(senior_places(&g, CLUB).given_up.len(), 1);
    }

    /// Given a player of the club who is not out on loan
    /// When a return place is changed for him
    /// Then it is refused.
    #[test]
    fn only_the_clubs_own_loanee_has_a_return_place() {
        let mut g = game(20);
        let own = g.players[0].id.clone();
        assert_eq!(
            set_return_place(&mut g, CLUB, &own, false).unwrap_err(),
            ERR_NOT_ON_LOAN_FROM_US
        );
    }
}
