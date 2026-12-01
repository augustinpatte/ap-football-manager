#![cfg(test)]

//! The limits on how an AI club makes room: the season's single academy reassignment, the squad it
//! must leave sound, and the rule that a sale is attempted first.
//!
//! The world is `room_making_tests::world()`: `buyer` has a full list and wants the right-back of
//! `seller`; its spare keeper is the player it could let go. Each scenario changes one fact.

use super::room_making::{
    MAX_ACADEMY_REASSIGNMENTS_PER_SEASON, reassignment_keeps_the_squad_sound,
};
use super::room_making_tests::{
    BUYER, SIGNING, SURPLUS_KEEPER, TAKER, club, club_of, pad, player_mut, role_of, senior,
    seniors_at, squad, sweep, world,
};
use crate::game::Game;
use domain::player::{PlayerMovementEntry, PlayerMovementKind, Position, SquadRole};

/// The day the transfer window of the scenarios opened: this season is everything from here on.
const WINDOW_OPENED: &str = "2026-07-04";

/// A world in which `buyer` has no one to sell to and a youngster it could register with the
/// academy, with the planned depth of three keepers left once he goes.
fn world_with_a_reassignable_youngster() -> Game {
    let mut game = world();
    game.season_context.transfer_window.season_started_on = Some(WINDOW_OPENED.to_string());
    // Nobody wants a keeper: the taker's list is full.
    pad(&mut game, TAKER, 30);
    game.players
        .retain(|player| player.id != format!("{BUYER}-bench-1"));
    game.players
        .push(senior(BUYER, "gk-4", Position::Goalkeeper, 50, 31));
    player_mut(&mut game, SURPLUS_KEEPER).date_of_birth = "2006-03-01".to_string();
    game
}

/// Records, as the market does, that `club` registered `player_id` with its academy on `date`.
fn record_reassignment(game: &mut Game, player_id: &str, club: &str, date: &str) {
    let entry = PlayerMovementEntry {
        from_team_id: Some(club.to_string()),
        to_team_id: Some(club.to_string()),
        ..PlayerMovementEntry::new(date, PlayerMovementKind::AcademyReassignment)
    };
    player_mut(game, player_id)
        .record_movement(entry)
        .expect("a reassignment carries no contract");
}

fn reloaded(game: &Game) -> Game {
    serde_json::from_str(&serde_json::to_string(game).expect("saves")).expect("loads")
}

fn reassignments_of(game: &Game, club: &str) -> usize {
    game.players
        .iter()
        .flat_map(|player| player.movement_history.iter())
        .filter(|entry| {
            entry.kind == PlayerMovementKind::AcademyReassignment
                && entry.from_team_id.as_deref() == Some(club)
        })
        .count()
}

/// Given a full club with no taker for its spare youngster
/// When the market sweeps and the club registers him with the academy to sign the right-back
/// Then the move is written in his ledger (the club on both sides, today's date), where the
///      season's limit reads it, and nothing about his contract changed.
#[test]
fn a_reassignment_is_written_to_the_players_ledger() {
    let mut game = world_with_a_reassignable_youngster();
    let wage_before = player_mut(&mut game, SURPLUS_KEEPER).wage();
    let today = game.clock.current_date.format("%Y-%m-%d").to_string();

    sweep(&mut game);

    assert_eq!(club_of(&game, SIGNING), Some(BUYER));
    let youngster = player_mut(&mut game, SURPLUS_KEEPER);
    assert_eq!(youngster.squad_role, SquadRole::Youth);
    let entry = youngster
        .movement_history
        .last()
        .cloned()
        .expect("the move is recorded");
    assert_eq!(entry.kind, PlayerMovementKind::AcademyReassignment);
    assert_eq!(entry.from_team_id.as_deref(), Some(BUYER));
    assert_eq!(entry.to_team_id.as_deref(), Some(BUYER));
    assert_eq!(entry.date, today);
    assert!(entry.contract.is_none() && entry.fee.is_none());
    assert_eq!(youngster.wage(), wage_before, "his contract is untouched");
}

