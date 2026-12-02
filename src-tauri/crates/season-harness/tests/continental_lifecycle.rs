//! The lifecycle rule that a continental competition is never silently lost: a missed edition, or
//! one with no fixtures past its opener, is a fault, and a healthy world is not.

use chrono::{TimeZone, Utc};
use domain::league::{CompetitionFormat, CompetitionScope, CompetitionType, League};
use domain::league_phase::{CompetitionStage, LeaguePhaseState, MissedEdition};
use domain::manager::Manager;
use ofm_core::clock::GameClock;
use ofm_core::game::Game;
use ofm_core::league_phase::profiles;
use season_harness::lifecycle;

fn continental(state: Option<LeaguePhaseState>, season: u32) -> League {
    let mut league = League::new("eu-ucl".into(), "Champions".into(), season, &[]);
    league.kind = CompetitionType::ContinentalClub;
    league.scope = CompetitionScope::Continental;
    league.rules.format = CompetitionFormat::LeaguePhaseAndKnockout;
    league.rules.league_phase = Some(profiles::champions_league_2026());
    league.season_start_month = 9;
    league.season_start_day = 1;
    league.league_phase = state;
    league
}

fn game_on(month: u32, day: u32, league: League) -> Game {
    let manager = Manager::new(
        "m".into(),
        "A".into(),
        "B".into(),
        "1980-01-01".into(),
        "ENG".into(),
    );
    let clock = GameClock::new(Utc.with_ymd_and_hms(2027, month, day, 12, 0, 0).unwrap());
    let mut game = Game::new(clock, manager, vec![], vec![], vec![], vec![]);
    game.competitions = vec![league];
    game
}

fn refused() -> LeaguePhaseState {
    LeaguePhaseState {
        stage: CompetitionStage::Created,
        draw_error: Some("be.error.leaguePhase.draw.searchExhausted".into()),
        draw_attempts: 3,
        ..Default::default()
    }
}

/// Given a Champions League whose draw was refused and whose opener has passed
/// When the rule reads the world
/// Then it is a fault: an edition with no fixtures is never a season that was played.
#[test]
fn an_edition_with_no_fixtures_past_its_opener_is_a_fault() {
    let game = game_on(10, 5, continental(Some(refused()), 2027));
    let faults = lifecycle::continental_editions_are_played(&game);
    assert_eq!(faults.len(), 1, "{faults:?}");
    assert!(faults[0].contains("searchExhausted"), "{faults:?}");
}

/// Given the same refused edition before its opener
/// When the rule reads the world
/// Then it is not a fault: the edition awaits its (retried) draw.
#[test]
fn a_refused_edition_before_its_opener_is_still_awaiting_its_draw() {
    let game = game_on(8, 10, continental(Some(refused()), 2027));
    assert!(lifecycle::continental_editions_are_played(&game).is_empty());
}

/// Given a competition that records an edition it renewed past without playing
/// When the rule reads the world, however much later
/// Then the missed season is reported, with its reason.
#[test]
fn a_recorded_missed_edition_is_always_a_fault() {
    let state = LeaguePhaseState {
        stage: CompetitionStage::LeaguePhaseScheduled,
        missed_editions: vec![MissedEdition {
            season: 2026,
            reason: "be.error.leaguePhase.draw.searchExhausted".into(),
            draw_attempts: 30,
        }],
        ..Default::default()
    };
    let game = game_on(11, 20, continental(Some(state), 2027));
    let faults = lifecycle::continental_editions_are_played(&game);
    assert_eq!(faults.len(), 1, "{faults:?}");
    assert!(faults[0].contains("2026"), "{faults:?}");
}

/// Given a competition with no league-phase rules (a domestic league)
/// When the rule reads the world
/// Then it has nothing to say.
#[test]
fn a_domestic_competition_is_not_a_continental_edition() {
    let mut league = continental(Some(refused()), 2027);
    league.rules.format = CompetitionFormat::LeagueTable;
    league.rules.league_phase = None;
    assert!(lifecycle::continental_editions_are_played(&game_on(10, 5, league)).is_empty());
}
