//! The edition's life around the competition itself: the strict completion proof, the archive,
//! the rollover guard and the daily renewal.

use super::tests::{competition, drawn, field, play_everything};
use super::*;
use crate::competition_completion::{CompletionFailure, verify_completed_edition};
use crate::edition_archive::{ArchiveOutcome, archive_completed_edition};
use crate::game::Game;
use chrono::Utc;
use domain::league_phase::{KnockoutStage, TieResolution};
use domain::team::Team;

fn finished(salt: u64) -> League {
    let mut league = drawn(profiles::champions_league_2026(), salt);
    play_everything(&mut league);
    league
}

/// Given a played-out edition
/// When it is proved complete and archived
/// Then the proof names the final's winner, the archive keeps the table in Article 18 order, the
///      frozen state and the champion, and archiving again records nothing more.
#[test]
fn a_finished_edition_is_proved_and_archived_once() {
    let league = finished(21);
    let champion = league.league_phase.as_ref().unwrap().champion_id.clone();

    let proof = verify_completed_edition(&league, None).expect("a finished edition proves out");
    let mut archive = Vec::new();
    let first = archive_completed_edition(&mut archive, &league);
    let again = archive_completed_edition(&mut archive, &league);

    assert_eq!(proof.champion_id, champion);
    assert_eq!(
        (first, again),
        (
            Ok(ArchiveOutcome::Archived),
            Ok(ArchiveOutcome::AlreadyArchived)
        )
    );
    let [record] = archive.as_slice() else {
        panic!("one record, got {}", archive.len());
    };
    assert_eq!(Some(&record.champion_id), champion.as_ref());
    assert_eq!(record.standings.len(), 36);
    let ranking = &league
        .league_phase
        .as_ref()
        .unwrap()
        .outcome
        .as_ref()
        .unwrap()
        .ranking;
    let archived_order: Vec<&String> = record.standings.iter().map(|row| &row.team_id).collect();
    assert_eq!(archived_order, ranking.iter().collect::<Vec<_>>());
    assert!(record.league_phase.is_some());
}

/// Given an edition at every unfinished point
/// When it is proved or archived
/// Then it is refused as unfinished and nothing is archived: no edition is archived early.
#[test]
fn an_unfinished_edition_is_never_archived() {
    let mut mid_league_phase = drawn(profiles::champions_league_2026(), 22);
    for index in 0..50 {
        super::tests::play(&mut mid_league_phase, index, None);
    }
    let mut at_the_final = drawn(profiles::champions_league_2026(), 23);
    while at_the_final.league_phase.as_ref().unwrap().stage != CompetitionStage::Final {
        let index = at_the_final
            .fixtures
            .iter()
            .position(|f| f.status == FixtureStatus::Scheduled)
            .unwrap();
        super::tests::play(&mut at_the_final, index, None);
    }
    assert_eq!(
        at_the_final
            .fixtures
            .iter()
            .filter(|f| f.status == FixtureStatus::Scheduled)
            .count(),
        1,
        "only the final is left to play"
    );

    for league in [&mid_league_phase, &at_the_final] {
        let mut archive = Vec::new();
        assert_eq!(
            archive_completed_edition(&mut archive, league),
            Err(CompletionFailure::UnfinishedFixtures)
        );
        assert!(archive.is_empty());
        assert!(!edition_is_renewable(league));
    }
}