/// Given a club that registered another senior with its academy earlier this season
/// When it is full again, finds a signing and has no taker for its spare youngster
/// Then it does not register a second one: the right-back is not signed and the youngster stays.
#[test]
fn a_club_that_has_used_its_reassignment_this_season_makes_no_second_one() {
    let mut game = world_with_a_reassignable_youngster();
    record_reassignment(&mut game, "buyer-bench-2", BUYER, "2026-07-20");

    sweep(&mut game);

    assert_eq!(role_of(&game, SURPLUS_KEEPER), SquadRole::Senior);
    assert_eq!(club_of(&game, SIGNING), Some("seller"));
    assert_eq!(reassignments_of(&game, BUYER), 1, "no second move");
}

/// Given the allowance is one a season
/// When the limit is read
/// Then it is one (the constant the brief fixed).
#[test]
fn the_seasons_allowance_is_one_reassignment() {
    assert_eq!(MAX_ACADEMY_REASSIGNMENTS_PER_SEASON, 1);
}

/// Given a club whose earlier reassignment was in the previous season (before this window opened)
/// When it is full again and has no taker for its spare youngster
/// Then it registers him and signs: only this season's counts.
#[test]
fn a_reassignment_from_a_previous_season_does_not_count() {
    let mut game = world_with_a_reassignable_youngster();
    record_reassignment(&mut game, "buyer-bench-2", BUYER, "2026-07-03");

    sweep(&mut game);

    assert_eq!(role_of(&game, SURPLUS_KEEPER), SquadRole::Youth);
    assert_eq!(club_of(&game, SIGNING), Some(BUYER));
    assert_eq!(reassignments_of(&game, BUYER), 2);
}

/// Given a club that registered a senior on the very day this season's window opened
/// When it needs room again with no taker
/// Then that reassignment counts (the season starts on the opening day, inclusive).
#[test]
fn a_reassignment_on_the_day_the_window_opened_counts_this_season() {
    let mut game = world_with_a_reassignable_youngster();
    record_reassignment(&mut game, "buyer-bench-2", BUYER, WINDOW_OPENED);

    sweep(&mut game);

    assert_eq!(role_of(&game, SURPLUS_KEEPER), SquadRole::Senior);
    assert_eq!(club_of(&game, SIGNING), Some("seller"));
}

/// A league whose opening round was published for 10 August, with every match of that round moved
/// to `moved_to` (an international window took it, say) and recorded as postponed from the 10th.
fn league_whose_opening_round_was_postponed_to(moved_to: &str) -> domain::league::League {
    use domain::league::{Fixture, FixtureCompetition, League, Postponement, RescheduleReason};
    let fixture = |id: &str, home: &str, away: &str| Fixture {
        id: id.to_string(),
        competition_id: "league".to_string(),
        matchday: 1,
        date: moved_to.to_string(),
        home_team_id: home.to_string(),
        away_team_id: away.to_string(),
        competition: FixtureCompetition::League,
        postponement: (moved_to != "2026-08-10").then(|| Postponement {
            original_date: "2026-08-10".to_string(),
            reason: RescheduleReason::InternationalWindow,
        }),
        ..Default::default()
    };
    League {
        id: "league".to_string(),
        season: 2026,
        fixtures: vec![fixture("a", BUYER, "seller"), fixture("b", TAKER, "user")],
        ..Default::default()
    }
}

