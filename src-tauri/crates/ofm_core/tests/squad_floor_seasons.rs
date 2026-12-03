//! A club never runs out of players — proven over seasons, not asserted.
//!
//! These play whole seasons of seeded generated worlds through the real day
//! (`turn::process_day`) and the real season rollover
//! (`end_of_season::advance_to_next_season`) — aging, retirements, every club's youth
//! intake, every AI club rebuilding, the annual wage-budget review, the new season's
//! fixtures and transfer envelopes — and check that ordinary squad management keeps
//! every AI club at the squad floor with no emergency top-up left unfilled, and that
//! the world's population holds steady rather than draining.
//!
//! **The lifecycle matters.** These tests used to advance 365 days and call only the
//! squad turnover, on a hand-built game whose one legacy league is played in its first
//! year and never renewed. From the second year on no club had a match, so none had
//! matchday or prize income: every AI club ran a loss of about a hundred million
//! between them, all sixteen were insolvent by the second season, and the strict AI
//! finance law (a club in debt does not renew, sign or take an academy intake beyond
//! its floor) then — correctly — let the forwards run out. They passed before that law
//! applied to unscoped worlds only because the legacy grace let a bankrupt club keep
//! hiring. The sustainability tests now start the career as the app does
//! (`career::begin_career`) and roll seasons over as the app does; the old lifecycle
//! survives, named for what it is, as the income-starved stress scenario at the end.
//!
//! The world is generated from the seed, and the save is given the same seed, so
//! the draws that go through `Game::rng_for` (the youth intake among them) differ
//! from one seed to the next. A run is still not repeatable: generation mints
//! club and player ids with `Uuid::new_v4`, and `rng_for` streams are keyed on
//! them, and parts of the day still draw from ambient randomness. So the proof is
//! a property: it must hold on every seed, on every run of it.

use chrono::{Months, TimeZone, Utc};
use domain::contract_ledger::{ContractRecord, ContractSource, MovementLedger};
use domain::manager::Manager;
use domain::player::{Player, PlayerMovementEntry, PlayerMovementKind, Position, SquadRole};
use domain::stats::StatsState;
use ofm_core::career::{CareerScope, begin_career};
use ofm_core::clock::GameClock;
use ofm_core::game::Game;
use ofm_core::generator::{
    DefinitionSources, WorldGenConfig, generate_world_data_seeded_with,
    repair_opening_youth_academies,
};
use ofm_core::squad_floor::{Shortage, SquadFloorTopUp, squad_shortfall};
use ofm_core::turn;
use std::collections::HashSet;

const SEEDS: [u64; 3] = [7, 19, 42];
/// Seasons the proof plays: long enough for the academies the generator
/// seeded to have graduated, and the free-agent pool it opened with to have
/// turned over, so that what is left is the intake's doing. Without an intake
/// the world drained by the ninth season.
const SEASONS: u32 = 12;

/// A seeded compact world built by hand, the player managing its first club, starting at the
/// season's opening, its clubs playing one legacy league that is never renewed. It is the
/// world the supply tests read, and the income-starved stress scenario plays it as it is;
/// it is not a career (see [`career_world`]).
fn seeded_world(seed: u64) -> Game {
    let world = generate_world_data_seeded_with(
        seed,
        &WorldGenConfig::compact(),
        &DefinitionSources::embedded_only(),
    );
    let start = Utc.with_ymd_and_hms(2026, 7, 1, 0, 0, 0).unwrap();
    let mut manager = Manager::new(
        "floor-mgr".to_string(),
        "Floor".to_string(),
        "Manager".to_string(),
        "1980-01-01".to_string(),
        "England".to_string(),
    );
    manager.hire(world.teams[0].id.clone());
    let team_ids: Vec<String> = world.teams.iter().map(|team| team.id.clone()).collect();
    let mut game = Game::new(
        GameClock::new(start),
        manager,
        world.teams,
        world.players,
        world.staff,
        vec![],
    );
    // The save's seed as well as the world's: without it every world would share
    // seed 0, and every draw through `Game::rng_for` the one stream.
    game.seed = seed;
    game.available_staff_market_last_activity_date = Some(start.format("%Y-%m-%d").to_string());
    repair_opening_youth_academies(&mut game);
    game.league = Some(ofm_core::schedule::generate_league(
        "Floor League",
        2026,
        &team_ids,
        start,
    ));
    ofm_core::season_context::refresh_game_context(&mut game);
    game
}