/// Given a finished edition whose persisted state was altered
/// When it is proved
/// Then each alteration is caught, because the table and every tie are recomputed from the fixtures.
#[test]
fn a_tampered_state_cannot_be_archived() {
    let genuine = finished(24);
    let swap_winner = |league: &mut League| {
        let state = league.league_phase.as_mut().unwrap();
        let tie = state
            .ties
            .iter_mut()
            .find(|t| t.stage == KnockoutStage::RoundOf16)
            .unwrap();
        let other = if tie.winner_id() == Some(tie.seeded_team_id.as_str()) {
            tie.unseeded_team_id.clone()
        } else {
            tie.seeded_team_id.clone()
        };
        let resolution: &mut TieResolution = tie.resolution.as_mut().unwrap();
        resolution.winner_id = other;
    };
    let wrong_champion = |league: &mut League| {
        league.league_phase.as_mut().unwrap().champion_id = Some("nobody".into());
    };
    let stale_table = |league: &mut League| {
        league.league_phase.as_mut().unwrap().table[0].points += 3;
    };
    let outsider_in_the_round_of_16 = |league: &mut League| {
        let state = league.league_phase.as_mut().unwrap();
        let tie = state
            .ties
            .iter_mut()
            .find(|t| t.stage == KnockoutStage::RoundOf16)
            .unwrap();
        tie.unseeded_team_id = "outsider".into();
    };
    let dropped_fixture = |league: &mut League| {
        league.fixtures.remove(3);
    };

    for (tamper, expected) in [
        (
            &swap_winner as &dyn Fn(&mut League),
            CompletionFailure::InvalidBracket,
        ),
        (&wrong_champion, CompletionFailure::InvalidBracket),
        (
            &outsider_in_the_round_of_16,
            CompletionFailure::InvalidBracket,
        ),
        (&stale_table, CompletionFailure::InvalidTableShape),
        (&dropped_fixture, CompletionFailure::InvalidTableShape),
    ] {
        let mut league = genuine.clone();
        tamper(&mut league);
        assert_eq!(verify_completed_edition(&league, None), Err(expected));
    }
    assert!(verify_completed_edition(&genuine, None).is_ok());
}

/// Given a competition mid-edition, one finished, and one with nothing in it
/// When the rollover asks which to regenerate
/// Then only the finished one and the empty one: an unfinished European edition is kept.
#[test]
fn the_rollover_regenerates_only_a_finished_or_empty_edition() {
    let mid = drawn(profiles::champions_league_2026(), 25);
    let done = finished(25);
    let empty = competition(profiles::champions_league_2026());

    assert!(!crate::end_of_season::is_regenerated_at_rollover(&mid));
    assert!(crate::end_of_season::is_regenerated_at_rollover(&done));
    assert!(crate::end_of_season::is_regenerated_at_rollover(&empty));
}

fn world_with(league: League) -> Game {
    let teams: Vec<Team> = field(1)
        .seeding
        .iter()
        .enumerate()
        .map(|(i, id)| {
            let mut team = Team::new(
                id.clone(),
                id.clone(),
                id.clone(),
                "ENG".into(),
                "City".into(),
                "Ground".into(),
                10_000,
            );
            team.football_nation = format!("assoc-{}", i % 18);
            team.reputation = 900 - i as u32;
            team
        })
        .collect();
    let manager = domain::manager::Manager::new(
        "m".into(),
        "A".into(),
        "B".into(),
        "1980-01-01".into(),
        "ENG".into(),
    );
    let clock = crate::clock::GameClock::new(
        chrono::TimeZone::with_ymd_and_hms(&Utc, 2027, 6, 10, 12, 0, 0).unwrap(),
    );
    let mut game = Game::new(clock, manager, teams, vec![], vec![], vec![]);
    game.seed = 77;
    game.competitions = vec![league];
    game
}

/// Given a finished edition whose next edition is four weeks from starting
/// When the day ends, twice
/// Then it is archived and renewed once: the next edition is drawn, scheduled and empty of
///      results, the archive holds the old champion, and nothing happens the second day.
#[test]
fn a_finished_edition_is_archived_and_renewed_once_when_the_next_is_near() {
    let mut game = world_with(finished(26));
    let champion = game.competitions[0]
        .league_phase
        .as_ref()
        .unwrap()
        .champion_id
        .clone();

    let first = crate::turn::cup_renewal::renew_finished_league_phases(&mut game, "2027-07-05");
    let second = crate::turn::cup_renewal::renew_finished_league_phases(&mut game, "2027-07-06");

    assert_eq!((first, second), (1, 0));
    let next = &game.competitions[0];
    assert_eq!(next.season, 2027);
    assert_eq!(next.fixtures.len(), 144);
    assert!(
        next.fixtures
            .iter()
            .all(|f| f.status == FixtureStatus::Scheduled)
    );
    let state = next.league_phase.as_ref().unwrap();
    assert_eq!(state.stage, CompetitionStage::LeaguePhaseScheduled);
    assert!(state.ties.is_empty() && state.champion_id.is_none());
    assert_eq!(game.edition_archive.len(), 1);
    assert_eq!(
        Some(&game.edition_archive[0].champion_id),
        champion.as_ref()
    );
    // The next edition's first matchday is a Tuesday in September, shifted by whole weeks.
    let first_date = next.fixtures.iter().map(|f| f.date.as_str()).min().unwrap();
    assert!(first_date.starts_with("2027-09-"), "{first_date}");
}