/// Given a club that registered its season's reassignment in July, before its league's opening round
///       (published for 10 August) was postponed to 30 August
/// When the season's context is derived again and the club is full with no taker for its youngster
/// Then it is still a spent allowance: the season began on the published day, so a calendar change
///      cannot hand the club a second reassignment in the same season.
#[test]
fn a_postponed_opening_round_does_not_give_a_club_its_allowance_back() {
    let mut game = world_with_a_reassignable_youngster();
    game.league = Some(league_whose_opening_round_was_postponed_to("2026-08-30"));
    crate::season_context::refresh_game_context(&mut game);
    assert_eq!(
        game.season_context.transfer_window.opens_on.as_deref(),
        Some("2026-06-29"),
        "the window opens forty-two days before the published opening, not the postponed one"
    );
    record_reassignment(&mut game, "buyer-bench-2", BUYER, "2026-07-20");

    sweep(&mut game);

    assert_eq!(role_of(&game, SURPLUS_KEEPER), SquadRole::Senior);
    assert_eq!(club_of(&game, SIGNING), Some("seller"));
    assert_eq!(reassignments_of(&game, BUYER), 1, "no second move");
}

/// Given a postponed opening round and a save written after it
/// When the save is loaded and the season's context is derived from it
/// Then the window opens on the same day as before the save: the original dates are saved with the
///      matches, so a reload does not turn a postponement into a new season.
#[test]
fn a_reload_after_a_postponement_keeps_the_seasons_boundary() {
    let mut game = world_with_a_reassignable_youngster();
    game.league = Some(league_whose_opening_round_was_postponed_to("2026-08-30"));
    crate::season_context::refresh_game_context(&mut game);
    let before = game.season_context.transfer_window.clone();

    let mut game = reloaded(&game);
    crate::season_context::refresh_game_context(&mut game);

    assert_eq!(game.season_context.transfer_window, before);
    assert_eq!(before.opens_on.as_deref(), Some("2026-06-29"));
}

/// Given the same club and the same July reassignment but a calendar that never moved
/// When the window's dates are derived and the club needs room again
/// Then the allowance is spent just the same: the postponed and the unmoved season agree.
#[test]
fn an_unmoved_opening_round_leaves_the_same_allowance_spent() {
    let mut game = world_with_a_reassignable_youngster();
    game.league = Some(league_whose_opening_round_was_postponed_to("2026-08-10"));
    crate::season_context::refresh_game_context(&mut game);
    assert_eq!(
        game.season_context.transfer_window.opens_on.as_deref(),
        Some("2026-06-29")
    );
    record_reassignment(&mut game, "buyer-bench-2", BUYER, "2026-07-20");

    sweep(&mut game);

    assert_eq!(reassignments_of(&game, BUYER), 1);
}

/// Given a club that registered its season's reassignment in the summer window
/// When the winter window opens in January and the full club again needs room with no taker
/// Then the allowance is still spent: a season has one summer and one winter window and one
///      allowance, and the window that opens in January must not read as a new season.
#[test]
fn the_winter_window_does_not_give_a_club_its_allowance_back() {
    let mut game = world_with_a_reassignable_youngster();
    game.league = Some(league_whose_opening_round_was_postponed_to("2026-08-10"));
    crate::season_context::refresh_game_context(&mut game);
    record_reassignment(&mut game, "buyer-bench-2", BUYER, "2026-07-20");
    game.clock = crate::clock::GameClock::new(
        chrono::TimeZone::with_ymd_and_hms(&chrono::Utc, 2027, 1, 12, 12, 0, 0).unwrap(),
    );
    crate::season_context::refresh_game_context(&mut game);
    let window = &game.season_context.transfer_window;
    assert_eq!(
        window.kind,
        Some(domain::season::TransferWindowKind::Winter)
    );
    assert_eq!(window.opens_on.as_deref(), Some("2027-01-01"));
    assert_eq!(
        window.season_started_on.as_deref(),
        Some("2026-06-29"),
        "the season began in the summer, not when the winter window opened"
    );

    sweep(&mut game);

    assert_eq!(role_of(&game, SURPLUS_KEEPER), SquadRole::Senior);
    assert_eq!(club_of(&game, SIGNING), Some("seller"));
    assert_eq!(
        reassignments_of(&game, BUYER),
        1,
        "no second move in January"
    );
}

