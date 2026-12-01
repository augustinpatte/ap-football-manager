//! What AI clubs sign, grouped by the strategy the market reads for them (GAMEPLAY9 A2).
//!
//! One [`StrategyWatch`] plays alongside a run and records every permanent signing of an AI club
//! with the profile its buyer had at the opening of that season (a club's strategy changes as its
//! squad does, so the profile of the world's first day says little about season three), and every
//! club-season. The questions asked of it are about clubs, which recur across seeds and seasons:
//! [`pooled_gap`] therefore compares the youth-built and least youth-built thirds of the
//! club-seasons of every run it is given, and the intervals the analysis script puts around it
//! resample clubs, not purchases.
//!
//! Measurement only: it reads the game and decides nothing.

use std::collections::{HashMap, HashSet};

use domain::player::{PlayerMovementKind, SquadRole};
use domain::season::TransferWindowKind;
use ofm_core::game::Game;
use ofm_core::transfers::{strategy_reports, take_deal_log};

use crate::driver::SeasonObserver;

/// A signing is young at this age or below.
pub const YOUNG_AT_MOST: i32 = 22;

/// The strategy a club had when its season opened.
#[derive(Debug, Clone)]
pub struct Profile {
    pub youth_focus: f64,
    pub means: &'static str,
    pub ambition: &'static str,
}

/// One permanent signing of an AI club.
#[derive(Debug, Clone)]
pub struct Buy {
    pub seed: u64,
    pub season: u32,
    pub club: String,
    pub window: &'static str,
    pub profile: Profile,
    pub reputation: u32,
    pub age: i32,
    pub ovr: u8,
    pub potential: u8,
    pub fee: u64,
    pub value: u64,
    /// His place among the club's seniors of his group by rating (1 is the best).
    pub group_rank: usize,
    pub group_size: usize,
    /// The club also sold a senior or registered one with its academy that day.
    pub made_room: bool,
}

/// What the market's deal log says one completed purchase weighed.
#[derive(Debug, Clone)]
pub struct Deal {
    pub seed: u64,
    pub season: u32,
    pub club: String,
    pub youth_focus: f64,
    pub age: i32,
    pub potential_gap: i32,
    pub pool_size: usize,
    pub pool_young: usize,
    pub shortlist_size: usize,
    pub shortlist_young: usize,
}

/// One club in one season, as its profile read at the opening.
#[derive(Debug, Clone)]
pub struct ClubSeason {
    pub seed: u64,
    pub season: u32,
    pub club: String,
    pub profile: Profile,
    pub reputation: u32,
    pub seniors: usize,
    pub loans: u32,
}

pub struct StrategyWatch {
    seed: u64,
    seen: HashMap<String, usize>,
    profiles: HashMap<String, Profile>,
    reputation: HashMap<String, u32>,
    manager_club: String,
    loans: HashMap<String, u32>,
    season: u32,
    pub buys: Vec<Buy>,
    pub deals: Vec<Deal>,
    pub club_seasons: Vec<ClubSeason>,
}

impl StrategyWatch {
    pub fn new(game: &Game, seed: u64) -> Self {
        Self {
            seed,
            seen: game
                .players
                .iter()
                .map(|p| (p.id.clone(), p.movement_history.len()))
                .collect(),
            profiles: HashMap::new(),
            reputation: HashMap::new(),
            manager_club: game.manager.team_id.clone().unwrap_or_default(),
            loans: HashMap::new(),
            season: 0,
            buys: Vec::new(),
            deals: Vec::new(),
            club_seasons: Vec::new(),
        }
    }

    fn read_profiles(&mut self, game: &Game, season: u32) {
        self.season = season;
        self.profiles = strategy_reports(game)
            .into_iter()
            .map(|report| {
                (
                    report.team_id,
                    Profile {
                        youth_focus: report.youth_focus,
                        means: report.means,
                        ambition: report.ambition,
                    },
                )
            })
            .collect();
        self.reputation = game
            .teams
            .iter()
            .map(|team| (team.id.clone(), team.reputation))
            .collect();
        self.loans.clear();
    }

    fn drain_deal_log(&mut self, season: u32) {
        for deal in take_deal_log() {
            let Some(profile) = self.profiles.get(&deal.buyer_id) else {
                continue;
            };
            self.deals.push(Deal {
                seed: self.seed,
                season,
                club: deal.buyer_id,
                youth_focus: profile.youth_focus,
                age: deal.age,
                potential_gap: i32::from(deal.potential) - i32::from(deal.ovr),
                pool_size: deal.pool_size,
                pool_young: deal.pool_young,
                shortlist_size: deal.shortlist_size,
                shortlist_young: deal.shortlist_young,
            });
        }
    }

