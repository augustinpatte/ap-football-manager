//! Scenario tests for the club's development readings. They call the real end-of-day observer on
//! a game state, and read back through the same query the profile uses.

use chrono::{TimeZone, Utc};
use domain::development_history::{ATTRIBUTE_ORDER, SampleKind};
use domain::manager::Manager;
use domain::player::{
    ActiveLoan, LoanTermsSource, PlayerMovementEntry, PlayerMovementKind, SquadRole,
};
use domain::team::Team;

use super::{observe_day, query_player_development};
use crate::clock::GameClock;
use crate::game::Game;

fn team(id: &str) -> Team {
    Team::new(
        id.into(),
        format!("{id} FC"),
        id.into(),
        "ENG".into(),
        "Town".into(),
        "Ground".into(),
        20_000,
    )
}

/// "mine": two seniors s1 (ovr 70) and s2 (ovr 60), an academy player "kid" (ovr 55, potential 90).
/// "rival": r1.
fn career() -> Game {
    let clock = GameClock::new(Utc.with_ymd_and_hms(2026, 8, 15, 12, 0, 0).unwrap());
    let mut manager = Manager::new(
        "boss".into(),
        "T".into(),
        "B".into(),
        "1980-01-01".into(),
        "England".into(),
    );
    manager.hire("mine".into());
    let mut players = Vec::new();
    for (id, club, ovr) in [
        ("s1", "mine", 70),
        ("s2", "mine", 60),
        ("kid", "mine", 55),
        ("r1", "rival", 65),
    ] {
        let mut p = crate::world::test_fixtures::player_at(id, club, "2029-06-30");
        p.ovr = ovr;
        p.potential = if id == "kid" { 90 } else { ovr };
        p.date_of_birth = if id == "kid" {
            "2009-03-01".into()
        } else {
            "1996-03-01".into()
        };
        if id == "kid" {
            p.squad_role = SquadRole::Youth;
        }
        players.push(p);
    }
    Game::new(
        clock,
        manager,
        vec![team("mine"), team("rival")],
        players,
        vec![],
        vec![],
    )
}

fn ovrs(game: &Game, id: &str) -> Vec<u8> {
    query_player_development(game, id)
        .unwrap()
        .samples
        .iter()
        .map(|s| s.ovr)
        .collect()
}

fn set(game: &mut Game, id: &str, f: impl FnOnce(&mut domain::player::Player)) {
    f(game.players.iter_mut().find(|p| p.id == id).unwrap());
}

/// Given the club's first look on an ordinary day
/// Then each of its own players is read once as a baseline, and a player of another club is not.
#[test]
fn the_first_look_reads_the_clubs_own_players_and_nobody_elses() {
    let mut game = career();
    observe_day(&mut game, "2026-08-15");
    observe_day(&mut game, "2026-08-15");
    for id in ["s1", "s2", "kid"] {
        let samples = query_player_development(&game, id).unwrap().samples;
        assert_eq!(samples.len(), 1, "{id}");
        assert_eq!(samples[0].kind, SampleKind::Baseline);
    }
    assert!(
        query_player_development(&game, "r1")
            .unwrap()
            .samples
            .is_empty()
    );
    assert_eq!(game.development.tracking_since, "2026-08-15");
}

/// Given a reading, and the player then improving
/// Then the reading keeps what was true that day, and the next month's shows the change; a reading is
/// assigned to the player it was taken of.
#[test]
fn a_reading_is_what_was_true_that_day_and_belongs_to_its_player() {
    let mut game = career();
    observe_day(&mut game, "2026-08-15");
    set(&mut game, "s1", |p| p.ovr = 73);
    set(&mut game, "s2", |p| p.ovr = 58);
    observe_day(&mut game, "2026-08-16");
    observe_day(&mut game, "2026-09-01");
    assert_eq!(ovrs(&game, "s1"), [70, 73]);
    assert_eq!(ovrs(&game, "s2"), [60, 58]);
    let latest = query_player_development(&game, "s1")
        .unwrap()
        .samples
        .pop()
        .unwrap();
    assert_eq!(latest.kind, SampleKind::Monthly);
    assert_eq!(latest.attributes.len(), ATTRIBUTE_ORDER.len());
}

/// Given days that are not the first of a month
/// Then nothing new is read, and a player who joins mid-month is read the day he arrives, with no
/// earlier reading made up for him.
#[test]
fn only_a_new_month_or_an_arrival_is_read_and_nothing_is_backfilled() {
    let mut game = career();
    observe_day(&mut game, "2026-08-15");
    for day in 16..=31 {
        observe_day(&mut game, &format!("2026-08-{day}"));
    }
    assert_eq!(ovrs(&game, "s1").len(), 1);
    let mut signing = crate::world::test_fixtures::player_at("new", "mine", "2029-06-30");
    signing.ovr = 66;
    game.players.push(signing);
    observe_day(&mut game, "2026-09-10");
    let samples = query_player_development(&game, "new").unwrap().samples;
    assert_eq!(samples.len(), 1);
    assert_eq!(
        (samples[0].kind, samples[0].date.as_str()),
        (SampleKind::Arrival, "2026-09-10")
    );
}