/// Given an edition still being played
/// When the daily renewal runs
/// Then it is left alone: no archive, no renewal.
#[test]
fn an_unfinished_edition_is_not_renewed() {
    let mut game = world_with(drawn(profiles::champions_league_2026(), 27));

    assert_eq!(
        crate::turn::cup_renewal::renew_finished_league_phases(&mut game, "2027-07-05"),
        0
    );
    assert!(game.edition_archive.is_empty());
    assert_eq!(game.competitions[0].season, 2026);
}

/// Given an edition finished a year ago whose next field was set aside by a rollover
/// When it renews
/// Then the next edition is drawn from that field, not from the old participants.
#[test]
fn the_renewal_draws_from_the_field_the_rollover_set_aside() {
    let mut league = finished(28);
    let mut new_field = league.participant_ids.clone();
    new_field.reverse();
    league.league_phase.as_mut().unwrap().next_entrants = new_field.clone();
    let mut game = world_with(league);

    crate::turn::cup_renewal::renew_finished_league_phases(&mut game, "2027-07-05");

    let mut got = game.competitions[0].participant_ids.clone();
    let mut want = new_field;
    got.sort();
    want.sort();
    assert_eq!(got, want);
}

/// Given a finished edition and a world that cannot supply a feasible field
/// When it renews
/// Then the edition is archived, the next one is an explicit failure (no fixtures, a stage of
///      Created and a key), never a calendar that looks fine.
#[test]
fn a_renewal_that_cannot_draw_says_so() {
    let mut game = world_with(finished(29));
    for team in &mut game.teams {
        team.football_nation = "ENG".into();
    }

    crate::turn::cup_renewal::renew_finished_league_phases(&mut game, "2027-07-05");

    let next = &game.competitions[0];
    assert!(next.fixtures.is_empty());
    let state = next.league_phase.as_ref().unwrap();
    assert_eq!(state.stage, CompetitionStage::Created);
    assert_eq!(
        state.draw_error.as_deref(),
        Some("be.error.leaguePhase.draw.infeasible")
    );
    assert_eq!(game.edition_archive.len(), 1);
}

fn drawn_as(id: &str, salt: u64) -> League {
    let mut league = competition(profiles::champions_league_2026());
    league.id = id.into();
    let start = chrono::TimeZone::with_ymd_and_hms(&Utc, 2026, 8, 1, 0, 0, 0).unwrap();
    regenerate_for_season(&mut league, &field(salt), 2026, start).expect("a feasible field draws");
    league
}

/// Given three editions: one finished, one renewed and not begun, and one in the middle of its
///       league phase
/// When it is asked whether any edition is in progress
/// Then only the one being played counts, so a finished or waiting edition never blocks a renewal.
#[test]
fn only_an_edition_being_played_is_in_progress() {
    let mut finished = drawn_as("a", 1);
    play_everything(&mut finished);
    let waiting = drawn_as("b", 2);
    let mut playing = drawn_as("c", 3);
    let first = playing
        .fixtures
        .iter()
        .position(|f| f.status == FixtureStatus::Scheduled)
        .unwrap();
    super::tests::play(&mut playing, first, None);

    assert!(!any_edition_in_progress(&[
        finished.clone(),
        waiting.clone()
    ]));
    assert!(any_edition_in_progress(&[finished, waiting, playing]));
}

/// Given a finished edition due for renewal and a sibling still being played
/// When the daily renewal runs, and again once the sibling has finished
/// Then nothing is renewed (and nothing archived) while the sibling is played, so its titleholder
///      can still move up; both are renewed together, and archived once each, afterwards.
#[test]
fn no_edition_renews_while_a_sibling_is_still_being_played() {
    let mut finished = drawn_as("a", 1);
    play_everything(&mut finished);
    let mut playing = drawn_as("b", 2);
    let first = playing
        .fixtures
        .iter()
        .position(|f| f.status == FixtureStatus::Scheduled)
        .unwrap();
    super::tests::play(&mut playing, first, None);
    let mut game = world_with(finished);
    game.competitions.push(playing);

    let renewed = crate::turn::cup_renewal::renew_finished_league_phases(&mut game, "2027-07-10");

    assert_eq!(renewed, 0, "the sibling is still being played");
    assert!(game.edition_archive.is_empty(), "nothing is archived early");
    assert_eq!(
        game.competitions[0].league_phase.as_ref().unwrap().stage,
        CompetitionStage::Completed,
        "the finished edition keeps its bracket"
    );

    let mut done = game.competitions.remove(1);
    play_everything(&mut done);
    game.competitions.push(done);
    let renewed = crate::turn::cup_renewal::renew_finished_league_phases(&mut game, "2027-07-10");

    assert_eq!(renewed, 2);
    assert_eq!(game.edition_archive.len(), 2);
}

