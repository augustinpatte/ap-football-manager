//! The long-career measurements, as pure functions of public game state (BALANCE11 A1, A2).
//!
//! `examples/long_career_study.rs` plays the career and prints; every number it prints is computed here, so the
//! measurement itself can be tested against a hand-built world instead of being trusted because it
//! printed something plausible. Three questions, kept apart because they were once confused:
//!
//! * **registration** — registered seniors and *full registration commitments* are different numbers
//!   ([`registration_report`], on top of the independent DATA8 oracle);
//! * **population** — who is a simulated club's player, who is an outside club's, who is unattached
//!   ([`census`]), and where every record came from and went ([`population_flow`]);
//! * **money** — what each kind of post contributed over a stretch of the career, in total and by
//!   club size ([`JournalTotals`], [`FlowTable`]).

use std::collections::{BTreeMap, HashMap, HashSet};

use domain::finance::{CashKind, CashPost};
use domain::player::{Player, SquadRole};

use crate::registration_oracle::{self, Commitments};

// ---------------------------------------------------------------- registration

/// Registration across a set of clubs, by the oracle's concepts.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct RegistrationReport {
    pub clubs: usize,
    pub registered_seniors: usize,
    pub held_loan_return_places: usize,
    pub pending_purchases: usize,
    pub pending_loans: usize,
    pub full_commitments: usize,
    /// Clubs whose *registered* list is longer than the limit.
    pub clubs_over_by_registration: usize,
    /// Clubs whose full commitments exceed the limit. This is the number the career probe used to
    /// call `over_limit` while counting only the first.
    pub clubs_over_by_commitments: usize,
    /// Places a club could still give a genuine new signing, summed over the clubs.
    pub recruitment_capacity: usize,
    /// Clubs with at least one place of recruitment capacity.
    pub clubs_with_capacity: usize,
}

/// The oracle's commitments, reduced to the numbers the report prints.
pub fn registration_report(players: &[Player], club_ids: &HashSet<String>) -> RegistrationReport {
    let held = registration_oracle::commitments_by_club(players, club_ids);
    let mut report = RegistrationReport {
        clubs: held.len(),
        ..Default::default()
    };
    for commitments in held.values() {
        let Commitments {
            registered,
            loaned_out_seniors,
            pending_purchases,
            pending_loans,
            ..
        } = *commitments;
        report.registered_seniors += registered;
        report.held_loan_return_places += loaned_out_seniors;
        report.pending_purchases += pending_purchases;
        report.pending_loans += pending_loans;
        report.full_commitments += commitments.full_registration_commitments();
        report.recruitment_capacity += commitments.recruitment_capacity();
        report.clubs_over_by_registration += usize::from(commitments.is_over_by_registration());
        report.clubs_over_by_commitments += usize::from(commitments.is_over_by_commitments());
        report.clubs_with_capacity += usize::from(commitments.recruitment_capacity() > 0);
    }
    report
}

// ------------------------------------------------------------------ population

/// Every non-retired record of the game, in exactly one class.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Census {
    /// Clubs of the authoritative registry (`Game::teams`), and how many of them are simulated in
    /// full (`in_scope`) as against held in the dormant tier.
    pub registry_clubs: usize,
    pub in_scope_clubs: usize,
    pub dormant_clubs: usize,
    pub in_scope: ClubPlayers,
    pub dormant: ClubPlayers,
    /// Borrowing club is outside the registry, the owner is a registry club: still the owner's
    /// player (`Commitments::loaned_out_*`), and not a member of any simulated club's squad.
    pub external_borrowers: usize,
    /// Registered or contracted at a club outside the registry and not on loan from one inside.
    pub external_registry_players: usize,
    /// Unattached players a club could sign.
    pub genuine_free_agents: usize,
    /// Unattached players made up for national squads.
    pub national_pool: usize,
    /// Records still flagged retired inside the active list.
    pub retired_in_active_list: usize,
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct ClubPlayers {
    pub seniors: usize,
    pub academy: usize,
    pub unregistered: usize,
}

impl ClubPlayers {
    pub fn total(self) -> usize {
        self.seniors + self.academy + self.unregistered
    }
}

