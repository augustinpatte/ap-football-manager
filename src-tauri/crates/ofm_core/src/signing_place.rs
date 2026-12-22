//! Whether one signing would have a place on the manager's senior list, told before he bids (RC32).
//!
//! The registration gate (`transfers::signing_place_refusal`) refuses at the end of a negotiation.
//! This is the same count read at the start of one, for one player: how many places are registered,
//! promised and usable, whether this deal already holds its own, how many must be freed, and the
//! day a place is known to come free. It decides nothing and promises nothing: the gate is asked
//! again when the deal is agreed and when it registers.

use domain::player::{LoanOfferStatus, Player, SquadRole, TransferOfferStatus};
use serde::Serialize;

use crate::game::Game;
use crate::senior_places::{PlaceReason, senior_places};
use crate::transfers::{places_to_free_for_a_signing, transfer_registration_date};

/// What the senior list says about signing one player.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SigningPlace {
    pub limit: usize,
    /// Senior players registered with the club today.
    pub registered: usize,
    /// Places promised to other players: this deal's own reservation is not among them.
    pub held: usize,
    pub loan_returns: usize,
    pub pending_transfers: usize,
    pub pending_loans: usize,
    /// Places this player could take today.
    pub usable: usize,
    /// This player's own deal is agreed and one of the places is already his.
    pub own_place_held: bool,
    /// The player is at the club already, so a deal for him takes no new place.
    pub already_at_club: bool,
    /// How many places must be freed before the gate lets him in; 0 when it would today.
    pub places_to_free: usize,
    /// The day a deal agreed today would register (`YYYY-MM-DD`): today for a free agent or while
    /// the window is open, its next opening otherwise. `None` when no opening is known.
    pub registers_on: Option<String>,
    /// The first day on which departures already agreed leave him a place, when some are needed and
    /// enough are known. A contract that may be renewed is not a known departure.
    pub place_known_on: Option<String>,
}

/// The day `player`, registered at `team_id`, is already due to leave its list: the end of his loan
/// here, or the registration of a sale agreed.
fn known_departure<'a>(player: &'a Player, team_id: &str) -> Option<&'a str> {
    if player.retired
        || player.squad_role != SquadRole::Senior
        || player.team_id.as_deref() != Some(team_id)
    {
        return None;
    }
    let loan_ends = player
        .active_loan
        .as_ref()
        .filter(|loan| loan.parent_team_id != team_id)
        .map(|loan| loan.end_date.as_str());
    let sold = player
        .transfer_offers
        .iter()
        .find(|o| o.status == TransferOfferStatus::PendingRegistration && o.from_team_id != team_id)
        .and_then(|o| o.registration_date.as_deref());
    loan_ends.into_iter().chain(sold).min()
}