/// Given a game built from a world whose European competitions were authored but never drawn, one
///       whose edition is already drawn, and one with no league-phase competition at all (a career
///       saved before the format existed)
/// When the pending editions are drawn
/// Then the first is drawn once, the second is left exactly as it is, and the third is untouched: an
///      old career is never given a European season it did not have.
#[test]
fn pending_editions_are_drawn_once_and_old_careers_are_left_alone() {
    let mut undrawn = competition(profiles::champions_league_2026());
    undrawn.participant_ids = field(1).seeding;
    let mut game = world_with(undrawn);
    assert!(game.competitions[0].fixtures.is_empty());

    assert_eq!(draw_pending_editions(&mut game), 1);
    assert_eq!(game.competitions[0].fixtures.len(), 144);
    let after_first = serde_json::to_string(&game.competitions[0]).unwrap();
    assert_eq!(
        draw_pending_editions(&mut game),
        0,
        "an edition is drawn once"
    );
    assert_eq!(
        serde_json::to_string(&game.competitions[0]).unwrap(),
        after_first
    );

    let mut old_career = world_with(League::new("domestic".into(), "Domestic".into(), 2026, &[]));
    old_career.competitions[0].rules.format = CompetitionFormat::LeagueTable;
    let before = serde_json::to_string(&old_career.competitions).unwrap();
    assert_eq!(draw_pending_editions(&mut old_career), 0);
    assert_eq!(
        serde_json::to_string(&old_career.competitions).unwrap(),
        before
    );
    assert!(old_career.edition_archive.is_empty());
}

/// An edition the rollover renewed but could not draw: the competition already carries the new
/// season, holds no fixtures and says why. Its opener is 9 September of that season.
fn refused_for(season: u32) -> League {
    let mut refused = competition(profiles::champions_league_2026());
    refused.season_start_month = 9;
    refused.season_start_day = 9;
    let mut bad_field = field(1);
    for club in bad_field.seeding.clone() {
        bad_field
            .associations
            .insert(club, "one-association".into());
    }
    let start = chrono::TimeZone::with_ymd_and_hms(&Utc, season as i32, 9, 9, 0, 0, 0).unwrap();
    regenerate_for_season(&mut refused, &bad_field, season, start).unwrap_err();
    refused
}

/// Given an edition whose draw was refused at the rollover (the competition already carries the new
///       season, so "its next edition" is the one after)
/// When the daily hook runs in the weeks before that edition's own opener
/// Then the SAME season is drawn again, so the Champions League of a whole season is not lost: the
///      hook used to look only for the edition after (a year away), retried nothing, and the
///      season passed without the competition (no football, no prize money).
#[test]
fn a_refused_edition_is_drawn_again_for_its_own_season_before_its_opener() {
    let mut game = world_with(refused_for(2027));

    let retried = crate::turn::cup_renewal::retry_unmade_league_phases(&mut game, "2027-06-11");

    assert_eq!(retried, 1);
    let edition = &game.competitions[0];
    assert_eq!(edition.season, 2027, "the same season, not the next");
    assert_eq!(edition.fixtures.len(), 144);
    let state = edition.league_phase.as_ref().unwrap();
    assert_eq!(
        (state.stage, state.draw_error.clone(), state.draw_attempts),
        (CompetitionStage::LeaguePhaseScheduled, None, 0)
    );
}

