#![cfg(test)]

//! PLAYTEST16: what the owner met playing a delegated Real Madrid, as scenarios. A squad was
//! stripped of players on the strength of what the money could buy, a first team was left off its
//! own list to hold places for its reserves, and nobody was bought in their stead.

use domain::delegation::{DelegationMode, Duty, ProposalAction};
use domain::negotiation_policy::{BuyingStance, SellingStance};
use domain::player::{ActiveLoan, Player, Position, SquadRole, TransferOfferStatus};

use super::delegation::resolve_proposal;
use super::delegation_scenarios::{
    add_squad, days, fair, is_sold_or_agreed, logged, member, offer_for, proposals_of, world,
};
use crate::game::Game;

fn total(mut g: Game) -> Game {
    g.delegation.apply_mode(DelegationMode::Full);
    g
}

fn player<'a>(g: &'a Game, id: &str) -> &'a Player {
    g.players.iter().find(|p| p.id == id).unwrap()
}

fn add(g: &mut Game, team: &str, id: &str, position: Position, ovr: u8) {
    g.players.push(member(
        id,
        team,
        position,
        ovr,
        u64::from(ovr) * 100_000,
        "1998-01-01",
    ));
}

/// Buys nobody: the assistant's recruiting is taken back so that a scenario is about selling.
fn selling_only(g: &mut Game) {
    g.delegation.set(Duty::PlayerRecruitment, false, false);
}

fn offered(g: &mut Game, player_id: &str, share_pct: u64) {
    let fee = fair(g, player_id) * share_pct / 100;
    offer_for(g, player_id, "bid", fee);
}

/// The scenarios' club with its elite second keeper offered for, the manager's replacements
/// asked for or not, and a squad of `size` wanted.
fn offered_keeper(secure: bool, size: u8, share_pct: u64) -> Game {
    let mut g = total(world(80));
    selling_only(&mut g);
    g.delegation.negotiation.preferred_squad_size = size;
    g.delegation.negotiation.secure_replacements = secure;
    offered(&mut g, "gk1", share_pct);
    g
}

/// Given a squad under the size the manager asked for, with an elite second keeper and nobody to
///       be had in his place
/// When a good offer comes for him under Total authority
/// Then he is not sold on the idea of what the money could mend, and the history says why.
#[test]
fn an_important_player_is_not_sold_before_he_can_be_replaced() {
    let mut g = offered_keeper(true, 25, 124);
    g.players.retain(|p| p.id != "bgk0");

    days(&mut g, 1);

    assert!(!is_sold_or_agreed(&g, "gk1", "bid"));
    assert_eq!(logged(&g, "delegation.log.offerKeptUntilReplaced"), 1);
}

/// Given a keeper who could really be bought in his place and a squad at about the size wanted
/// When the manager does not ask for replacements to be secured first
/// Then the sale is made, to be followed by the purchase.
#[test]
fn without_secure_replacements_a_sale_with_a_real_path_is_made() {
    let mut g = offered_keeper(false, 21, 124);

    days(&mut g, 1);

    assert!(is_sold_or_agreed(&g, "gk1", "bid"));
}

/// Given the same squad, offer and keeper to be had
/// When the manager asks, as he does by default, for replacements to be secured first
/// Then the offer is refused until one is in, however high it is.
#[test]
fn secure_replacements_holds_the_player_whatever_the_price() {
    for share in [124, 250] {
        let mut g = offered_keeper(true, 21, share);

        days(&mut g, 1);

        assert!(!is_sold_or_agreed(&g, "gk1", "bid"), "{share}");
    }
}

/// Given a manager who does not ask for replacements first, and a squad already five under the
///       size wanted
/// When another needed player is offered for
/// Then he waits: departures do not pile up faster than signings.
#[test]
fn without_secure_replacements_departures_still_do_not_pile_up() {
    let mut g = offered_keeper(false, 25, 124);

    days(&mut g, 1);

    assert!(!is_sold_or_agreed(&g, "gk1", "bid"));
}

/// A squad with one midfielder it plainly does not need.
fn with_a_spare(stance: SellingStance) -> Game {
    let mut g = total(world(80));
    selling_only(&mut g);
    add(&mut g, "team1", "spare", Position::CentralMidfielder, 40);
    g.delegation.negotiation.selling = stance;
    g
}

