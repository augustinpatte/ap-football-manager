//! The academy staff's estimate of a ceiling: what it promises and what it does not.

use chrono::{TimeZone, Utc};
use domain::manager::Manager;
use domain::player::Player;
use domain::team::Team;

use super::*;
use crate::clock::GameClock;

fn game_with(players: Vec<Player>) -> Game {
    let clock = GameClock::new(Utc.with_ymd_and_hms(2026, 8, 1, 12, 0, 0).unwrap());
    let mut manager = Manager::new(
        "m".into(),
        "T".into(),
        "M".into(),
        "1980-01-01".into(),
        "England".into(),
    );
    manager.hire("mine".into());
    let team = Team::new(
        "mine".into(),
        "Mine".into(),
        "MIN".into(),
        "ENG".into(),
        "T".into(),
        "G".into(),
        1,
    );
    Game::new(clock, manager, vec![team], players, vec![], vec![])
}

fn youngster(id: &str, ovr: u8, potential: u8) -> Player {
    let mut p = crate::world::test_fixtures::player_at(id, "mine", "2030-06-30");
    p.ovr = ovr;
    p.potential = potential;
    p.date_of_birth = "2008-03-01".into();
    p
}

fn lens(game: &Game, rating: f64) -> AcademyLens<'_> {
    AcademyLens {
        game,
        team_id: "mine".into(),
        youth_rating: rating,
        tier: Tier::of(rating),
        epoch: "2026-07-01".into(),
    }
}

/// Given the three departments
/// Then a better one is wrong by less and is trusted more, with the cut-offs where they were.
#[test]
fn a_better_department_reads_with_less_error() {
    assert!(
        Tier::Strong.sigma() < Tier::Average.sigma() && Tier::Average.sigma() < Tier::Weak.sigma()
    );
    assert!(Tier::Strong.band_width() < Tier::Average.band_width());
    assert!(Tier::Average.band_width() < Tier::Weak.band_width());
    assert_eq!(Tier::of(70.0), Tier::Strong);
    assert_eq!(Tier::of(69.9), Tier::Average);
    assert_eq!(Tier::of(50.0), Tier::Average);
    assert_eq!(Tier::of(49.9), Tier::Weak);
    assert_eq!(
        (
            Tier::Weak.confidence(),
            Tier::Average.confidence(),
            Tier::Strong.confidence()
        ),
        (Confidence::Low, Confidence::Moderate, Confidence::High)
    );
}

/// Given many youngsters and each department
/// When their ceilings are assessed
/// Then each range is an 80% interval (the truth is inside it between 75% and 90% of the time, not
/// always), the staff over- and underestimate about equally, and a better department misses by less.
#[test]
fn an_assessment_can_be_wrong_and_is_calibrated() {
    let players: Vec<Player> = (0..3000)
        .map(|n| youngster(&format!("y{n}"), 50, 55 + (n % 35) as u8))
        .collect();
    let game = game_with(players);
    let mut previous_error = f64::MAX;
    for rating in [30.0, 60.0, 85.0].iter().rev() {
        let lens = lens(&game, *rating);
        let (mut inside, mut over, mut error) = (0usize, 0usize, 0.0);
        for p in &game.players {
            let range = lens.ceiling_range_of(p).unwrap();
            let truth = p.potential.max(p.ovr);
            inside += usize::from(range.contains(truth));
            over += usize::from(f64::from(range.mid()) > f64::from(truth));
            error += (f64::from(range.mid()) - f64::from(truth)).abs();
        }
        let n = game.players.len() as f64;
        let coverage = inside as f64 / n;
        assert!(
            (0.75..=0.92).contains(&coverage),
            "rating {rating}: coverage {coverage}"
        );
        assert!(
            coverage < 0.95,
            "an assessment that is never wrong is not an estimate"
        );
        let share_over = over as f64 / n;
        assert!(
            (0.40..=0.60).contains(&share_over),
            "rating {rating}: over {share_over}"
        );
        // The strong department comes first in this order: each later one misses by more.
        assert!(error / n > 0.0);
        assert!(
            previous_error == f64::MAX || error / n > previous_error,
            "{rating}"
        );
        previous_error = error / n;
    }
}

/// Given one player read twice, and then after his rating has moved
/// Then the reading is the same each time (it is not redrawn), apart from the floor under his own
/// rating, and the department's exact rating inside its tier changes nothing.
#[test]
fn an_assessment_is_stable_and_does_not_move_inside_a_tier() {
    let mut game = game_with(vec![youngster("y", 52, 78)]);
    let first = lens(&game, 72.0)
        .ceiling_range_of(&game.players[0])
        .unwrap();
    assert_eq!(
        first,
        lens(&game, 72.0)
            .ceiling_range_of(&game.players[0])
            .unwrap()
    );
    assert_eq!(
        first,
        lens(&game, 99.0)
            .ceiling_range_of(&game.players[0])
            .unwrap()
    );
    game.players[0].ovr = 55;
    let after = lens(&game, 72.0)
        .ceiling_range_of(&game.players[0])
        .unwrap();
    assert_eq!(
        (after.low, after.high),
        (first.low.max(55), first.high.max(first.low.max(55)))
    );
}

/// Given the same player read by a strong and by a weak department
/// Then the two readings are independent draws, so changing staff and reading again can never be
/// solved against the first reading for the true ceiling.
#[test]
fn a_new_tier_is_a_new_independent_reading_not_the_same_error_rescaled() {
    // If the error were shared and only rescaled, (x_weak - x_strong) / (sigma_weak - sigma_strong)
    // would recover it, and the ceiling with it. Over many players, that recovered "error" must not
    // agree with the truth.
    let players: Vec<Player> = (0..2000)
        .map(|n| youngster(&format!("y{n}"), 45, 60 + (n % 30) as u8))
        .collect();
    let game = game_with(players);
    let strong = lens(&game, 90.0);
    let weak = lens(&game, 20.0);
    let (mut solved_exactly, mut n) = (0usize, 0usize);
    for p in &game.players {
        let (a, b) = (
            strong.ceiling_range_of(p).unwrap(),
            weak.ceiling_range_of(p).unwrap(),
        );
        let (sa, sb) = (Tier::Strong.sigma() * 1.35, Tier::Weak.sigma() * 1.35);
        let solved = (sb * f64::from(a.mid()) - sa * f64::from(b.mid())) / (sb - sa);
        n += 1;
        if (solved - f64::from(p.potential)).abs() < 1.0 {
            solved_exactly += 1;
        }
    }
    // Under independence the "solved" figure is still a noisy estimate: right to within a point
    // only occasionally, nowhere near always.
    assert!(
        (solved_exactly as f64 / n as f64) < 0.35,
        "{solved_exactly}/{n}"
    );
}

/// Given a player who is not the club's
/// Then the academy has no assessment of him.
#[test]
fn a_stranger_is_not_assessed() {
    let mut stranger = youngster("s", 50, 70);
    stranger.team_id = Some("away".into());
    let game = game_with(vec![stranger]);
    assert!(
        lens(&game, 80.0)
            .ceiling_range_of(&game.players[0])
            .is_none()
    );
}

/// Given a youngster already at his ceiling
/// Then the range never starts under his own rating, and is not a number.
#[test]
fn the_range_never_starts_below_the_players_own_rating() {
    let game = game_with(vec![youngster("y", 70, 70)]);
    let range = lens(&game, 90.0)
        .ceiling_range_of(&game.players[0])
        .unwrap();
    assert!(range.low >= 70 && range.high >= range.low);
}