/// Given the same refused edition, whose opener is 9 September
/// When the daily hook runs on 8 September (the opener is tomorrow), and on 9 and 10 September
/// Then it is drawn on the 8th, and left alone from the 9th: an edition cannot start today or in the
///      past, and the following edition is the renewal's business (nothing drawn, nothing counted).
#[test]
fn a_refused_edition_is_retried_until_the_day_before_its_opener() {
    for (today, expected) in [("2027-09-08", 1), ("2027-09-09", 0), ("2027-09-10", 0)] {
        let mut game = world_with(refused_for(2027));

        let retried = crate::turn::cup_renewal::retry_unmade_league_phases(&mut game, today);

        assert_eq!(retried, expected, "{today}");
        let edition = &game.competitions[0];
        assert_eq!(edition.fixtures.is_empty(), expected == 0, "{today}");
        if expected == 0 {
            assert_eq!(edition.league_phase.as_ref().unwrap().draw_attempts, 1);
        }
    }
}

/// Given a played edition, a drawn one and a competition with no league phase
/// When the daily hook looks for refused editions
/// Then none is touched.
#[test]
fn only_a_refused_edition_is_retried() {
    let drawn_edition = drawn(profiles::champions_league_2026(), 5);
    let plain = League::new("domestic".into(), "Domestic".into(), 2026, &[]);
    for edition in [finished(31), drawn_edition, plain] {
        let mut game = world_with(edition);
        let before = serde_json::to_string(&game.competitions).unwrap();

        let retried = crate::turn::cup_renewal::retry_unmade_league_phases(&mut game, "2026-06-11");

        assert_eq!(retried, 0);
        assert_eq!(serde_json::to_string(&game.competitions).unwrap(), before);
    }
}

/// The thirty-six clubs of the Champions League edition a Thionville career (FM24 world, seed 13)
/// could not draw for 2027: club, football nation, reputation, in the order the draw was fed them.
/// Six Italian clubs, five English, five Spanish and four German ones. Recorded by the career probe
/// (`refused_field`), not invented.
const REFUSED_2027_FIELD: [(&str, &str, u32); 36] = [
    ("fm-c-689", "IT", 769),
    ("fm-c-962", "PT", 765),
    ("fm-c-389", "ENG", 888),
    ("fm-c-1207", "TR", 758),
    ("fm-c-387", "ENG", 898),
    ("fm-c-358", "ENG", 876),
    ("fm-c-1119", "ES", 766),
    ("fm-c-1206", "TR", 741),
    ("fm-c-528", "DE", 871),
    ("fm-c-563", "GR", 679),
    ("fm-c-1113", "ES", 900),
    ("fm-c-699", "IT", 886),
    ("fm-c-57", "BE", 681),
    ("fm-c-813", "NO", 647),
    ("fm-c-498", "FR", 899),
    ("fm-c-952", "PT", 824),
    ("fm-c-1099", "ES", 920),
    ("fm-c-321", "ENG", 872),
    ("fm-c-34313", "DE", 869),
    ("fm-c-501", "FR", 885),
    ("fm-c-614", "NL", 767),
    ("fm-c-1221", "UA", 650),
    ("fm-c-1088", "ES", 878),
    ("fm-c-38", "AT", 682),
    ("fm-c-466", "FR", 922),
    ("fm-c-601", "NL", 753),
    ("fm-c-921", "NO", 623),
    ("fm-c-238", "CZ", 672),
    ("fm-c-675", "IT", 873),
    ("fm-c-347", "ENG", 862),
    ("fm-c-1445", "IT", 935),
    ("fm-c-697", "IT", 869),
    ("fm-c-703", "IT", 843),
    ("fm-c-1075", "ES", 868),
    ("fm-c-532", "DE", 927),
    ("fm-c-526", "DE", 817),
];