/// Given a player of the club on loan elsewhere, and one on loan to it
/// Then the first is still read (his contract is the club's, and he is marked on loan) and the
/// second is not (his development is not the club's to keep).
#[test]
fn an_owned_loanee_is_read_and_a_borrowed_player_is_not() {
    let mut game = career();
    let loan = |parent: &str, to: &str| ActiveLoan {
        parent_team_id: parent.into(),
        loan_team_id: to.into(),
        loan_team_name: None,
        start_date: "2026-07-01".into(),
        end_date: "2027-06-30".into(),
        wage_contribution_pct: 50,
        buy_option_fee: None,
        loan_start_minutes: 0,
        loan_start_appearances: 0,
        development_reported_minutes: 0,
        development_reported_appearances: 0,
        terms_source: LoanTermsSource::Agreed,
        return_place_held: true,
    };
    set(&mut game, "s2", |p| {
        p.team_id = Some("rival".into());
        p.active_loan = Some(loan("mine", "rival"));
    });
    set(&mut game, "r1", |p| {
        p.team_id = Some("mine".into());
        p.active_loan = Some(loan("rival", "mine"));
    });
    observe_day(&mut game, "2026-08-15");
    let s2 = query_player_development(&game, "s2").unwrap();
    assert!(s2.owned_now);
    assert!(s2.samples[0].on_loan && s2.samples[0].club_id == "rival");
    assert!(
        query_player_development(&game, "r1")
            .unwrap()
            .samples
            .is_empty()
    );
}

/// Given a player sold after being read
/// Then his readings stay, he is no longer owned, and nothing more is read for him.
#[test]
fn a_sold_player_keeps_his_readings_and_gets_no_more() {
    let mut game = career();
    observe_day(&mut game, "2026-08-15");
    set(&mut game, "s1", |p| p.team_id = Some("rival".into()));
    observe_day(&mut game, "2026-09-01");
    let s1 = query_player_development(&game, "s1").unwrap();
    assert!(!s1.owned_now);
    assert_eq!(s1.samples.len(), 1);
}

/// Given the season's statistics reset (a new season) before a reading
/// Then the reading shows the new season's zeros as the season to date, never the old figures, and
/// the minutes already played are in the reading before the reset.
#[test]
fn a_reading_after_a_season_reset_shows_the_new_season_not_the_old() {
    let mut game = career();
    set(&mut game, "s1", |p| {
        p.stats.minutes_played = 2_700;
        p.stats.appearances = 30;
        p.stats.injured_days = 12;
    });
    observe_day(&mut game, "2026-06-01");
    set(&mut game, "s1", |p| p.stats = Default::default());
    observe_day(&mut game, "2026-07-01");
    let samples = query_player_development(&game, "s1").unwrap().samples;
    assert_eq!(
        samples
            .iter()
            .map(|s| (
                s.season_minutes,
                s.season_appearances,
                s.season_injured_days
            ))
            .collect::<Vec<_>>(),
        [(2_700, 30, 12), (0, 0, 0)]
    );
}

/// Given an academy player whose true ceiling is far above his rating
/// Then no reading carries a potential, the staff's assessment is kept only for a youngster, and a
/// senior over the age limit has none.
#[test]
fn a_reading_never_carries_the_ceiling_only_the_staffs_assessment() {
    let mut game = career();
    observe_day(&mut game, "2026-08-15");
    let kid = query_player_development(&game, "kid")
        .unwrap()
        .samples
        .pop()
        .unwrap();
    let json = serde_json::to_string(&kid).unwrap();
    assert!(!json.contains("potential"), "{json}");
    let (low, high) = kid.assessed_ceiling.expect("the staff assess a youngster");
    assert!(low <= high && kid.youth);
    assert_eq!(
        query_player_development(&game, "s1").unwrap().samples[0].assessed_ceiling,
        None
    );
}

/// Given the whole game
/// When a day is observed
/// Then nothing but the readings changes.
#[test]
fn observing_changes_nothing_but_the_readings() {
    let mut game = career();
    observe_day(&mut game, "2026-08-15");
    let mut before = game.clone();
    before.development = Default::default();
    observe_day(&mut game, "2026-09-01");
    let mut after = game.clone();
    after.development = Default::default();
    assert_eq!(
        serde_json::to_string(&before).unwrap(),
        serde_json::to_string(&after).unwrap()
    );
}