/// What the club got for the spare player, as a share of its own price: `None` while unsold.
fn sold_for(stance: SellingStance, share_pct: u64) -> Option<u64> {
    let mut g = with_a_spare(stance);
    let price = fair(&g, "spare");
    offered(&mut g, "spare", share_pct);
    days(&mut g, 1);
    is_sold_or_agreed(&g, "spare", "bid").then(|| {
        let spare = player(&g, "spare");
        let bid = spare
            .transfer_offers
            .iter()
            .find(|o| o.id == "bid")
            .unwrap();
        (bid.fee * 100 + price / 2) / price
    })
}

/// Given the same spare player and the same offer at nine tenths of the club's price
/// When each selling stance answers it
/// Then the flexible seller takes it as it is, and the others get more or nothing.
#[test]
fn only_a_flexible_seller_takes_an_offer_under_the_price() {
    assert_eq!(sold_for(SellingStance::Flexible, 92), Some(92));
    assert!(sold_for(SellingStance::Balanced, 92).is_none_or(|got| got >= 100));
    assert!(sold_for(SellingStance::Firm, 92).is_none_or(|got| got >= 116));
    assert!(sold_for(SellingStance::VeryFirm, 92).is_none_or(|got| got >= 124));
}

/// Given an offer at the club's full price
/// When each stance answers it
/// Then the flexible and balanced sellers take it and the firm ones hold out for more.
#[test]
fn a_firm_seller_holds_out_at_the_clubs_own_price() {
    assert_eq!(sold_for(SellingStance::Flexible, 100), Some(100));
    assert_eq!(sold_for(SellingStance::Balanced, 100), Some(100));
    assert!(sold_for(SellingStance::Firm, 100).is_none_or(|got| got >= 116));
    assert!(sold_for(SellingStance::VeryFirm, 100).is_none_or(|got| got >= 124));
}

/// Given a keen buyer who offers 5 % over the club's price for the spare player
/// When the firm and the very firm sellers answer
/// Then both sell, each at its own asking price or above: a firm stance is dear, not closed.
#[test]
fn a_firm_seller_sells_to_a_keen_buyer_at_its_price() {
    assert!(sold_for(SellingStance::Firm, 105).is_some_and(|got| got >= 116));
    assert!(sold_for(SellingStance::VeryFirm, 105).is_some_and(|got| got >= 124));
}

/// Given a squad whose second keeper the money-for-the-attack rule would put on the list
/// When the assistant reviews it for five weeks under Total authority
/// Then the keeper is never listed only to be taken off again the week after.
#[test]
fn a_needed_player_is_not_listed_and_delisted_week_after_week() {
    let mut g = total(world(80));
    selling_only(&mut g);
    g.delegation.negotiation.preferred_squad_size = 25;

    days(&mut g, 36);

    let moves = g
        .delegation
        .log
        .iter()
        .filter(|e| e.params.iter().any(|(k, v)| k == "player_id" && v == "gk1"))
        .count();
    assert_eq!(moves, 0, "{:?}", g.delegation.log);
    assert!(!player(&g, "gk1").transfer_listed);
    assert_eq!(logged(&g, "delegation.log.delisted"), 0);
}

/// Given a forward the club owns but has left off its list, far better than its only striker, and
///       a free place
/// When the assistant runs under Total authority
/// Then he registers him and neither lists nor sells him.
#[test]
fn a_useful_unregistered_player_is_registered_not_sold() {
    let mut g = total(world(80));
    // A second striker, so the squad floor has no gap of its own to fill with him.
    add(&mut g, "team1", "second", Position::Striker, 55);
    add(&mut g, "team1", "benched", Position::Striker, 75);
    g.players.last_mut().unwrap().squad_role = SquadRole::Unregistered;

    days(&mut g, 8);

    assert_eq!(player(&g, "benched").squad_role, SquadRole::Senior);
    assert!(!player(&g, "benched").transfer_listed);
    assert!(logged(&g, "delegation.log.registered") >= 1);
}

