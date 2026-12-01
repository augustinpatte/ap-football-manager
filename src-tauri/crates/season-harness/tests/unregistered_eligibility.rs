//! An unregistered professional never plays, over a whole season of the real daily turn
//! (GAMEPLAY9 A3.4), and the manager's own list is never changed by the AI's reviews.

use domain::player::SquadRole;
use ofm_core::game::Game;
use season_harness::driver::{RunOptions, run_seasons};
use season_harness::eligibility::UnregisteredNeverPlay;
use season_harness::worlds::WorldSpec;

/// The manager's six best outfield players, left off his senior list: the strongest players of the
/// side, so that picking any of them would be the obvious thing for a careless selection to do.
fn leave_the_stars_off_the_list(game: &mut Game) -> Vec<String> {
    let user = game.manager.team_id.clone().expect("a club");
    let mut stars: Vec<(u8, String)> = game
        .players
        .iter()
        .filter(|p| {
            p.team_id.as_deref() == Some(user.as_str())
                && p.squad_role == SquadRole::Senior
                && p.position.to_group_position() != domain::player::Position::Goalkeeper
        })
        .map(|p| (p.ovr, p.id.clone()))
        .collect();
    stars.sort_by(|a, b| b.cmp(a));
    let ids: Vec<String> = stars.into_iter().take(6).map(|(_, id)| id).collect();
    for player in game.players.iter_mut().filter(|p| ids.contains(&p.id)) {
        player.squad_role = SquadRole::Unregistered;
    }
    let team = game.teams.iter_mut().find(|t| t.id == user).unwrap();
    for id in &ids {
        team.remove_player_references(id);
    }
    ids
}

/// Given the manager's club with its six best outfield players off the senior list
/// When a season is played through the real daily turn
/// Then none of them appears in any match line of his club, the watch saw many appearances, and
///      none was registered behind the manager's back by an AI review.
#[test]
fn six_stars_off_the_managers_list_never_play_and_are_never_registered_for_him() {
    let mut game = WorldSpec::gate(3).build().expect("the world builds");
    let stars = leave_the_stars_off_the_list(&mut game);
    let mut watch = UnregisteredNeverPlay::new(&game);

    run_seasons(&mut game, RunOptions::seasons(1), &mut watch).unwrap_or_else(|e| panic!("{e}"));

    assert!(
        watch.appearances_checked() > 500,
        "the watch saw only {} appearances",
        watch.appearances_checked()
    );
    assert!(
        watch.is_clean(),
        "an unregistered player played: {:?}",
        watch.violations().iter().take(5).collect::<Vec<_>>()
    );
    for id in &stars {
        // A player who retired in the season's turnover is archived and no longer in the list.
        let Some(player) = game.players.iter().find(|p| &p.id == id) else {
            continue;
        };
        assert!(
            player.retired
                || player.team_id.as_deref() != game.manager.team_id.as_deref()
                || player.squad_role == SquadRole::Unregistered,
            "{id} was registered without the manager"
        );
    }
}