/// The same seeded compact world, opened the way the app opens a career: the player takes
/// its first club through [`begin_career`], which builds the pyramid, the national teams and
/// the calendar, resolves the simulation scope and dates every contract. Every AI club then
/// has fixtures, and so income, in every season.
fn career_world(seed: u64) -> Game {
    let world = generate_world_data_seeded_with(
        seed,
        &WorldGenConfig::compact(),
        &DefinitionSources::embedded_only(),
    );
    let start = Utc.with_ymd_and_hms(2026, 7, 1, 0, 0, 0).unwrap();
    let manager = Manager::new(
        "floor-mgr".to_string(),
        "Floor".to_string(),
        "Manager".to_string(),
        "1980-01-01".to_string(),
        "England".to_string(),
    );
    let first_club = world.teams[0].id.clone();
    let mut game = Game::new(
        GameClock::new(start),
        manager,
        world.teams,
        world.players,
        world.staff,
        vec![],
    );
    game.seed = seed;
    game.available_staff_market_last_activity_date = Some(start.format("%Y-%m-%d").to_string());
    repair_opening_youth_academies(&mut game);
    begin_career(
        &mut game,
        &first_club,
        CareerScope::default(),
        StatsState::default(),
    )
    .expect("the career opens");
    game
}

/// The player's seat is not what these tests are about: a manager sacked mid-run would
/// leave no club for the AI set to exclude. The season harness holds the same guard.
fn keep_the_manager_employed(game: &mut Game) {
    game.manager.satisfaction = game.manager.satisfaction.max(60);
    game.manager.warning_stage = 0;
}

/// Players the game made up to fill thin national squads belong to no club's market
/// (`Player::is_national_pool_filler`); they are not part of the population a club can
/// draw on, so no census counts them.
fn is_in_the_club_world(player: &Player) -> bool {
    !player.retired && !player.is_national_pool_filler()
}

fn ai_clubs(game: &Game) -> Vec<String> {
    game.teams
        .iter()
        .map(|team| team.id.clone())
        .filter(|id| Some(id) != game.manager.team_id.as_ref())
        .collect()
}

/// Whether the season-end intake on `date` created this player: his first recorded movement is
/// the free-agent signing the intake writes, with its contract starting that day.
///
/// The current contract is not the marker. A transfer writes a new contract from the day the move
/// happens (`transfers::execution`), and a renewal does the same, so a recruit sold or renewed in
/// the weeks after the intake no longer starts his current contract on the intake date. His first
/// ledger entry still does, and only the intake creates a player that way.
fn created_by_the_intake_on(player: &Player, date: &str) -> bool {
    player.movement_history.first().is_some_and(|entry| {
        entry.kind == PlayerMovementKind::FreeAgentSigning
            && entry.date == date
            && entry.contract.as_ref().is_some_and(|contract| {
                contract.source == ContractSource::FreeAgent
                    && contract.start.as_deref() == Some(date)
            })
    })
}

/// The world's population at one season's end.
#[derive(Debug)]
struct Census {
    /// Players of the club world who have not retired, wherever they are.
    active: usize,
    /// Of those, the ones a club could sign today.
    free_agents: usize,
    /// Senior players at each AI club.
    ai_seniors: Vec<usize>,
    /// AI clubs that took no youngster into their academy at this season's end,
    /// and whether each was in debt at the time.
    ai_without_recruits: Vec<(String, bool)>,
}

/// The census at a season's end, `before` being the players there before its
/// turnover ran on `season_end`.
fn census(game: &Game, before: &HashSet<String>, season_end: &str) -> Census {
    let active: Vec<_> = game
        .players
        .iter()
        .filter(|p| is_in_the_club_world(p))
        .collect();
    let took_someone = |club: &str| {
        game.players.iter().any(|p| {
            !before.contains(&p.id)
                && p.squad_role == SquadRole::Youth
                && p.contract_club_id() == Some(club)
                && p.contract_start() == Some(season_end)
        })
    };
    Census {
        ai_without_recruits: ai_clubs(game)
            .into_iter()
            .filter(|club| !took_someone(club))
            .map(|club| {
                let in_debt = game
                    .teams
                    .iter()
                    .any(|team| team.id == club && team.finance < 0);
                (club, in_debt)
            })
            .collect(),
        active: active.len(),
        free_agents: active.iter().filter(|p| p.is_on_free_market()).count(),
        ai_seniors: ai_clubs(game)
            .iter()
            .map(|club| {
                active
                    .iter()
                    .filter(|p| p.team_id.as_deref() == Some(club.as_str()))
                    .filter(|p| p.squad_role == SquadRole::Senior)
                    .count()
            })
            .collect(),
    }
}

