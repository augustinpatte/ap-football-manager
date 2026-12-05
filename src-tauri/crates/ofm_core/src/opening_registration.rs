//! The senior list of every club of a world, settled once when a career opens in it (DATA8).
//!
//! A source world may legitimately hold more contracted players at a club than the game's senior
//! list takes: the FM24 import registers a whole source squad of 31 to 49 players as seniors for 82
//! of its 310 clubs, and 163 clubs are over the limit once the places promised to seniors out on
//! loan are counted. The importer must not delete a real player or touch a contract, and a player
//! of senior age must not be passed off as an academy player (the academy's age limit would send
//! him back to the senior list the day a place opened). So the club keeps all of them under
//! contract and leaves the weakest off its list: [`SquadRole::Unregistered`].
//!
//! This is *initial registration*, not a movement. Nobody changes club, no fee, no news item, no
//! ledger entry and none of an AI club's seasonal academy allowance is spent: only the role of the
//! players a club cannot register changes. It runs once, on the world a career is built from
//! (`normalize_imported_world_for_career_start`), never on a save being loaded.
//!
//! What a club must fit within [`senior_limit`], in the order they are protected:
//!
//! 1. its **loanees** (registered here, never touched) and the places of **deals agreed and waiting
//!    to register** — the same places the registration gate counts;
//! 2. its **saved eleven**, the **depth the squad floor demands** in every position group and its
//!    strongest eighteen — the strongest are not traded for depth, and depth is not traded for
//!    strength;
//! 3. the **depth a club plans for** (one over the floor in each group);
//! 4. the rest **on merit**, its own surplus and the places held for its **own seniors out on
//!    loan** (the loan-return reservation principle) ranked together: no player is left off the
//!    list so that a weaker one can have a place waiting.
//!
//! Strength is the rating, then the ceiling, then the id, so the result does not depend on the
//! order the players are stored in.
//!
//! A club that cannot hold every return place gives up the weakest ones rather than the floor, and
//! gives up only the *place* (`ActiveLoan::return_place_held`): the loan, the player's registration
//! with his borrower and his contract are untouched. He comes home a senior if a place is free that
//! day and unregistered if not.

use std::cmp::Ordering;
use std::collections::{BTreeMap, HashMap, HashSet};

use domain::player::{Player, SquadRole};
use domain::team::Team;

use crate::squad_floor::{
    MIN_PLAYERS_PER_GROUP, PLANNING_MARGIN_PER_GROUP, PLANNING_TARGET_SENIORS, group_index,
};

/// What settling the lists did, for the log of a career opening.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct OpeningRegistration {
    /// Clubs whose commitments were over the limit.
    pub clubs_adjusted: usize,
    /// Own players left off the senior list (they stay under contract).
    pub left_off_the_list: usize,
    /// Seniors out on loan whose owner gave up the place held for their return (they stay
    /// registered with their borrower, and come back as seniors only if a place is free then).
    pub loan_returns_without_a_place: usize,
}

/// The senior list's limit, as the registration gate states it.
fn senior_limit() -> usize {
    crate::contracts::SquadCapacity::seniors_only(0).senior_limit
}

/// Who a club has on and around its list, as indices into the players.
#[derive(Default)]
struct ClubBook {
    /// Its own registered seniors, not on loan.
    own: Vec<usize>,
    /// Registered seniors it has on loan from another club.
    loaned_in: Vec<usize>,
    /// Its own registered seniors out on loan whose return place it holds. Their registration with
    /// the borrower is never touched (the role is one field, and the borrower fields them); a club
    /// that cannot keep every such place gives up only the *place* (`return_place_held`).
    loaned_out: Vec<usize>,
    /// Places promised to deals agreed and waiting to register.
    pending: usize,
}

/// Strongest first; the id decides a tie, so the order of the players cannot.
fn strongest_first(players: &[Player], left: usize, right: usize) -> Ordering {
    let (a, b) = (&players[left], &players[right]);
    b.ovr
        .cmp(&a.ovr)
        .then_with(|| b.potential.cmp(&a.potential))
        .then_with(|| a.id.cmp(&b.id))
}

