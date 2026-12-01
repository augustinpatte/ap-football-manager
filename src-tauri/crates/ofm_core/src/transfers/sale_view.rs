//! An AI club reading its own players as things it might sell, through Squad Intelligence.
//!
//! What a player is to his club ([`PlayerStatus`]) decides whether it will sell him and what it asks.
//! It used to be read from his rank among the players of the same broad position: the second of two
//! goalkeepers was always "first cover", whoever the first was, and a club's best forward was a
//! starter even when a forward as good sat on its bench. Here it is read from what the sale costs
//! the side the club fields, once the club has bought the cheapest replacement it could:
//!
//! * a player nobody of his standard replaces, even on the cheap market, is **indispensable**;
//! * one whose absence is clearly felt is a **starter**; one whose absence is a little felt is
//!   **rotation** or **backup**;
//! * one the club would not miss is **surplus**, and **unwanted** if he is also dear (or the club's
//!   books are in trouble).
//!
//! A club also sells an important player when the offer is exceptional and it can put the money to
//! work: [`rational_sale`].

use std::cell::RefCell;
use std::collections::HashMap;

use chrono::NaiveDate;
use domain::player::Player;
use domain::team::Team;

use super::ClubProfile;
use super::realism::PlayerStatus;
use crate::game::Game;
use crate::squad_intelligence::ClubSquad;
use crate::squad_intelligence::appetite::Appetite;
use crate::squad_intelligence::impact::{REINVESTMENT_RATIO, STARTER_LOSS, SURPLUS_LOSS, SaleCase};
use crate::squad_intelligence::needs::NeedKind;

/// A sale costing at least this much makes a player rotation.
const ROTATION_LOSS: f32 = 0.06;

/// A wage this many per cent of the wage budget makes a spare costly.
const COSTLY_WAGE_PCT: i64 = 4;

/// A fee this many per cent of a player's value is an exceptional offer.
const EXCEPTIONAL_FEE_PCT: u64 = 125;

/// Whether an asking price is an exceptional one for a player of this value.
pub(super) fn is_exceptional(fee: u64, value: u64) -> bool {
    fee.saturating_mul(100) >= value.saturating_mul(EXCEPTIONAL_FEE_PCT)
}

/// A prospect this young, with this much to grow, is brought on rather than counted as a spare.
const PROSPECT_AGE: i32 = 22;
const PROSPECT_ROOM: i32 = 8;

/// What a player is to his club, from what his sale would cost the side.
pub(super) fn status_from_sale(
    case: &SaleCase,
    player: &Player,
    age: i32,
    wage_share_pct: i64,
    club_in_trouble: bool,
) -> PlayerStatus {
    if case.critical {
        return PlayerStatus::Indispensable;
    }
    if case.net_loss >= STARTER_LOSS {
        return PlayerStatus::Starter;
    }
    if case.net_loss >= ROTATION_LOSS {
        return PlayerStatus::Rotation;
    }
    if case.net_loss >= SURPLUS_LOSS {
        return PlayerStatus::Backup;
    }
    // Not missed. A young player with room to grow is a prospect to be brought on, not a spare.
    let prospect =
        age <= PROSPECT_AGE && i32::from(player.potential) - i32::from(player.ovr) >= PROSPECT_ROOM;
    if prospect {
        return PlayerStatus::Backup;
    }
    if age >= 24 && (wage_share_pct >= COSTLY_WAGE_PCT || club_in_trouble) {
        return PlayerStatus::Unwanted;
    }
    PlayerStatus::Surplus
}

/// The status of each senior of a club, from its own squad. `in_trouble` is the club's books.
pub(super) fn club_statuses_by_impact(
    squad: &ClubSquad,
    club_id: &str,
    players: &[&Player],
    wage_budget: i64,
    in_trouble: bool,
    age_of: &dyn Fn(&Player) -> i32,
) -> HashMap<String, PlayerStatus> {
    let sales = squad.sales(club_id);
    let cases: HashMap<&str, &SaleCase> =
        sales.iter().map(|(id, case)| (id.as_str(), case)).collect();
    let mut statuses = HashMap::new();
    for player in players {
        let Some(case) = cases.get(player.id.as_str()) else {
            continue;
        };
        let wage_share_pct = if wage_budget > 0 {
            i64::from(player.wage()) * 100 / wage_budget
        } else {
            0
        };
        statuses.insert(
            player.id.clone(),
            status_from_sale(case, player, age_of(player), wage_share_pct, in_trouble),
        );
    }
    statuses
}

/// Sellers' squads, built on demand and kept for the sweep, and the registered seniors each club
/// holds per position group, read from the club's players on first ask and kept until a move
/// invalidates the club.
pub(super) struct SaleView {
    squads: RefCell<HashMap<String, ClubSquad>>,
    depths: RefCell<HashMap<String, [usize; 4]>>,
}

impl SaleView {
    pub(super) fn new() -> Self {
        Self {
            squads: RefCell::new(HashMap::new()),
            depths: RefCell::new(HashMap::new()),
        }
    }