/// Given the same player and a manager who wants to be asked
/// When the assistant proposes registering him and the manager says no
/// Then he stays off the list and is not proposed again in the weeks after.
#[test]
fn a_declined_registration_is_not_proposed_again() {
    let mut g = world(80);
    g.delegation.apply_mode(DelegationMode::Approval);
    add(&mut g, "team1", "second", Position::Striker, 55);
    add(&mut g, "team1", "benched", Position::Striker, 75);
    g.players.last_mut().unwrap().squad_role = SquadRole::Unregistered;
    days(&mut g, 1);
    let id = proposals_of(&g, Duty::PlayerRecruitment)
        .iter()
        .find(|p| matches!(p.action, ProposalAction::RegisterPlayer { .. }))
        .expect("the registration is proposed")
        .id
        .clone();

    resolve_proposal(&mut g, &id, false).unwrap();
    days(&mut g, 21);

    assert_eq!(player(&g, "benched").squad_role, SquadRole::Unregistered);
    assert!(
        !proposals_of(&g, Duty::PlayerRecruitment)
            .iter()
            .any(|p| matches!(p.action, ProposalAction::RegisterPlayer { .. }))
    );
}

/// A club whose twenty registered seniors and ten places held for weak loanees fill its list,
/// short of forwards.
fn full_of_promises(mode: DelegationMode) -> Game {
    let mut g = world(80);
    g.delegation.apply_mode(mode);
    for n in 0..10u8 {
        let id = format!("away{n}");
        add(&mut g, "team2", &id, Position::CentralMidfielder, 40 + n);
        g.players.last_mut().unwrap().active_loan = Some(ActiveLoan {
            parent_team_id: "team1".to_string(),
            loan_team_id: "team2".to_string(),
            loan_team_name: None,
            start_date: "2026-07-01".to_string(),
            end_date: "2027-06-30".to_string(),
            wage_contribution_pct: 0,
            buy_option_fee: None,
            loan_start_minutes: 0,
            loan_start_appearances: 0,
            development_reported_minutes: 0,
            development_reported_appearances: 0,
            terms_source: Default::default(),
            return_place_held: true,
        });
    }
    g
}

fn given_up(g: &Game) -> Vec<String> {
    g.players
        .iter()
        .filter(|p| p.active_loan.as_ref().is_some_and(|l| !l.return_place_held))
        .map(|p| p.id.clone())
        .collect()
}

/// Given a list filled by places held for loanees who would not make the squad, and a squad short
///       of forwards
/// When the assistant runs under Total authority
/// Then he gives up the weakest loanee's place, says so, and leaves the loan itself alone.
#[test]
fn total_authority_gives_up_the_weakest_held_place_when_the_squad_is_short() {
    let mut g = full_of_promises(DelegationMode::Full);
    assert_eq!(crate::senior_places::senior_places(&g, "team1").usable, 0);

    days(&mut g, 1);

    assert_eq!(given_up(&g), vec!["away0".to_string()]);
    assert_eq!(logged(&g, "delegation.log.returnPlaceReleased"), 1);
    let away = player(&g, "away0");
    assert_eq!(away.team_id.as_deref(), Some("team2"));
    assert_eq!(away.active_loan.as_ref().unwrap().end_date, "2027-06-30");
}

/// Given the same list under a manager who wants to be asked
/// When the assistant runs
/// Then he proposes giving the place up and nothing changes until the manager agrees.
#[test]
fn prudent_proposes_giving_up_a_held_place() {
    let mut g = full_of_promises(DelegationMode::Approval);

    days(&mut g, 1);

    assert!(given_up(&g).is_empty());
    let id = proposals_of(&g, Duty::PlayerRecruitment)
        .iter()
        .find(|p| matches!(p.action, ProposalAction::ReleaseReturnPlace { .. }))
        .expect("the release is proposed")
        .id
        .clone();
    resolve_proposal(&mut g, &id, true).unwrap();
    assert_eq!(given_up(&g), vec!["away0".to_string()]);
}