/// Classify every player. `in_scope` is `Game::active_team_ids()`: `None` means every club is
/// simulated in full.
pub fn census(
    players: &[Player],
    registry: &HashSet<String>,
    in_scope: Option<&HashSet<String>>,
) -> Census {
    let simulated = |club: &str| in_scope.is_none_or(|ids| ids.contains(club));
    let mut out = Census {
        registry_clubs: registry.len(),
        in_scope_clubs: registry.iter().filter(|id| simulated(id)).count(),
        ..Default::default()
    };
    out.dormant_clubs = out.registry_clubs - out.in_scope_clubs;
    for player in players {
        if player.retired {
            out.retired_in_active_list += 1;
            continue;
        }
        let Some(team) = player.team_id.as_deref() else {
            if player.is_national_pool_filler() {
                out.national_pool += 1;
            } else {
                out.genuine_free_agents += 1;
            }
            continue;
        };
        if !registry.contains(team) {
            let borrowed_from_a_world_club = player
                .active_loan
                .as_ref()
                .is_some_and(|loan| registry.contains(&loan.parent_team_id));
            if borrowed_from_a_world_club {
                out.external_borrowers += 1;
            } else {
                out.external_registry_players += 1;
            }
            continue;
        }
        let bucket = if simulated(team) {
            &mut out.in_scope
        } else {
            &mut out.dormant
        };
        match player.squad_role {
            SquadRole::Senior => bucket.seniors += 1,
            SquadRole::Youth => bucket.academy += 1,
            SquadRole::Unregistered => bucket.unregistered += 1,
        }
    }
    out
}

/// What happened to the player records between two readings of the game.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct PopulationFlow {
    pub opening: usize,
    /// New people made by the game (youth intake, generated free agents).
    pub newgens: usize,
    /// People from the external registry the world brought into the game.
    pub promoted_from_registry: usize,
    /// Left the active list into the retired archive.
    pub retired: usize,
    /// Left the active list and are not in the archive. A non-zero value is not necessarily a bug
    /// (a purge of stale free agents is legitimate) but it is never silent.
    pub other_removed: usize,
    pub closing: usize,
}

impl PopulationFlow {
    /// `opening + added - removed == closing`: the reconciliation the brief asks for.
    pub fn reconciles(&self) -> bool {
        self.opening + self.newgens + self.promoted_from_registry
            == self.closing + self.retired + self.other_removed
    }
}

/// Reconcile an earlier set of ids with the players the game holds now. `is_registry_id` says which
/// new ids belong to a person the source world already had (so were brought in, not made up).
/// Transfers, loans and releases change a player's club, never his id, so they appear in neither
/// column: that separation is the point.
pub fn population_flow(
    opening_ids: &HashSet<String>,
    closing: &[Player],
    retired_archive_ids: &HashSet<String>,
    is_registry_id: impl Fn(&str) -> bool,
) -> PopulationFlow {
    let closing_ids: HashSet<&str> = closing.iter().map(|p| p.id.as_str()).collect();
    let mut flow = PopulationFlow {
        opening: opening_ids.len(),
        closing: closing.len(),
        ..Default::default()
    };
    for player in closing {
        if !opening_ids.contains(&player.id) {
            if is_registry_id(&player.id) {
                flow.promoted_from_registry += 1;
            } else {
                flow.newgens += 1;
            }
        }
    }
    for id in opening_ids {
        if !closing_ids.contains(id.as_str()) {
            if retired_archive_ids.contains(id) {
                flow.retired += 1;
            } else {
                flow.other_removed += 1;
            }
        }
    }
    flow
}

/// Registry clubs whose senior list lacks a position group (goalkeeper, defender, midfielder,
/// forward), each with whether the club is simulated in full. A dormant club may legitimately be
/// thin; one that is simulated, or that the manager meets, may not.
pub fn clubs_missing_a_position_group(
    players: &[Player],
    registry: &HashSet<String>,
    in_scope: Option<&HashSet<String>>,
) -> Vec<(String, [usize; 4], bool)> {
    let mut groups: HashMap<&str, [usize; 4]> = registry
        .iter()
        .map(|club| (club.as_str(), [0; 4]))
        .collect();
    for player in players
        .iter()
        .filter(|p| !p.retired && p.squad_role == SquadRole::Senior)
    {
        if let Some(club) = player.team_id.as_deref()
            && let Some(slot) = groups.get_mut(club)
        {
            let group = match player.position.to_group_position() {
                domain::player::Position::Goalkeeper => 0,
                domain::player::Position::Defender => 1,
                domain::player::Position::Midfielder => 2,
                _ => 3,
            };
            slot[group] += 1;
        }
    }
    let mut thin: Vec<(String, [usize; 4], bool)> = groups
        .into_iter()
        .filter(|(_, counts)| counts.contains(&0))
        .map(|(club, counts)| {
            let simulated = in_scope.is_none_or(|ids| ids.contains(club));
            (club.to_string(), counts, simulated)
        })
        .collect();
    thin.sort();
    thin
}