    /// Forgets what the view holds of `club_id`: a transfer, a loan or a registration with the
    /// academy has changed its senior group.
    pub(super) fn invalidate(&self, club_id: &str) {
        self.squads.borrow_mut().remove(club_id);
        self.depths.borrow_mut().remove(club_id);
    }

    /// The registered seniors `club_id` holds in each position group *now*: the same count the
    /// squad floor keeps (`squad_floor::senior_counts_among`) over the players the sweep lists for
    /// the club, read once and then from memory until [`Self::invalidate`] is told the club moved.
    /// The sweep asks it for every seller of every target it scans, which used to walk the seller's
    /// whole squad each time (DATA8 made the check live; GAMEPLAY9 A5 made it cheap again without
    /// making it stale).
    pub(super) fn senior_depths(
        &self,
        game: &Game,
        club_id: &str,
        club_players: &[usize],
    ) -> [usize; 4] {
        let held = *self
            .depths
            .borrow_mut()
            .entry(club_id.to_string())
            .or_insert_with(|| {
                crate::squad_floor::senior_counts_among(game, club_id, club_players)
            });
        // Every debug and test build checks the memory against a fresh count on every ask, so a
        // move that did not invalidate its clubs fails the suite instead of skewing a market.
        debug_assert_eq!(
            held,
            crate::squad_floor::senior_counts_among(game, club_id, club_players),
            "the depth held for {club_id} is stale: a move did not invalidate it"
        );
        held
    }

    /// Whether the seller would let `player` go for `fee` although he is not for sale on the usual
    /// terms: the offer is exceptional, he is not indispensable, and the seller has weaknesses
    /// elsewhere that the money would mend by a good deal more than he is worth to the side.
    pub(super) fn rational_sale(
        &self,
        game: &Game,
        seller: &Seller<'_>,
        player: &Player,
        fee: u64,
    ) -> bool {
        if !is_exceptional(fee, player.market_value) {
            return false;
        }
        let mut squads = self.squads.borrow_mut();
        let seller_squad = squads.entry(seller.team.id.clone()).or_insert_with(|| {
            ClubSquad::for_planning(
                seller.squad.iter().map(|&index| &game.players[index]),
                seller.team,
                seller.today,
                Appetite::of(&seller.profile),
            )
        });
        let case = seller_squad.sale(&player.id);
        if case.critical {
            return false;
        }
        reinvestment_gain(seller_squad, &player.id) >= REINVESTMENT_RATIO * case.net_loss
    }
}

/// What a club's asking price reads of the world, beyond the player: the same for every player a
/// sweep prices, so it is built once. The shortlist prices each AI club's player with it, and a club
/// that makes room for a signing by selling a surplus player prices him with the same rule.
pub(super) struct AskingContext<'a> {
    pub phase: super::realism::WindowPhase,
    pub today: NaiveDate,
    pub troubled_clubs: &'a std::collections::HashSet<String>,
    pub cutting_clubs: &'a std::collections::HashSet<String>,
    pub position_depths: &'a HashMap<String, [usize; 4]>,
}

impl AskingContext<'_> {
    /// What `owner_id` asks for `player`, who is `status` to it, on this day.
    pub(super) fn fee_for(
        &self,
        player: &Player,
        owner_id: &str,
        status: PlayerStatus,
        listed: bool,
    ) -> u64 {
        let group = crate::squad_floor::group_index(&player.position);
        super::realism::asking_fee(&super::realism::AskingFacts {
            value: player.market_value,
            status,
            phase: self.phase,
            contract_days_left: super::contract_days_remaining(self.today, player.contract_end()),
            listed,
            age: domain::age::age_on_or_unknown(self.today, &player.date_of_birth),
            potential_gap: i32::from(player.potential) - i32::from(player.ovr),
            morale: player.morale,
            seller_in_trouble: self.troubled_clubs.contains(owner_id),
            seller_cutting_costs: self.cutting_clubs.contains(owner_id),
            replacement_hard: self.position_depths.get(owner_id).is_some_and(|depths| {
                depths[group]
                    <= crate::squad_floor::MIN_PLAYERS_PER_GROUP[group].1
                        + crate::squad_floor::PLANNING_MARGIN_PER_GROUP
            }),
        })
    }
}

/// The club that would sell: its row, where its players stand in `game.players`, its strategy.
pub(super) struct Seller<'a> {
    pub team: &'a Team,
    pub squad: &'a [usize],
    pub profile: ClubProfile,
    pub today: NaiveDate,
}

/// What the club could gain by mending its two worst weaknesses other than the sold player's own
/// slot: the weakest starter slots and the weakest cover, in strength points.
pub(crate) fn reinvestment_gain(squad: &ClubSquad, sold_player: &str) -> f32 {
    let sold_slot = squad.base.years[0].starter_index.iter().position(|index| {
        index.is_some_and(|i| {
            squad
                .model
                .members
                .get(i)
                .is_some_and(|member| member.id == sold_player)
        })
    });
    squad
        .needs()
        .into_iter()
        .filter(|need| need.kind == NeedKind::Starter && Some(need.slot) != sold_slot)
        .take(2)
        .map(|need| need.severity / crate::squad_intelligence::model::SLOTS as f32)
        .sum()
}