/// Given the field a real career's Champions League draw refused (`searchExhausted`: no draw was
///       found from any of the search's restarts, in any of 93 daily retries from other streams)
/// When the edition is built
/// Then the pots are laid out within the limit the Italian clubs' number sets (four in one pot was
///      one too many), by one recorded exchange, and the league phase is drawn: 144 fixtures and
///      the stage scheduled.
#[test]
fn a_field_the_search_could_not_draw_is_drawn_after_one_recorded_trade() {
    let teams: Vec<Team> = REFUSED_2027_FIELD
        .iter()
        .map(|(id, nation, reputation)| {
            let mut team = Team::new(
                (*id).into(),
                (*id).into(),
                (*id).into(),
                "ENG".into(),
                "City".into(),
                "Ground".into(),
                10_000,
            );
            team.football_nation = (*nation).into();
            team.reputation = *reputation;
            team
        })
        .collect();
    let mut league = competition(profiles::champions_league_2026());
    league.participant_ids = REFUSED_2027_FIELD
        .iter()
        .map(|(id, _, _)| (*id).into())
        .collect();
    let opener = chrono::TimeZone::with_ymd_and_hms(&Utc, 2027, 9, 9, 0, 0, 0).unwrap();
    // The career seeded the field by its European coefficients; the recorded order is that seeding,
    // so coefficients that descend along it reproduce the pots the draw was fed.
    let coefficients: std::collections::BTreeMap<String, u32> = REFUSED_2027_FIELD
        .iter()
        .enumerate()
        .map(|(rank, (id, _, _))| ((*id).to_string(), 1_000 - rank as u32))
        .collect();

    renew_with_coefficients(&mut league, &teams, &coefficients, 13, 2027, opener)
        .expect("the crowded pot is relieved and the field draws");

    assert_eq!(league.fixtures.len(), 144);
    let state = league.league_phase.as_ref().unwrap();
    assert_eq!(state.stage, CompetitionStage::LeaguePhaseScheduled);
    assert_eq!(state.draw_error, None);
    assert_eq!(
        state.pot_adjustments.len(),
        1,
        "{:?}",
        state.pot_adjustments
    );
    let trade = &state.pot_adjustments[0];
    assert_eq!(
        trade.reason,
        domain::league_phase::PotAdjustmentReason::AssociationLoad
    );
    assert!(
        trade.rank_displacement > 0 && trade.rank_displacement <= 10,
        "{trade:?}"
    );
}

/// Given an edition whose draw was refused because the world's clubs were not fit to draw
/// When the world has since been fixed and the next edition is near
/// Then the daily renewal draws it (nothing is archived: nothing was played), instead of leaving
///      the competition dead for the rest of the career.
#[test]
fn a_refused_draw_is_retried_once_the_world_can_draw() {
    let mut refused = competition(profiles::champions_league_2026());
    let mut bad_field = field(1);
    for club in bad_field.seeding.clone() {
        bad_field
            .associations
            .insert(club, "one-association".into());
    }
    let start = chrono::TimeZone::with_ymd_and_hms(&Utc, 2026, 8, 1, 0, 0, 0).unwrap();
    regenerate_for_season(&mut refused, &bad_field, 2026, start).unwrap_err();
    assert_eq!(
        refused.league_phase.as_ref().unwrap().stage,
        CompetitionStage::Created
    );
    assert!(
        edition_is_renewable(&refused),
        "a never-started edition is renewable"
    );
    let mut game = world_with(refused);

    let renewed = crate::turn::cup_renewal::renew_finished_league_phases(&mut game, "2027-07-05");

    assert_eq!(renewed, 1);
    let next = &game.competitions[0];
    assert_eq!(next.fixtures.len(), 144);
    let state = next.league_phase.as_ref().unwrap();
    assert_eq!(
        (state.stage, state.draw_error.clone()),
        (CompetitionStage::LeaguePhaseScheduled, None)
    );
    assert!(
        game.edition_archive.is_empty(),
        "nothing was played, so nothing is archived"
    );
}

/// Given an edition that was played but never made it into the archive
/// When the rollover renews it
/// Then it is kept as it is (renewing it would lose it); once it is on record it is renewed.
#[test]
fn the_rollover_never_renews_a_played_edition_that_is_not_on_record() {
    let game = world_with(finished(32));
    let mut kept = game.competitions[0].clone();
    let before = serde_json::to_string(&kept).unwrap();
    let start = chrono::TimeZone::with_ymd_and_hms(&Utc, 2027, 8, 1, 0, 0, 0).unwrap();

    super::rollover::renew(
        &mut kept,
        &game.teams,
        &[],
        &Default::default(),
        5,
        (2027, start),
    );
    assert_eq!(
        serde_json::to_string(&kept).unwrap(),
        before,
        "kept untouched"
    );

    let mut archive = Vec::new();
    archive_completed_edition(&mut archive, &kept).unwrap();
    super::rollover::renew(
        &mut kept,
        &game.teams,
        &archive,
        &Default::default(),
        5,
        (2027, start),
    );
    assert_eq!(kept.season, 2027);
    assert_eq!(kept.fixtures.len(), 144);
}

