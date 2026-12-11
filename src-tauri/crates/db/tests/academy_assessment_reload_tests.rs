//! What the youth staff tell the manager of an academy player's ceiling, saved to a real `.db` file
//! and read back by a fresh `SaveManager`: the assessment is a pure function of what the save
//! holds, so it must read the same after a reload, while the save keeps the exact ceiling the
//! development model needs.

#[path = "../../ofm_core/tests/market_fixtures/mod.rs"]
#[expect(
    dead_code,
    reason = "a shared fixture: this file uses only part of it; owner=#589"
)]
mod market_fixtures;

use db::save_manager::SaveManager;
use domain::player::SquadRole;
use domain::staff::{Staff, StaffAttributes, StaffPost};
use market_fixtures::{game_with, rated_player};
use ofm_core::academy_review::academy_review;
use ofm_core::game::Game;
use ofm_core::rating_view::RatingView;

/// The manager's club with three academy players: two whose true ceilings (62 and 71) fall in one
/// assessment band and one far above (90). No youth staff, so the bands are the widest.
fn academy_career() -> Game {
    let mut game = game_with(rated_player("2000-01-01", 70));
    for (id, ovr, ceiling) in [("kid-low", 50, 62), ("kid-high", 50, 71), ("star", 55, 90)] {
        let mut kid = rated_player("2008-01-01", ovr);
        kid.id = id.to_string();
        kid.team_id = Some("team-1".to_string());
        kid.squad_role = SquadRole::Youth;
        kid.ovr = ovr;
        kid.potential = ceiling;
        game.players.push(kid);
    }
    game
}

fn ceiling_of(game: &Game, id: &str) -> (u8, u8) {
    let review = academy_review(game).expect("the manager has a club");
    let row = review
        .rows
        .iter()
        .find(|row| row.player_id == id)
        .expect("an academy row");
    match row.ceiling {
        RatingView::Estimate { low, high, .. } => (low, high),
        ref other => panic!("an assessed band, not {other:?}"),
    }
}

/// Every academy row's assessed ceiling and the department's summary, as the screens receive them.
fn assessments(game: &Game) -> (Vec<(String, serde_json::Value)>, serde_json::Value) {
    let review = academy_review(game).expect("the manager has a club");
    let rows = review
        .rows
        .iter()
        .map(|row| {
            (
                row.player_id.clone(),
                serde_json::to_value(&row.ceiling).expect("a ceiling serializes"),
            )
        })
        .collect();
    (
        rows,
        serde_json::to_value(&review.summary).expect("a summary serializes"),
    )
}

fn saved_and_loaded(game: &Game, dir: &std::path::Path, name: &str) -> Game {
    let saves = dir.join("saves");
    let id = SaveManager::init(&saves)
        .unwrap()
        .create_save(game, name)
        .unwrap();
    SaveManager::init(&saves).unwrap().load_game(&id).unwrap()
}

/// Given an academy of three players saved to disk and loaded by a fresh save manager
/// When the assessments are read before and after, and the loaded game is saved and loaded again
/// Then every ceiling estimate and the youth summary are identical across the reload (the estimate
///      is a function of the player, the club, the tier and the season, so nothing is redrawn), the
///      whole review is identical across the second reload, and the save still holds each player's
///      exact potential (which the estimate need not contain).
///
/// (The whole review is not compared with the unsaved game: the fixture's legacy depth positions
/// are rewritten on load, which moves the squad cover and so the verdicts, not the assessments.)
#[test]
fn the_assessments_survive_a_save_and_a_reload_and_the_save_keeps_the_truth() {
    let game = academy_career();
    assert_ne!(ceiling_of(&game, "kid-low"), ceiling_of(&game, "star"));
    let dir = tempfile::tempdir().unwrap();

    let reloaded = saved_and_loaded(&game, dir.path(), "Academy");

    assert_eq!(assessments(&game), assessments(&reloaded));
    for (id, ceiling) in [("kid-low", 62), ("kid-high", 71), ("star", 90)] {
        let stored = reloaded.players.iter().find(|p| p.id == id).unwrap();
        assert_eq!(
            stored.potential, ceiling,
            "{id}: the save must keep the exact ceiling"
        );
        let (low, high) = ceiling_of(&reloaded, id);
        assert_eq!(
            (low, high),
            ceiling_of(&game, id),
            "{id}: the estimate is not redrawn by a reload"
        );
        assert!(low <= high && high <= 99);
    }
    let again = saved_and_loaded(&reloaded, dir.path(), "Academy again");
    let first = serde_json::to_string(&academy_review(&reloaded).unwrap()).unwrap();
    let second = serde_json::to_string(&academy_review(&again).unwrap()).unwrap();
    assert_eq!(first, second);
    assert!(!first.contains("\"potential\""), "{first}");
}

fn head_of_youth(level: u8) -> Staff {
    let mut staff = Staff::new(
        "head-of-youth".to_string(),
        "Y".to_string(),
        "H".to_string(),
        "1975-01-01".to_string(),
        StaffPost::HeadOfYouth.role(),
        StaffAttributes {
            coaching: level,
            judging_ability: level,
            judging_potential: level,
            physiotherapy: level,
        },
    );
    staff.specialization = StaffPost::HeadOfYouth.specialization();
    staff.post = Some(StaffPost::HeadOfYouth);
    staff.team_id = Some("team-1".to_string());
    staff
}

/// Given a club with a strong head of youth, saved to disk and loaded by a fresh save manager
/// When the assessments are read before and after
/// Then the department is the strong tier both times (the staff and their post survive the save),
///      reads the same estimates, the nominal range is narrower than a weak department's, and the
///      summary says the department has staff.
#[test]
fn a_strong_youth_department_still_reads_a_narrow_estimate_after_a_reload() {
    let mut game = academy_career();
    game.staff.push(head_of_youth(90));
    let dir = tempfile::tempdir().unwrap();

    let reloaded = saved_and_loaded(&game, dir.path(), "Academy staffed");

    assert_eq!(assessments(&game), assessments(&reloaded));
    let summary = academy_review(&reloaded).unwrap().summary.unwrap();
    assert!(summary.coaching.has_staff);
    let bare = academy_review(&saved_and_loaded(
        &academy_career(),
        dir.path(),
        "Academy bare",
    ))
    .unwrap()
    .summary
    .unwrap();
    assert!(summary.coaching.band_width < bare.coaching.band_width);
    assert_eq!(summary.coaching.band_width, 8);
}
