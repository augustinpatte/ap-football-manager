//! The one squad plan the delegated duties share (PLAYTEST16).
//!
//! Buying, selling and the academy used to read the squad each in its own way, so the assistant
//! could sell a winger because the money "could" mend something, list him again the week after he
//! came off the list, and promote a boy into a place the recruiter needed. They now ask the same
//! plan: **how many players of each kind the manager wants** (from his preferred squad size), **how
//! many the club will actually have** (counting agreed arrivals and departures, loans about to
//! end and long absences), **where it is short**, and **whether a player can be let go**.
//!
//! Nothing here changes the game.

use std::collections::HashSet;

use chrono::NaiveDate;
use domain::player::{LoanOfferStatus, Player, SquadRole, TransferOfferStatus};

use crate::game::Game;
use crate::squad_floor::{MIN_PLAYERS_PER_GROUP, group_index};

/// An injury at least this long leaves the player out of the plan until he is nearly back: the
/// squad needs somebody for the months, and a signing made today is still useful in two.
const LONG_ABSENCE_DAYS: u32 = 60;
/// A loan ending within this many days is counted as ended: the loanee in as leaving, the
/// club's own as coming back.
const LOAN_HORIZON_DAYS: i64 = 60;
/// A contract the manager has decided to let run out, ending within this many days, is a
/// departure.
const EXPIRY_HORIZON_DAYS: i64 = 120;
/// The first-team core: letting one of the club's best this-many players go is never routine.
const CORE_PLAYERS: usize = 18;
/// A replacement this many rating points under the player he replaces is still his equal.
const COMPARABLE_POINTS: u8 = 3;
/// How far under the middle of the core a body for a short group may be, and how far when the
/// group is badly short.
const DEPTH_ALLOWANCE: u8 = 12;
const URGENT_ALLOWANCE: u8 = 15;

pub(super) const GROUP_NAMES: [&str; 4] = ["Goalkeeper", "Defender", "Midfielder", "Forward"];

/// The players of each group a squad of `size` is built from: three keepers (two for the smallest
/// squads) and the rest shared as 8 defenders, 8 midfielders and 6 forwards are in a squad of 25.
pub(super) fn group_targets(size: usize) -> [usize; 4] {
    let keepers = if size >= 23 { 3 } else { 2 };
    let outfield = size.saturating_sub(keepers);
    let share = |of_twenty_two: usize| (outfield * of_twenty_two + 11) / 22;
    let defenders = share(8);
    let forwards = share(6);
    let midfielders = outfield.saturating_sub(defenders + forwards);
    [keepers, defenders, midfielders, forwards]
}

/// Under this many a group is badly short.
fn urgent_floor(targets: &[usize; 4], group: usize) -> usize {
    let margin = match group {
        0 | 3 => 1,
        _ => 2,
    };
    targets[group]
        .saturating_sub(margin)
        .max(MIN_PLAYERS_PER_GROUP[group].1)
}

/// A player the club will have.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Planned {
    pub id: String,
    pub ovr: u8,
}

/// The squad the club will have, by group, best first.
#[derive(Debug, Clone)]
pub(super) struct SquadPlan {
    pub preferred: usize,
    pub targets: [usize; 4],
    groups: [Vec<Planned>; 4],
    core: HashSet<String>,
    eleven: HashSet<String>,
}

fn date_of(text: &str) -> Option<NaiveDate> {
    NaiveDate::parse_from_str(text, "%Y-%m-%d").ok()
}

fn days_until(today: NaiveDate, day: &str) -> Option<i64> {
    date_of(day).map(|day| (day - today).num_days())
}

/// Whether a player on the list today will not be playing for the club: sold or lent and waiting
/// to move, a loanee about to go home, one the manager lets walk, or one out for months.
fn is_leaving(player: &Player, today: NaiveDate) -> bool {
    let moving = player
        .transfer_offers
        .iter()
        .any(|o| o.status == TransferOfferStatus::PendingRegistration)
        || player
            .loan_offers
            .iter()
            .any(|o| o.status == LoanOfferStatus::PendingRegistration);
    let going_home = player.active_loan.as_ref().is_some_and(|loan| {
        days_until(today, &loan.end_date).is_some_and(|days| days <= LOAN_HORIZON_DAYS)
    });
    let walking = player.active_loan.is_none()
        && crate::contracts::has_let_expire_intent(player)
        && player
            .contract_end()
            .and_then(|end| days_until(today, end))
            .is_some_and(|days| days <= EXPIRY_HORIZON_DAYS);
    moving || going_home || walking
}