/// Given a field of the wrong size offered at the rollover
/// When it is offered
/// Then it is refused and the competition keeps its clubs; a right-sized one is set aside while
///      the edition is still being played, and adopted when the rollover renews it.
#[test]
fn the_rollover_offers_a_field_only_when_it_is_the_right_size() {
    let mut playing = drawn(profiles::champions_league_2026(), 33);
    let mut short = playing.participant_ids.clone();
    short.pop();
    let mut full = playing.participant_ids.clone();
    full.reverse();

    super::rollover::offer_field(&mut playing, &short, false);
    assert!(
        playing
            .league_phase
            .as_ref()
            .unwrap()
            .next_entrants
            .is_empty()
    );

    super::rollover::offer_field(&mut playing, &full, false);
    assert_eq!(playing.league_phase.as_ref().unwrap().next_entrants, full);

    let mut done = finished(33);
    super::rollover::offer_field(&mut done, &full, true);
    assert_eq!(done.participant_ids, full);
}

/// Given a manager whose club is drawn into a European competition they were not following
/// When the daily renewal draws the new edition
/// Then the competition joins the competitions the manager follows, so their own matches are played
///      on the engine (and can be managed) instead of being settled by scoreline all season.
#[test]
fn a_renewed_edition_joins_the_scope_of_the_manager_whose_club_is_in_it() {
    let mut game = world_with(finished(34));
    let club = game.competitions[0].participant_ids[0].clone();
    game.manager.hire(club);
    game.active_competition_ids = vec!["domestic-league".to_string()];

    let renewed = crate::turn::cup_renewal::renew_finished_league_phases(&mut game, "2027-07-05");

    assert_eq!(renewed, 1);
    assert!(
        game.active_competition_ids
            .contains(&game.competitions[0].id),
        "the manager's competitions are {:?}",
        game.active_competition_ids
    );
}

fn undrawable_field() -> Field {
    let mut field = field(1);
    for club in field.seeding.clone() {
        field.associations.insert(club, "one-association".into());
    }
    field
}

fn opening(year: i32) -> chrono::DateTime<Utc> {
    chrono::TimeZone::with_ymd_and_hms(&Utc, year, 9, 1, 0, 0, 0).unwrap()
}

/// Given an edition at each point of its life
/// When its phase is read
/// Then each is in exactly one of the five phases, only a played-out edition with a champion is
///      completed, and a never-played one (not drawn, or refused) is renewable but never completed.
#[test]
fn an_edition_is_in_exactly_one_phase_and_only_a_champion_completes_it() {
    let not_drawn = competition(profiles::champions_league_2026());
    let mut refused = competition(profiles::champions_league_2026());
    regenerate_for_season(&mut refused, &undrawable_field(), 2026, opening(2026)).unwrap_err();
    let scheduled = drawn(profiles::champions_league_2026(), 40);
    let mut playing = drawn(profiles::champions_league_2026(), 41);
    super::tests::play(&mut playing, 0, None);
    let done = finished(42);

    let phases = [&not_drawn, &refused, &scheduled, &playing, &done].map(edition_phase);
    assert_eq!(
        phases,
        [
            EditionPhase::NotDrawn,
            EditionPhase::DrawRefused,
            EditionPhase::Scheduled,
            EditionPhase::InProgress,
            EditionPhase::Completed
        ]
    );
    let completed = [&not_drawn, &refused, &scheduled, &playing, &done].map(edition_is_completed);
    assert_eq!(completed, [false, false, false, false, true]);
    let renewable = [&not_drawn, &refused, &scheduled, &playing, &done].map(edition_is_renewable);
    assert_eq!(renewable, [true, true, false, false, true]);
}