/// A rich club with one striker, and a seller with good forwards to spare.
fn rich_and_short_up_front() -> Game {
    let mut g = world(80);
    add_squad(
        &mut g,
        "team2",
        &[("target", Position::Striker, &[74, 73, 72, 71, 70, 69])],
    );
    g.delegation.negotiation.preferred_squad_size = 25;
    // Forwards their club is ready to part with, so the price is a price and not a refusal.
    for player in g.players.iter_mut().filter(|p| p.id.starts_with("target")) {
        player.transfer_listed = true;
    }
    g
}

fn arrivals(g: &Game) -> usize {
    g.players
        .iter()
        .filter(|p| {
            p.team_id.as_deref() == Some("team1") && p.id.starts_with("target")
                || p.transfer_offers.iter().any(|o| {
                    o.from_team_id == "team1"
                        && o.status == TransferOfferStatus::PendingRegistration
                })
        })
        .count()
}

/// Given a wealthy club with one striker, targets it can afford and an open window
/// When the assistant has Total authority for a month
/// Then he buys more than one of them, within the books.
#[test]
fn a_wealthy_club_that_is_badly_short_buys_in_the_window() {
    let mut g = total(rich_and_short_up_front());

    for _ in 0..10 {
        days(&mut g, 3);
        crate::transfers::process_pending_transfer_registrations(&mut g);
    }

    assert!(arrivals(&g) >= 2, "{} {:?}", arrivals(&g), g.delegation.log);
    let team = &g.teams[0];
    assert!(team.finance >= 0 && team.transfer_budget >= 0);
}

fn opening_bid(stance: BuyingStance) -> u64 {
    let mut g = rich_and_short_up_front();
    g.delegation.apply_mode(DelegationMode::Approval);
    g.delegation.negotiation.buying = stance;
    days(&mut g, 1);
    proposals_of(&g, Duty::PlayerRecruitment)
        .iter()
        .find_map(|p| match &p.action {
            ProposalAction::SignPlayer { fee, .. } => Some(*fee),
            _ => None,
        })
        .expect("a signing is proposed")
}

/// Given the same need and the same market
/// When each buying stance makes its first approach
/// Then the more ambitious the buyer, the higher he opens.
#[test]
fn a_more_ambitious_buyer_opens_higher() {
    let [economical, balanced, ambitious] = [
        BuyingStance::Economical,
        BuyingStance::Balanced,
        BuyingStance::Ambitious,
    ]
    .map(opening_bid);
    assert!(
        economical < balanced && balanced < ambitious,
        "{economical} {balanced} {ambitious}"
    );
}

/// A youngster as good as the club's squad.
fn with_a_ready_boy(position: Position) -> Game {
    let mut g = total(world(80));
    selling_only(&mut g);
    add(&mut g, "team1", "boy", position, 74);
    let boy = g.players.last_mut().unwrap();
    boy.squad_role = SquadRole::Youth;
    boy.date_of_birth = "2008-01-01".to_string();
    g
}

/// Given a ready youngster in a group the squad plan has full
/// When the youth duty runs
/// Then he is not promoted into a place the squad has no use for.
#[test]
fn a_youngster_is_not_promoted_into_a_full_group() {
    let mut g = with_a_ready_boy(Position::CentralMidfielder);
    for p in g.players.iter_mut().filter(|p| p.id.starts_with("cm")) {
        p.ovr = 80;
    }
    for p in g
        .players
        .iter_mut()
        .filter(|p| p.id.starts_with("lm") || p.id.starts_with("rm"))
    {
        p.ovr = 80;
    }

    days(&mut g, 8);

    assert_eq!(player(&g, "boy").squad_role, SquadRole::Youth);
}

/// Given a ready youngster in a group the squad is short of
/// When the youth duty runs
/// Then he is promoted.
#[test]
fn a_youngster_fills_a_gap_before_anybody_is_bought() {
    let mut g = with_a_ready_boy(Position::Striker);

    days(&mut g, 8);

    assert_eq!(player(&g, "boy").squad_role, SquadRole::Senior);
}