/// Reads the senior list of `team_id` for a deal that would bring `player_id` to it.
pub fn signing_place(game: &Game, team_id: &str, player_id: &str) -> Result<SigningPlace, String> {
    let player = game
        .players
        .iter()
        .find(|p| p.id == player_id)
        .ok_or("be.error.playerNotFound")?;
    let already_at_club = player.team_id.as_deref() == Some(team_id);
    let own_place_held = !already_at_club
        && (player.transfer_offers.iter().any(|o| {
            o.status == TransferOfferStatus::PendingRegistration && o.from_team_id == team_id
        }) || player.loan_offers.iter().any(|o| {
            o.status == LoanOfferStatus::PendingRegistration && o.from_team_id == team_id
        }));

    let mut places = senior_places(game, team_id);
    places.held.retain(|c| c.player_id != player_id);
    let places_to_free = if already_at_club {
        0
    } else {
        places_to_free_for_a_signing(game, team_id, player_id)
    };
    let place_known_on = places_to_free.checked_sub(1).and_then(|last| {
        let mut days: Vec<&str> = game
            .players
            .iter()
            .filter_map(|p| known_departure(p, team_id))
            .collect();
        days.sort_unstable();
        days.get(last).map(|day| (*day).to_string())
    });

    Ok(SigningPlace {
        limit: places.limit,
        registered: places.registered,
        held: places.held.len(),
        loan_returns: places.held_for(PlaceReason::LoanReturn),
        pending_transfers: places.held_for(PlaceReason::PendingTransfer),
        pending_loans: places.held_for(PlaceReason::PendingLoan),
        usable: places
            .limit
            .saturating_sub(places.registered + places.held.len()),
        own_place_held,
        already_at_club,
        places_to_free,
        registers_on: if player.team_id.is_none() {
            Some(game.clock.current_date.date_naive())
        } else {
            transfer_registration_date(game).ok()
        }
        .map(|day| day.format("%Y-%m-%d").to_string()),
        place_known_on,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::squad_intelligence::test_squads::{Squad, team};
    use crate::transfers::signing_place_refusal;
    use domain::player::{ActiveLoan, Position};
    use domain::season::TransferWindowStatus;

    const CLUB: &str = "club";
    const TARGET: &str = "target";

    fn loan(parent: &str, borrower: &str, end: &str) -> ActiveLoan {
        ActiveLoan {
            parent_team_id: parent.to_string(),
            loan_team_id: borrower.to_string(),
            loan_team_name: None,
            start_date: "2026-07-01".to_string(),
            end_date: end.to_string(),
            wage_contribution_pct: 50,
            buy_option_fee: None,
            loan_start_minutes: 0,
            loan_start_appearances: 0,
            development_reported_minutes: 0,
            development_reported_appearances: 0,
            terms_source: Default::default(),
            return_place_held: true,
        }
    }

    fn agree_purchase(player: &mut Player, buyer: &str, day: &str) {
        player.transfer_offers.push(
            serde_json::from_value(serde_json::json!({
                "id": format!("o-{}", player.id), "from_team_id": buyer, "fee": 1,
                "wage_offered": 0, "status": "PendingRegistration", "date": "2026-11-22",
                "registration_date": day
            }))
            .unwrap(),
        );
    }

    /// `registered` seniors at the club, `away` more out on loan with their place held, and one
    /// target at another club.
    fn game(registered: usize, away: usize) -> Game {
        let mut players = Squad::new()
            .add(
                Position::CentralMidfielder,
                &vec![60; registered + away + 1],
            )
            .players;
        for (index, player) in players.iter_mut().enumerate() {
            player.id = format!("p{index}");
            player.team_id = Some(CLUB.to_string());
            if (registered..registered + away).contains(&index) {
                player.team_id = Some("other".to_string());
                player.active_loan = Some(loan(CLUB, "other", "2027-06-30"));
            }
        }
        let target = players.last_mut().unwrap();
        target.id = TARGET.to_string();
        target.team_id = Some("other".to_string());
        let mut club = team("4-4-2", 1_000_000, 500_000);
        club.id = CLUB.to_string();
        let manager = domain::manager::Manager::new(
            "m".into(),
            "A".into(),
            "B".into(),
            "1980-01-01".into(),
            "ENG".into(),
        );
        let clock = "2026-11-22T12:00:00Z".parse().unwrap();
        let mut game = Game::new(
            crate::clock::GameClock::new(clock),
            manager,
            vec![club],
            players,
            Vec::new(),
            Vec::new(),
        );
        game.season_context.transfer_window.status = TransferWindowStatus::Closed;
        game.season_context.transfer_window.opens_on = Some("2027-01-01".to_string());
        game
    }

    fn player<'a>(game: &'a mut Game, id: &str) -> &'a mut Player {
        game.players.iter_mut().find(|p| p.id == id).unwrap()
    }

    fn read(game: &Game) -> SigningPlace {
        let place = signing_place(game, CLUB, TARGET).unwrap();
        assert_eq!(
            place.places_to_free > 0,
            signing_place_refusal(game, CLUB, TARGET).is_some(),
            "the projection and the gate disagree: {place:?}"
        );
        assert_eq!(place.usable > 0, place.places_to_free == 0, "{place:?}");
        place
    }

    /// Given 19 registered seniors with 11 places held for loan returns, and 30 registered
    /// When a signing is read
    /// Then both lists are full for him, and each says why.
    #[test]
    fn a_list_full_of_promises_is_told_apart_from_a_list_full_of_players() {
        let promised = read(&game(19, 11));
        assert_eq!((promised.registered, promised.held), (19, 11));
        assert_eq!(
            (
                promised.loan_returns,
                promised.usable,
                promised.places_to_free
            ),
            (11, 0, 1)
        );
        let full = read(&game(30, 0));
        assert_eq!((full.registered, full.held, full.usable), (30, 0, 0));
        assert_eq!(full.places_to_free, 1);
    }

    /// Given one usable place and a club with no senior at all
    /// When a signing is read
    /// Then neither is blocked.
    #[test]
    fn a_free_place_is_reported_as_usable() {
        assert_eq!(read(&game(18, 11)).usable, 1);
        assert_eq!(read(&game(0, 0)).usable, 30);
    }

    /// Given the last place promised to this very player
    /// When his deal is read, and then another player's
    /// Then his own reservation is not counted against him, and it is against the other.
    #[test]
    fn a_deals_own_reservation_counts_only_against_the_others() {
        let mut g = game(18, 11);
        agree_purchase(player(&mut g, TARGET), CLUB, "2027-01-01");
        let own = read(&g);
        assert!(own.own_place_held);
        assert_eq!((own.held, own.usable), (11, 1));

        let mut rival = player(&mut g, TARGET).clone();
        rival.id = "rival".to_string();
        rival.transfer_offers.clear();
        g.players.push(rival);
        let other = signing_place(&g, CLUB, "rival").unwrap();
        assert!(!other.own_place_held);
        assert_eq!((other.pending_transfers, other.usable), (1, 0));
        assert_eq!(other.places_to_free, 1);
        assert!(signing_place_refusal(&g, CLUB, "rival").is_some());
    }

    /// Given a full list with two players here on loan until different days
    /// When a signing is read
    /// Then the day the first of them leaves is named; two over the limit, the day the second does.
    #[test]
    fn a_known_departure_gives_the_day_a_place_comes_free() {
        let mut g = game(30, 0);
        player(&mut g, "p0").active_loan = Some(loan("other", CLUB, "2027-06-30"));
        player(&mut g, "p1").active_loan = Some(loan("other", CLUB, "2027-01-31"));
        assert_eq!(read(&g).place_known_on.as_deref(), Some("2027-01-31"));

        player(&mut g, "p2").transfer_offers.clear();
        let mut extra = player(&mut g, "p2").clone();
        extra.id = "p31".to_string();
        g.players.push(extra);
        assert_eq!(read(&g).place_known_on.as_deref(), Some("2027-06-30"));
    }

    /// Given a full list with no departure agreed, only contracts that end one day
    /// When a signing is read
    /// Then no day is promised.
    #[test]
    fn an_unknown_departure_is_never_promised() {
        assert_eq!(read(&game(30, 0)).place_known_on, None);
        assert_eq!(read(&game(18, 0)).place_known_on, None, "none is needed");
    }

    /// Given a sale already agreed that registers in January
    /// When a signing into the full list is read
    /// Then the day the sold player leaves is the day a place is known to come free.
    #[test]
    fn a_sale_already_agreed_is_a_known_departure() {
        let mut g = game(30, 0);
        agree_purchase(player(&mut g, "p4"), "other", "2027-01-01");
        assert_eq!(read(&g).place_known_on.as_deref(), Some("2027-01-01"));
    }

    /// Given the window shut until January, then open
    /// When a signing is read
    /// Then it registers on the opening day, then today.
    #[test]
    fn the_registration_day_follows_the_window() {
        let mut g = game(20, 0);
        assert_eq!(read(&g).registers_on.as_deref(), Some("2027-01-01"));
        g.season_context.transfer_window.status = TransferWindowStatus::Open;
        assert_eq!(read(&g).registers_on.as_deref(), Some("2026-11-22"));
        g.season_context.transfer_window.status = TransferWindowStatus::Closed;
        g.season_context.transfer_window.opens_on = None;
        assert_eq!(read(&g).registers_on, None);
        // A free agent waits for no window.
        player(&mut g, TARGET).team_id = None;
        assert_eq!(read(&g).registers_on.as_deref(), Some("2026-11-22"));
    }

    /// Given a full list and a player who is already here on loan
    /// When a deal to keep him is read
    /// Then he needs no new place.
    #[test]
    fn a_player_already_at_the_club_needs_no_place() {
        let mut g = game(30, 0);
        player(&mut g, "p0").active_loan = Some(loan("other", CLUB, "2027-06-30"));
        let place = signing_place(&g, CLUB, "p0").unwrap();
        assert!(place.already_at_club);
        assert_eq!(place.places_to_free, 0);
    }

    /// Given a full list with held places
    /// When the manager gives one up
    /// Then the same signing, read again, has a place, and reading changed nothing.
    #[test]
    fn giving_up_a_held_place_opens_the_deal() {
        let mut g = game(19, 11);
        let before = serde_json::to_value(&g.players).unwrap();
        assert_eq!(read(&g).usable, 0);
        assert_eq!(serde_json::to_value(&g.players).unwrap(), before);
        crate::senior_places::set_return_place(&mut g, CLUB, "p19", false).unwrap();
        assert_eq!(read(&g).usable, 1);
    }

    fn loan_waiting_for_january() -> domain::player::LoanOffer {
        serde_json::from_value(serde_json::json!({
            "id": "l", "from_team_id": CLUB, "parent_team_id": "other",
            "start_date": "2027-01-01", "end_date": "2027-06-30", "wage_contribution_pct": 50,
            "status": "PendingRegistration", "date": "2026-11-22"
        }))
        .unwrap()
    }

    /// Given the last place, and a loan agreed for another player that waits for the window
    /// When a signing is read, and read again after the career went through its stored form
    /// Then the loan holds that place both times.
    #[test]
    fn a_loan_agreed_for_january_holds_the_last_place_before_and_after_a_reload() {
        let mut g = game(29, 0);
        let mut coming = player(&mut g, TARGET).clone();
        coming.id = "coming".to_string();
        coming.loan_offers.push(loan_waiting_for_january());
        g.players.push(coming);
        let place = read(&g);
        assert_eq!((place.pending_loans, place.usable), (1, 0));

        let stored = serde_json::to_string(&g.players).unwrap();
        g.players = serde_json::from_str(&stored).unwrap();
        assert_eq!(read(&g), place);
    }

    /// Given one usable place and two agreed arrivals waiting for it
    /// When each deal is read
    /// Then each holds its own place and still needs one freed: neither is told it is safe.
    #[test]
    fn two_agreed_deals_for_one_place_are_both_short() {
        let mut g = game(29, 0);
        agree_purchase(player(&mut g, TARGET), CLUB, "2027-01-01");
        let mut rival = player(&mut g, TARGET).clone();
        rival.id = "rival".to_string();
        g.players.push(rival);
        for id in [TARGET, "rival"] {
            let place = signing_place(&g, CLUB, id).unwrap();
            assert!(place.own_place_held);
            assert_eq!((place.usable, place.places_to_free), (0, 1), "{id}");
        }
    }

    /// Given a loan agreed for the player himself
    /// When his deal is read
    /// Then the place it holds is his own.
    #[test]
    fn a_loan_agreed_for_him_is_his_own_place() {
        let mut g = game(29, 0);
        player(&mut g, TARGET)
            .loan_offers
            .push(loan_waiting_for_january());
        let place = read(&g);
        assert!(place.own_place_held);
        assert_eq!((place.pending_loans, place.usable), (0, 1));
    }

    /// Given a full list, and a player sold for January who holds no senior place
    /// When a signing is read
    /// Then his leaving promises none.
    #[test]
    fn a_departure_that_frees_no_senior_place_is_not_promised() {
        let mut g = game(30, 0);
        let mut young = player(&mut g, "p4").clone();
        young.id = "young".to_string();
        young.squad_role = SquadRole::Youth;
        agree_purchase(&mut young, "other", "2027-01-01");
        g.players.push(young);
        assert_eq!(read(&g).place_known_on, None);
    }

    /// Given a full senior list and young players of the club's own
    /// When a signing is read
    /// Then the young players take no senior place, so one senior fewer is enough.
    #[test]
    fn youth_players_take_no_senior_place() {
        let mut g = game(30, 0);
        player(&mut g, "p3").squad_role = SquadRole::Youth;
        let place = read(&g);
        assert_eq!((place.registered, place.usable), (29, 1));
    }

    /// Given an id nobody has
    /// When a signing is read
    /// Then it is refused by name rather than read as an empty list.
    #[test]
    fn an_unknown_player_is_refused() {
        assert_eq!(
            signing_place(&game(1, 0), CLUB, "nobody").unwrap_err(),
            "be.error.playerNotFound"
        );
    }
}