fn open_books(players: &[Player], teams: &[Team]) -> BTreeMap<String, ClubBook> {
    let mut books: BTreeMap<String, ClubBook> = teams
        .iter()
        .map(|team| (team.id.clone(), ClubBook::default()))
        .collect();
    for (index, player) in players.iter().enumerate().filter(|(_, p)| !p.retired) {
        if player.squad_role == SquadRole::Senior {
            if let Some(book) = player
                .team_id
                .as_deref()
                .and_then(|club| books.get_mut(club))
            {
                if player.active_loan.is_some() {
                    book.loaned_in.push(index);
                } else {
                    book.own.push(index);
                }
            }
            if let Some(loan) = &player.active_loan
                && crate::transfers::holds_return_place(player, &loan.parent_team_id)
                && player.team_id.as_deref() != Some(loan.parent_team_id.as_str())
                && let Some(book) = books.get_mut(&loan.parent_team_id)
            {
                book.loaned_out.push(index);
            }
        }
        let named: HashSet<&str> = player
            .transfer_offers
            .iter()
            .map(|offer| offer.from_team_id.as_str())
            .chain(
                player
                    .loan_offers
                    .iter()
                    .map(|offer| offer.from_team_id.as_str()),
            )
            .collect();
        for club in named {
            if player.team_id.as_deref() != Some(club)
                && let Some(book) = books.get_mut(club)
            {
                book.pending += crate::transfers::pending_places_reserved_by(player, club);
            }
        }
    }
    books
}

/// The own players a club keeps registered while its list is being filled, in the order they are
/// protected. Every stage stops at `slots`, so an extreme club gives up the later stages first.
struct Core<'a> {
    players: &'a [Player],
    book: &'a ClubBook,
    /// Own players, strongest first.
    own: Vec<usize>,
    slots: usize,
    kept: Vec<usize>,
    /// Registered players per position group, loanees included: what the floor is measured on.
    held: [usize; 4],
}

impl<'a> Core<'a> {
    fn new(players: &'a [Player], book: &'a ClubBook, slots: usize) -> Self {
        let mut own = book.own.clone();
        own.sort_by(|&left, &right| strongest_first(players, left, right));
        let mut held = [0usize; 4];
        for &index in &book.loaned_in {
            held[group_index(&players[index].position)] += 1;
        }
        Self {
            players,
            book,
            own,
            slots,
            kept: Vec::new(),
            held,
        }
    }

    fn keep(&mut self, index: usize) {
        if self.kept.len() < self.slots && !self.kept.contains(&index) {
            self.kept.push(index);
            self.held[group_index(&self.players[index].position)] += 1;
        }
    }

    fn keep_the_saved_eleven(&mut self, saved_eleven: &HashSet<&str>) {
        for index in self.own.clone() {
            if saved_eleven.contains(self.players[index].id.as_str()) {
                self.keep(index);
            }
        }
    }

    /// Strongest own players of each group until the group holds its floor plus `margin`.
    fn keep_depth(&mut self, margin: usize) {
        for (group, (_, floor)) in MIN_PLAYERS_PER_GROUP.iter().enumerate() {
            for index in self.own.clone() {
                if self.held[group] >= floor + margin {
                    break;
                }
                if group_index(&self.players[index].position) == group {
                    self.keep(index);
                }
            }
        }
    }

    /// The own players among the club's `count` strongest registered players, loanees counted.
    fn keep_the_strongest(&mut self, count: usize) {
        let mut ranked: Vec<usize> = self
            .own
            .iter()
            .chain(&self.book.loaned_in)
            .copied()
            .collect();
        ranked.sort_by(|&left, &right| strongest_first(self.players, left, right));
        for index in ranked.into_iter().take(count) {
            if self.book.own.contains(&index) {
                self.keep(index);
            }
        }
    }
}