/// How a season is played and closed.
#[derive(Clone, Copy)]
enum Lifecycle {
    /// What the app does: days until the player's competitions are complete, then the full
    /// rollover (`advance_to_next_season`).
    Career,
    /// What these tests used to do, kept for the stress scenario: 365 days, then only the
    /// squad turnover, on a world that never gets a second season of fixtures.
    IncomeStarved,
}

/// Play one season under `lifecycle` and return the day the season's turnover ran on.
fn play_one_season(game: &mut Game, lifecycle: Lifecycle, year: u32) -> chrono::NaiveDate {
    match lifecycle {
        Lifecycle::Career => {
            let mut days = 0;
            while !ofm_core::end_of_season::is_season_complete(game) {
                keep_the_manager_employed(game);
                turn::process_day(game);
                days += 1;
                assert!(days <= 800, "season {year} never completed");
            }
            let today = game.clock.current_date.date_naive();
            keep_the_manager_employed(game);
            ofm_core::end_of_season::advance_to_next_season(game).expect("the rollover");
            today
        }
        Lifecycle::IncomeStarved => {
            for _ in 0..365 {
                turn::process_day(game);
            }
            let today = game.clock.current_date.date_naive();
            ofm_core::end_of_season::apply_season_end_squad_turnover(game, today, 2026 + year);
            today
        }
    }
}

/// Play `years` seasons as a career — every day, then the season's rollover — and fail
/// on the first AI club found below the floor at a season's end. Returns the census at
/// each season's end.
fn play_seasons(game: &mut Game, years: u32, label: &str) -> Vec<Census> {
    play_seasons_watching(game, years, label, |_, _| {})
}

/// [`play_seasons`], handing each season's census to `after_each` as that season
/// ends, with the one before it — so a check fails on the season it is about,
/// before a later season's floor check can fail first.
fn play_seasons_watching(
    game: &mut Game,
    years: u32,
    label: &str,
    after_each: impl FnMut(&Census, Option<&Census>),
) -> Vec<Census> {
    play_lifecycle_watching(game, Lifecycle::Career, years, label, after_each)
}

fn play_lifecycle_watching(
    game: &mut Game,
    lifecycle: Lifecycle,
    years: u32,
    label: &str,
    mut after_each: impl FnMut(&Census, Option<&Census>),
) -> Vec<Census> {
    play_lifecycle_sabotaged(game, lifecycle, years, label, |_, _| {}, &mut after_each)
}

/// [`play_lifecycle_watching`], letting `sabotage` change the world once a season's turnover
/// has run — given the players who were there before it — and before the floor is checked.
/// Only the negative control uses it.
fn play_lifecycle_sabotaged(
    game: &mut Game,
    lifecycle: Lifecycle,
    years: u32,
    label: &str,
    mut sabotage: impl FnMut(&mut Game, &HashSet<String>),
    mut after_each: impl FnMut(&Census, Option<&Census>),
) -> Vec<Census> {
    let mut censuses: Vec<Census> = Vec::new();
    for year in 0..years {
        let before: HashSet<String> = game.players.iter().map(|p| p.id.clone()).collect();
        let today = play_one_season(game, lifecycle, year);
        sabotage(game, &before);
        for club in ai_clubs(game) {
            assert!(
                squad_shortfall(game, &club).is_empty(),
                "{label}: {club} below the floor after season {year}: {:?}",
                squad_shortfall(game, &club)
            );
        }
        let this_season = census(game, &before, &today.format("%Y-%m-%d").to_string());
        after_each(&this_season, censuses.last());
        censuses.push(this_season);
    }
    censuses
}

fn ai_emergencies(game: &Game) -> Vec<&ofm_core::squad_floor::SquadFloorTopUp> {
    let ai = ai_clubs(game);
    game.squad_floor_top_ups
        .iter()
        .filter(|top_up| ai.contains(&top_up.team_id))
        .collect()
}

/// What the emergency top-ups of one run amount to. The requirement is that no emergency is left
/// unfilled; how often one fires, how many players it had to find and how long a club stayed short
/// are recorded (printed with `--nocapture`) because they say how close ordinary planning runs to
/// the floor, not because the game promises to keep them at zero.
#[derive(Debug, Default)]
struct EmergencyReport {
    /// Top-up records written for AI clubs.
    fired: usize,
    /// Players those records found a club short of.
    players_short: usize,
    /// Records that left a gap nobody on the market could fill. The one number asserted.
    unfilled: Vec<ofm_core::squad_floor::SquadFloorTopUp>,
    /// Longest run of consecutive days one club had a record: 1 is "found short and filled the
    /// same day".
    longest_days_short: usize,
}