/// Given the allowance spent in one season and the next season's league opening a year later
/// When the context is derived for the new season
/// Then the window opens a year on and last season's reassignment no longer counts: the allowance
///      resets at the genuine season boundary and nowhere else.
#[test]
fn the_allowance_resets_at_the_next_seasons_boundary() {
    let mut game = world_with_a_reassignable_youngster();
    game.league = Some(league_whose_opening_round_was_postponed_to("2026-08-30"));
    crate::season_context::refresh_game_context(&mut game);
    record_reassignment(&mut game, "buyer-bench-2", BUYER, "2026-07-20");
    let mut next = league_whose_opening_round_was_postponed_to("2027-08-10");
    for fixture in &mut next.fixtures {
        fixture.postponement = None;
        fixture.date = "2027-08-10".to_string();
    }
    next.season = 2027;
    game.league = Some(next);
    game.clock = crate::clock::GameClock::new(
        chrono::TimeZone::with_ymd_and_hms(&chrono::Utc, 2027, 7, 25, 12, 0, 0).unwrap(),
    );
    crate::season_context::refresh_game_context(&mut game);
    assert_eq!(
        game.season_context.transfer_window.opens_on.as_deref(),
        Some("2027-06-29")
    );
    let since = game
        .season_context
        .transfer_window
        .season_started_on
        .clone();
    let counted = game
        .players
        .iter()
        .flat_map(|p| p.movement_history.iter())
        .filter(|e| {
            e.kind == PlayerMovementKind::AcademyReassignment
                && since
                    .as_deref()
                    .is_none_or(|start| e.date.as_str() >= start)
        })
        .count();
    assert_eq!(
        counted, 0,
        "last season's reassignment is not this season's"
    );
}

/// Given another club's reassignment earlier this season
/// When this club needs room and has no taker for its youngster
/// Then its own allowance is untouched: the limit is per club.
#[test]
fn another_clubs_reassignment_does_not_use_up_this_clubs_allowance() {
    let mut game = world_with_a_reassignable_youngster();
    record_reassignment(&mut game, "taker-bench-1", TAKER, "2026-07-20");

    sweep(&mut game);

    assert_eq!(role_of(&game, SURPLUS_KEEPER), SquadRole::Youth);
    assert_eq!(club_of(&game, SIGNING), Some(BUYER));
}

/// Given a club that registered its season's reassignment, saved and reloaded
/// When the reloaded game's market sweeps a week later with the club full again and another
///      spare youngster
/// Then it does not make a second one: the limit is read from what was saved, so it survives the
///      reload, the next day's sweep and the next window sweep alike.
#[test]
fn the_limit_survives_a_save_and_reload() {
    let mut game = world_with_a_reassignable_youngster();
    sweep(&mut game);
    assert_eq!(role_of(&game, SURPLUS_KEEPER), SquadRole::Youth);
    assert_eq!(club_of(&game, SIGNING), Some(BUYER));

    // A week on: the right-back is back on the market, the club is full again and has a second
    // spare youngster.
    let mut game = reloaded(&game);
    let signing = player_mut(&mut game, SIGNING);
    signing.team_id = Some("seller".to_string());
    signing.transfer_listed = true;
    let mut second = senior(BUYER, "gk-5", Position::Goalkeeper, 49, 20);
    second.date_of_birth = "2006-05-01".to_string();
    let second_id = second.id.clone();
    game.players.push(second);
    game.players
        .push(senior(BUYER, "gk-6", Position::Goalkeeper, 48, 30));
    game.players.retain(|player| {
        player.id != format!("{BUYER}-bench-2") && player.id != format!("{BUYER}-bench-3")
    });
    game.players
        .retain(|player| !(player.id == SIGNING && player.team_id.as_deref() == Some(BUYER)));
    pad(&mut game, BUYER, 30);
    game.clock = crate::clock::GameClock::new(game.clock.current_date + chrono::Duration::days(7));
    let mut game = reloaded(&game);

    sweep(&mut game);

    assert_eq!(
        reassignments_of(&game, BUYER),
        1,
        "the club registered one this season and the reload did not reset it"
    );
    assert_eq!(role_of(&game, &second_id), SquadRole::Senior);
}