/// Given the same full list with two places held for loanees good enough to be fringe players and
///       one held for a loanee who would walk into the side
/// When the assistant, short of forwards, needs a place under Total authority
/// Then a fringe loanee's place goes and the good one's is kept (PLAYTEST16: a club with eight
///      held places and a short forward line signed nobody all season).
#[test]
fn a_fringe_loanee_gives_way_but_one_who_would_play_keeps_his_place() {
    let mut g = full_of_promises(DelegationMode::Full);
    for p in g.players.iter_mut().filter(|p| p.id.starts_with("away")) {
        p.ovr = 64;
        p.potential = 64;
    }
    let star = g.players.iter_mut().find(|p| p.id == "away0").unwrap();
    star.ovr = 84;
    star.potential = 86;

    days(&mut g, 1);

    let released = given_up(&g);
    assert_eq!(released.len(), 1, "{released:?}");
    assert_ne!(released[0], "away0");
}

/// Given a full list whose only held place is for a loanee due back within weeks
/// When the assistant needs a place
/// Then it does not give away the place he is about to need.
#[test]
fn a_loanee_about_to_return_keeps_his_place() {
    let mut g = full_of_promises(DelegationMode::Full);
    let soon = (g.clock.current_date + chrono::Duration::days(30))
        .format("%Y-%m-%d")
        .to_string();
    for p in g.players.iter_mut() {
        if let Some(loan) = p.active_loan.as_mut() {
            loan.end_date = soon.clone();
        }
    }

    days(&mut g, 1);

    assert!(given_up(&g).is_empty());
}

/// A list filled by twenty-four seniors, over the preferred size, and six places held, a weak attack, money
/// to spend and the window open.
fn full_but_weak_up_front() -> Game {
    let mut g = full_of_promises(DelegationMode::Full);
    // Three keepers, eight defenders, eight midfielders and five forwards: no group of a squad of
    // twenty-three is short.
    g.delegation.negotiation.preferred_squad_size = 23;
    add(&mut g, "team1", "second", Position::Striker, 58);
    add(&mut g, "team1", "third", Position::Striker, 57);
    add(&mut g, "team1", "fourth", Position::Striker, 56);
    add(&mut g, "team1", "fifth", Position::Striker, 55);
    g.players
        .retain(|p| p.id != "away9" && p.id != "away8" && p.id != "away7");
    g.players.retain(|p| p.id != "away6");
    g
}

/// Given a squad at its preferred size whose list is full of promises, with a weak attack, money
///       and an open window
/// When the assistant visits under Total authority
/// Then one fringe loanee's place is given up so that an upgrade can be registered, and only one.
#[test]
fn a_funded_upgrade_also_earns_a_fringe_loanees_place() {
    let mut g = full_but_weak_up_front();
    assert_eq!(crate::senior_places::senior_places(&g, "team1").usable, 0);

    days(&mut g, 1);

    assert_eq!(given_up(&g).len(), 1);
}

/// Given the same list with no money for a transfer
/// When the assistant visits
/// Then no promise is given up for an upgrade nobody can pay for.
#[test]
fn no_place_is_given_up_for_an_upgrade_without_money() {
    let mut g = full_but_weak_up_front();
    g.teams[0].transfer_budget = 0;

    days(&mut g, 1);

    assert!(given_up(&g).is_empty());
}

/// Given a useful player the manager has just left off the list himself, and a free place
/// When the assistant runs under Total authority
/// Then he does not put the player back.
#[test]
fn the_assistant_does_not_undo_a_registration_the_manager_changed_by_hand() {
    let mut g = total(world(80));
    add(&mut g, "team1", "second", Position::Striker, 55);
    add(&mut g, "team1", "benched", Position::Striker, 75);
    g.players.last_mut().unwrap().squad_role = SquadRole::Unregistered;
    super::delegation::leave_to_manager(&mut g, "benched");

    days(&mut g, 8);

    assert_eq!(player(&g, "benched").squad_role, SquadRole::Unregistered);
}

/// Given a squad badly short up front, nobody it can buy, and a forward listed for loan
/// When a Prudent assistant visits
/// Then the loan is proposed with a reason that asks for nothing the proposal does not carry.
#[test]
fn a_loan_proposal_gives_a_reason_it_can_fill_in() {
    let mut g = world(80);
    g.delegation.apply_mode(DelegationMode::Approval);
    g.delegation.negotiation.preferred_squad_size = 25;
    add(&mut g, "team2", "borrow", Position::Striker, 70);
    g.players.last_mut().unwrap().loan_listed = true;
    for team in &mut g.teams {
        team.transfer_budget = 0;
    }

    days(&mut g, 1);

    let loan = proposals_of(&g, Duty::PlayerRecruitment)
        .into_iter()
        .find(|p| matches!(p.action, ProposalAction::LoanPlayer { .. }))
        .expect("a loan is proposed");
    assert_eq!(loan.reason_key, "delegation.reason.loanCover");
}

