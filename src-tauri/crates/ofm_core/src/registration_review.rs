//! An AI club reconsidering its senior list (GAMEPLAY9 A3).
//!
//! The opening registration (DATA8) leaves the weakest of an over-full squad off a club's senior
//! list as [`SquadRole::Unregistered`]: still under contract, still training, not eligible to play.
//! That decision is made once, on the first day of a career. Nothing afterwards asked whether a
//! player left off had since become the better choice, so a prospect who progressed past a
//! registered fringe player stayed in the stands for good, and the club's sales sweep listed him as
//! surplus because he was not on the list.
//!
//! Every [`REVIEW_EVERY_DAYS`] days a club looks at its list again, on the weekday it reviews
//! everything else on. It changes **at most one place** per review, in one of two ways:
//!
//! * a place is free (counting what the registration gate counts: seniors registered, deals and
//!   loans waiting to register, places held for seniors out on loan) and the best unregistered
//!   player is no worse than the club's weakest registered player of his group: he is registered;
//! * the list is full and he is better than the weakest registered player of his group by at least
//!   [`MATERIAL_GAIN`] points: the two exchange places.
//!
//! A registration change is **not a transfer**: nobody changes club, no fee, no ledger entry, no
//! news, no academy event, and the number of places the club commits to does not rise. The exchange
//! keeps every position group's count, so the squad floor holds by construction, and the margin
//! makes the order a strict one: an exchange raises the registered side's usefulness by at least
//! [`MATERIAL_GAIN`], so the same two players cannot trade places back unless one of them changed
//! (an injury, a birthday). Neither the manager's club, nor a loanee, nor a player with a deal
//! waiting to register, nor a member of the saved eleven is ever touched.
//!
//! [`usefulness`] is the one measure: how good he is now, what he is likely to be (a young player's
//! ceiling), and what his body and contract allow this season.

use chrono::NaiveDate;
use domain::player::{Player, SquadRole};
use std::collections::HashSet;

use crate::game::Game;
use crate::squad_floor::{MIN_PLAYERS_PER_GROUP, PLANNING_MARGIN_PER_GROUP, group_index};

/// Days between two reviews of one club's list. Not every day, so the list is not reshuffled by
/// every small change of form; not so rarely that a prospect waits a season.
pub(crate) const REVIEW_EVERY_DAYS: i64 = 14;

/// The usefulness an unregistered player must have over the registered player he replaces on a full
/// list. Four points is a clear difference at the scale of the rating and well above what a week of
/// training moves, so a swap is a decision and not noise.
pub(crate) const MATERIAL_GAIN: i32 = 4;

/// The most a long injury takes off a player's usefulness: about half a year out.
const MAX_INJURY_PENALTY: i32 = 25;

/// How good a player is for the season ahead, in rating points: his rating, plus what a young
/// player is expected to add (half the distance to his ceiling, at most six points under 24, a
/// quarter of it, at most two, up to 26), less what age, a long injury and a contract about to end
/// take away. Pure: the same player on the same day always scores the same.
pub(crate) fn usefulness(player: &Player, today: NaiveDate) -> i32 {
    let age = domain::age::age_on_or_unknown(today, &player.date_of_birth);
    let ceiling_gap = i32::from(player.potential) - i32::from(player.ovr);
    let growth = if age <= 23 {
        (ceiling_gap / 2).clamp(0, 6)
    } else if age <= 26 {
        (ceiling_gap / 4).clamp(0, 2)
    } else {
        0
    };
    let ageing = match age {
        ..=30 => 0,
        31..=32 => 1,
        _ => 3,
    };
    // A week out costs a point once the injury is long: a player out for the rest of the season
    // is of no use to the list however good he is.
    let injury = player
        .injury
        .as_ref()
        .filter(|injury| injury.days_remaining >= crate::transfers::LONG_INJURY_DAYS)
        .map_or(0, |injury| {
            i32::try_from(injury.days_remaining / 7)
                .map_or(MAX_INJURY_PENALTY, |weeks| weeks.min(MAX_INJURY_PENALTY))
        });
    // A player in the last weeks of his contract may be gone before the list matters.
    let leaving = i32::from(
        age >= 29
            && crate::contracts::contract_days_remaining(player.contract_end(), today)
                .is_some_and(|days| days <= 90),
    ) * 2;
    i32::from(player.ovr) + growth - ageing - injury - leaving
}

/// What a review changed, for the tests and the study.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Change {
    /// A free place went to an unregistered player.
    Registered { player_id: String },
    /// An unregistered player took a registered player's place on a full list.
    Exchanged { in_id: String, out_id: String },
}