/// Given an edition whose draw was refused
/// When its own season is retried, and when a later season replaces it
/// Then the retry is not a miss (the edition still awaits its opener), the replacement records the
///      season as missed with the refusal's reason, and the record survives every later renewal.
#[test]
fn an_edition_renewed_past_without_being_played_is_recorded_as_missed() {
    let mut league = competition(profiles::champions_league_2026());
    regenerate_for_season(&mut league, &undrawable_field(), 2026, opening(2026)).unwrap_err();

    regenerate_for_season(&mut league, &undrawable_field(), 2026, opening(2026)).unwrap_err();
    assert!(
        league
            .league_phase
            .as_ref()
            .unwrap()
            .missed_editions
            .is_empty()
    );

    regenerate_for_season(&mut league, &field(3), 2027, opening(2027)).unwrap();
    let missed = league
        .league_phase
        .as_ref()
        .unwrap()
        .missed_editions
        .clone();
    assert_eq!(missed.len(), 1);
    assert_eq!(missed[0].season, 2026);
    assert_eq!(missed[0].draw_attempts, 2);
    assert!(missed[0].reason.contains("draw"), "{}", missed[0].reason);

    // A played edition replaced by the next is not a miss; a refused one after it is, and both stay.
    regenerate_for_season(&mut league, &undrawable_field(), 2028, opening(2028)).unwrap_err();
    regenerate_for_season(&mut league, &field(4), 2029, opening(2029)).unwrap();
    let seasons: Vec<u32> = league
        .league_phase
        .as_ref()
        .unwrap()
        .missed_editions
        .iter()
        .map(|missed| missed.season)
        .collect();
    assert_eq!(seasons, [2026, 2028]);
}

/// Given a refused edition before and after its authored opener
/// When it is asked whether it has missed its opener
/// Then before it, it is awaiting a retried draw; after it, it has missed its opener.
#[test]
fn a_refused_edition_awaits_its_opener_and_then_has_missed_it() {
    let mut league = competition(profiles::champions_league_2026());
    league.season_start_month = 9;
    league.season_start_day = 1;
    regenerate_for_season(&mut league, &undrawable_field(), 2026, opening(2026)).unwrap_err();

    let before = chrono::TimeZone::with_ymd_and_hms(&Utc, 2026, 8, 20, 0, 0, 0).unwrap();
    let after = chrono::TimeZone::with_ymd_and_hms(&Utc, 2026, 9, 10, 0, 0, 0).unwrap();
    assert!(!edition_has_missed_its_opener(&league, before));
    assert!(edition_has_missed_its_opener(&league, after));
}

/// Given a refused edition that has already been refused the most times the daily retry allows
/// When the daily retry runs
/// Then it does not draw again: the search is bounded, never one every day until the opener.
#[test]
fn the_daily_retry_stops_after_its_bound() {
    let mut game = world_with(competition(profiles::champions_league_2026()));
    game.competitions[0].season_start_month = 9;
    game.competitions[0].season_start_day = 1;
    game.competitions[0].season = 2027;
    regenerate_for_season(
        &mut game.competitions[0],
        &undrawable_field(),
        2027,
        opening(2027),
    )
    .unwrap_err();
    game.competitions[0]
        .league_phase
        .as_mut()
        .unwrap()
        .draw_attempts = MAX_DRAW_ATTEMPTS;
    let before = serde_json::to_string(&game.competitions[0]).unwrap();

    let retried = crate::turn::cup_renewal::retry_unmade_league_phases(&mut game, "2027-06-11");

    assert_eq!(retried, 0);
    assert_eq!(
        serde_json::to_string(&game.competitions[0]).unwrap(),
        before
    );
}

/// Given an edition whose draw was refused, saved and loaded again
/// When the daily retry runs before its opener, with a field that can now be drawn
/// Then the reloaded edition is drawn: a failed draw survives a save, with its error and its count.
#[test]
fn a_refused_draw_survives_a_save_and_is_retried_after_the_reload() {
    let mut game = world_with(competition(profiles::champions_league_2026()));
    game.competitions[0].season_start_month = 9;
    game.competitions[0].season_start_day = 1;
    regenerate_for_season(
        &mut game.competitions[0],
        &undrawable_field(),
        2027,
        opening(2027),
    )
    .unwrap_err();
    let saved = serde_json::to_string(&game.competitions[0]).unwrap();
    game.competitions[0] = serde_json::from_str(&saved).unwrap();
    let state = game.competitions[0].league_phase.as_ref().unwrap();
    assert_eq!(state.draw_attempts, 1);
    assert!(state.draw_error.is_some());
    game.competitions[0].participant_ids = field(1).seeding;

    let retried = crate::turn::cup_renewal::retry_unmade_league_phases(&mut game, "2027-06-11");

    assert_eq!(retried, 1);
    assert_eq!(game.competitions[0].fixtures.len(), 144);
    assert_eq!(
        edition_phase(&game.competitions[0]),
        EditionPhase::Scheduled
    );
}