#[cfg(test)]
mod depth_tests {
    //! The per-club depth the sweep reads for every seller it scans is exactly the squad floor's
    //! count, whatever has moved since it was first read (GAMEPLAY9 A5).

    use super::SaleView;
    use crate::squad_floor::senior_counts_among;
    use crate::squad_intelligence::test_squads::{Squad, player, team};
    use domain::player::{Position, SquadRole};

    const CLUB: &str = "club";

    fn game() -> crate::game::Game {
        let squad = Squad::new()
            .add(Position::Goalkeeper, &[70, 60, 55])
            .add(Position::CenterBack, &[70, 68, 66, 64, 60])
            .add(Position::CentralMidfielder, &[70, 68, 66, 64, 60])
            .add(Position::Striker, &[72, 66, 60]);
        let mut club = team("4-4-2", 1_000_000, 500_000);
        club.id = CLUB.to_string();
        let manager = domain::manager::Manager::new(
            "m".into(),
            "A".into(),
            "B".into(),
            "1980-01-01".into(),
            "ENG".into(),
        );
        crate::game::Game::new(
            crate::clock::GameClock::new(chrono::Utc::now()),
            manager,
            vec![club],
            squad.players,
            vec![],
            vec![],
        )
    }

    fn indices(game: &crate::game::Game) -> Vec<usize> {
        game.players
            .iter()
            .enumerate()
            .filter(|(_, p)| p.team_id.as_deref() == Some(CLUB))
            .map(|(i, _)| i)
            .collect()
    }

    /// Given a club's players
    /// When the view is asked for its depths
    /// Then they are the squad floor's own count.
    #[test]
    fn the_held_depths_are_the_squad_floors_count() {
        let game = game();
        let club = indices(&game);
        let view = SaleView::new();
        assert_eq!(
            view.senior_depths(&game, CLUB, &club),
            senior_counts_among(&game, CLUB, &club)
        );
        assert_eq!(view.senior_depths(&game, CLUB, &club), [3, 5, 5, 3]);
    }

    /// Given depths already read
    /// When a senior leaves (a sale), another is registered with the academy, another is loaned
    ///      out and another is released, each followed by the club's invalidation
    /// Then the next ask reflects each of them, exactly.
    #[test]
    fn every_kind_of_move_is_seen_once_the_club_is_invalidated() {
        let mut game = game();
        let club = indices(&game);
        let view = SaleView::new();
        assert_eq!(view.senior_depths(&game, CLUB, &club), [3, 5, 5, 3]);

        // A sale: he is no longer the club's.
        let keeper = game
            .players
            .iter()
            .position(|p| p.position == Position::Goalkeeper)
            .unwrap();
        game.players[keeper].team_id = Some("elsewhere".to_string());
        view.invalidate(CLUB);
        assert_eq!(view.senior_depths(&game, CLUB, &club), [2, 5, 5, 3]);

        // A registration with the academy: he stays at the club and leaves the senior list.
        let defender = game
            .players
            .iter()
            .position(|p| p.position == Position::CenterBack)
            .unwrap();
        game.players[defender].squad_role = SquadRole::Youth;
        view.invalidate(CLUB);
        assert_eq!(view.senior_depths(&game, CLUB, &club), [2, 4, 5, 3]);

        // A loan out: his team is the borrower's now.
        let midfielder = game
            .players
            .iter()
            .position(|p| p.position == Position::CentralMidfielder)
            .unwrap();
        game.players[midfielder].team_id = Some("borrower".to_string());
        view.invalidate(CLUB);
        assert_eq!(view.senior_depths(&game, CLUB, &club), [2, 4, 4, 3]);

        // A release or a retirement: he has no club (a retired player leaves the list at the
        // rollover).
        let striker = game
            .players
            .iter()
            .position(|p| p.position == Position::Striker)
            .unwrap();
        game.players[striker].team_id = None;
        view.invalidate(CLUB);
        assert_eq!(view.senior_depths(&game, CLUB, &club), [2, 4, 4, 2]);
        assert_eq!(
            view.senior_depths(&game, CLUB, &club),
            senior_counts_among(&game, CLUB, &club)
        );
    }

    /// Given another club's depths read in between
    /// When one club is invalidated
    /// Then the other's held depths are kept: invalidating is per club.
    #[test]
    fn invalidating_one_club_keeps_the_others() {
        let mut game = game();
        let mut other = player("other-gk", Position::Goalkeeper, 60, 25);
        other.team_id = Some("other".to_string());
        game.players.push(other);
        let club = indices(&game);
        let view = SaleView::new();
        let _ = view.senior_depths(&game, CLUB, &club);
        let other_players: Vec<usize> = game
            .players
            .iter()
            .enumerate()
            .filter(|(_, p)| p.team_id.as_deref() == Some("other"))
            .map(|(i, _)| i)
            .collect();
        assert_eq!(
            view.senior_depths(&game, "other", &other_players),
            [1, 0, 0, 0]
        );
        view.invalidate(CLUB);
        assert!(view.depths.borrow().contains_key("other"));
        assert!(!view.depths.borrow().contains_key(CLUB));
    }
}