/// A useful forward off the list, with an offer for him at the full price.
fn benched_with_an_offer(mut g: Game) -> Game {
    add(&mut g, "team1", "second", Position::Striker, 55);
    add(&mut g, "team1", "benched", Position::Striker, 75);
    g.players.last_mut().unwrap().squad_role = SquadRole::Unregistered;
    offered(&mut g, "benched", 130);
    g
}

/// Given a useful player the manager has just moved off the list by hand, and an offer for him
/// When the assistant runs under Total authority
/// Then he neither sells him nor lists him: leaving him alone includes not letting him go.
#[test]
fn a_player_left_to_the_manager_is_not_sold_as_surplus() {
    let mut g = benched_with_an_offer(total(world(80)));
    super::delegation::leave_to_manager(&mut g, "benched");

    days(&mut g, 8);

    assert!(!is_sold_or_agreed(&g, "benched", "bid"));
    assert!(!player(&g, "benched").transfer_listed);
}

/// Given recruitment that asks first while selling acts alone
/// When the assistant proposes registering a player and an offer for him is open the same day
/// Then the offer is not accepted while the question is unanswered.
#[test]
fn a_player_proposed_for_registration_is_not_sold_the_same_day() {
    let mut g = benched_with_an_offer(total(world(80)));
    g.delegation.set(Duty::PlayerRecruitment, true, true);

    days(&mut g, 1);

    assert!(
        proposals_of(&g, Duty::PlayerRecruitment)
            .iter()
            .any(|p| matches!(p.action, ProposalAction::RegisterPlayer { .. }))
    );
    assert!(!is_sold_or_agreed(&g, "benched", "bid"));
}

/// Given a ready youngster the manager has just sent back to the academy
/// When the youth duty runs
/// Then he is not promoted again.
#[test]
fn the_youth_duty_does_not_undo_a_move_to_the_academy() {
    let mut g = with_a_ready_boy(Position::Striker);
    super::delegation::leave_to_manager(&mut g, "boy");

    days(&mut g, 15);

    assert_eq!(player(&g, "boy").squad_role, SquadRole::Youth);
}

/// Given a youth duty that asks first, and a promotion the manager declines
/// When the following weeks pass
/// Then the same promotion is not asked again.
#[test]
fn a_declined_promotion_is_not_asked_again() {
    let mut g = with_a_ready_boy(Position::Striker);
    g.delegation.apply_mode(DelegationMode::Approval);
    g.delegation.set(Duty::PlayerRecruitment, false, true);
    days(&mut g, 1);
    let id = proposals_of(&g, Duty::Youth)
        .first()
        .expect("the promotion is proposed")
        .id
        .clone();

    resolve_proposal(&mut g, &id, false).unwrap();
    days(&mut g, 21);

    assert!(proposals_of(&g, Duty::Youth).is_empty());
}

/// Given a loan proposed while a place was free
/// When the list has filled by the time the manager approves it
/// Then it is refused with the squad-full sentence and no thirty-first senior is registered.
#[test]
fn an_approved_loan_cannot_register_a_thirty_first_senior() {
    let mut g = world(80);
    g.delegation.apply_mode(DelegationMode::Approval);
    add(&mut g, "team2", "borrow", Position::Striker, 70);
    g.players.last_mut().unwrap().loan_listed = true;
    g.teams[0].transfer_budget = 0;
    days(&mut g, 1);
    let id = proposals_of(&g, Duty::PlayerRecruitment)
        .iter()
        .find(|p| matches!(p.action, ProposalAction::LoanPlayer { .. }))
        .expect("a loan is proposed")
        .id
        .clone();
    for n in 0..10 {
        add(
            &mut g,
            "team1",
            &format!("late{n}"),
            Position::CentralMidfielder,
            50,
        );
    }

    let refusal = resolve_proposal(&mut g, &id, true).unwrap_err();

    assert!(
        refusal.starts_with("be.error.freeAgents.squadFull"),
        "{refusal}"
    );
    assert_eq!(player(&g, "borrow").team_id.as_deref(), Some("team2"));
}