// ----------------------------------------------------------------------- money

/// The size class of a club, from its reputation rank: the top tenth, the next 40 %, the rest.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SizeClass {
    Major,
    Middle,
    Small,
}

impl SizeClass {
    pub const ALL: [SizeClass; 3] = [SizeClass::Major, SizeClass::Middle, SizeClass::Small];

    pub fn name(self) -> &'static str {
        match self {
            SizeClass::Major => "major",
            SizeClass::Middle => "middle",
            SizeClass::Small => "small",
        }
    }
}

/// Every club's size class by reputation rank (ties broken by id so the result is deterministic).
pub fn size_classes(clubs: &[(String, u32)]) -> HashMap<String, SizeClass> {
    let mut ranked: Vec<&(String, u32)> = clubs.iter().collect();
    ranked.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    let total = ranked.len();
    ranked
        .iter()
        .enumerate()
        .map(|(rank, (id, _))| {
            let class = if rank * 10 < total {
                SizeClass::Major
            } else if rank * 10 < total * 5 {
                SizeClass::Middle
            } else {
                SizeClass::Small
            };
            (id.clone(), class)
        })
        .collect()
}

/// Cumulative signed totals of the journal by club and kind. Folding the journal changes no
/// per-club, per-kind total, so the difference of two readings is the true flow of the stretch
/// between them even if a fold happened in between.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct JournalTotals {
    totals: HashMap<(String, CashKind), i64>,
}

impl JournalTotals {
    /// Opening balances are the starting point of a career, not a flow, and are left out.
    pub fn read(journal: &[CashPost]) -> Self {
        let mut totals: HashMap<(String, CashKind), i64> = HashMap::new();
        for post in journal
            .iter()
            .filter(|p| p.kind != CashKind::OpeningBalance)
        {
            *totals.entry((post.club_id.clone(), post.kind)).or_default() += post.amount;
        }
        Self { totals }
    }

    /// What each (club, kind) added since `earlier`.
    pub fn since(&self, earlier: &Self) -> Self {
        let mut totals = HashMap::new();
        for (key, now) in &self.totals {
            let before = earlier.totals.get(key).copied().unwrap_or(0);
            if now - before != 0 {
                totals.insert(key.clone(), now - before);
            }
        }
        Self { totals }
    }

    pub fn total(&self) -> i64 {
        self.totals.values().sum()
    }
}

/// A stretch's flows: by kind over the whole world, and by club size.
///
/// Income and expense are kept separate per kind because a kind can be both (a loan fee is income
/// to the lender and expense to the borrower; a sale is income and a purchase expense).
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct FlowTable {
    /// kind -> (sum of positive posts, sum of negative posts)
    pub by_kind: BTreeMap<String, (i64, i64)>,
    /// size class -> kind -> signed total
    pub by_class: BTreeMap<SizeClass, BTreeMap<String, i64>>,
}

impl FlowTable {
    pub fn of(flows: &JournalTotals, classes: &HashMap<String, SizeClass>) -> Self {
        let mut table = FlowTable::default();
        for ((club, kind), amount) in &flows.totals {
            let name = format!("{kind:?}");
            let entry = table.by_kind.entry(name.clone()).or_default();
            if *amount >= 0 {
                entry.0 += amount;
            } else {
                entry.1 += amount;
            }
            if let Some(class) = classes.get(club) {
                *table
                    .by_class
                    .entry(*class)
                    .or_default()
                    .entry(name)
                    .or_default() += amount;
            }
        }
        table
    }

    fn signed(&self, kind: &str) -> i64 {
        self.by_kind
            .get(kind)
            .map_or(0, |(income, spend)| income + spend)
    }