/// The roles one club's commitments leave: `(own to leave off, returns to give up)`.
fn settle_club(
    players: &[Player],
    book: &ClubBook,
    saved_eleven: &HashSet<&str>,
    limit: usize,
) -> (Vec<usize>, Vec<usize>) {
    let slots = limit.saturating_sub(book.loaned_in.len() + book.pending);
    if book.own.len() + book.loaned_out.len() <= slots {
        return (Vec::new(), Vec::new());
    }
    // What the club cannot do without comes first, then the depth it plans for...
    let mut core = Core::new(players, book, slots);
    core.keep_the_saved_eleven(saved_eleven);
    core.keep_depth(0);
    core.keep_the_strongest(PLANNING_TARGET_SENIORS);
    core.keep_depth(PLANNING_MARGIN_PER_GROUP);
    // ...and the places left go on merit, to its own surplus and to the seniors it has out on
    // loan alike. Nobody is left off the list to keep a place waiting for a weaker player: a
    // first team's reserves, imported as loans, held the places of better first-team players
    // (PLAYTEST16).
    let mut claimants: Vec<usize> = book
        .own
        .iter()
        .copied()
        .filter(|index| !core.kept.contains(index))
        .chain(book.loaned_out.iter().copied())
        .collect();
    claimants.sort_by(|&left, &right| strongest_first(players, left, right));
    let refused = claimants.split_off(slots.saturating_sub(core.kept.len()).min(claimants.len()));
    refused
        .into_iter()
        .partition(|index| book.own.contains(index))
}