/// Given a full list, a far better player off it whom the manager has put up for sale
/// When the assistant runs under Total authority
/// Then he does not swap him back on in another's place.
#[test]
fn a_listed_player_is_never_swapped_back_onto_the_list() {
    let mut g = full_of_promises(DelegationMode::Full);
    // A second striker, so the squad floor has no gap of its own to fill with him.
    g.players.retain(|p| p.id != "away9");
    add(&mut g, "team1", "second", Position::Striker, 55);
    add(&mut g, "team1", "going", Position::Striker, 90);
    let going = g.players.last_mut().unwrap();
    going.squad_role = SquadRole::Unregistered;
    going.transfer_listed = true;

    days(&mut g, 4);

    assert_eq!(player(&g, "going").squad_role, SquadRole::Unregistered);
}

/// Given a manager who wants to be asked, one gap up front and two players of the club who could
///       fill it
/// When the assistant visits for a week
/// Then he asks about one of them, not both.
#[test]
fn one_gap_is_asked_about_once() {
    let mut g = world(80);
    g.delegation.apply_mode(DelegationMode::Approval);
    // Five forwards where a squad of twenty-five has six, and twenty-four players in all.
    g.delegation.negotiation.preferred_squad_size = 25;
    for id in ["second", "third", "fourth", "fifth"] {
        add(&mut g, "team1", id, Position::Striker, 60);
    }
    for id in ["off0", "off1"] {
        add(&mut g, "team1", id, Position::Striker, 74);
        g.players.last_mut().unwrap().squad_role = SquadRole::Unregistered;
    }

    days(&mut g, 7);

    let asked = proposals_of(&g, Duty::PlayerRecruitment)
        .iter()
        .filter(|p| matches!(p.action, ProposalAction::RegisterPlayer { .. }))
        .count();
    assert_eq!(asked, 1);
}

/// Given a manager who wants to be asked, a full list, a releasable held place and a better player
///       off the list
/// When the assistant visits
/// Then the release is still proposed: a swap he may not make does not silence him.
#[test]
fn a_swap_he_may_not_make_does_not_stop_the_release_proposal() {
    let mut g = full_of_promises(DelegationMode::Approval);
    add(&mut g, "team1", "better", Position::CentralMidfielder, 90);
    g.players.last_mut().unwrap().squad_role = SquadRole::Unregistered;

    days(&mut g, 1);

    assert!(
        proposals_of(&g, Duty::PlayerRecruitment)
            .iter()
            .any(|p| matches!(p.action, ProposalAction::ReleaseReturnPlace { .. }))
    );
}

/// Given the manager's own decision at the bottom of a memory the assistant then fills with notes
/// When the memory overflows
/// Then the assistant's oldest notes are dropped and the manager's decision is kept.
#[test]
fn the_managers_decision_outlives_the_assistants_notes() {
    let mut g = world(80);
    super::delegation::leave_to_manager(&mut g, "gk0");
    let memory = &mut g.delegation.recruitment;
    for n in 0..(domain::delegation::SHELF_CAPACITY + 5) {
        memory.shelve(
            &format!("note{n}"),
            "2027-01-01",
            domain::delegation::ShelveReason::ClubRefused,
        );
    }
    assert_eq!(memory.shelved.len(), domain::delegation::SHELF_CAPACITY);
    assert!(memory.is_shelved("gk0", "2026-09-01"));
}