/// Given a surplus keeper another club wants, and a youngster the academy could take
/// When the full club needs room
/// Then a keeper is sold, and nobody is registered with the academy: a reassignment is the last resort and no
///      allowance is spent.
#[test]
fn a_reassignment_is_not_made_while_a_sale_is_possible() {
    let mut game = world();
    game.season_context.transfer_window.season_started_on = Some(WINDOW_OPENED.to_string());
    // A fourth keeper, so the planned depth would let the club register him with the academy: only
    // the order (sale first) keeps him out of it.
    game.players
        .retain(|player| player.id != format!("{BUYER}-bench-1"));
    game.players
        .push(senior(BUYER, "gk-4", Position::Goalkeeper, 50, 31));
    player_mut(&mut game, SURPLUS_KEEPER).date_of_birth = "2006-03-01".to_string();

    sweep(&mut game);

    assert_eq!(club_of(&game, SIGNING), Some(BUYER));
    assert_eq!(
        role_of(&game, SURPLUS_KEEPER),
        SquadRole::Senior,
        "the youngster the academy could take was not the one who made room"
    );
    assert_eq!(reassignments_of(&game, BUYER), 0);
    let sold = game
        .players
        .iter()
        .filter(|player| {
            player.team_id.as_deref() == Some(TAKER)
                && player
                    .movement_history
                    .last()
                    .is_some_and(|entry| entry.kind == PlayerMovementKind::PermanentTransfer)
        })
        .count();
    assert_eq!(sold, 1, "a keeper was sold to the club that needed one");
}

/// Given a club whose squad would be thinner than it plans for without the youngster (three
///       keepers are planned, it has three)
/// When it needs room and nobody wants him
/// Then he is not registered with the academy and the right-back is not signed.
#[test]
fn a_reassignment_never_takes_a_group_below_the_depth_the_club_plans_for() {
    let mut game = world();
    game.season_context.transfer_window.season_started_on = Some(WINDOW_OPENED.to_string());
    pad(&mut game, TAKER, 30);
    player_mut(&mut game, SURPLUS_KEEPER).date_of_birth = "2006-03-01".to_string();

    sweep(&mut game);

    assert_eq!(role_of(&game, SURPLUS_KEEPER), SquadRole::Senior);
    assert_eq!(club_of(&game, SIGNING), Some("seller"));
    assert_eq!(reassignments_of(&game, BUYER), 0);
}

fn club_squad(game: &Game, club: &str) -> Vec<usize> {
    game.players
        .iter()
        .enumerate()
        .filter(|(_, player)| player.team_id.as_deref() == Some(club))
        .map(|(index, _)| index)
        .collect()
}

fn index_of(game: &Game, player_id: &str) -> usize {
    game.players
        .iter()
        .position(|player| player.id == player_id)
        .expect("player exists")
}

/// Given a club whose midfield is deep enough that no group's depth is in question
/// When the weakest midfielder of its eighteen best seniors, then the best midfielder outside
///      them, is considered
/// Then the first is essential to the side and the second is not.
#[test]
fn a_player_among_the_clubs_best_eighteen_is_essential() {
    let game = world();
    let squad = club_squad(&game, BUYER);
    let mut ranked: Vec<usize> = squad
        .iter()
        .copied()
        .filter(|&i| game.players[i].squad_role == SquadRole::Senior)
        .collect();
    ranked.sort_by(|&a, &b| {
        game.players[b]
            .ovr
            .cmp(&game.players[a].ovr)
            .then_with(|| game.players[a].id.cmp(&game.players[b].id))
    });
    let is_midfielder =
        |&i: &usize| game.players[i].position.to_group_position() == Position::Midfielder;
    let inside = *ranked[..18]
        .iter()
        .rfind(|i| is_midfielder(i))
        .expect("a midfielder among the best eighteen");
    let outside = *ranked[18..]
        .iter()
        .find(|i| is_midfielder(i))
        .expect("a midfielder outside the best eighteen");

    assert!(
        !reassignment_keeps_the_squad_sound(&game, BUYER, &squad, inside),
        "one of the eighteen best is not spare"
    );
    assert!(
        reassignment_keeps_the_squad_sound(&game, BUYER, &squad, outside),
        "a deep group's nineteenth-best senior is"
    );
}