    fn record_signing(&mut self, game: &Game, index: usize, to: &str, fee: u64, made_room: bool) {
        let Some(profile) = self.profiles.get(to) else {
            return;
        };
        let player = &game.players[index];
        let today = game.clock.current_date.date_naive();
        let group = player.position.to_group_position();
        let mut group_ovr: Vec<u8> = game
            .players
            .iter()
            .filter(|p| {
                p.team_id.as_deref() == Some(to)
                    && p.squad_role == SquadRole::Senior
                    && p.position.to_group_position() == group
            })
            .map(|p| p.ovr)
            .collect();
        group_ovr.sort_unstable_by(|a, b| b.cmp(a));
        let window = match game.season_context.transfer_window.kind {
            Some(TransferWindowKind::Summer) => "Summer",
            Some(TransferWindowKind::Winter) => "Winter",
            None => "None",
        };
        self.buys.push(Buy {
            seed: self.seed,
            season: self.season,
            club: to.to_string(),
            window,
            profile: profile.clone(),
            reputation: self.reputation.get(to).copied().unwrap_or(0),
            age: domain::age::age_on_or_unknown(today, &player.date_of_birth),
            ovr: player.ovr,
            potential: player.potential,
            fee,
            value: player.market_value,
            group_rank: group_ovr
                .iter()
                .position(|ovr| *ovr <= player.ovr)
                .unwrap_or(0)
                + 1,
            group_size: group_ovr.len(),
            made_room,
        });
    }

    fn flush_season(&mut self, game: &Game) {
        let mut seniors: HashMap<&str, usize> = HashMap::new();
        for player in &game.players {
            if player.squad_role == SquadRole::Senior
                && !player.retired
                && let Some(club) = player.team_id.as_deref()
            {
                *seniors.entry(club).or_default() += 1;
            }
        }
        for team in game.teams.iter().filter(|t| t.id != self.manager_club) {
            let Some(profile) = self.profiles.get(&team.id) else {
                continue;
            };
            self.club_seasons.push(ClubSeason {
                seed: self.seed,
                season: self.season,
                club: team.id.clone(),
                profile: profile.clone(),
                reputation: self.reputation.get(&team.id).copied().unwrap_or(0),
                seniors: seniors.get(team.id.as_str()).copied().unwrap_or(0),
                loans: self.loans.get(&team.id).copied().unwrap_or(0),
            });
        }
    }
}

impl SeasonObserver for StrategyWatch {
    fn on_day_end(&mut self, game: &Game, season: u32, day: u32) {
        if day == 1 {
            self.read_profiles(game, season);
        }
        self.drain_deal_log(season);
        let mut made_room: HashSet<String> = HashSet::new();
        let mut entries = Vec::new();
        for (index, player) in game.players.iter().enumerate() {
            let before = self.seen.get(&player.id).copied().unwrap_or(0);
            for entry in player.movement_history.iter().skip(before) {
                if matches!(
                    entry.kind,
                    PlayerMovementKind::AcademyReassignment | PlayerMovementKind::PermanentTransfer
                ) && let Some(from) = entry.from_team_id.as_deref()
                {
                    made_room.insert(from.to_string());
                }
                entries.push((index, entry.clone()));
            }
            self.seen
                .insert(player.id.clone(), player.movement_history.len());
        }
        for (index, entry) in entries {
            let Some(to) = entry.to_team_id.as_deref() else {
                continue;
            };
            if to == self.manager_club || entry.from_team_id.as_deref() == Some(&self.manager_club)
            {
                continue;
            }
            match entry.kind {
                PlayerMovementKind::LoanStart => {
                    *self.loans.entry(to.to_string()).or_default() += 1;
                }
                PlayerMovementKind::PermanentTransfer => self.record_signing(
                    game,
                    index,
                    to,
                    entry.fee.unwrap_or(0),
                    made_room.contains(to),
                ),
                _ => {}
            }
        }
    }

    fn on_before_rollover(&mut self, game: &Game, _season: u32) {
        self.flush_season(game);
    }
}

/// Which third of the club-seasons of its run a club-season's youth focus puts it in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Third {
    Low,
    Middle,
    High,
}

/// The third each club-season is in, within its own seed and season (the thresholds move as the
/// world does, so a third is always a third of the clubs that season).
pub fn thirds(club_seasons: &[ClubSeason]) -> HashMap<(u64, u32, String), Third> {
    let mut groups: HashMap<(u64, u32), Vec<&ClubSeason>> = HashMap::new();
    for club in club_seasons {
        groups
            .entry((club.seed, club.season))
            .or_default()
            .push(club);
    }
    let mut label = HashMap::new();
    for ((seed, season), members) in groups {
        let mut focus: Vec<f64> = members.iter().map(|m| m.profile.youth_focus).collect();
        focus.sort_by(f64::total_cmp);
        let (low, high) = (focus[focus.len() / 3], focus[focus.len() * 2 / 3]);
        for member in members {
            let third = if member.profile.youth_focus <= low {
                Third::Low
            } else if member.profile.youth_focus >= high {
                Third::High
            } else {
                Third::Middle
            };
            label.insert((seed, season, member.club.clone()), third);
        }
    }
    label
}