fn emergency_report(game: &Game) -> EmergencyReport {
    let emergencies = ai_emergencies(game);
    let mut dates_by_club: std::collections::BTreeMap<&str, Vec<chrono::NaiveDate>> =
        std::collections::BTreeMap::new();
    for top_up in &emergencies {
        if let Ok(date) = chrono::NaiveDate::parse_from_str(&top_up.date, "%Y-%m-%d") {
            dates_by_club.entry(&top_up.team_id).or_default().push(date);
        }
    }
    let longest_days_short = dates_by_club
        .values_mut()
        .map(|dates| {
            dates.sort();
            dates.dedup();
            let (mut longest, mut run) = (0, 0);
            let mut previous: Option<chrono::NaiveDate> = None;
            for date in dates.iter() {
                run = match previous {
                    Some(p) if (*date - p).num_days() == 1 => run + 1,
                    _ => 1,
                };
                longest = longest.max(run);
                previous = Some(*date);
            }
            longest
        })
        .max()
        .unwrap_or(0);
    EmergencyReport {
        fired: emergencies.len(),
        players_short: emergencies
            .iter()
            .flat_map(|top_up| top_up.short.iter())
            .map(|(_, count)| *count)
            .sum(),
        unfilled: emergencies
            .iter()
            .filter(|top_up| !top_up.unfilled.is_empty())
            .map(|top_up| (*top_up).clone())
            .collect(),
        longest_days_short,
    }
}

/// Record a run's emergencies and require that none was left unfilled.
fn assert_no_emergency_is_left_unfilled(game: &Game, label: &str) {
    let report = emergency_report(game);
    println!(
        "{label}: emergency top-ups fired {}, players found short {}, longest stretch short {} day(s), unfilled {}",
        report.fired,
        report.players_short,
        report.longest_days_short,
        report.unfilled.len()
    );
    assert!(
        report.unfilled.is_empty(),
        "{label}: an emergency top-up found nobody to fill it: {:?}",
        report.unfilled
    );
}

fn academy_players(game: &Game, team_id: &str, group: Position) -> usize {
    game.players
        .iter()
        .filter(|p| p.team_id.as_deref() == Some(team_id))
        .filter(|p| p.squad_role == SquadRole::Youth)
        .filter(|p| p.position.to_group_position() == group)
        .count()
}

// --- World supply ------------------------------------------------------------

/// Given a generated world, every club has two senior keepers and an academy
/// keeper, and no two of a club's players share a shirt number.
#[test]
fn a_generated_club_opens_with_an_academy_keeper() {
    let game = seeded_world(SEEDS[0]);
    for team in &game.teams {
        let senior_keepers = game
            .players
            .iter()
            .filter(|p| p.team_id.as_deref() == Some(team.id.as_str()))
            .filter(|p| p.squad_role == SquadRole::Senior)
            .filter(|p| p.position.to_group_position() == Position::Goalkeeper)
            .count();
        assert!(
            senior_keepers >= 2,
            "{} has {senior_keepers} senior keepers",
            team.id
        );
        assert!(
            academy_players(&game, &team.id, Position::Goalkeeper) >= 1,
            "{} has no academy keeper",
            team.id
        );
        let mut numbers: Vec<u8> = game
            .players
            .iter()
            .filter(|p| p.team_id.as_deref() == Some(team.id.as_str()))
            .filter_map(|p| p.jersey_number)
            .collect();
        let count = numbers.len();
        numbers.sort_unstable();
        numbers.dedup();
        assert_eq!(numbers.len(), count, "{} has a shirt number twice", team.id);
    }
}

/// Given a generated world of N clubs, it opens with free agents in every
/// position group, keepers included, in proportion to N: no club, no
/// contract, no wage, not retired.
#[test]
fn a_generated_world_opens_with_a_free_agent_pool_keepers_included() {
    let game = seeded_world(SEEDS[0]);
    let clubs = game.teams.len();
    for group in [
        Position::Goalkeeper,
        Position::Defender,
        Position::Midfielder,
        Position::Forward,
    ] {
        let pool: Vec<_> = game
            .players
            .iter()
            .filter(|p| p.team_id.is_none() && p.position.to_group_position() == group)
            .collect();
        assert_eq!(pool.len(), clubs, "{group:?} free agents");
        for agent in pool {
            assert!(!agent.retired);
            assert_eq!(agent.contract_end(), None);
            assert_eq!(agent.wage(), 0);
        }
    }
}