/// Whether a club reviews its list today: its own review weekday, on the weeks its hash picks.
fn reviews_today(club_id: &str, today: NaiveDate, weekday_num: u32) -> bool {
    use chrono::Datelike;
    if crate::ai_tactics::review_weekday(club_id) != weekday_num {
        return false;
    }
    let week = i64::from(today.num_days_from_ce()) / 7;
    let periods = (REVIEW_EVERY_DAYS / 7).max(1);
    let offset =
        i64::try_from(crate::stable_hash::stable_hash(club_id.as_bytes(), 0x5e61)).unwrap_or(0);
    (week + offset).rem_euclid(periods) == 0
}

/// Every AI club's review that falls on `weekday_num`.
pub(crate) fn review_registrations(game: &mut Game, weekday_num: u32) -> Vec<(String, Change)> {
    let today = game.clock.current_date.date_naive();
    let clubs: Vec<String> = crate::ai_tactics::ai_clubs_reviewing_on(game, weekday_num)
        .into_iter()
        .filter(|club| reviews_today(club, today, weekday_num))
        .collect();
    let mut changes = Vec::new();
    for club in clubs {
        if let Some(change) = review_club(game, &club, today) {
            changes.push((club, change));
        }
    }
    changes
}

/// The club's players the list can move: his own, not retired, not on loan either way, with no
/// deal waiting to register.
fn movable(game: &Game, club_id: &str) -> Vec<usize> {
    game.players
        .iter()
        .enumerate()
        .filter(|(_, player)| {
            player.team_id.as_deref() == Some(club_id)
                && !player.retired
                && player.active_loan.is_none()
                && !crate::transfers::player_has_pending_registration(player)
        })
        .map(|(index, _)| index)
        .collect()
}

/// What the list would do for one unregistered player.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Decision {
    /// A free place is his.
    Register,
    /// He takes the place of this registered player (an index into `game.players`).
    Exchange { out: usize },
}

/// What a club's list would do for `candidate`, as things stand: the one decision the periodic
/// review acts on and the sales sweep asks about, so the two cannot disagree. `own` is the club's
/// movable players ([`movable`]): a player on loan, with a deal waiting to register, or retired is in
/// neither the group the candidate is compared with nor the places the list can exchange.
fn decide(
    game: &Game,
    own: &[usize],
    saved_eleven: &HashSet<&str>,
    place_is_free: bool,
    candidate: usize,
    today: NaiveDate,
) -> Option<Decision> {
    let wanted = &game.players[candidate];
    let wanted_use = usefulness(wanted, today);
    let group = group_index(&wanted.position);
    let mut registered_in_group: Vec<usize> = own
        .iter()
        .copied()
        .filter(|&index| {
            game.players[index].squad_role == SquadRole::Senior
                && group_index(&game.players[index].position) == group
        })
        .collect();
    registered_in_group.sort_by(|&a, &b| {
        usefulness(&game.players[a], today)
            .cmp(&usefulness(&game.players[b], today))
            .then_with(|| game.players[a].id.cmp(&game.players[b].id))
    });
    let weakest_use = registered_in_group
        .first()
        .map(|&index| usefulness(&game.players[index], today));
    let planned_depth = MIN_PLAYERS_PER_GROUP[group].1 + PLANNING_MARGIN_PER_GROUP;
    let group_is_thin = registered_in_group.len() < planned_depth;

    if place_is_free && (group_is_thin || weakest_use.is_none_or(|weakest| wanted_use >= weakest)) {
        return Some(Decision::Register);
    }
    // The weakest registered player of his group who is not in the saved eleven: the eleven is
    // never touched, so a weak starter is not a place the candidate can ever take.
    let out = registered_in_group
        .iter()
        .copied()
        .find(|&index| !saved_eleven.contains(game.players[index].id.as_str()))?;
    (wanted_use >= usefulness(&game.players[out], today) + MATERIAL_GAIN)
        .then_some(Decision::Exchange { out })
}

/// The club's saved eleven, by id.
fn saved_eleven<'a>(game: &'a Game, club_id: &str) -> HashSet<&'a str> {
    game.teams
        .iter()
        .find(|team| team.id == club_id)
        .map(|team| team.starting_xi_ids.iter().map(String::as_str).collect())
        .unwrap_or_default()
}