/// Given a club with exactly the three keepers it plans for
/// When its weakest keeper, who is outside its best eighteen, is considered
/// Then he is essential to the club's depth; with a fourth keeper he is not.
#[test]
fn a_player_the_groups_planned_depth_needs_is_essential() {
    let mut game = world();
    let squad = club_squad(&game, BUYER);
    let spare = index_of(&game, SURPLUS_KEEPER);
    assert!(
        !reassignment_keeps_the_squad_sound(&game, BUYER, &squad, spare),
        "three keepers are planned and the club has three"
    );

    game.players
        .push(senior(BUYER, "gk-4", Position::Goalkeeper, 50, 31));
    let squad = club_squad(&game, BUYER);
    assert!(reassignment_keeps_the_squad_sound(
        &game, BUYER, &squad, spare
    ));
}

// --- The day's cap on completed deals ----------------------------------------------------------

const LEFT_BACK: &str = "seller-lb-80";

/// `world()` with a second shopper that is served before `buyer` today: `rival` has a place on its
/// list and a hole at left-back, and the 80-rated left-back on `seller`'s list is the one signing it
/// wants. The day allows two completed deals; the rival's takes one, so a swap by a sale (which
/// spends two) no longer fits under the cap.
fn world_in_which_a_rival_buys_first() -> Game {
    let mut game = world();
    game.season_context.transfer_window.season_started_on = Some(WINDOW_OPENED.to_string());
    let day = u64::try_from(chrono::Datelike::num_days_from_ce(
        &game.clock.current_date.date_naive(),
    ))
    .expect("a date after year one");
    let rival = (0..)
        .map(|n| format!("rival-{n}"))
        .find(|id| {
            crate::stable_hash::stable_hash(id.as_bytes(), day)
                < crate::stable_hash::stable_hash(BUYER.as_bytes(), day)
        })
        .expect("a club id that sorts first");
    game.teams.push(club(&rival, 700, 30_000_000));
    let mut players = squad(&rival, 80, &[], 22);
    players.retain(|player| player.position != Position::LeftBack);
    players.push(senior(&rival, "lb-1", Position::LeftBack, 50, 27));
    players.push(senior(&rival, "lb-2", Position::LeftBack, 45, 27));
    game.players.extend(players);
    let mut left_back = senior("seller", "lb-80", Position::LeftBack, 80, 26);
    left_back.transfer_listed = true;
    left_back.market_value = 900_000;
    left_back.morale = 60;
    game.players.push(left_back);
    for league in &mut game.competitions {
        if league.id == "active-league" {
            league
                .standings
                .push(domain::league::StandingEntry::new(rival.clone()));
        }
    }
    game
}

fn permanent_transfers_today(game: &Game) -> usize {
    let today = game.clock.current_date.format("%Y-%m-%d").to_string();
    game.players
        .iter()
        .flat_map(|player| player.movement_history.iter())
        .filter(|entry| entry.kind == PlayerMovementKind::PermanentTransfer && entry.date == today)
        .count()
}