/// Given the same seed twice, the free-agent pools match in position, age and
/// rating.
#[test]
fn a_seeded_world_opens_with_the_same_pool() {
    let pool = |game: &Game| {
        let mut agents: Vec<(String, String, u8)> = game
            .players
            .iter()
            .filter(|p| p.team_id.is_none())
            .map(|p| (format!("{:?}", p.position), p.date_of_birth.clone(), p.ovr))
            .collect();
        agents.sort();
        agents
    };
    assert_eq!(pool(&seeded_world(SEEDS[1])), pool(&seeded_world(SEEDS[1])));
}

// --- Seasons -----------------------------------------------------------------

/// Given seeded generated worlds, when twelve seasons are played — every day,
/// then the season end's retirements, intake and rebuild — then no AI club is ever
/// found below the floor at a season's end, and no emergency top-up is left unfilled: on every
/// seed, on both runs of it. An emergency that fires and is filled the same day is recorded, not
/// failed (see [`EmergencyReport`]).
#[test]
fn ai_clubs_stay_at_the_floor_for_seasons_with_no_emergency_left_unfilled() {
    for seed in SEEDS {
        for run in 0..2 {
            let label = format!("seed {seed}, run {run}");
            let mut game = career_world(seed);
            play_seasons(&mut game, SEASONS, &label);
            assert_no_emergency_is_left_unfilled(&game, &label);
        }
    }
}

fn top_up(team_id: &str, date: &str, unfilled: bool) -> SquadFloorTopUp {
    SquadFloorTopUp {
        date: date.to_string(),
        team_id: team_id.to_string(),
        short: vec![(Shortage::Seniors, 1)],
        unfilled: if unfilled {
            vec![(Shortage::Seniors, 1)]
        } else {
            Vec::new()
        },
    }
}

/// Given an AI club's emergency top-up that found nobody on the market
/// When the run's emergencies are checked
/// Then the requirement fails: the helper is not vacuous, it fails on the one thing it asserts.
#[test]
#[should_panic(expected = "found nobody to fill it")]
fn an_emergency_left_unfilled_fails_the_requirement() {
    let mut game = seeded_world(SEEDS[0]);
    let club = ai_clubs(&game)[0].clone();
    game.squad_floor_top_ups
        .push(top_up(&club, "2034-07-01", true));

    assert_no_emergency_is_left_unfilled(&game, "a control");
}

/// Given filled emergencies of one club on two consecutive days and one three days later, and one
///       of another club
/// When the run's emergencies are reported
/// Then none is unfilled, the counts are the records', and the longest stretch is two days: the
///      numbers the closure records are the ones read, not guessed.
#[test]
fn filled_emergencies_are_recorded_with_their_frequency_severity_and_stretch() {
    let mut game = seeded_world(SEEDS[0]);
    let clubs = ai_clubs(&game);
    for date in ["2034-07-01", "2034-07-02", "2034-07-05"] {
        game.squad_floor_top_ups
            .push(top_up(&clubs[0], date, false));
    }
    game.squad_floor_top_ups
        .push(top_up(&clubs[1], "2034-07-03", false));

    let report = emergency_report(&game);

    assert_eq!(
        (
            report.fired,
            report.players_short,
            report.longest_days_short
        ),
        (4, 4, 2)
    );
    assert!(report.unfilled.is_empty());
    assert_no_emergency_is_left_unfilled(&game, "filled emergencies");
}

/// Given a world where one AI club has no academy at all, when twelve seasons
/// are played, it keeps to the floor — from the free-agent market until its
/// intake comes through — without an emergency.
#[test]
fn a_club_with_an_empty_academy_keeps_its_floor_through_the_market() {
    let mut game = career_world(SEEDS[2]);
    let club = ai_clubs(&game)[0].clone();
    game.players.retain(|p| {
        !(p.team_id.as_deref() == Some(club.as_str()) && p.squad_role == SquadRole::Youth)
    });

    play_seasons(&mut game, SEASONS, "empty academy");

    let unfilled: Vec<_> = game
        .squad_floor_top_ups
        .iter()
        .filter(|top_up| top_up.team_id == club && !top_up.unfilled.is_empty())
        .collect();
    assert!(
        unfilled.is_empty(),
        "the club with no academy was left short by an emergency top-up: {unfilled:?}"
    );
    assert_no_emergency_is_left_unfilled(&game, "empty academy");
}