/// Given an offer with a free agent that the manager's own signing has made unnecessary
/// When the assistant next visits
/// Then the offer is taken back before the player can accept it.
#[test]
fn a_free_agent_offer_no_longer_wanted_is_withdrawn() {
    let mut g = total(world(80));
    add(&mut g, "team1", "free", Position::CentralMidfielder, 30);
    let free = g.players.last_mut().unwrap();
    free.team_id = None;
    let terms = crate::contracts::OfferTerms {
        weekly_wage: 20_000,
        contract_years: 2,
        signing_bonus: 0,
        promise_stepping_stone: false,
    };
    crate::contracts::submit_free_agent_offer(&mut g, "free", terms).unwrap();
    g.delegation
        .recruitment
        .replace(domain::delegation::ActiveApproach {
            player_id: "free".into(),
            started: "2026-08-01".into(),
            need: "Midfielder".into(),
            max_fee: 0,
            next_fee: 0,
            wage: 20_000,
            years: 2,
            rounds: 1,
            role: "CentralMidfielder".into(),
            gain: 0,
            reason: "freeAgent".into(),
        });

    days(&mut g, 1);

    assert!(!g.delegation.recruitment.is_active("free"));
    assert!(
        player(&g, "free")
            .morale_core
            .free_agent_talks
            .iter()
            .all(|talk| !talk.is_open())
    );
}

/// Given a list full of promises, a squad short of forwards, a youngster a little under the
///       standard a body for the gap needs, and a shut window
/// When the assistant visits under Total authority
/// Then no held place is given up and the youngster is not pushed into the side (PLAYTEST16: on
///      the owner's save seven places were given up in a week with the window shut, and academy
///      players as good as the loanees put in them).
#[test]
fn no_place_is_given_up_while_the_window_is_shut() {
    let mut g = full_of_promises(DelegationMode::Full);
    g.season_context.transfer_window.status = domain::season::TransferWindowStatus::Closed;
    add(&mut g, "team1", "boy", Position::Striker, 74);
    let boy = g.players.last_mut().unwrap();
    boy.squad_role = SquadRole::Youth;
    boy.date_of_birth = "2008-01-01".to_string();

    days(&mut g, 7);

    assert!(given_up(&g).is_empty(), "{:?}", g.delegation.log);
    assert_eq!(player(&g, "boy").squad_role, SquadRole::Youth);
}

/// Given a short forward line, a free place and a youngster just under the standard a body for the
///       gap needs
/// When the assistant looks at his own players
/// Then he does not promote him: an academy player fills a gap only if he is good enough for it.
#[test]
fn a_youngster_under_the_standard_does_not_fill_a_gap() {
    let mut g = total(world(80));
    g.delegation.negotiation.preferred_squad_size = 25;
    // The side's core sits around 72, so a body for a short forward line needs to be about 57;
    // an own senior is allowed three points less, a youngster none.
    add(&mut g, "team1", "second", Position::Striker, 55);
    add(&mut g, "team1", "boy", Position::Striker, 55);
    let boy = g.players.last_mut().unwrap();
    boy.squad_role = SquadRole::Youth;
    boy.date_of_birth = "2008-01-01".to_string();
    let bar = super::delegation_plan::SquadPlan::of(&g, "team1").depth_bar(3);
    g.players.last_mut().unwrap().ovr = bar - 2;

    super::delegation_internal::arrange(
        &mut g,
        "team1",
        super::delegation_search::Eye {
            id: "assist",
            rating: 80.0,
        },
    );

    assert_eq!(player(&g, "boy").squad_role, SquadRole::Youth);
}

/// Given a squad badly short up front, no money for a fee, and a forward listed for loan
/// When the assistant visits under Total authority
/// Then he borrows him through the ordinary loan path, within the wage room, and says so.
#[test]
fn total_authority_borrows_for_a_hole_nothing_can_be_bought_for() {
    let mut g = total(world(80));
    g.delegation.negotiation.preferred_squad_size = 25;
    add(&mut g, "team2", "borrow", Position::Striker, 70);
    g.players.last_mut().unwrap().loan_listed = true;
    for team in &mut g.teams {
        team.transfer_budget = 0;
    }

    days(&mut g, 1);

    let borrowed = player(&g, "borrow");
    let agreed = borrowed.team_id.as_deref() == Some("team1")
        || borrowed.loan_offers.iter().any(|offer| {
            offer.from_team_id == "team1"
                && offer.status == domain::player::LoanOfferStatus::PendingRegistration
        });
    assert!(agreed, "{:?}", g.delegation.log);
    assert_eq!(logged(&g, "delegation.log.loanAgreed"), 1);
}