fn is_long_absent(player: &Player) -> bool {
    player
        .injury
        .as_ref()
        .is_some_and(|injury| injury.days_remaining >= LONG_ABSENCE_DAYS)
}

/// Whether somebody not on the club's list today is on his way onto it.
fn is_arriving(player: &Player, team_id: &str, today: NaiveDate) -> bool {
    let bought = player
        .transfer_offers
        .iter()
        .any(|o| o.status == TransferOfferStatus::PendingRegistration && o.from_team_id == team_id);
    let borrowed = player
        .loan_offers
        .iter()
        .any(|o| o.status == LoanOfferStatus::PendingRegistration && o.from_team_id == team_id);
    let returning = crate::transfers::holds_return_place(player, team_id)
        && player.active_loan.as_ref().is_some_and(|loan| {
            days_until(today, &loan.end_date).is_some_and(|days| days <= LOAN_HORIZON_DAYS)
        });
    bought || borrowed || returning
}

impl SquadPlan {
    pub(super) fn of(game: &Game, team_id: &str) -> Self {
        let today = game.clock.current_date.date_naive();
        let preferred = game.delegation.negotiation.squad_size();
        let mut groups: [Vec<Planned>; 4] = Default::default();
        for player in game.players.iter().filter(|p| !p.retired) {
            let here = player.team_id.as_deref() == Some(team_id);
            let counts = if here {
                player.squad_role == SquadRole::Senior
                    && !is_leaving(player, today)
                    && !is_long_absent(player)
            } else {
                is_arriving(player, team_id, today)
            };
            if counts {
                groups[group_index(&player.natural_position)].push(Planned {
                    id: player.id.clone(),
                    ovr: player.ovr,
                });
            }
        }
        for group in &mut groups {
            group.sort_by(|a, b| b.ovr.cmp(&a.ovr).then_with(|| a.id.cmp(&b.id)));
        }
        let targets = group_targets(preferred);
        // The core: the best players among those a squad of this size would be built from. A
        // sixteenth midfielder is not core however thin the rest of the squad is, and a second
        // keeper does not rotate.
        let mut built_from: Vec<&Planned> = groups
            .iter()
            .enumerate()
            .flat_map(|(group, players)| {
                players
                    .iter()
                    .take(if group == 0 { 1 } else { targets[group] })
            })
            .collect();
        built_from.sort_by(|a, b| b.ovr.cmp(&a.ovr).then_with(|| a.id.cmp(&b.id)));
        let core = built_from
            .iter()
            .take(CORE_PLAYERS)
            .map(|p| p.id.clone())
            .collect();
        let eleven = game
            .teams
            .iter()
            .find(|t| t.id == team_id)
            .map(|t| t.starting_xi_ids.iter().cloned().collect())
            .unwrap_or_default();
        Self {
            preferred,
            targets,
            groups,
            core,
            eleven,
        }
    }

    pub(super) fn count(&self, group: usize) -> usize {
        self.groups[group].len()
    }

    pub(super) fn total(&self) -> usize {
        self.groups.iter().map(Vec::len).sum()
    }

    pub(super) fn deficit(&self, group: usize) -> usize {
        self.targets[group].saturating_sub(self.count(group))
    }

    pub(super) fn total_deficit(&self) -> usize {
        self.preferred.saturating_sub(self.total())
    }

    pub(super) fn is_urgent(&self, group: usize) -> bool {
        self.count(group) < urgent_floor(&self.targets, group)
    }