    /// The world's cash identity. The balance of money between the clubs and the outside:
    ///
    /// `change in cash = recurring income + prizes + support + exceptional posts
    ///                   - wages - staff - upkeep - bonuses - terminations - facilities
    ///                   + net of transfer and loan fees`
    ///
    /// The last term is zero while every transfer is between two clubs of the registry (one pays
    /// what the other receives), so a non-zero value there is money entering or leaving through an
    /// outside club, and it is reported on its own line instead of being hidden in a total.
    pub fn identity(&self) -> CashIdentity {
        let inflow = |k: &str| self.signed(k);
        let transfers_and_loans =
            self.signed("TransferFeeIn") + self.signed("TransferFeeOut") + self.signed("LoanFee");
        CashIdentity {
            matchday: inflow("Matchday"),
            sponsorship: inflow("Sponsorship"),
            prize_money: inflow("PrizeMoney"),
            board_support: inflow("BoardSupport"),
            commercial_campaigns_net: inflow("CommercialCampaign"),
            other: inflow("Other"),
            player_wages: inflow("PlayerWages"),
            staff_wages: inflow("StaffWages"),
            upkeep: inflow("Upkeep"),
            facilities: inflow("Facilities"),
            signing_bonuses: inflow("SigningBonus"),
            terminations: inflow("ContractTermination"),
            transfers_and_loans_net: transfers_and_loans,
            total_change: self
                .by_kind
                .values()
                .map(|(income, spend)| income + spend)
                .sum(),
        }
    }
}

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct CashIdentity {
    pub matchday: i64,
    pub sponsorship: i64,
    pub prize_money: i64,
    pub board_support: i64,
    pub commercial_campaigns_net: i64,
    pub other: i64,
    pub player_wages: i64,
    pub staff_wages: i64,
    pub upkeep: i64,
    pub facilities: i64,
    pub signing_bonuses: i64,
    pub terminations: i64,
    pub transfers_and_loans_net: i64,
    pub total_change: i64,
}