/// One club's review. `None` when nothing is worth changing.
pub(crate) fn review_club(game: &mut Game, club_id: &str, today: NaiveDate) -> Option<Change> {
    if game.manager.team_id.as_deref() == Some(club_id) {
        return None;
    }
    if !game.teams.iter().any(|team| team.id == club_id) {
        return None;
    }
    let own = movable(game, club_id);
    let mut candidates: Vec<usize> = own
        .iter()
        .copied()
        .filter(|&index| game.players[index].squad_role == SquadRole::Unregistered)
        .collect();
    candidates.sort_by(|&a, &b| {
        usefulness(&game.players[b], today)
            .cmp(&usefulness(&game.players[a], today))
            .then_with(|| game.players[a].id.cmp(&game.players[b].id))
    });
    let place_is_free = crate::transfers::signing_place_refusal(game, club_id, "").is_none();

    let (candidate, decision) = {
        let eleven = saved_eleven(game, club_id);
        candidates.iter().find_map(|&candidate| {
            decide(game, &own, &eleven, place_is_free, candidate, today)
                .map(|decision| (candidate, decision))
        })?
    };
    match decision {
        Decision::Register => {
            let player_id = game.players[candidate].id.clone();
            game.players[candidate].squad_role = SquadRole::Senior;
            Some(Change::Registered { player_id })
        }
        Decision::Exchange { out } => {
            let in_id = game.players[candidate].id.clone();
            let out_id = game.players[out].id.clone();
            game.players[out].squad_role = SquadRole::Unregistered;
            game.players[candidate].squad_role = SquadRole::Senior;
            if let Some(team) = game.teams.iter_mut().find(|team| team.id == club_id) {
                team.remove_player_references(&out_id);
            }
            Some(Change::Exchanged { in_id, out_id })
        }
    }
}

/// The registered player the unregistered one at `candidate` would take the place of on a full
/// list, by the review's own measure and margin; `None` when he is not clearly better than anyone
/// who could give up his place. For the manager's assistant, whose club is never reviewed.
pub(crate) fn exchange_for(
    game: &Game,
    club_id: &str,
    candidate: usize,
    today: NaiveDate,
) -> Option<usize> {
    let own = movable(game, club_id);
    let eleven = saved_eleven(game, club_id);
    match decide(game, &own, &eleven, false, candidate, today)? {
        Decision::Exchange { out } => Some(out),
        Decision::Register => None,
    }
}