    /// The groups short of their target, the badly short first, then by how many are missing. Only
    /// while the squad as a whole is under the size the manager asked for, unless a group is badly
    /// short whatever the total.
    pub(super) fn short_groups(&self) -> Vec<usize> {
        let mut short: Vec<usize> = (0..4)
            .filter(|&g| self.deficit(g) > 0 && (self.total_deficit() > 0 || self.is_urgent(g)))
            .collect();
        short.sort_by_key(|&g| (!self.is_urgent(g), std::cmp::Reverse(self.deficit(g)), g));
        short
    }

    /// The rating in the middle of the club's best eighteen.
    pub(super) fn core_middle(&self) -> u8 {
        let mut everyone: Vec<u8> = self.groups.iter().flatten().map(|p| p.ovr).collect();
        everyone.sort_unstable_by(|a, b| b.cmp(a));
        let core = &everyone[..everyone.len().min(CORE_PLAYERS)];
        core.get(core.len() / 2).copied().unwrap_or(0)
    }

    /// The least a player must be worth to be a useful body for `group`: some way under the
    /// middle of the club's core, further under when the group is badly short.
    pub(super) fn depth_bar(&self, group: usize) -> u8 {
        self.core_middle().saturating_sub(if self.is_urgent(group) {
            URGENT_ALLOWANCE
        } else {
            DEPTH_ALLOWANCE
        })
    }

    /// The weakest planned player of `group`.
    pub(super) fn weakest(&self, group: usize) -> Option<&Planned> {
        self.groups[group].last()
    }

    /// Whether losing `player` is never routine: he is in the manager's eleven, in the club's core,
    /// or the side the club fields would miss him (`net_loss`, from Squad Intelligence).
    pub(super) fn is_important(&self, player_id: &str, net_loss: f32) -> bool {
        self.eleven.contains(player_id)
            || self.core.contains(player_id)
            || net_loss >= crate::squad_intelligence::impact::STARTER_LOSS
    }

    /// Whether somebody comparable already stands where `player` stands, with the group still at
    /// its target without him: his replacement is secured.
    fn is_replaced(&self, group: usize, player: &Player) -> bool {
        let others = self.groups[group].iter().filter(|p| p.id != player.id);
        let after = others.clone().count();
        let better = others.clone().filter(|p| p.ovr > player.ovr).count();
        let comparable = others
            .filter(|p| p.ovr.saturating_add(COMPARABLE_POINTS) >= player.ovr)
            .count();
        after >= self.targets[group] && comparable > better
    }

    /// Whether `player` may be let go as the squad stands.
    pub(super) fn may_leave(&self, player: &Player, net_loss: f32) -> Departure {
        let group = group_index(&player.natural_position);
        let planned = self.groups[group].iter().any(|p| p.id == player.id);
        let after = self.count(group) - usize::from(planned);
        let spare = after >= self.targets[group]
            || (self.total() > self.preferred && after >= urgent_floor(&self.targets, group));
        let important = self.is_important(&player.id, net_loss);
        if !important && (spare || !planned) {
            return Departure::Spare;
        }
        if planned && self.is_replaced(group, player) {
            return Departure::Replaced;
        }
        if important {
            Departure::Important
        } else {
            Departure::LeavesShort
        }
    }

    /// The rating a replacement for `player` has to reach to count as one.
    pub(super) fn replacement_bar(player: &Player) -> u8 {
        player.ovr.saturating_sub(COMPARABLE_POINTS + 2)
    }
}

/// What the plan says of one player leaving.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Departure {
    /// The squad does not need him.
    Spare,
    /// He matters, but somebody comparable is already in.
    Replaced,
    /// A first-team player nobody has replaced.
    Important,
    /// Not a first-team player, but the group would be short without him.
    LeavesShort,
}

impl Departure {
    /// Whether he can go without anybody being signed first.
    pub(super) fn is_free(self) -> bool {
        matches!(self, Self::Spare | Self::Replaced)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::squad_intelligence::test_squads::{Squad, team};
    use domain::player::{Injury, Position};

    fn game(squad: Squad) -> Game {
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
            vec![team("4-4-2", 1_000_000, 500_000)],
            squad.players,
            Vec::new(),
            Vec::new(),
        )
    }