/// Given a world with no free agents and no academies anywhere, when a season
/// is played, every day still finishes: clubs that cannot be filled play with
/// who they have, and nobody is created for them — the only newcomers are the
/// season end's youth intake, into the academies.
#[test]
fn a_world_with_no_free_agents_and_no_academies_still_finishes_every_day() {
    let mut game = seeded_world(SEEDS[0]);
    game.players
        .retain(|p| p.team_id.is_some() && p.squad_role == SquadRole::Senior);

    for _ in 0..365 {
        turn::process_day(&mut game);
    }
    let before: std::collections::HashSet<String> =
        game.players.iter().map(|p| p.id.clone()).collect();
    // Every academy is empty, so every club takes the intake an empty academy
    // plans for.
    let intake: usize = game
        .teams
        .iter()
        .map(|_| {
            ofm_core::youth_intake::plan_for(std::iter::empty())
                .groups
                .len()
        })
        .sum();
    let today = game.clock.current_date.date_naive();
    ofm_core::end_of_season::apply_season_end_squad_turnover(&mut game, today, 2026);
    for _ in 0..30 {
        turn::process_day(&mut game);
    }

    let newcomers: Vec<_> = game
        .players
        .iter()
        .filter(|p| !before.contains(&p.id))
        .collect();
    assert_eq!(
        newcomers.len(),
        intake,
        "a player was created beyond the intake"
    );
    let season_end = today.format("%Y-%m-%d").to_string();
    for newcomer in newcomers {
        assert!(
            created_by_the_intake_on(newcomer, &season_end),
            "{} was created, and not by the season end's intake",
            newcomer.id
        );
        assert!(
            newcomer.team_id.is_some(),
            "{} was created by the intake and left without a club",
            newcomer.id
        );
    }
}

/// Given an intake recruit and a paid transfer fourteen days later — which writes a new contract
/// from the day of the move — when the test asks whether the intake created him, then it still
/// says the intake date even though his current contract starts on the transfer date; and a
/// player created another way on that same date is still rejected.
#[test]
fn a_recruit_transferred_after_the_intake_is_still_recognised_as_intake_created() {
    let mut game = seeded_world(SEEDS[0]);
    let intake_date = game.clock.current_date.date_naive();
    ofm_core::youth_intake::apply_youth_intake(&mut game, intake_date, 2026);
    let intake_day = intake_date.format("%Y-%m-%d").to_string();
    let index = game
        .players
        .iter()
        .position(|player| created_by_the_intake_on(player, &intake_day))
        .expect("the intake created at least one recruit");
    let seller = game.players[index]
        .team_id
        .clone()
        .expect("an intake recruit joins a club");
    let buyer = game
        .teams
        .iter()
        .find(|team| team.id != seller)
        .expect("the world has a second club")
        .id
        .clone();

    // What `execute_transfer_with_terms` writes when a club buys him: a permanent transfer whose
    // contract starts on the day of the move, not on the day the intake signed him.
    let transfer_date = intake_date + chrono::Duration::days(14);
    let transfer_day = transfer_date.format("%Y-%m-%d").to_string();
    let contract_end = transfer_date
        .checked_add_months(Months::new(36))
        .expect("the transfer's contract end")
        .format("%Y-%m-%d")
        .to_string();
    let player = &mut game.players[index];
    let wage = player.wage().max(1);
    player.team_id = Some(buyer.clone());
    player
        .record_movement(PlayerMovementEntry {
            from_team_id: Some(seller),
            to_team_id: Some(buyer),
            fee: Some(1_000_000),
            contract: Some(ContractRecord {
                start: Some(transfer_day.clone()),
                end: Some(contract_end.clone()),
                weekly_wage: wage,
                source: ContractSource::Transfer,
            }),
            ..PlayerMovementEntry::new(transfer_day.clone(), PlayerMovementKind::PermanentTransfer)
        })
        .expect("the ledger records the transfer");

    // The contract's start moves with the transfer: this is the marker the season test used to
    // read, and it is no longer the intake date.
    assert_eq!(
        game.players[index].contract_start(),
        Some(transfer_day.as_str())
    );
    // His creation does not: the first entry is still the intake's signing.
    assert!(
        created_by_the_intake_on(&game.players[index], &intake_day),
        "a recruit sold after the intake is still an intake recruit"
    );

    // A player created another way on the same day — the generator's opening contract — does not
    // pass, so the check still tells an intake recruit from a player created outside it.
    let mut outsider = game.players[index].clone();
    outsider.movement_history = MovementLedger::default();
    outsider
        .record_movement(PlayerMovementEntry {
            contract: Some(ContractRecord {
                start: Some(intake_day.clone()),
                end: Some(contract_end),
                weekly_wage: 1,
                source: ContractSource::Initial,
            }),
            ..PlayerMovementEntry::new(intake_day.clone(), PlayerMovementKind::InitialContract)
        })
        .expect("the ledger records the opening contract");
    assert!(
        !created_by_the_intake_on(&outsider, &intake_day),
        "an opening contract is not an intake signing"
    );
}