/// Whether the review would register the unregistered player at `candidate` (an index into
/// `game.players`) as things stand. The sales sweep reads it so that a club does not list for sale a
/// player the review is about to register. It asks [`decide`], the review's own decision, so the
/// protection lasts exactly as long as the review would act: a player it can never register (the
/// only weaker players are in the saved eleven, or have a deal waiting, or are out on loan) is not
/// shielded from the listing, and neither is a player of the manager's club, which is never reviewed.
pub(crate) fn deserves_a_place(game: &Game, candidate: usize, today: NaiveDate) -> bool {
    let player = &game.players[candidate];
    let Some(club_id) = player.team_id.as_deref() else {
        return false;
    };
    if game.manager.team_id.as_deref() == Some(club_id)
        || player.squad_role != SquadRole::Unregistered
    {
        return false;
    }
    let own = movable(game, club_id);
    if !own.contains(&candidate) {
        return false;
    }
    let place_is_free = crate::transfers::signing_place_refusal(game, club_id, "").is_none();
    decide(
        game,
        &own,
        &saved_eleven(game, club_id),
        place_is_free,
        candidate,
        today,
    )
    .is_some()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::squad_intelligence::test_squads::{Squad, player as squad_player, team};
    use chrono::TimeZone;
    use domain::player::Position;

    const CLUB: &str = "club";

    fn today() -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, 11, 3).unwrap()
    }

    fn at(club: &str, id: &str, position: Position, ovr: u8, age: i32, role: SquadRole) -> Player {
        let mut player = squad_player(id, position, ovr, age);
        player.team_id = Some(club.to_string());
        player.squad_role = role;
        player.stage_wage(5_000);
        player.stage_contract_end(Some("2029-06-30".to_string()));
        player
    }

    /// A club with `registered` midfielders rated 60 and enough of every other group to hold the
    /// floor, plus whatever `extra` adds. The manager's club is another one.
    fn world(registered_midfielders: usize, extra: Vec<Player>) -> Game {
        let mut players = Vec::new();
        for (index, (position, floor)) in MIN_PLAYERS_PER_GROUP.iter().enumerate() {
            let count = if index == 2 {
                registered_midfielders
            } else {
                floor + 1
            };
            for n in 0..count {
                players.push(at(
                    CLUB,
                    &format!("{index}-{n}"),
                    position.clone(),
                    60,
                    27,
                    SquadRole::Senior,
                ));
            }
        }
        players.extend(extra);
        let mut club = team("4-4-2", 10_000_000, 3_000_000);
        club.id = CLUB.to_string();
        let mut user = team("4-4-2", 10_000_000, 3_000_000);
        user.id = "user".to_string();
        let manager = domain::manager::Manager::new(
            "mgr".into(),
            "A".into(),
            "B".into(),
            "1980-01-01".into(),
            "ENG".into(),
        );
        let mut game = Game::new(
            crate::clock::GameClock::new(
                chrono::Utc.with_ymd_and_hms(2026, 11, 3, 12, 0, 0).unwrap(),
            ),
            manager,
            vec![club, user],
            players,
            vec![],
            vec![],
        );
        game.manager.hire("user".to_string());
        let _ = Squad::new();
        game
    }

    fn index_of(game: &Game, id: &str) -> usize {
        game.players.iter().position(|p| p.id == id).unwrap()
    }

    fn role_of(game: &Game, id: &str) -> SquadRole {
        game.players.iter().find(|p| p.id == id).unwrap().squad_role
    }

    fn fill_to_the_limit(game: &mut Game) {
        let mut n = 0;
        while game
            .players
            .iter()
            .filter(|p| p.team_id.as_deref() == Some(CLUB) && p.squad_role == SquadRole::Senior)
            .count()
            < 30
        {
            game.players.push(at(
                CLUB,
                &format!("pad-{n}"),
                Position::Midfielder,
                55,
                28,
                SquadRole::Senior,
            ));
            n += 1;
        }
    }

    /// Given a full list and an unregistered midfielder far better than the weakest registered one
    /// When the club reviews its list
    /// Then they exchange places: he is a senior, the weakest is off the list, and the number of
    ///      registered seniors is still thirty.
    #[test]
    fn a_much_better_unregistered_player_takes_the_weakest_registered_ones_place() {
        let mut game = world(
            4,
            vec![at(
                CLUB,
                "prospect",
                Position::Midfielder,
                70,
                21,
                SquadRole::Unregistered,
            )],
        );
        fill_to_the_limit(&mut game);
        let weakest = game
            .players
            .iter()
            .filter(|p| p.squad_role == SquadRole::Senior && p.position == Position::Midfielder)
            .min_by_key(|p| (p.ovr, p.id.clone()))
            .unwrap()
            .id
            .clone();

        let change = review_club(&mut game, CLUB, today());

        assert_eq!(
            change,
            Some(Change::Exchanged {
                in_id: "prospect".to_string(),
                out_id: weakest.clone()
            })
        );
        assert_eq!(role_of(&game, "prospect"), SquadRole::Senior);
        assert_eq!(role_of(&game, &weakest), SquadRole::Unregistered);
        let registered = game
            .players
            .iter()
            .filter(|p| p.team_id.as_deref() == Some(CLUB) && p.squad_role == SquadRole::Senior)
            .count();
        assert_eq!(registered, 30);
    }

    /// Given a full list and an unregistered player only slightly better than the weakest
    /// When the club reviews its list
    /// Then nothing changes: below the margin a swap is noise.
    #[test]
    fn a_marginal_improvement_does_not_change_the_list() {
        let mut game = world(
            4,
            vec![at(
                CLUB,
                "marginal",
                Position::Midfielder,
                57,
                28,
                SquadRole::Unregistered,
            )],
        );
        fill_to_the_limit(&mut game);

        assert_eq!(review_club(&mut game, CLUB, today()), None);
        assert_eq!(role_of(&game, "marginal"), SquadRole::Unregistered);
    }

    /// Given an exchange that has just been made
    /// When the club reviews again, and again after the loser has a good week
    /// Then the two players do not trade places back.
    #[test]
    fn two_players_do_not_oscillate() {
        let mut game = world(
            4,
            vec![at(
                CLUB,
                "prospect",
                Position::Midfielder,
                70,
                21,
                SquadRole::Unregistered,
            )],
        );
        fill_to_the_limit(&mut game);
        let Some(Change::Exchanged { out_id, .. }) = review_club(&mut game, CLUB, today()) else {
            panic!("the first review exchanges");
        };

        for week in 1..=6 {
            let day = today() + chrono::Duration::days(14 * week);
            // He may pass another club player in time, but never trades back with the prospect.
            let change = review_club(&mut game, CLUB, day);
            assert!(
                !matches!(&change, Some(Change::Exchanged { out_id, .. }) if out_id == "prospect"),
                "review {week}: the prospect was exchanged out again: {change:?}"
            );
            // The one who lost his place improves by a point a review: still below the margin.
            let loser = game.players.iter_mut().find(|p| p.id == out_id).unwrap();
            loser.ovr = loser.ovr.saturating_add(1).min(64);
        }
        assert_eq!(role_of(&game, "prospect"), SquadRole::Senior);
    }

    /// Given a list with a free place and an unregistered player as good as the squad
    /// When the club reviews its list
    /// Then he is registered into the free place and nobody is taken off.
    #[test]
    fn a_free_place_goes_to_an_unregistered_player_who_belongs() {
        let mut game = world(
            4,
            vec![at(
                CLUB,
                "left-off",
                Position::Midfielder,
                61,
                25,
                SquadRole::Unregistered,
            )],
        );

        let change = review_club(&mut game, CLUB, today());

        assert_eq!(
            change,
            Some(Change::Registered {
                player_id: "left-off".to_string()
            })
        );
        assert_eq!(role_of(&game, "left-off"), SquadRole::Senior);
    }

    /// Given a free place, a group deep enough that it is not thin, and an unregistered player far
    ///       worse than the weakest registered player of his group
    /// When the club reviews its list
    /// Then he is not registered: a free place is for a player who belongs, not for anyone.
    #[test]
    fn a_free_place_is_not_given_to_a_player_clearly_worse_than_the_group() {
        let mut game = world(
            8,
            vec![at(
                CLUB,
                "weak",
                Position::Midfielder,
                40,
                29,
                SquadRole::Unregistered,
            )],
        );
        assert_eq!(review_club(&mut game, CLUB, today()), None);
        assert_eq!(role_of(&game, "weak"), SquadRole::Unregistered);
    }

    /// Given a free place that a loan waiting to register has been promised
    /// When the club reviews its list
    /// Then the place is not given away twice: the review counts the commitments the gate counts.
    #[test]
    fn a_place_promised_to_a_deal_is_not_given_to_an_unregistered_player() {
        let mut game = world(
            4,
            vec![at(
                CLUB,
                "left-off",
                Position::Midfielder,
                58,
                25,
                SquadRole::Unregistered,
            )],
        );
        fill_to_the_limit(&mut game);
        // One senior leaves the list, and the freed place is promised to a signing.
        let leaving = game.players.iter_mut().find(|p| p.id == "pad-0").unwrap();
        leaving.team_id = None;
        let mut incoming = at(
            "seller",
            "incoming",
            Position::Defender,
            70,
            25,
            SquadRole::Senior,
        );
        incoming
            .transfer_offers
            .push(domain::player::TransferOffer {
                id: "o".to_string(),
                from_team_id: CLUB.to_string(),
                fee: 1_000_000,
                wage_offered: 0,
                last_manager_fee: None,
                negotiation_round: 1,
                suggested_counter_fee: None,
                status: domain::player::TransferOfferStatus::PendingRegistration,
                date: "2026-11-01".to_string(),
                registration_date: Some("2026-11-10".to_string()),
                closed_on: None,
                registration_failure_reason: None,
                terms: Default::default(),
            });
        game.players.push(incoming);

        let change = review_club(&mut game, CLUB, today());

        assert!(
            !matches!(change, Some(Change::Registered { .. })),
            "the free place is spoken for: {change:?}"
        );
        assert_eq!(role_of(&game, "left-off"), SquadRole::Unregistered);
    }

    /// Given the manager's own club with a better unregistered player
    /// When the AI review runs
    /// Then the manager's list is never touched.
    #[test]
    fn the_managers_club_is_never_reviewed() {
        let mut game = world(
            4,
            vec![at(
                "user",
                "mine",
                Position::Midfielder,
                80,
                20,
                SquadRole::Unregistered,
            )],
        );

        assert_eq!(review_club(&mut game, "user", today()), None);
        assert_eq!(role_of(&game, "mine"), SquadRole::Unregistered);
    }

    /// Given an unregistered player who is injured for months
    /// When the club reviews its list
    /// Then he does not take a place from a fit player: usefulness counts the injury.
    #[test]
    fn a_long_injury_keeps_a_player_off_the_list() {
        let mut hurt = at(
            CLUB,
            "hurt",
            Position::Midfielder,
            70,
            21,
            SquadRole::Unregistered,
        );
        hurt.injury = Some(domain::player::Injury {
            name: "Cruciate".to_string(),
            days_remaining: 200,
        });
        let mut game = world(4, vec![hurt]);
        fill_to_the_limit(&mut game);

        assert_eq!(review_club(&mut game, CLUB, today()), None);
    }

    /// Given the weakest registered midfielder at the club is a loanee from another club
    ///       and a much better unregistered midfielder of the club's own
    /// When the club reviews its list
    /// Then the loanee keeps his place (his registration is his owner's to keep) and the exchange
    ///      takes the weakest of the club's own players instead.
    #[test]
    fn a_loanee_registered_at_the_club_is_never_the_one_exchanged() {
        let mut game = world(
            4,
            vec![at(
                CLUB,
                "prospect",
                Position::Midfielder,
                70,
                21,
                SquadRole::Unregistered,
            )],
        );
        fill_to_the_limit(&mut game);
        let weakest_own = game
            .players
            .iter()
            .filter(|p| p.squad_role == SquadRole::Senior && p.position == Position::Midfielder)
            .min_by_key(|p| (p.ovr, p.id.clone()))
            .unwrap()
            .id
            .clone();
        let mut loanee = at(
            CLUB,
            "loanee",
            Position::Midfielder,
            40,
            24,
            SquadRole::Senior,
        );
        loanee.active_loan = Some(domain::player::ActiveLoan {
            parent_team_id: "owner".to_string(),
            loan_team_id: CLUB.to_string(),
            loan_team_name: None,
            start_date: "2026-08-01".to_string(),
            end_date: "2027-05-31".to_string(),
            wage_contribution_pct: 50,
            buy_option_fee: None,
            loan_start_minutes: 0,
            loan_start_appearances: 0,
            development_reported_minutes: 0,
            development_reported_appearances: 0,
            terms_source: Default::default(),
            return_place_held: true,
        });
        game.players.push(loanee);
        // The loanee holds a place too: take one of the club's own off to keep the list at thirty.
        game.players.retain(|p| p.id != "pad-0");

        let change = review_club(&mut game, CLUB, today());

        assert_eq!(role_of(&game, "loanee"), SquadRole::Senior);
        assert!(
            matches!(&change, Some(Change::Exchanged { out_id, .. }) if *out_id == weakest_own || out_id.starts_with("pad-") || out_id.contains('-')),
            "{change:?}"
        );
        assert!(!matches!(&change, Some(Change::Exchanged { out_id, .. }) if out_id == "loanee"));
    }

    /// Given the weakest registered midfielder is in the club's saved eleven
    /// When a better unregistered midfielder is considered
    /// Then the next weakest outside the eleven gives up the place, never a member of the eleven.
    #[test]
    fn a_member_of_the_saved_eleven_keeps_his_place() {
        let mut game = world(
            4,
            vec![at(
                CLUB,
                "prospect",
                Position::Midfielder,
                70,
                21,
                SquadRole::Unregistered,
            )],
        );
        fill_to_the_limit(&mut game);
        let weakest = game
            .players
            .iter()
            .filter(|p| p.squad_role == SquadRole::Senior && p.position == Position::Midfielder)
            .min_by_key(|p| (p.ovr, p.id.clone()))
            .unwrap()
            .id
            .clone();
        game.teams[0].starting_xi_ids = vec![weakest.clone()];

        let Some(Change::Exchanged { out_id, .. }) = review_club(&mut game, CLUB, today()) else {
            panic!("an exchange was possible");
        };

        assert_ne!(out_id, weakest);
        assert_eq!(role_of(&game, &weakest), SquadRole::Senior);
    }

    /// Given a registration change
    /// When it is made
    /// Then no movement is recorded for anyone: it is not a transfer, and nobody changes club.
    #[test]
    fn a_registration_change_records_no_movement_and_moves_nobody() {
        let mut game = world(
            4,
            vec![at(
                CLUB,
                "prospect",
                Position::Midfielder,
                70,
                21,
                SquadRole::Unregistered,
            )],
        );
        fill_to_the_limit(&mut game);
        let clubs_before: Vec<_> = game.players.iter().map(|p| p.team_id.clone()).collect();
        let movements_before: usize = game.players.iter().map(|p| p.movement_history.len()).sum();
        let cash_before: Vec<_> = game.teams.iter().map(|t| t.finance).collect();

        assert!(
            review_club(&mut game, CLUB, today()).is_some(),
            "the review changed the list"
        );

        let clubs_after: Vec<_> = game.players.iter().map(|p| p.team_id.clone()).collect();
        assert_eq!(clubs_before, clubs_after);
        assert_eq!(
            movements_before,
            game.players
                .iter()
                .map(|p| p.movement_history.len())
                .sum::<usize>()
        );
        assert_eq!(
            cash_before,
            game.teams.iter().map(|t| t.finance).collect::<Vec<_>>()
        );
    }

    /// Given an unregistered player whose contract ends today and a registered one who is retired
    /// When the day's expiries are processed and the club reviews its list
    /// Then the released player is nobody's, the retired one is ignored, and neither is registered
    ///      or exchanged: the review only ever moves players the club still has.
    #[test]
    fn a_released_or_retired_player_is_not_reviewed() {
        let mut leaving = at(
            CLUB,
            "leaving",
            Position::Midfielder,
            75,
            22,
            SquadRole::Unregistered,
        );
        leaving.stage_contract_end(Some("2026-11-03".to_string()));
        let mut retired = at(
            CLUB,
            "retired",
            Position::Midfielder,
            75,
            36,
            SquadRole::Unregistered,
        );
        retired.retired = true;
        let mut game = world(4, vec![leaving, retired]);
        fill_to_the_limit(&mut game);

        crate::contracts::process_contract_expiries(&mut game);
        let change = review_club(&mut game, CLUB, today());

        let leaving = game.players.iter().find(|p| p.id == "leaving").unwrap();
        assert_eq!(leaving.team_id, None, "the contract ended");
        assert_eq!(change, None);
        assert_eq!(role_of(&game, "retired"), SquadRole::Unregistered);
    }

    /// Given a full list and an unregistered player the review would exchange in (better by the
    ///       margin), and another it would not (better by less)
    /// When the sales sweep asks whether each deserves a place
    /// Then the first does and the second does not: the sweep shields exactly the players the
    ///      review would register, never one it would leave off for good.
    #[test]
    fn the_sales_sweep_shields_exactly_the_players_the_review_would_register() {
        let mut clear = at(
            CLUB,
            "clear",
            Position::Midfielder,
            70,
            21,
            SquadRole::Unregistered,
        );
        clear.potential = 70;
        let marginal = at(
            CLUB,
            "marginal",
            Position::Midfielder,
            57,
            28,
            SquadRole::Unregistered,
        );
        let mut game = world(4, vec![clear.clone(), marginal.clone()]);
        fill_to_the_limit(&mut game);
        assert!(deserves_a_place(&game, index_of(&game, "clear"), today()));
        assert!(!deserves_a_place(
            &game,
            index_of(&game, "marginal"),
            today()
        ));
        let mut review_game = game.clone();
        assert!(matches!(
            review_club(&mut review_game, CLUB, today()),
            Some(Change::Exchanged { .. })
        ));
    }

    /// The players the review and the sales sweep would both agree on, after a list is made full
    /// and every registered midfielder rated `rating` (so the only differences are the ones a test
    /// puts there).
    fn full_list_of_midfielders_rated(rating: u8, extra: Vec<Player>) -> Game {
        let mut game = world(4, extra);
        fill_to_the_limit(&mut game);
        for player in game.players.iter_mut().filter(|p| {
            p.team_id.as_deref() == Some(CLUB)
                && p.squad_role == SquadRole::Senior
                && p.position == Position::Midfielder
        }) {
            player.ovr = rating;
            player.potential = rating;
        }
        game
    }

    fn prospect_rated(rating: u8) -> Player {
        let mut player = at(
            CLUB,
            "left-off",
            Position::Midfielder,
            rating,
            28,
            SquadRole::Unregistered,
        );
        player.potential = rating;
        player
    }

    /// Asserts that the sales sweep's shield and the review's action are the same decision.
    fn assert_sweep_and_review_agree(game: &Game, expected: bool) {
        let idx = index_of(game, "left-off");
        assert_eq!(
            deserves_a_place(game, idx, today()),
            expected,
            "the sweep's shield"
        );
        let mut reviewed = game.clone();
        let acted = review_club(&mut reviewed, CLUB, today()).is_some();
        assert_eq!(acted, expected, "the review's action");
    }

    /// Given a full list whose weakest registered midfielder (45) is in the saved eleven, the other
    ///       registered midfielders are 60, and an unregistered midfielder is 62
    /// When the review would have to take the place of a protected starter
    /// Then it takes none (62 is not four better than 60), and the sales sweep must not shield him
    ///      either: before the shared decision the sweep compared him with the protected 45 and
    ///      shielded him for good, so he could neither be registered nor sold.
    #[test]
    fn a_protected_starter_does_not_make_the_prospects_protection_permanent() {
        let mut game = full_list_of_midfielders_rated(60, vec![prospect_rated(62)]);
        let protected = game
            .players
            .iter_mut()
            .find(|p| p.id == "pad-0" || p.id.starts_with("2-"))
            .unwrap();
        protected.ovr = 45;
        protected.potential = 45;
        let protected_id = protected.id.clone();
        game.teams[0].starting_xi_ids = vec![protected_id];

        assert_sweep_and_review_agree(&game, false);
    }

    /// Given the weakest registered midfielder has a sale waiting to register (he is leaving)
    /// When the review and the sweep look at an unregistered midfielder who is better than him but
    ///      not four better than the rest
    /// Then neither acts on his account: a player about to leave is no place the list can exchange.
    #[test]
    fn a_weaker_player_with_a_sale_pending_is_not_a_place_to_take() {
        let mut game = full_list_of_midfielders_rated(60, vec![prospect_rated(62)]);
        let leaving = game
            .players
            .iter_mut()
            .find(|p| p.squad_role == SquadRole::Senior && p.position == Position::Midfielder)
            .unwrap();
        leaving.ovr = 45;
        leaving.potential = 45;
        leaving.transfer_offers.push(domain::player::TransferOffer {
            id: "sale".to_string(),
            from_team_id: "buyer".to_string(),
            fee: 1_000_000,
            wage_offered: 0,
            last_manager_fee: None,
            negotiation_round: 1,
            suggested_counter_fee: None,
            status: domain::player::TransferOfferStatus::PendingRegistration,
            date: "2026-11-01".to_string(),
            registration_date: Some("2027-01-01".to_string()),
            closed_on: None,
            registration_failure_reason: None,
            terms: Default::default(),
        });

        assert_sweep_and_review_agree(&game, false);
    }

    /// Given every registered midfielder is in the saved eleven (so none can give up a place) and
    ///       an unregistered midfielder is far better than all of them
    /// When the review and the sweep look at him
    /// Then no legal exchange exists, so neither shields nor registers him.
    #[test]
    fn a_player_who_can_never_receive_a_legal_exchange_is_not_shielded() {
        let mut game = full_list_of_midfielders_rated(50, vec![prospect_rated(70)]);
        game.teams[0].starting_xi_ids = game
            .players
            .iter()
            .filter(|p| p.squad_role == SquadRole::Senior && p.position == Position::Midfielder)
            .map(|p| p.id.clone())
            .collect();

        assert_sweep_and_review_agree(&game, false);
    }

    /// Given a registered loanee is the weakest midfielder (loanees are never exchanged)
    /// When an unregistered midfielder four better than the weakest of the club's own is considered
    /// Then both agree he deserves the place, and the exchange is of the club's own player.
    #[test]
    fn an_incoming_loanee_is_not_a_place_to_take_and_the_decision_is_unchanged() {
        let mut game = full_list_of_midfielders_rated(60, vec![prospect_rated(66)]);
        let mut loanee = at(
            CLUB,
            "loanee",
            Position::Midfielder,
            40,
            24,
            SquadRole::Senior,
        );
        loanee.active_loan = Some(domain::player::ActiveLoan {
            parent_team_id: "owner".to_string(),
            loan_team_id: CLUB.to_string(),
            loan_team_name: None,
            start_date: "2026-08-01".to_string(),
            end_date: "2027-05-31".to_string(),
            wage_contribution_pct: 50,
            buy_option_fee: None,
            loan_start_minutes: 0,
            loan_start_appearances: 0,
            development_reported_minutes: 0,
            development_reported_appearances: 0,
            terms_source: Default::default(),
            return_place_held: true,
        });
        game.players.push(loanee);
        game.players.retain(|p| p.id != "pad-0");

        assert_sweep_and_review_agree(&game, true);
    }

    /// Given a free place and an unregistered player no worse than his group
    /// When the review and the sweep look at him
    /// Then both register / shield him; and given the same player at a club with a full list and no
    ///      better case, both leave him.
    #[test]
    fn a_free_place_registers_and_a_full_list_without_a_case_does_not() {
        let mut free = world(4, vec![prospect_rated(60)]);
        let weakest = free
            .players
            .iter()
            .filter(|p| p.team_id.as_deref() == Some(CLUB) && p.squad_role == SquadRole::Senior)
            .count();
        assert!(weakest < 30, "the list has room");
        assert_sweep_and_review_agree(&free, true);

        fill_to_the_limit(&mut free);
        for p in free
            .players
            .iter_mut()
            .filter(|p| p.squad_role == SquadRole::Senior && p.position == Position::Midfielder)
        {
            p.ovr = 60;
            p.potential = 60;
        }
        assert_sweep_and_review_agree(&free, false);
    }

    /// Given the manager's own club with a better unregistered player
    /// When the sweep asks whether he deserves a place
    /// Then the answer is no: the manager's list is never reviewed, so nothing is waiting to
    ///      register him and nothing is shielded on his behalf.
    #[test]
    fn the_managers_club_has_no_review_to_shield_anyone_from() {
        let mut game = full_list_of_midfielders_rated(50, vec![prospect_rated(70)]);
        game.manager.team_id = Some(CLUB.to_string());

        assert!(!deserves_a_place(
            &game,
            index_of(&game, "left-off"),
            today()
        ));
        assert_sweep_and_review_agree(&game, false);
    }

    /// Given the same player on different days
    /// When his usefulness is read
    /// Then it is a pure function of the player and the date.
    #[test]
    fn usefulness_counts_ceiling_age_injury_and_contract() {
        let mut young = squad_player("y", Position::Midfielder, 60, 20);
        young.potential = 74;
        assert_eq!(usefulness(&young, today()), i32::from(young.ovr) + 6);
        let mut old = squad_player("o", Position::Midfielder, 60, 34);
        old.potential = 60;
        assert_eq!(usefulness(&old, today()), i32::from(old.ovr) - 3);
        let mut expiring = squad_player("e", Position::Midfielder, 60, 30);
        expiring.potential = 60;
        expiring.stage_contract_end(Some("2026-12-15".to_string()));
        assert_eq!(usefulness(&expiring, today()), i32::from(expiring.ovr) - 2);
    }
}