/// Given a day on which another club's signing has already used one of the two completed deals the
///       market may make, and a full club whose swap by a sale would spend two more
/// When the market sweeps
/// Then the swap is not made at all (not the sale, not a signing it has no room for): the day's
///      cap is not a way round for a club making room.
#[test]
fn a_swap_by_a_sale_does_not_go_over_the_days_cap_on_completed_deals() {
    let mut game = world_in_which_a_rival_buys_first();

    sweep(&mut game);

    assert_eq!(
        club_of(&game, LEFT_BACK).map(|club| club.starts_with("rival-")),
        Some(true),
        "the rival was served first, as the scenario needs"
    );
    assert_eq!(
        club_of(&game, SURPLUS_KEEPER),
        Some(BUYER),
        "the keeper was not sold: the swap would not fit"
    );
    assert_eq!(club_of(&game, SIGNING), Some("seller"));
    assert_eq!(
        permanent_transfers_today(&game),
        1,
        "one completed deal today, not three"
    );
}

/// Given the same day, and a spare youngster the club could register with the academy
/// When the cap keeps the club from selling him
/// Then he is not registered with the academy either: a reassignment is for a club that tried to
///      sell, and this one waits for a day with room.
#[test]
fn a_club_the_cap_kept_from_selling_does_not_reassign_instead() {
    let mut game = world_in_which_a_rival_buys_first();
    player_mut(&mut game, SURPLUS_KEEPER).date_of_birth = "2006-03-01".to_string();
    game.players
        .retain(|player| player.id != format!("{BUYER}-bench-1"));
    game.players
        .push(senior(BUYER, "gk-4", Position::Goalkeeper, 50, 31));

    sweep(&mut game);

    assert_eq!(
        club_of(&game, LEFT_BACK).map(|club| club.starts_with("rival-")),
        Some(true)
    );
    assert_eq!(role_of(&game, SURPLUS_KEEPER), SquadRole::Senior);
    assert_eq!(reassignments_of(&game, BUYER), 0);
    assert_eq!(club_of(&game, SIGNING), Some("seller"));
}

// --- A signing that is not worth a place ------------------------------------------------------

const STRIKER_SIGNING: &str = "seller-st-new";

/// A full club (30) with one striker, 75, which is under the floor of two up front: it will take any
/// body there, whatever he adds, which is the waiver a club short of players gets. The listed
/// striker of `signing_ovr` on `seller`'s list is such a body; a youngster on the bench is what the
/// club could register with the academy to make the place.
fn one_striker_world(signing_ovr: u8) -> Game {
    let mut game = world();
    game.season_context.transfer_window.season_started_on = Some(WINDOW_OPENED.to_string());
    game.players.retain(|player| {
        player.id != SIGNING
            && !(player.team_id.as_deref() == Some(BUYER)
                && player.position == Position::Striker
                && player.ovr < 75)
    });
    pad(&mut game, BUYER, 30);
    let mut striker = senior("seller", "st-new", Position::Striker, signing_ovr, 30);
    striker.transfer_listed = true;
    striker.market_value = 300_000;
    striker.morale = 60;
    game.players.push(striker);
    pad(&mut game, TAKER, 30);
    player_mut(&mut game, &format!("{BUYER}-pad-1")).date_of_birth = "2006-03-01".to_string();
    game
}

/// Given a full club under the floor up front, which would take any striker as a body, and a
///       striker so weak that he adds nothing to its side
/// When the market sweeps
/// Then the club gives up no place for him: nobody is registered with the academy and he is not
///      signed (a place is only worth a signing that is worth its fee on the club's own scale).
#[test]
fn a_club_gives_up_no_place_for_a_signing_that_adds_nothing() {
    let mut game = one_striker_world(50);

    sweep(&mut game);

    assert_eq!(club_of(&game, STRIKER_SIGNING), Some("seller"));
    assert_eq!(reassignments_of(&game, BUYER), 0);
    assert_eq!(
        role_of(&game, &format!("{BUYER}-pad-1")),
        SquadRole::Senior,
        "nobody was given up for him"
    );
}

/// Given the same club and a striker who does improve its side
/// When the market sweeps
/// Then the swap is made, so the refusal above is the signing's value and not the fixture.
#[test]
fn the_same_club_makes_room_for_a_striker_who_improves_its_side() {
    let mut game = one_striker_world(60);

    sweep(&mut game);

    assert_eq!(club_of(&game, STRIKER_SIGNING), Some(BUYER));
    assert_eq!(reassignments_of(&game, BUYER), 1);
}