/// Given seeded generated worlds, when twelve seasons are played, then the
/// world's population holds steady rather than draining: the number of active
/// players stays within a band of where it started, the free-agent market is
/// never emptied nor flooded, and every AI club's senior squad stays between
/// the floor and a squad a club could actually pick from.
///
/// The bands are measured, not chosen. A generated world opens below the
/// intake's equilibrium — four free agents and four academy players a club,
/// against about seven and six once it settles — so it grows for the first
/// dozen seasons and then holds: over twenty-five seasons of seed 42, active
/// players ran 432 at the opening, 514 by the twelfth season and 501–537 from
/// then on, free agents peaked at 141 for sixteen clubs, and every AI club
/// kept 18–27 seniors. Without the intake the same world had lost half its
/// players by the eleventh season.
#[test]
fn the_worlds_population_stays_stable_over_twelve_seasons() {
    for seed in SEEDS {
        let game = assert_the_population_holds(seed);
        assert_no_emergency_is_left_unfilled(&game, &format!("seed {seed}"));
    }
}

/// Seeds no decision about the lifecycle or the tests was made on: the diagnosis that found the
/// old fixture's defect read seeds 5, 7, 11, 19 and 42 only.
const INDEPENDENT_SEEDS: [u64; 5] = [23, 31, 64, 101, 2026];

/// Given seeds that none of the above was developed on, when twelve seasons are played as a
/// career, then the floor holds at every season's end, the population stays in its bands, and no
/// emergency top-up finds the world without a player for a short club.
///
/// An emergency filled the same day is recorded, not failed: on sixteen further seeds, five runs
/// had one, a one-player group gap on or just after the 30 June / 1 July boundary, when two
/// contracts end together or a loanee goes home, filled the same day by the floor from the
/// free-agent market. The owner chose "no emergency remains unfilled" over "none ever fires".
#[test]
fn the_same_properties_hold_on_independent_seeds() {
    for seed in INDEPENDENT_SEEDS {
        let game = assert_the_population_holds(seed);
        assert_no_emergency_is_left_unfilled(&game, &format!("seed {seed}"));
    }
}

/// The population properties of one seed's twelve seasons, and the game they were played on.
fn assert_the_population_holds(seed: u64) -> Game {
    let mut game = career_world(seed);
    let clubs = game.teams.len();
    let start = game
        .players
        .iter()
        .filter(|p| is_in_the_club_world(p))
        .count();
    let label = format!("seed {seed}");
    let censuses = play_seasons(&mut game, SEASONS, &label);
    for (year, census) in censuses.iter().enumerate() {
        println!("{label}, season {year}: {census:?}");
        assert!(
            census.active * 10 >= start * 9 && census.active * 10 <= start * 14,
            "{label}: {} active players after season {year}, from {start}",
            census.active
        );
        assert!(
            census.free_agents >= clubs && census.free_agents <= clubs * 12,
            "{label}: {} free agents after season {year}, for {clubs} clubs",
            census.free_agents
        );
        for &seniors in &census.ai_seniors {
            assert!(
                (ofm_core::squad_floor::MIN_SENIOR_PLAYERS..=30).contains(&seniors),
                "{label}: an AI club holds {seniors} seniors after season {year}"
            );
        }
    }
    game
}