/// Given a retired player and an unknown id
/// Then the retired player's readings are answered and an unknown id has none.
#[test]
fn a_retired_player_still_has_his_readings() {
    let mut game = career();
    observe_day(&mut game, "2026-08-15");
    set(&mut game, "s2", |p| p.retired = true);
    crate::retirees::archive_retired_players(&mut game, "2027-06-30", 2026);
    let answer = query_player_development(&game, "s2").unwrap();
    assert!(answer.retired && !answer.owned_now);
    assert_eq!(answer.samples.len(), 1);
    assert!(query_player_development(&game, "nobody").is_none());
}

/// Given the copy that goes to the screens
/// Then it carries no readings.
#[test]
fn the_wire_copy_carries_no_readings() {
    let mut game = career();
    observe_day(&mut game, "2026-08-15");
    assert_eq!(game.ui_clone().development.total(), 0);
    assert!(game.development.total() > 0);
}

fn move_to(
    game: &mut Game,
    id: &str,
    date: &str,
    kind: PlayerMovementKind,
    (from, to): (&str, &str),
) {
    set(game, id, |p| {
        p.record_movement(PlayerMovementEntry {
            from_team_id: Some(from.into()),
            to_team_id: Some(to.into()),
            ..PlayerMovementEntry::new(date, kind)
        })
        .expect("recorded");
        p.team_id = Some(to.into());
    });
}

/// Given a player sold and signed again a fortnight later, mid-month
/// When the day he returns is observed
/// Then that day gets an arrival reading, so the new stint is observable from its first day; the
///   weeks he was not the club's have no reading, and the gap is a gap.
#[test]
fn a_player_who_is_signed_again_is_read_on_the_day_he_returns() {
    let mut game = career();
    observe_day(&mut game, "2026-08-15");
    move_to(
        &mut game,
        "s1",
        "2026-09-05",
        PlayerMovementKind::PermanentTransfer,
        ("mine", "rival"),
    );
    observe_day(&mut game, "2026-09-05");
    observe_day(&mut game, "2026-09-12");
    move_to(
        &mut game,
        "s1",
        "2026-09-20",
        PlayerMovementKind::PermanentTransfer,
        ("rival", "mine"),
    );
    observe_day(&mut game, "2026-09-20");

    let samples = query_player_development(&game, "s1").unwrap().samples;
    let kinds: Vec<(&str, SampleKind)> =
        samples.iter().map(|s| (s.date.as_str(), s.kind)).collect();
    assert_eq!(
        kinds,
        [
            ("2026-08-15", SampleKind::Baseline),
            ("2026-09-20", SampleKind::Arrival)
        ]
    );
}

/// Given a player sold and signed back on one day, between two of the club's readings
/// When that day ends
/// Then he has an arrival reading that day: the round trip is a new stint even though the next
///   day's squad looks as it did before, and the chart breaks there.
#[test]
fn a_player_sold_and_signed_back_the_same_day_is_read_that_evening() {
    let mut game = career();
    observe_day(&mut game, "2026-08-15");
    for (from, to) in [("mine", "rival"), ("rival", "mine")] {
        move_to(
            &mut game,
            "s1",
            "2026-08-20",
            PlayerMovementKind::PermanentTransfer,
            (from, to),
        );
    }
    observe_day(&mut game, "2026-08-20");

    let samples = query_player_development(&game, "s1").unwrap().samples;
    let kinds: Vec<(&str, SampleKind)> =
        samples.iter().map(|s| (s.date.as_str(), s.kind)).collect();
    assert_eq!(
        kinds,
        [
            ("2026-08-15", SampleKind::Baseline),
            ("2026-08-20", SampleKind::Arrival)
        ]
    );
}

/// Given a player who renews, goes on loan and comes back (the club never changed)
/// Then none of that is an arrival: he is read monthly and no new stint is announced.
#[test]
fn a_renewal_and_a_loan_are_not_arrivals() {
    let mut game = career();
    observe_day(&mut game, "2026-08-15");
    move_to(
        &mut game,
        "s2",
        "2026-09-03",
        PlayerMovementKind::Renewal,
        ("mine", "mine"),
    );
    move_to(
        &mut game,
        "s2",
        "2026-09-04",
        PlayerMovementKind::LoanReturn,
        ("rival", "mine"),
    );
    observe_day(&mut game, "2026-09-04");
    observe_day(&mut game, "2026-10-01");
    let kinds: Vec<SampleKind> = query_player_development(&game, "s2")
        .unwrap()
        .samples
        .iter()
        .map(|s| s.kind)
        .collect();
    assert_eq!(kinds, [SampleKind::Baseline, SampleKind::Monthly]);
}