// --- A sale must not strand its signing --------------------------------------------------------
//
// Reachability of "a departure completes, then the signing it was for fails" (MARKET7.1): the
// signing is rehearsed before the sale, and the sale can change the executor's verdict on it only
// through the buyer's wage bill, the buyer's cash, the seller's squad floor and the buyer's place.
// The first two can only improve (a departure takes a wage off and brings a fee in); the third only
// if the taker is the signing's owner, who then has one more player; the fourth is the point.
// The one non-monotone rule is the board's wage policy, which changes regime at the wage budget
// (below it a contract may take the bill to 110 % of it; above it, only to the bill plus a grace),
// so a sale that took a club from over its budget to under it could in principle turn a verdict
// round. It cannot be reached from the market, because an AI club's own books admit a signing only
// while the bill stays within 100 % of the budget (`SigningBooks::can_carry`): a club over its
// budget never chooses a signing, so never sells for one. The tests pin each leg of that argument.

/// `world()` with `buyer`'s wage bill and budget set so that the right-back it wants fits the budget
/// with `headroom` to spare (negative: it does not fit).
fn world_with_headroom(headroom: i64) -> Game {
    let mut game = world();
    // What the signing will be paid, read from a world in which the swap is made.
    let mut reference = world();
    sweep(&mut reference);
    let new_wage = i64::from(player_mut(&mut reference, SIGNING).wage());
    let bill = crate::finances::calc_wages(&game, BUYER);
    game.teams
        .iter_mut()
        .find(|team| team.id == BUYER)
        .expect("buyer")
        .wage_budget = bill + new_wage + headroom;
    game
}

/// Given a full club whose wage budget has exactly room for the signing's wage once the surplus
///       keeper is still on the books (bill plus the new wage equals the budget)
/// When the market sweeps
/// Then the swap completes: the sale does not strand the signing, which the sale only makes easier.
#[test]
fn a_signing_that_fits_the_wage_budget_to_the_penny_follows_its_sale() {
    let mut game = world_with_headroom(0);

    sweep(&mut game);

    assert_eq!(club_of(&game, SURPLUS_KEEPER), Some(TAKER));
    assert_eq!(club_of(&game, SIGNING), Some(BUYER));
}

/// Given a full club that is over its wage budget by one unit once the signing is added, and whose
///       sale of the surplus keeper would bring the bill back under it
/// When the market sweeps
/// Then the club does not sell the keeper: it never chooses a signing it cannot carry, so no
///      departure is made for a signing the board's rule could then refuse.
#[test]
fn a_club_over_its_wage_budget_sells_nobody_for_a_signing() {
    let mut game = world_with_headroom(-1);

    sweep(&mut game);

    assert_eq!(club_of(&game, SURPLUS_KEEPER), Some(BUYER));
    assert_eq!(club_of(&game, SIGNING), Some("seller"));
    assert_eq!(
        seniors_at(&game, BUYER),
        30,
        "nothing left the list and nothing joined it"
    );
}

/// Given the signing's own club is the one that takes the surplus keeper (the club sells to the club
///       it buys from)
/// When the market sweeps
/// Then both halves complete: the taker has one more player after the sale, so it cannot be left
///      short by the signing leaving it.
#[test]
fn the_club_that_takes_the_keeper_may_be_the_club_the_signing_comes_from() {
    let mut game = world();
    // The right-back is the taker's: it needs a keeper and lists a right-back.
    let signing = player_mut(&mut game, SIGNING);
    signing.team_id = Some(TAKER.to_string());
    signing.transfer_listed = true;

    sweep(&mut game);

    assert_eq!(club_of(&game, SURPLUS_KEEPER), Some(TAKER));
    assert_eq!(club_of(&game, SIGNING), Some(BUYER));
}