/// Leaves every club of `teams` within its senior list, as described in the module's documentation.
/// Only `Senior` players of a club of `teams` can change, and only to `Unregistered`; a player of a
/// club outside `teams`, an academy player, a retired player and a free agent are never touched.
pub fn normalize_opening_registration(
    players: &mut [Player],
    teams: &mut [Team],
) -> OpeningRegistration {
    let limit = senior_limit();
    let books = open_books(players, teams);
    let saved_elevens: HashMap<String, HashSet<String>> = teams
        .iter()
        .map(|team| {
            (
                team.id.clone(),
                team.starting_xi_ids.iter().cloned().collect(),
            )
        })
        .collect();
    let mut report = OpeningRegistration::default();
    let mut changes: Vec<(usize, Option<String>)> = Vec::new();
    for (club, book) in &books {
        let saved: HashSet<&str> = saved_elevens
            .get(club)
            .map(|ids| ids.iter().map(String::as_str).collect())
            .unwrap_or_default();
        let (left_off, given_up) = settle_club(players, book, &saved, limit);
        if left_off.is_empty() && given_up.is_empty() {
            continue;
        }
        report.clubs_adjusted += 1;
        report.left_off_the_list += left_off.len();
        report.loan_returns_without_a_place += given_up.len();
        changes.extend(
            left_off
                .into_iter()
                .map(|index| (index, Some(club.clone()))),
        );
        changes.extend(given_up.into_iter().map(|index| (index, None)));
    }
    for (index, club) in changes {
        match club {
            Some(club) => {
                players[index].squad_role = SquadRole::Unregistered;
                if let Some(team) = teams.iter_mut().find(|team| team.id == club) {
                    team.remove_player_references(&players[index].id);
                }
            }
            // A senior on loan keeps his registration with the borrower; his owner gives up the
            // place it held for his return.
            None => {
                if let Some(loan) = players[index].active_loan.as_mut() {
                    loan.return_place_held = false;
                }
            }
        }
    }
    report
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::uniform_attributes;
    use crate::world::test_fixtures::nation_team;
    use domain::player::{ActiveLoan, LoanOffer, LoanOfferStatus, Position};

    /// A club's players: 3 GK, 8 DEF, 8 MID, 6 FWD (25) and however many extra midfielders a test
    /// asks for, strongest first within each group.
    fn squad_of(club: &str, extra_midfielders: usize) -> Vec<Player> {
        let mut players = Vec::new();
        let mut add = |position: Position, count: usize, base: u8, tag: &str| {
            for n in 0..count {
                let mut player = Player::new(
                    format!("{club}-{tag}{n:02}"),
                    tag.to_string(),
                    format!("{n}"),
                    "1998-01-01".to_string(),
                    "England".to_string(),
                    position.clone(),
                    uniform_attributes(60),
                );
                player.team_id = Some(club.to_string());
                player.ovr = base.saturating_sub(n as u8);
                player.potential = player.ovr;
                players.push(player);
            }
        };
        add(Position::Goalkeeper, 3, 70, "gk");
        add(Position::Defender, 8, 70, "df");
        add(Position::Midfielder, 8 + extra_midfielders, 70, "mf");
        add(Position::Forward, 6, 70, "fw");
        players
    }

    /// Everything a player is, as the save would write it: `Player` has no equality of its own.
    fn saved(player: &Player) -> serde_json::Value {
        serde_json::to_value(player).expect("a player serializes")
    }

    fn teams(ids: &[&str]) -> Vec<Team> {
        ids.iter()
            .map(|id| nation_team(id, "England", 500))
            .collect()
    }

    fn registered(players: &[Player], club: &str) -> usize {
        players
            .iter()
            .filter(|p| p.team_id.as_deref() == Some(club) && p.squad_role == SquadRole::Senior)
            .count()
    }

    fn unregistered(players: &[Player], club: &str) -> Vec<String> {
        let mut ids: Vec<String> = players
            .iter()
            .filter(|p| {
                p.team_id.as_deref() == Some(club) && p.squad_role == SquadRole::Unregistered
            })
            .map(|p| p.id.clone())
            .collect();
        ids.sort();
        ids
    }

    /// What the registration gate counts against `club`: its registered seniors (loanees included)
    /// and the places it holds for its own seniors out on loan.
    fn commitments_of(players: &[Player], club: &str) -> usize {
        players
            .iter()
            .filter(|p| p.squad_role == SquadRole::Senior)
            .filter(|p| {
                p.team_id.as_deref() == Some(club)
                    || p.active_loan
                        .as_ref()
                        .is_some_and(|l| l.parent_team_id == club && l.return_place_held)
            })
            .count()
    }

    fn lend_out(player: &mut Player, parent: &str, borrower: &str) {
        player.team_id = Some(borrower.to_string());
        player.active_loan = Some(ActiveLoan {
            parent_team_id: parent.to_string(),
            loan_team_id: borrower.to_string(),
            loan_team_name: None,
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
    }

    /// Given a club whose commitments fit the senior list
    /// When the opening registration runs
    /// Then nobody changes role and the report is empty.
    #[test]
    fn a_club_within_its_limit_is_left_alone() {
        let mut players = squad_of("a", 0);
        let before: Vec<_> = players.iter().map(saved).collect();
        let report = normalize_opening_registration(&mut players, &mut teams(&["a"]));
        assert_eq!(report, OpeningRegistration::default());
        assert_eq!(players.iter().map(saved).collect::<Vec<_>>(), before);
    }

    /// Given a club with 45 registered seniors
    /// When the opening registration runs
    /// Then exactly 30 stay on the list, the other 15 are unregistered, and none is an academy
    /// player.
    #[test]
    fn an_over_full_club_keeps_exactly_its_thirty_places() {
        let mut players = squad_of("a", 20);
        assert_eq!(players.len(), 45);
        let report = normalize_opening_registration(&mut players, &mut teams(&["a"]));
        assert_eq!(registered(&players, "a"), 30);
        assert_eq!(unregistered(&players, "a").len(), 15);
        assert!(players.iter().all(|p| p.squad_role != SquadRole::Youth));
        assert_eq!((report.clubs_adjusted, report.left_off_the_list), (1, 15));
    }

    /// Given an over-full club
    /// When the opening registration runs
    /// Then the players left off are the weakest of each position, not an arbitrary 15.
    #[test]
    fn the_weakest_players_are_left_off_the_list() {
        let mut players = squad_of("a", 20);
        normalize_opening_registration(&mut players, &mut teams(&["a"]));
        let weakest_kept = players
            .iter()
            .filter(|p| p.squad_role == SquadRole::Senior)
            .map(|p| p.ovr)
            .min()
            .unwrap();
        let strongest_left_off = players
            .iter()
            .filter(|p| p.squad_role == SquadRole::Unregistered)
            .map(|p| p.ovr)
            .max()
            .unwrap();
        // Depth may keep a weaker keeper over a stronger midfielder, but never by more than the
        // group's own ordering: every unregistered midfielder is weaker than every registered one.
        assert!(strongest_left_off <= 70);
        let worst_registered_midfielder = players
            .iter()
            .filter(|p| p.squad_role == SquadRole::Senior && p.position == Position::Midfielder)
            .map(|p| p.ovr)
            .min()
            .unwrap();
        let best_unregistered_midfielder = players
            .iter()
            .filter(|p| {
                p.squad_role == SquadRole::Unregistered && p.position == Position::Midfielder
            })
            .map(|p| p.ovr)
            .max()
            .unwrap();
        assert!(best_unregistered_midfielder <= worst_registered_midfielder);
        assert!(weakest_kept > 0);
    }

    /// Given an over-full club whose three goalkeepers are its three weakest players
    /// When the opening registration runs
    /// Then all three stay registered: depth is not traded for strength.
    #[test]
    fn positional_depth_is_kept_even_when_the_keepers_are_the_weakest() {
        let mut players = squad_of("a", 20);
        for player in players
            .iter_mut()
            .filter(|p| p.position == Position::Goalkeeper)
        {
            player.ovr = 30;
            player.potential = 30;
        }
        normalize_opening_registration(&mut players, &mut teams(&["a"]));
        let keepers = players
            .iter()
            .filter(|p| p.position == Position::Goalkeeper && p.squad_role == SquadRole::Senior)
            .count();
        assert_eq!(keepers, 3);
    }

    /// Given an over-full club and a player of its saved eleven who is one of its weakest
    /// When the opening registration runs
    /// Then the eleven keeps its player.
    #[test]
    fn the_saved_eleven_stays_registered() {
        let mut players = squad_of("a", 20);
        let mut clubs = teams(&["a"]);
        let weakest = players
            .iter()
            .filter(|p| p.position == Position::Midfielder)
            .min_by_key(|p| p.ovr)
            .unwrap()
            .id
            .clone();
        clubs[0].starting_xi_ids = vec![weakest.clone()];
        normalize_opening_registration(&mut players, &mut clubs);
        let role = players.iter().find(|p| p.id == weakest).unwrap().squad_role;
        assert_eq!(role, SquadRole::Senior);
    }

    /// Given a club with eight of its seniors out on loan
    /// When the opening registration runs
    /// Then their places are held (they stay seniors) and the club registers 22 of its own, so the
    /// gate's count of registered plus promised places is exactly 30.
    #[test]
    fn places_held_for_loan_returns_come_out_of_the_list() {
        let mut players = squad_of("a", 20);
        for player in players
            .iter_mut()
            .filter(|p| p.id.starts_with("a-mf"))
            .take(8)
        {
            lend_out(player, "a", "elsewhere");
        }
        normalize_opening_registration(&mut players, &mut teams(&["a"]));
        let out: Vec<_> = players.iter().filter(|p| p.active_loan.is_some()).collect();
        assert!(out.iter().all(|p| p.squad_role == SquadRole::Senior));
        let own_registered = players
            .iter()
            .filter(|p| {
                p.team_id.as_deref() == Some("a")
                    && p.active_loan.is_none()
                    && p.squad_role == SquadRole::Senior
            })
            .count();
        assert_eq!(own_registered + out.len(), 30);
    }

    /// Given a club with loanees from other clubs and an over-full list
    /// When the opening registration runs
    /// Then the loanees stay registered: a loan is not the club's to cancel.
    #[test]
    fn loanees_are_never_left_off() {
        let mut players = squad_of("a", 20);
        let mut visitors = squad_of("b", 0);
        visitors.truncate(5);
        for visitor in &mut visitors {
            lend_out(visitor, "b", "a");
        }
        players.extend(visitors);
        normalize_opening_registration(&mut players, &mut teams(&["a", "b"]));
        assert!(
            players
                .iter()
                .filter(|p| p.active_loan.is_some())
                .all(|p| p.squad_role == SquadRole::Senior)
        );
        assert_eq!(registered(&players, "a"), 30);
    }

    /// Given a club with a loan agreed and waiting to register
    /// When the opening registration runs
    /// Then the place it will take is left free.
    #[test]
    fn a_deal_waiting_to_register_keeps_its_place() {
        let mut players = squad_of("a", 20);
        let mut incoming = squad_of("b", 0).remove(0);
        incoming.loan_offers.push(LoanOffer {
            id: "offer".to_string(),
            from_team_id: "a".to_string(),
            parent_team_id: "b".to_string(),
            start_date: "2026-08-01".to_string(),
            end_date: "2027-06-30".to_string(),
            wage_contribution_pct: 50,
            buy_option_fee: None,
            last_manager_wage_contribution_pct: None,
            last_manager_end_date: None,
            last_manager_buy_option_fee: None,
            negotiation_round: 1,
            suggested_wage_contribution_pct: None,
            suggested_end_date: None,
            suggested_buy_option_fee: None,
            status: LoanOfferStatus::PendingRegistration,
            date: "2026-07-01".to_string(),
            closed_on: None,
        });
        players.push(incoming);
        normalize_opening_registration(&mut players, &mut teams(&["a", "b"]));
        assert_eq!(registered(&players, "a"), 29);
    }

    /// Given a club whose loans alone (seven in, twenty-eight out) exceed the limit
    /// When the opening registration runs
    /// Then it keeps the squad floor of its own players and gives up the weakest return places,
    /// not a loan and not a registration: every loanee is still a senior of his borrower, and he
    /// comes home a senior only if a place is free.
    #[test]
    fn a_club_whose_loans_exceed_the_limit_gives_up_the_weakest_return_places() {
        let mut players = squad_of("a", 20);
        let mut visitors = squad_of("b", 0);
        visitors.truncate(7);
        for visitor in &mut visitors {
            lend_out(visitor, "b", "a");
        }
        for player in players.iter_mut().take(28) {
            lend_out(player, "a", "elsewhere");
        }
        players.extend(visitors);
        let report = normalize_opening_registration(&mut players, &mut teams(&["a", "b"]));
        assert_eq!(commitments_of(&players, "a"), 30);
        assert!(report.loan_returns_without_a_place > 0);
        // No loan was cancelled, nobody was removed, nobody on loan was deregistered.
        let on_loan: Vec<&Player> = players.iter().filter(|p| p.active_loan.is_some()).collect();
        assert_eq!(on_loan.len(), 28 + 7);
        assert!(on_loan.iter().all(|p| p.squad_role == SquadRole::Senior));
        let own_registered = players
            .iter()
            .filter(|p| {
                p.team_id.as_deref() == Some("a")
                    && p.active_loan.is_none()
                    && p.squad_role == SquadRole::Senior
            })
            .count();
        assert!(own_registered >= crate::squad_floor::MIN_SENIOR_PLAYERS - 7);
    }

    /// A club of 25 own players (3 keepers of rating 30, then outfield players of 70 and below)
    /// with `lent` of its seniors out on loan, all of them rated above its own players.
    fn club_with_a_crowd_of_return_places(lent: usize) -> Vec<Player> {
        let mut players = squad_of("a", 0);
        for keeper in players
            .iter_mut()
            .filter(|p| p.position == Position::Goalkeeper)
        {
            keeper.ovr = 30;
            keeper.potential = 30;
        }
        for n in 0..lent {
            let mut away = squad_of("a", 0).remove(3);
            away.id = format!("away-{n:02}");
            away.ovr = 80;
            away.potential = 80;
            lend_out(&mut away, "a", "elsewhere");
            players.push(away);
        }
        players
    }

    /// Given a club with 28 players of its own and eight much weaker seniors out on loan (a
    ///       first team and its reserves, as an imported world holds them)
    /// When the opening registration runs
    /// Then every own player is registered, only the two places left over are held for the best
    ///      loanees, and no player is left off the list while a weaker one holds a place.
    #[test]
    fn no_player_is_left_off_to_hold_a_place_for_a_weaker_loanee() {
        let mut players = squad_of("a", 3);
        for n in 0..8u8 {
            let mut away = squad_of("a", 0).remove(3);
            away.id = format!("away-{n:02}");
            away.ovr = 40 + n;
            away.potential = away.ovr;
            lend_out(&mut away, "a", "elsewhere");
            players.push(away);
        }
        normalize_opening_registration(&mut players, &mut teams(&["a"]));
        assert_eq!(unregistered(&players, "a"), Vec::<String>::new());
        let held: Vec<&str> = players
            .iter()
            .filter(|p| p.active_loan.as_ref().is_some_and(|l| l.return_place_held))
            .map(|p| p.id.as_str())
            .collect();
        assert_eq!(held, vec!["away-06", "away-07"]);
        assert_eq!(commitments_of(&players, "a"), 30);
    }

    /// Given an over-full club with one loanee better than the players it must leave off
    /// When the opening registration runs
    /// Then that loanee keeps his place and the weakest own player is the one left off.
    #[test]
    fn a_loanee_better_than_the_surplus_keeps_his_place() {
        let mut players = squad_of("a", 5);
        let mut away = squad_of("a", 0).remove(3);
        away.id = "away-star".to_string();
        away.ovr = 90;
        away.potential = 90;
        lend_out(&mut away, "a", "elsewhere");
        players.push(away);
        normalize_opening_registration(&mut players, &mut teams(&["a"]));
        let star = players.iter().find(|p| p.id == "away-star").unwrap();
        assert!(
            star.active_loan
                .as_ref()
                .is_some_and(|l| l.return_place_held)
        );
        assert_eq!(unregistered(&players, "a").len(), 1);
    }

    /// Given a club whose weakest players are its keepers and whose list is crowded by places held
    ///       for seniors out on loan
    /// When the opening registration runs
    /// Then it still registers the two keepers the squad floor demands: a return place is not worth
    ///      a club that cannot field a goalkeeper.
    #[test]
    fn the_floor_comes_before_the_places_held_for_loan_returns() {
        let mut players = club_with_a_crowd_of_return_places(25);
        normalize_opening_registration(&mut players, &mut teams(&["a"]));
        let keepers = players
            .iter()
            .filter(|p| {
                p.team_id.as_deref() == Some("a")
                    && p.position == Position::Goalkeeper
                    && p.squad_role == SquadRole::Senior
            })
            .count();
        assert!(keepers >= 2, "{keepers} keepers registered");
    }

    /// Given a club whose list is crowded by places held for weaker seniors out on loan
    /// When the opening registration runs
    /// Then its strongest eighteen own players are all registered: the places held for loan returns
    ///      come after them, not before.
    #[test]
    fn the_strongest_players_are_not_traded_for_return_places() {
        let mut players = squad_of("a", 6);
        for n in 0..25 {
            let mut away = squad_of("a", 0).remove(3);
            away.id = format!("away-{n:02}");
            away.ovr = 40;
            away.potential = 40;
            lend_out(&mut away, "a", "elsewhere");
            players.push(away);
        }
        normalize_opening_registration(&mut players, &mut teams(&["a"]));
        let mut own: Vec<&Player> = players
            .iter()
            .filter(|p| p.team_id.as_deref() == Some("a") && p.active_loan.is_none())
            .collect();
        own.sort_by(|a, b| b.ovr.cmp(&a.ovr).then_with(|| a.id.cmp(&b.id)));
        for player in own.iter().take(18) {
            assert_eq!(
                player.squad_role,
                SquadRole::Senior,
                "{} is left off",
                player.id
            );
        }
    }

    /// Given a club that has twenty of its seniors on loan at another club of the world, and an
    ///       over-full list
    /// When the opening registration runs
    /// Then those twenty are still registered seniors of their borrower, whatever place their owner
    ///      holds for them: the owner's list is settled by giving up places, not by taking a
    ///      loanee off the list of the club that is playing him.
    #[test]
    fn a_loanee_playing_for_a_club_of_the_world_stays_registered_whoever_holds_his_place() {
        let mut players = squad_of("a", 20);
        for n in 0..20 {
            let mut away = squad_of("b", 0).remove(3);
            away.id = format!("away-{n:02}");
            away.ovr = 40;
            away.potential = 40;
            lend_out(&mut away, "a", "b");
            players.push(away);
        }
        let report = normalize_opening_registration(&mut players, &mut teams(&["a", "b"]));
        assert!(
            players
                .iter()
                .filter(|p| p.id.starts_with("away-"))
                .all(|p| p.squad_role == SquadRole::Senior
                    && p.team_id.as_deref() == Some("b")
                    && p.active_loan.is_some())
        );
        assert_eq!(commitments_of(&players, "a"), 30);
        assert!(report.loan_returns_without_a_place > 0);
    }

    /// Given the same over-full club with its players stored in two different orders
    /// When the opening registration runs on each
    /// Then the same players are left off: ties are broken by id, not by storage order.
    #[test]
    fn the_result_does_not_depend_on_the_order_players_are_stored_in() {
        let mut forward = squad_of("a", 20);
        for player in &mut forward {
            player.ovr = 60;
            player.potential = 60;
        }
        let mut backward = forward.clone();
        backward.reverse();
        normalize_opening_registration(&mut forward, &mut teams(&["a"]));
        normalize_opening_registration(&mut backward, &mut teams(&["a"]));
        assert_eq!(unregistered(&forward, "a"), unregistered(&backward, "a"));
        assert_eq!(unregistered(&forward, "a").len(), 15);
    }

    /// Given a club the opening registration has already settled
    /// When it runs again
    /// Then nothing changes.
    #[test]
    fn running_it_twice_changes_nothing_the_second_time() {
        let mut players = squad_of("a", 20);
        normalize_opening_registration(&mut players, &mut teams(&["a"]));
        let once: Vec<_> = players.iter().map(saved).collect();
        let again = normalize_opening_registration(&mut players, &mut teams(&["a"]));
        assert_eq!(again, OpeningRegistration::default());
        assert_eq!(players.iter().map(saved).collect::<Vec<_>>(), once);
    }

    /// Given an over-full club
    /// When the opening registration runs
    /// Then every player keeps his club, contract, wage, value and ledger: no movement is made up.
    #[test]
    fn nothing_but_the_role_of_a_player_changes() {
        let mut players = squad_of("a", 20);
        let before: Vec<_> = players.iter().map(saved).collect();
        normalize_opening_registration(&mut players, &mut teams(&["a"]));
        for (after, before) in players.iter().zip(before) {
            let mut after = saved(after);
            let mut before = before;
            // Only the role may differ.
            after["squad_role"] = serde_json::Value::Null;
            before["squad_role"] = serde_json::Value::Null;
            assert_eq!(after, before);
        }
    }

    /// Given players of a club the world does not contain, academy players and a retired senior
    /// When the opening registration runs
    /// Then none of them is touched.
    #[test]
    fn players_outside_the_clubs_of_the_world_are_not_touched() {
        let mut players = squad_of("a", 20);
        players.extend(squad_of("outside", 20));
        let mut academy = squad_of("a", 0);
        for player in &mut academy {
            player.id = format!("{}-youth", player.id);
            player.squad_role = SquadRole::Youth;
        }
        players.extend(academy);
        let mut retired = squad_of("a", 0).remove(0);
        retired.id = "retired".to_string();
        retired.retired = true;
        players.push(retired);
        normalize_opening_registration(&mut players, &mut teams(&["a"]));
        assert_eq!(registered(&players, "outside"), 45);
        assert!(
            players
                .iter()
                .filter(|p| p.id.ends_with("-youth"))
                .all(|p| p.squad_role == SquadRole::Youth)
        );
        assert_eq!(
            players
                .iter()
                .find(|p| p.id == "retired")
                .unwrap()
                .squad_role,
            SquadRole::Senior
        );
    }
}