impl CashIdentity {
    /// Whether the named terms add up to the total change: nothing is posted under a kind the
    /// identity does not name.
    pub fn is_complete(&self) -> bool {
        self.matchday
            + self.sponsorship
            + self.prize_money
            + self.board_support
            + self.commercial_campaigns_net
            + self.other
            + self.player_wages
            + self.staff_wages
            + self.upkeep
            + self.facilities
            + self.signing_bonuses
            + self.terminations
            + self.transfers_and_loans_net
            == self.total_change
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::registration_oracle::SENIOR_LIMIT;
    use domain::player::{ActiveLoan, LoanTermsSource, PlayerAttributes, Position};

    fn attributes() -> PlayerAttributes {
        PlayerAttributes {
            pace: 50,
            stamina: 50,
            strength: 50,
            agility: 50,
            passing: 50,
            shooting: 50,
            tackling: 50,
            dribbling: 50,
            defending: 50,
            positioning: 50,
            vision: 50,
            decisions: 50,
            composure: 50,
            aggression: 50,
            teamwork: 50,
            leadership: 50,
            handling: 50,
            reflexes: 50,
            aerial: 50,
        }
    }

    fn player(id: &str, team: Option<&str>, role: SquadRole) -> Player {
        let mut p = Player::new(
            id.into(),
            id.into(),
            id.into(),
            "2000-01-01".into(),
            "England".into(),
            Position::CentralMidfielder,
            attributes(),
        );
        p.team_id = team.map(str::to_string);
        p.squad_role = role;
        p
    }

    fn loan(parent: &str, borrower: &str, return_place_held: bool) -> ActiveLoan {
        ActiveLoan {
            parent_team_id: parent.into(),
            loan_team_id: borrower.into(),
            loan_team_name: None,
            start_date: "2026-08-01".into(),
            end_date: "2027-05-31".into(),
            wage_contribution_pct: 50,
            buy_option_fee: None,
            loan_start_minutes: 0,
            loan_start_appearances: 0,
            development_reported_minutes: 0,
            development_reported_appearances: 0,
            terms_source: LoanTermsSource::default(),
            return_place_held,
        }
    }

    fn ids(names: &[&str]) -> HashSet<String> {
        names.iter().map(|s| s.to_string()).collect()
    }

    /// Given a club with 29 registered seniors and 3 more it holds return places for (out on loan),
    /// when registration is measured, then the club is NOT over by registration but IS over by full
    /// commitments, and its recruitment capacity is zero: the two numbers cannot be confused.
    #[test]
    fn fewer_than_thirty_registered_but_more_than_thirty_commitments_is_over_by_commitments() {
        let mut players: Vec<Player> = (0..29)
            .map(|i| player(&format!("own{i}"), Some("a"), SquadRole::Senior))
            .collect();
        for i in 0..3 {
            let mut lent = player(&format!("lent{i}"), Some("b"), SquadRole::Senior);
            lent.active_loan = Some(loan("a", "b", true));
            players.push(lent);
        }

        let report = registration_report(&players, &ids(&["a", "b"]));

        assert_eq!(
            report.clubs_over_by_registration, 0,
            "29 are registered at a"
        );
        assert_eq!(
            report.clubs_over_by_commitments, 1,
            "29 + 3 held places = 32"
        );
        assert_eq!(report.held_loan_return_places, 3);
        assert_eq!(
            report.full_commitments,
            29 + 3 + 3,
            "b registers the three loanees"
        );
        let held = registration_oracle::commitments_by_club(&players, &ids(&["a", "b"]));
        assert_eq!(
            held["a"].recruitment_capacity(),
            0,
            "no place for a new signing at a"
        );
        assert_eq!(report.clubs_with_capacity, 1, "only b has room");
    }

    /// Given a club with a free place, when registration is measured, then the place is capacity,
    /// and a place given up on loan (return place not held) is not counted as a commitment.
    #[test]
    fn a_free_place_is_capacity_and_a_given_up_loan_place_is_not_a_commitment() {
        let mut players: Vec<Player> = (0..28)
            .map(|i| player(&format!("own{i}"), Some("a"), SquadRole::Senior))
            .collect();
        let mut lent = player("lent", Some("b"), SquadRole::Senior);
        lent.active_loan = Some(loan("a", "b", false));
        players.push(lent);

        let report = registration_report(&players, &ids(&["a", "b"]));

        assert_eq!(report.held_loan_return_places, 0);
        let a_capacity = SENIOR_LIMIT - 28;
        assert!(report.recruitment_capacity >= a_capacity);
        assert_eq!(report.clubs_over_by_commitments, 0);
    }

    /// Given players at a registry club, at an outside borrower (on loan from a registry club), at
    /// an outside club that owns them, free agents and a national-pool filler, when the world is
    /// counted, then each is in exactly one class and an outside borrower is not a simulated club.
    #[test]
    fn every_record_is_in_exactly_one_class_and_an_external_borrower_is_not_a_club() {
        let mut borrowed = player("borrowed", Some("outsider"), SquadRole::Senior);
        borrowed.active_loan = Some(loan("a", "outsider", true));
        let mut retired = player("old", Some("a"), SquadRole::Senior);
        retired.retired = true;
        let mut filler = player("np-1", None, SquadRole::Senior);
        filler.jersey_number = Some(7);
        let players = vec![
            player("s", Some("a"), SquadRole::Senior),
            player("y", Some("a"), SquadRole::Youth),
            player("d", Some("dormant"), SquadRole::Senior),
            player("u", Some("a"), SquadRole::Unregistered),
            borrowed,
            player("owned", Some("outsider"), SquadRole::Senior),
            player("free", None, SquadRole::Senior),
            filler,
            retired,
        ];
        let registry = ids(&["a", "dormant"]);
        let scope = ids(&["a"]);

        let c = census(&players, &registry, Some(&scope));

        assert_eq!(
            (c.registry_clubs, c.in_scope_clubs, c.dormant_clubs),
            (2, 1, 1)
        );
        assert_eq!(
            (
                c.in_scope.seniors,
                c.in_scope.academy,
                c.in_scope.unregistered
            ),
            (1, 1, 1)
        );
        assert_eq!(c.dormant.seniors, 1);
        assert_eq!(c.external_borrowers, 1);
        assert_eq!(c.external_registry_players, 1);
        assert_eq!(c.genuine_free_agents, 1);
        assert_eq!(c.national_pool, 1);
        assert_eq!(c.retired_in_active_list, 1);
        let counted = c.in_scope.total()
            + c.dormant.total()
            + c.external_borrowers
            + c.external_registry_players
            + c.genuine_free_agents
            + c.national_pool
            + c.retired_in_active_list;
        assert_eq!(
            counted,
            players.len(),
            "no record is counted twice or dropped"
        );
    }

    /// Given a season boundary with retirements, newgens, a registry promotion and a silent
    /// removal, when the flow is read, then each is in its own column and the identity holds; a
    /// player who merely changed club appears in none.
    #[test]
    fn the_population_flow_names_each_addition_and_removal_and_reconciles() {
        let before = ids(&["stays", "moves", "retires", "vanishes"]);
        let after = vec![
            player("stays", Some("a"), SquadRole::Senior),
            player("moves", Some("b"), SquadRole::Senior),
            player("fm-p-9", Some("a"), SquadRole::Senior),
            player("newgen-1", Some("a"), SquadRole::Youth),
            player("newgen-2", None, SquadRole::Senior),
        ];

        let flow = population_flow(&before, &after, &ids(&["retires"]), |id| {
            id.starts_with("fm-p-")
        });

        assert_eq!(
            (
                flow.opening,
                flow.newgens,
                flow.promoted_from_registry,
                flow.retired,
                flow.other_removed,
                flow.closing
            ),
            (4, 2, 1, 1, 1, 5)
        );
        assert!(flow.reconciles());
    }

    /// Given a registry club with no goalkeeper, one in scope and one dormant, when thin squads are
    /// listed, then both are named with their scope; a club with every group is not listed.
    #[test]
    fn a_club_without_a_position_group_is_listed_with_its_scope() {
        let mut players = Vec::new();
        for (club, positions) in [
            (
                "full",
                vec![
                    Position::Goalkeeper,
                    Position::CenterBack,
                    Position::CentralMidfielder,
                    Position::Striker,
                ],
            ),
            (
                "thin_in",
                vec![
                    Position::CenterBack,
                    Position::CentralMidfielder,
                    Position::Striker,
                ],
            ),
            ("thin_out", vec![Position::Goalkeeper]),
        ] {
            for (i, position) in positions.into_iter().enumerate() {
                let mut p = player(&format!("{club}{i}"), Some(club), SquadRole::Senior);
                p.position = position;
                players.push(p);
            }
        }
        let registry = ids(&["full", "thin_in", "thin_out"]);
        let scope = ids(&["full", "thin_in"]);

        let thin = clubs_missing_a_position_group(&players, &registry, Some(&scope));

        let named: Vec<(&str, bool)> = thin.iter().map(|(c, _, s)| (c.as_str(), *s)).collect();
        assert_eq!(named, vec![("thin_in", true), ("thin_out", false)]);
    }

    fn post(id: &str, club: &str, amount: i64, kind: CashKind, date: &str) -> CashPost {
        CashPost {
            id: id.into(),
            club_id: club.into(),
            amount,
            kind,
            date: date.into(),
        }
    }

    /// Given a journal with a transfer between two clubs, a prize and wages, when a stretch's flows
    /// are read, then the transfer nets to zero in the identity, the identity is complete, and the
    /// opening balance is not a flow.
    #[test]
    fn a_transfer_between_two_clubs_nets_to_zero_in_the_world_cash_identity() {
        let journal = vec![
            post("o", "a", 1_000, CashKind::OpeningBalance, "2026-07-01"),
            post("1", "a", -500, CashKind::TransferFeeOut, "2026-08-01"),
            post("2", "b", 500, CashKind::TransferFeeIn, "2026-08-01"),
            post("3", "a", 300, CashKind::PrizeMoney, "2027-05-30"),
            post("4", "b", -100, CashKind::PlayerWages, "2026-08-03"),
        ];
        let classes = size_classes(&[("a".into(), 900), ("b".into(), 100)]);

        let table = FlowTable::of(&JournalTotals::read(&journal), &classes);
        let identity = table.identity();

        assert_eq!(identity.transfers_and_loans_net, 0);
        assert_eq!(identity.prize_money, 300);
        assert_eq!(identity.player_wages, -100);
        assert_eq!(identity.total_change, 200);
        assert!(identity.is_complete());
    }

    /// Given a journal that is folded between two readings, when the flows since the first are
    /// taken, then they equal the posts made after it: a fold does not invent or hide a flow.
    #[test]
    fn a_fold_between_two_readings_does_not_change_the_stretch_flow() {
        let mut journal = domain::finance::CashJournal::from_vec(vec![
            post("1", "a", -100, CashKind::PlayerWages, "2026-08-03"),
            post("2", "a", -100, CashKind::PlayerWages, "2026-08-10"),
        ]);
        let first = JournalTotals::read(&journal);
        journal.extend([post("3", "a", -70, CashKind::PlayerWages, "2027-02-02")]);
        journal.fold_before("2027-01-01");
        let second = JournalTotals::read(&journal);

        assert_eq!(second.since(&first).total(), -70);
    }

    /// Given ten clubs by reputation, when they are classed, then the top is major, the next four
    /// middle and the rest small, and the order does not depend on input order.
    #[test]
    fn clubs_are_classed_by_reputation_rank() {
        let clubs: Vec<(String, u32)> = (0..10).map(|i| (format!("c{i}"), 100 * i)).collect();
        let classes = size_classes(&clubs);
        assert_eq!(classes["c9"], SizeClass::Major);
        assert_eq!(classes["c8"], SizeClass::Middle);
        assert_eq!(classes["c5"], SizeClass::Middle);
        assert_eq!(classes["c4"], SizeClass::Small);
    }
}