/// How the youth-built third's signings differ from the least youth-built third's, pooled over
/// every run given.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Gap {
    pub high_signings: usize,
    pub low_signings: usize,
    pub high_young_share: f64,
    pub low_young_share: f64,
    pub high_mean_age: f64,
    pub low_mean_age: f64,
}

impl Gap {
    /// Share of the youth-built third's signings aged [`YOUNG_AT_MOST`] or under, less the least
    /// youth-built third's.
    pub fn young_share(&self) -> f64 {
        self.high_young_share - self.low_young_share
    }

    /// Years younger the youth-built third's signings are, on average.
    pub fn years_younger(&self) -> f64 {
        self.low_mean_age - self.high_mean_age
    }
}

/// The gap between the youth-built and least youth-built thirds over `buys`, or `None` when either
/// third signed nobody.
pub fn pooled_gap(buys: &[Buy], club_seasons: &[ClubSeason]) -> Option<Gap> {
    let label = thirds(club_seasons);
    let mut sides: [Vec<&Buy>; 2] = [Vec::new(), Vec::new()];
    for buy in buys {
        match label.get(&(buy.seed, buy.season, buy.club.clone())) {
            Some(Third::High) => sides[0].push(buy),
            Some(Third::Low) => sides[1].push(buy),
            _ => {}
        }
    }
    if sides[0].is_empty() || sides[1].is_empty() {
        return None;
    }
    let share = |side: &[&Buy]| {
        side.iter().filter(|b| b.age <= YOUNG_AT_MOST).count() as f64 / side.len() as f64
    };
    let mean_age =
        |side: &[&Buy]| side.iter().map(|b| f64::from(b.age)).sum::<f64>() / side.len() as f64;
    Some(Gap {
        high_signings: sides[0].len(),
        low_signings: sides[1].len(),
        high_young_share: share(&sides[0]),
        low_young_share: share(&sides[1]),
        high_mean_age: mean_age(&sides[0]),
        low_mean_age: mean_age(&sides[1]),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn club(seed: u64, club: &str, youth_focus: f64) -> ClubSeason {
        ClubSeason {
            seed,
            season: 1,
            club: club.to_string(),
            profile: Profile {
                youth_focus,
                means: "comfortable",
                ambition: "established",
            },
            reputation: 500,
            seniors: 25,
            loans: 0,
        }
    }

    fn buy(seed: u64, club: &str, age: i32) -> Buy {
        Buy {
            seed,
            season: 1,
            club: club.to_string(),
            window: "Summer",
            profile: Profile {
                youth_focus: 0.0,
                means: "comfortable",
                ambition: "established",
            },
            reputation: 500,
            age,
            ovr: 60,
            potential: 60,
            fee: 0,
            value: 0,
            group_rank: 1,
            group_size: 5,
            made_room: false,
        }
    }

    /// Given six clubs whose youth focus rises with their number
    /// When the thirds are taken
    /// Then the two least focused are the low third and the two most focused the high one.
    #[test]
    fn thirds_split_the_clubs_of_a_season_by_youth_focus() {
        let clubs: Vec<ClubSeason> = (0..6)
            .map(|n| club(1, &format!("c{n}"), f64::from(n) / 10.0))
            .collect();
        let label = thirds(&clubs);
        assert_eq!(label[&(1, 1, "c0".to_string())], Third::Low);
        assert_eq!(label[&(1, 1, "c1".to_string())], Third::Low);
        assert_eq!(label[&(1, 1, "c5".to_string())], Third::High);
        assert_eq!(label[&(1, 1, "c4".to_string())], Third::High);
    }

    /// Given signings in which the high third buys younger
    /// When the gap is pooled
    /// Then it reports the share of young signings and the years younger, and nothing is reported
    ///      for a third that signed nobody.
    #[test]
    fn the_pooled_gap_reports_share_and_years() {
        let clubs: Vec<ClubSeason> = (0..6)
            .map(|n| club(1, &format!("c{n}"), f64::from(n) / 10.0))
            .collect();
        let buys = vec![
            buy(1, "c5", 20),
            buy(1, "c5", 28),
            buy(1, "c4", 21),
            buy(1, "c4", 30),
            buy(1, "c0", 27),
            buy(1, "c0", 31),
            buy(1, "c1", 22),
            buy(1, "c1", 29),
        ];
        let gap = pooled_gap(&buys, &clubs).unwrap();
        assert_eq!((gap.high_signings, gap.low_signings), (4, 4));
        assert!((gap.young_share() - 0.25).abs() < 1e-9, "{gap:?}");
        assert!((gap.years_younger() - 2.5).abs() < 1e-9, "{gap:?}");
        assert!(pooled_gap(&buys[..2], &clubs).is_none());
    }
}