/// Given seeded generated worlds, when twelve seasons are played, then no AI club
/// goes two season ends running without taking a youngster into its academy,
/// unless it was in debt both times. The board may turn an intake away on wages;
/// it may not starve a solvent club of youth season after season.
///
/// The bound is measured, not chosen. On these worlds, and on a three-nation
/// pyramid of 80 clubs over five seasons (`youth_intake_wages_probe`), the board
/// turned away none of the intake: no club ever took nobody. Two seasons running
/// leaves one season's slack over what was seen.
#[test]
fn no_solvent_ai_club_goes_without_youngsters_two_seasons_running() {
    for seed in SEEDS {
        let mut game = career_world(seed);
        let label = format!("seed {seed}");
        let mut season = 0;
        let censuses = play_seasons_watching(&mut game, SEASONS, &label, |this, last| {
            for (club, in_debt) in &this.ai_without_recruits {
                let also_last_season = last
                    .into_iter()
                    .flat_map(|census| &census.ai_without_recruits)
                    .find(|(other, _)| other == club);
                if let Some((_, was_in_debt)) = also_last_season {
                    assert!(
                        *in_debt && *was_in_debt,
                        "{label}: {club} took no youngster after seasons {} and {season}, \
                         and was not in debt both times",
                        season - 1
                    );
                }
            }
            season += 1;
        });
        let without: usize = censuses.iter().map(|c| c.ai_without_recruits.len()).sum();
        println!("{label}: AI club-seasons without a recruit: {without}");
    }
}

// --- Stress and negative controls ---------------------------------------------

/// Given the sustainability checks above, when the supply they defend is cut — no youngster
/// the season's turnover creates is kept, and nobody is left on the free-agent market — then
/// they fail, on the floor. A check that cannot fail proves nothing, and the world's own
/// supply is the one thing it is there to notice losing.
#[test]
fn the_sustainability_check_notices_when_the_supply_is_cut() {
    let outcome = std::panic::catch_unwind(|| {
        let mut game = career_world(SEEDS[0]);
        play_lifecycle_sabotaged(
            &mut game,
            Lifecycle::Career,
            SEASONS,
            "supply cut",
            |game, before| {
                game.players.retain(|player| {
                    before.contains(&player.id)
                        && !(player.team_id.is_none() && player.squad_role == SquadRole::Senior)
                });
            },
            |_, _| {},
        );
    });
    let message = match outcome {
        Ok(()) => panic!("twelve seasons with the supply cut passed the floor check"),
        Err(payload) => payload
            .downcast_ref::<String>()
            .cloned()
            .or_else(|| {
                payload
                    .downcast_ref::<&str>()
                    .map(|text| (*text).to_string())
            })
            .unwrap_or_default(),
    };
    assert!(
        message.contains("below the floor"),
        "the check failed, but not on the floor: {message}"
    );
}

/// Given the world these tests used to play — no club has a fixture after its first season,
/// so none has matchday or prize income — when twelve seasons are played, then the world
/// degrades without cheating: every day finishes, nobody is created but by a season end's
/// youth intake, no club's cash is changed except through the journal, and a club the market
/// cannot fill is told so by the squad floor rather than given a player.
///
/// This is the constrained-supply stress scenario, not a sustainability claim: clubs that
/// cannot pay do not renew, sign or take a full intake, and a forward who is not there cannot
/// be signed. What must hold is that the shortage is reported and nothing is made up for it.
#[test]
fn an_income_starved_world_runs_short_without_making_players_or_money_up() {
    for seed in SEEDS {
        let mut game = seeded_world(seed);
        let before_the_run: HashSet<String> = game.players.iter().map(|p| p.id.clone()).collect();
        let mut season_ends: Vec<String> = Vec::new();
        for year in 0..SEASONS {
            let today = play_one_season(&mut game, Lifecycle::IncomeStarved, year);
            season_ends.push(today.format("%Y-%m-%d").to_string());
            assert!(
                ofm_core::finances::journal::journal_matches_cash(&game),
                "seed {seed}: cash moved outside the journal by season {year}"
            );
        }
        for newcomer in game
            .players
            .iter()
            .filter(|p| !before_the_run.contains(&p.id))
        {
            assert!(
                season_ends
                    .iter()
                    .any(|day| created_by_the_intake_on(newcomer, day)),
                "seed {seed}: {} was created, and not by a season end's intake",
                newcomer.id
            );
        }
        // One more day, and the squad floor says what it could not fill.
        turn::process_day(&mut game);
        let today = game.clock.current_date.date_naive() - chrono::Duration::days(1);
        let today = today.format("%Y-%m-%d").to_string();
        for club in ai_clubs(&game) {
            let still_short = squad_shortfall(&game, &club);
            if still_short.is_empty() {
                continue;
            }
            let reported = game.squad_floor_top_ups.iter().any(|top_up| {
                top_up.team_id == club && top_up.date == today && !top_up.unfilled.is_empty()
            });
            assert!(
                reported,
                "seed {seed}: {club} is short {still_short:?} and the floor did not report it"
            );
        }
    }
}