    fn squad(keepers: &[u8], defenders: &[u8], midfielders: &[u8], forwards: &[u8]) -> Squad {
        Squad::new()
            .add(Position::Goalkeeper, keepers)
            .add(Position::CenterBack, defenders)
            .add(Position::CentralMidfielder, midfielders)
            .add(Position::Striker, forwards)
    }

    fn named<'a>(g: &'a Game, prefix: &str) -> &'a Player {
        g.players.iter().find(|p| p.id.starts_with(prefix)).unwrap()
    }

    /// Given each squad size the manager may ask for
    /// When the group targets are worked out
    /// Then they add up to it, and a squad of 25 is 3, 8, 8 and 6.
    #[test]
    fn the_group_targets_add_up_to_the_preferred_size() {
        for size in 20..=30 {
            assert_eq!(group_targets(size).iter().sum::<usize>(), size, "{size}");
        }
        assert_eq!(group_targets(25), [3, 8, 8, 6]);
        assert_eq!(group_targets(20)[0], 2);
    }

    /// Given a squad with two forwards, nineteen players in all
    /// When the plan is read at the default size
    /// Then the forwards are urgently short and listed first.
    #[test]
    fn a_squad_with_two_forwards_is_urgently_short_up_front() {
        let g = game(squad(
            &[80, 70],
            &[80, 79, 78, 77, 76, 75, 74],
            &[80, 79, 78, 77, 76, 75, 74, 73],
            &[84, 82],
        ));
        let plan = SquadPlan::of(&g, "club");
        assert_eq!((plan.total(), plan.total_deficit()), (19, 6));
        assert!(plan.is_urgent(3));
        assert_eq!(plan.short_groups().first(), Some(&3));
    }

    /// Given a full group with a fringe player and a star
    /// When each is judged for leaving
    /// Then the fringe player is spare and the star is not to be let go unreplaced.
    #[test]
    fn a_fringe_player_of_a_full_group_is_spare_and_a_star_is_not() {
        let g = game(squad(
            &[80, 70, 60],
            &[80, 79, 78, 77, 76, 75, 74, 73, 40],
            &[80, 79, 78, 77, 76, 75, 74, 73],
            &[90, 76, 75, 74, 73, 72],
        ));
        let plan = SquadPlan::of(&g, "club");
        let fringe = g
            .players
            .iter()
            .find(|p| p.id.ends_with("-40"))
            .unwrap_or_else(|| g.players.iter().min_by_key(|p| p.ovr).unwrap());
        let star = g.players.iter().max_by_key(|p| p.ovr).unwrap();
        assert_eq!(plan.may_leave(fringe, 0.0), Departure::Spare);
        assert_eq!(plan.may_leave(star, 0.5), Departure::Important);
    }

    /// Given a group at its target with two equals for one place
    /// When one of them is judged
    /// Then his replacement is already in.
    #[test]
    fn an_equal_already_in_the_group_is_a_secured_replacement() {
        let g = game(squad(
            &[80, 79, 60, 59],
            &[80, 79, 78, 77, 76, 75, 74, 73],
            &[80, 79, 78, 77, 76, 75, 74, 73],
            &[84, 82, 75, 74, 73, 72],
        ));
        let plan = SquadPlan::of(&g, "club");
        assert_eq!(
            plan.may_leave(named(&g, "Goalkeeper0"), 0.2),
            Departure::Replaced
        );
    }

    /// Given a forward line at its target
    /// When one of its forwards is out for four months
    /// Then the plan counts the group one short.
    #[test]
    fn a_long_injury_opens_a_gap_in_the_plan() {
        let mut g = game(squad(&[80], &[80; 8], &[80; 8], &[80, 79, 78, 77, 76, 75]));
        assert_eq!(SquadPlan::of(&g, "club").deficit(3), 0);
        let id = named(&g, "Striker").id.clone();
        g.players.iter_mut().find(|p| p.id == id).unwrap().injury = Some(Injury {
            name: "knee".into(),
            days_remaining: 120,
        });
        assert_eq!(SquadPlan::of(&g, "club").deficit(3), 1);
    }
}
