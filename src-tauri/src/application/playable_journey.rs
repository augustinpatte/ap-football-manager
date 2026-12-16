//! The playable-career journey, driven through the same application-layer functions the Tauri
//! commands call (no window, no IPC): choose a squad and tactics, advance the calendar, play the
//! user's match, bid for a player, answer the assistant, save, reload and play on.
//!
//! This is a backend integration test of the journey's seams. It is **not** a GUI test: nothing
//! here renders a component or clicks a button, and it says nothing about whether a screen is
//! usable (see `docs/validation/manual-gui-acceptance-checklist.md`).

use db::save_manager::SaveManager;
use domain::delegation::{DelegationMode, ProposalAction};
use domain::player::Player;
use domain::stats::StatsState;
use ofm_core::end_of_season::is_season_complete;
use ofm_core::game::Game;
use ofm_core::interactive_match::{AdvanceRequest, AdvanceTarget, StopReason};
use ofm_core::state::StateManager;
use season_harness::fingerprint::{fingerprint, first_difference};
use season_harness::worlds::WorldSpec;
use tempfile::TempDir;

use crate::application::career::install_career;
use crate::application::interactive_match::{
    advance_interactive_match_internal, finish_interactive_match_internal, restore_saved_match,
    start_interactive_match_internal,
};
use crate::application::saving::persist_active_game;
use crate::application::time_advancement::advance_time_with_mode;
use crate::commands::scouting::{
    get_academy_review_internal, get_scouting_dossier_internal, shortlist_player_internal,
};
use crate::commands::season::advance_to_next_season_internal;
use crate::commands::squad::{
    apply_tactic_preset_internal, set_formation_internal, set_player_squad_role_internal,
    set_starting_xi_internal,
};
use crate::commands::staff::set_mode;
use crate::commands::transfers::make_transfer_bid_internal;
use crate::commands::util::mutate_active_game;

const SEED: u64 = 1;
/// More days than any season has, so a loop that never finds its target fails instead of hanging.
const DAY_GUARD: u32 = 460;
/// Stretches of play one match may take before the test calls it hung (a match is a handful of requests).
const MATCH_GUARD: u32 = 500;

/// One career on disk: the state a player's session holds, and the folder their saves live in.
struct Session {
    state: StateManager,
    saves: SaveManager,
    dir: TempDir,
}

impl Session {
    /// A new career with a generated world and the first save, as "new game" leaves it.
    fn begin() -> Self {
        let game = WorldSpec::gate(SEED).build().expect("a generated world");
        let dir = tempfile::tempdir().expect("a temporary folder");
        let mut saves = SaveManager::init(dir.path()).expect("a save folder");
        let save_id = saves
            .create_save_with_stats(&game, &StatsState::default(), "journey")
            .expect("the opening save");
        let state = StateManager::new();
        install_career(&state, game, StatsState::default(), Some(save_id));
        Self { state, saves, dir }
    }

    fn game(&self) -> Game {
        self.state.get_game(|g| g.clone()).expect("an active game")
    }

    /// The save button, then closing the session and opening the save again as "load game" does.
    /// Returns the game exactly as the file held it, before the load command's own refresh.
    fn save_close_and_reopen(&mut self) -> Game {
        persist_active_game(&self.state, &mut self.saves).expect("the save succeeds");
        let save_id = self.state.get_save_id().expect("the career has a save");
        let before = fingerprint(&self.game());
        let mut reopened_saves = SaveManager::init(self.dir.path()).expect("the folder reopens");
        let stored = reopened_saves.load_game(&save_id).expect("the save loads");
        let after = fingerprint(&stored);
        assert!(
            before == after,
            "the reloaded career differs from the saved one: {}",
            first_difference(&before, &after)
        );
        let stats = reopened_saves
            .load_stats_state(&save_id)
            .expect("stats load");
        let mut installed = stored.clone();
        ofm_core::ai_hiring::seed_ai_managers(&mut installed);
        ofm_core::season_context::refresh_game_context(&mut installed);
        let state = StateManager::new();
        install_career(&state, installed, stats, Some(save_id));
        self.state = state;
        self.saves = reopened_saves;
        stored
    }
}

fn user_team_id(game: &Game) -> String {
    game.manager
        .team_id
        .clone()
        .expect("the manager has a club")
}

fn user_squad(game: &Game) -> Vec<&Player> {
    let team = user_team_id(game);
    game.players
        .iter()
        .filter(|p| p.team_id.as_deref() == Some(team.as_str()))
        .collect()
}

/// Matches the club's own table rows say it has played, summed over its competitions. Friendlies
/// and cups do not count for a table, so this is not "matches played".
fn own_played(game: &Game) -> u32 {
    let team = user_team_id(game);
    game.competitions
        .iter()
        .flat_map(|c| c.standings.iter())
        .filter(|s| s.team_id == team)
        .map(|s| s.played)
        .sum()
}

/// The club's fixtures that carry a result, in every competition and friendly.
fn own_completed(game: &Game) -> usize {
    let team = user_team_id(game);
    game.competitions
        .iter()
        .flat_map(|c| c.fixtures.iter())
        .filter(|f| f.home_team_id == team || f.away_team_id == team)
        .filter(|f| f.status == domain::league::FixtureStatus::Completed && f.result.is_some())
        .count()
}

/// A full eleven for `formation`, in slot order: for each slot, the playable player who fits it
/// best among those not yet used. Slot geometry and fit are the backend's own
/// (`player_rating`), so the eleven is one a manager could have set by hand.
fn eleven_for(game: &Game, formation: &str) -> Vec<String> {
    use ofm_core::player_rating::{effective_rating_for_assignment, formation_slots};
    let squad = user_squad(game);
    let mut eleven: Vec<String> = Vec::new();
    for slot in formation_slots(formation) {
        let best = squad
            .iter()
            .filter(|p| p.can_play() && !eleven.contains(&p.id))
            .max_by(|a, b| {
                effective_rating_for_assignment(a, &slot)
                    .total_cmp(&effective_rating_for_assignment(b, &slot))
            })
            .expect("the squad can fill the formation");
        eleven.push(best.id.clone());
    }
    eleven
}

/// Advances one day at a time in `mode` until the user's match is the day's action.
fn advance_until_user_match(state: &StateManager, mode: &str) {
    for _ in 0..DAY_GUARD {
        let response = advance_time_with_mode(state, mode).expect("a day advances");
        if response.action == "live_match" {
            return;
        }
    }
    panic!("no user match in {DAY_GUARD} days");
}

fn play_interactive_match(state: &StateManager) {
    start_interactive_match_internal(state).expect("the interactive match starts");
    let mut ended = false;
    for _ in 0..MATCH_GUARD {
        let out = advance_interactive_match_internal(
            state,
            AdvanceRequest {
                target: AdvanceTarget::ToEnd,
                stop_at_key_events: false,
            },
            0,
            false,
        )
        .expect("the match advances");
        if out.stop == StopReason::Finished {
            ended = true;
            break;
        }
    }
    assert!(
        ended,
        "the match never reached full time in {MATCH_GUARD} stretches"
    );
    finish_interactive_match_internal(state).expect("the match is finalised");
}

/// The journey is about the season's bookkeeping, not about the board's verdict on a season the
/// assistant played for him: whether this seeded club does well enough to keep its manager is the
/// world's doing (any change to results or to the market re-rolls it), and a sacking would leave
/// the rest of the scenario meaningless, a season included that never counts as complete.
fn keep_the_board_content(state: &StateManager) {
    mutate_active_game(state, |game| {
        game.manager.satisfaction = 90;
        game.manager.fan_approval = 90;
        Ok(())
    })
    .expect("the board is content");
}

/// Plays days in `delegate` mode until the season is complete.
fn play_season_delegated(state: &StateManager) {
    for day in 1..=DAY_GUARD {
        if state.get_game(is_season_complete).expect("an active game") {
            return;
        }
        keep_the_board_content(state);
        advance_time_with_mode(state, "delegate")
            .unwrap_or_else(|error| panic!("day {day} of the season failed: {error}"));
    }
    panic!("the season did not complete in {DAY_GUARD} days");
}

/// Given a new career,
/// When the manager picks a formation and a preset, then swaps a bench player into the eleven,
/// Then the club holds exactly those choices, and they are still there after the save is closed and
///      reopened.
#[test]
fn squad_and_tactic_choices_are_kept_and_survive_a_reload() {
    let mut session = Session::begin();
    apply_tactic_preset_internal(&session.state, "4-3-3", "HighPress").expect("a preset applies");
    let game = session.game();
    let mut eleven = eleven_for(&game, "4-3-3");
    set_starting_xi_internal(&session.state, eleven.clone()).expect("an eleven is set");
    let squad = user_squad(&game);
    let (slot, bench_player) = eleven
        .iter()
        .enumerate()
        .find_map(|(slot, id)| {
            let starter = squad.iter().find(|p| &p.id == id)?;
            squad
                .iter()
                .find(|p| p.position == starter.position && p.can_play() && !eleven.contains(&p.id))
                .map(|bench| (slot, bench.id.clone()))
        })
        .expect("a bench player shares a position with a starter");
    eleven[slot] = bench_player;
    set_starting_xi_internal(&session.state, eleven.clone()).expect("the swap is saved");

    let stored = session.save_close_and_reopen();
    let team = stored
        .teams
        .iter()
        .find(|t| t.id == user_team_id(&stored))
        .unwrap();
    assert_eq!(team.formation, "4-3-3");
    assert_eq!(team.play_style, domain::team::PlayStyle::HighPress);
    assert_eq!(team.starting_xi_ids, eleven, "the swap holds its slot");
}

/// Given a formation the game does not know,
/// When the manager sets it,
/// Then it is refused with a translation key and the club's formation is untouched.
#[test]
fn an_unknown_formation_is_refused_without_changing_the_club() {
    let session = Session::begin();
    let before = session.game();
    let error = set_formation_internal(&session.state, "9-9-9").expect_err("refused");
    assert!(error.starts_with("be.error."), "{error}");
    let after = session.game();
    let formation = |g: &Game| {
        g.teams
            .iter()
            .find(|t| t.id == user_team_id(g))
            .unwrap()
            .formation
            .clone()
    };
    assert_eq!(formation(&before), formation(&after));
}

/// Given the day of the user's match, started live,
/// When the calendar is advanced again, or the match is finished twice,
/// Then the second advance and the second finish are refused, and the match counts once in the
///      club's results.
#[test]
fn a_live_match_cannot_be_advanced_past_or_finalised_twice() {
    let session = Session::begin();
    advance_until_user_match(&session.state, "live");
    let completed_before = own_completed(&session.game());

    let blocked = advance_time_with_mode(&session.state, "live").expect_err("advance refused");
    assert_eq!(blocked, "be.error.liveMatch.inProgress");

    play_interactive_match(&session.state);
    assert_eq!(own_completed(&session.game()), completed_before + 1);
    finish_interactive_match_internal(&session.state).expect_err("a second finish is refused");
    assert_eq!(own_completed(&session.game()), completed_before + 1);
}

/// Given the day of the user's match, with the match delegated to the simulation,
/// When the days are advanced one at a time,
/// Then the match is finalised inside that one advance (one more result for the club, no live
///      session left open) and no other day adds a result for the club.
#[test]
fn a_delegated_match_day_finalises_the_match_once() {
    let session = Session::begin();
    let mut results_seen = 0;
    for _ in 0..DAY_GUARD {
        let before = own_completed(&session.game());
        advance_time_with_mode(&session.state, "delegate").expect("a day advances");
        let gained = own_completed(&session.game()) - before;
        assert!(gained <= 1, "a club cannot play twice in a day");
        assert!(
            session.state.with_live_match(|_| ()).is_none(),
            "a live session was left open"
        );
        results_seen += gained;
        if results_seen == 2 {
            return;
        }
    }
    panic!("fewer than two user matches in {DAY_GUARD} days");
}

/// Given a listed player at another club and a fee the club can afford,
/// When the manager bids, the clubs agree, and the calendar reaches the registration date,
/// Then the player is at the club only from that date (not before), the squad grew by one and the
///      club paid no more than the fee plus a wage-sized margin.
#[test]
fn a_transfer_is_scheduled_on_acceptance_and_completes_on_its_registration_date() {
    let session = Session::begin();
    let game = session.game();
    let user = user_team_id(&game);
    let cash = |g: &Game| g.teams.iter().find(|t| t.id == user).unwrap().finance;
    let (cash_before, squad_before) = (cash(&game), user_squad(&game).len());
    let AgreedSigning {
        player_id: target,
        fee,
        registration_date: date,
    } = agree_a_signing(&session);

    let at_club = |g: &Game| user_squad(g).iter().any(|p| p.id == target);
    let today = |g: &Game| g.clock.current_date.format("%Y-%m-%d").to_string();
    let on_acceptance = session.game();
    assert!(
        date > today(&on_acceptance),
        "the deal is registered on a later day ({date})"
    );
    assert!(
        !at_club(&on_acceptance),
        "the player joined before his registration date"
    );
    for _ in 0..30 {
        if at_club(&session.game()) {
            break;
        }
        advance_time_with_mode(&session.state, "delegate").expect("a day advances");
    }
    let after = session.game();
    assert!(
        at_club(&after),
        "the player never arrived (registration date {date})"
    );
    assert!(
        today(&after) >= date,
        "the player arrived on {} before his registration date {date}",
        today(&after)
    );
    assert_eq!(
        user_squad(&after).len(),
        squad_before + 1,
        "exactly one player arrived"
    );
    assert!(
        cash(&after) < cash_before,
        "the signing cost the club nothing"
    );
    assert!(
        cash_before - cash(&after) <= (fee as i64) * 2,
        "the club paid far more than the fee"
    );
}

/// Given a fee larger than the club's transfer budget,
/// When the manager bids,
/// Then the bid is refused with a translation key and the club's books and squad are untouched.
#[test]
fn a_bid_above_the_transfer_budget_is_refused_and_changes_nothing() {
    use domain::transfer_terms::TransferTerms;

    let session = Session::begin();
    let before = session.game();
    let user = user_team_id(&before);
    let team = before.teams.iter().find(|t| t.id == user).unwrap();
    let fee = (team.transfer_budget.max(0) as u64) + 1_000_000;
    let target = before
        .players
        .iter()
        .find(|p| p.team_id.as_deref().is_some_and(|t| t != user))
        .expect("a player at another club")
        .id
        .clone();

    let error =
        make_transfer_bid_internal(&session.state, None, &target, fee, TransferTerms::default())
            .expect_err("the bid is beyond the budget");

    assert_eq!(error, "be.error.transfers.transferBudgetTooLow");
    let after = session.game();
    let team_after = after.teams.iter().find(|t| t.id == user).unwrap();
    assert_eq!(team_after.finance, team.finance);
    assert_eq!(team_after.transfer_budget, team.transfer_budget);
    assert_eq!(user_squad(&after).len(), user_squad(&before).len());
}

/// Queues one "list this player for sale" proposal, as the assistant would, and returns the player
/// it concerns and the proposal's id.
fn queue_listing_proposal(session: &Session) -> (String, String) {
    let game = session.game();
    // An unlisted outfielder: the squad floor refuses to list the club's only spare keeper.
    let player_id = user_squad(&game)
        .iter()
        .find(|p| p.natural_position != domain::player::Position::Goalkeeper && !p.transfer_listed)
        .expect("the squad has an outfielder")
        .id
        .clone();
    mutate_active_game(&session.state, |game| {
        let queued = game.delegation.propose(
            domain::delegation::Duty::Offers,
            "2033-07-01",
            ProposalAction::ListForSale {
                player_id: player_id.clone(),
            },
            "delegation.proposal.listForSale",
            vec![],
            "delegation.reason.surplus",
        );
        assert!(queued);
        Ok(())
    })
    .expect("a proposal is queued");
    let pending = session.game().delegation.proposals.clone();
    assert_eq!(pending.len(), 1);
    assert!(
        !session
            .game()
            .players
            .iter()
            .find(|p| p.id == player_id)
            .unwrap()
            .transfer_listed,
        "the player starts unlisted"
    );
    (player_id, pending[0].id.clone())
}

fn answer_proposal(session: &Session, proposal_id: &str, accept: bool) {
    mutate_active_game(&session.state, |game| {
        ofm_core::staff_system::delegation::resolve_proposal(game, proposal_id, accept)
    })
    .expect("the proposal is answered");
}

fn is_listed(game: &Game, player_id: &str) -> bool {
    game.players
        .iter()
        .find(|p| p.id == player_id)
        .unwrap()
        .transfer_listed
}

/// Given the assistant has left a proposal to list a player,
/// When the manager rejects it,
/// Then no proposal is pending (what the dashboard alert counts), the player is not listed, and
///      he is still at the club.
#[test]
fn a_rejected_proposal_leaves_the_player_unlisted_and_clears_the_alert_count() {
    let session = Session::begin();
    let (player_id, proposal_id) = queue_listing_proposal(&session);

    answer_proposal(&session, &proposal_id, false);

    let game = session.game();
    assert!(game.delegation.proposals.is_empty());
    assert!(!is_listed(&game, &player_id));
    assert!(user_squad(&game).iter().any(|p| p.id == player_id));
}

/// Given the same proposal,
/// When the manager accepts it,
/// Then no proposal is pending and the player is listed for sale.
#[test]
fn an_accepted_proposal_acts_and_clears_the_alert_count() {
    let session = Session::begin();
    let (player_id, proposal_id) = queue_listing_proposal(&session);

    answer_proposal(&session, &proposal_id, true);

    let game = session.game();
    assert!(game.delegation.proposals.is_empty());
    assert!(is_listed(&game, &player_id));
}

/// Given a club with no assistant manager,
/// When the manager asks for an assistant to act with approval,
/// Then it is refused (nobody to delegate to), while taking everything back (manual) is allowed.
#[test]
fn delegation_needs_an_assistant_but_taking_control_back_does_not() {
    let session = Session::begin();
    mutate_active_game(&session.state, |game| {
        let team = user_team_id(game);
        game.staff.retain(|s| {
            !(s.team_id.as_deref() == Some(team.as_str())
                && s.post() == domain::staff::StaffPost::AssistantManager)
        });
        Ok(())
    })
    .expect("the assistant leaves");
    let refused = mutate_active_game(&session.state, |game| {
        set_mode(game, DelegationMode::Approval)
    })
    .expect_err("no assistant to delegate to");
    assert_eq!(refused, "be.error.delegation.noAssistant");
    mutate_active_game(&session.state, |game| {
        set_mode(game, DelegationMode::Manual)
    })
    .expect("manual control is always available");
}

/// Given a career saved and reopened mid-way through the first season,
/// When it is played to the end of two seasons through the calendar, rolling over in between,
/// Then both seasons complete, the second season starts a year later with fixtures to play, and the
///      career is still the same world after the save is closed and reopened at the end.
/// Opens saves written by older builds, from COPIES of them, and plays them on.
///
/// `APFM_OLD_SAVES_COPY=<folder holding a copy of save_index.json and the .db files to try>`
/// `cargo test --lib --locked old_saves_load_and_play_on -- --ignored --nocapture`
///
/// For every save in the folder: it loads as "Load Game" does (the file is migrated in place, which
/// is why this must only ever be pointed at a copy), nothing is waiting from a match, the career is
/// played on for sixty days, the user's next match is watched and finalised once, and a save and
/// reload of the result is the same career. It checks nothing it cannot measure: no old save holds
/// a dossier, so the dossier must simply come up empty rather than break the load.
#[test]
#[ignore = "needs APFM_OLD_SAVES_COPY=<a copy of real saves>; never point it at the originals"]
fn old_saves_load_and_play_on() {
    let Ok(folder) = std::env::var("APFM_OLD_SAVES_COPY") else {
        return;
    };
    let folder = std::path::PathBuf::from(folder);
    let mut saves = SaveManager::init(&folder).expect("the copy's save folder opens");
    let ids: Vec<String> = saves
        .list_saves()
        .iter()
        .filter(|entry| folder.join(&entry.db_filename).exists())
        .map(|entry| entry.id.clone())
        .collect();
    assert!(!ids.is_empty(), "no save of the index exists in the copy");
    for save_id in ids {
        let stored = saves.load_game(&save_id).expect("the old save loads");
        let stats = saves
            .load_stats_state(&save_id)
            .expect("its statistics load");
        let mut game = stored.clone();
        ofm_core::ai_hiring::seed_ai_managers(&mut game);
        ofm_core::season_context::refresh_game_context(&mut game);
        let team = user_team_id(&game);
        let seniors = user_squad(&game).len();
        println!(
            "OLD SAVE {save_id}: club {team}, {} players, {} seniors, {} competitions, date {}, dossier reports {}",
            game.players.len(),
            seniors,
            game.competitions.len(),
            game.clock.current_date.format("%Y-%m-%d"),
            game.scouting_dossier.reports.len(),
        );
        assert!(
            seniors > 0,
            "{save_id}: the club has no players after loading"
        );
        assert!(
            game.scouting_dossier.reports.is_empty(),
            "{save_id}: an old save cannot hold scouting reports"
        );
        let state = StateManager::new();
        install_career(&state, game, stats, Some(save_id.clone()));
        restore_saved_match(&state, &mut saves, &save_id);
        assert!(
            state.take_restore_notice().is_none(),
            "{save_id}: an old save was reported as holding a damaged match"
        );
        assert!(
            state.with_interactive_match(|_| ()).is_none(),
            "{save_id}: an old save cannot hold a match in progress"
        );

        let played_before = state.get_game(own_completed).expect("game");
        for _ in 0..60 {
            if advance_time_with_mode(&state, "delegate").is_err() {
                break;
            }
        }
        let played_after = state.get_game(own_completed).expect("game");
        println!("  60 days later: own completed fixtures {played_before} -> {played_after}");
        assert!(played_after >= played_before);

        advance_until_user_match(&state, "live");
        let completed = state.get_game(own_completed).expect("game");
        play_interactive_match(&state);
        let after = state.get_game(own_completed).expect("game");
        assert_eq!(after, completed + 1, "{save_id}: the match counts once");
        finish_interactive_match_internal(&state).expect_err("a second finish is refused");
        assert_eq!(
            state.get_game(own_completed).expect("game"),
            after,
            "{save_id}: a second finish changed the career"
        );

        persist_active_game(&state, &mut saves).expect("the old career saves in the new format");
        let reopened = saves
            .load_game(&save_id)
            .expect("the new-format save loads");
        // The squad-floor top-up log is a session diagnostic that is never saved
        // (`Game::squad_floor_top_ups`), and a club with a short squad tops up within sixty days.
        let persisted = |game: &Game| {
            fingerprint(game)
                .lines()
                .filter(|line| !line.starts_with("top_up "))
                .collect::<Vec<_>>()
                .join("\n")
        };
        let live = state.get_game(persisted).expect("game");
        assert!(
            live == persisted(&reopened),
            "{save_id}: reload differs: {}",
            first_difference(&live, &persisted(&reopened))
        );
        println!("  watched match finalised once; save and reload equal");
    }
}

/// Given a new career whose club has academy prospects, and one of them promoted by the manager,
/// When the career is saved, closed and opened again,
/// Then the academy and the senior squad are exactly as they were left (the promoted player is a
/// senior, the others are still in the academy), the academy review reads the same rows, and the
/// review is not the empty default a lost field would give.
#[test]
fn an_academy_promotion_survives_a_reload() {
    use domain::player::SquadRole;
    let mut session = Session::begin();
    let game = session.game();
    let team = user_team_id(&game);
    let prospects: Vec<String> = game
        .players
        .iter()
        .filter(|p| {
            p.contract_club_id() == Some(team.as_str())
                && p.squad_role == SquadRole::Youth
                && !p.retired
        })
        .map(|p| p.id.clone())
        .collect();
    assert!(
        prospects.len() >= 2,
        "the generated club needs an academy to prove anything ({} prospects)",
        prospects.len()
    );
    let seniors_before = user_squad(&game)
        .iter()
        .filter(|p| p.squad_role == SquadRole::Senior)
        .count();
    let promoted = prospects[0].clone();
    set_player_squad_role_internal(&session.state, &promoted, "Senior").expect("a place is free");
    let review_before = serde_json::to_string(
        &get_academy_review_internal(&session.state)
            .expect("the review reads")
            .expect("the club has an academy review"),
    )
    .expect("serializes");

    let stored = session.save_close_and_reopen();
    let role_of = |game: &Game, id: &str| {
        game.players
            .iter()
            .find(|p| p.id == id)
            .map(|p| p.squad_role)
    };
    assert_eq!(role_of(&stored, &promoted), Some(SquadRole::Senior));
    for id in &prospects[1..] {
        assert_eq!(role_of(&stored, id), Some(SquadRole::Youth), "{id} stays");
    }
    let seniors_after = user_squad(&stored)
        .iter()
        .filter(|p| p.squad_role == SquadRole::Senior)
        .count();
    assert_eq!(seniors_after, seniors_before + 1);
    let review_after = serde_json::to_string(
        &get_academy_review_internal(&session.state)
            .expect("the review reads")
            .expect("the club has an academy review"),
    )
    .expect("serializes");
    assert_eq!(
        review_after, review_before,
        "the academy review changed across the reload"
    );
}

#[test]
#[ignore = "plays two full seasons; run with --release -- --ignored"]
fn a_reloaded_career_completes_two_seasons() {
    let mut session = Session::begin();
    for _ in 0..30 {
        advance_time_with_mode(&session.state, "delegate").expect("a day advances");
    }
    session.save_close_and_reopen();

    let first_year = session.game().clock.current_date.format("%Y").to_string();
    for season in 1..=2 {
        play_season_delegated(&session.state);
        assert!(
            own_played(&session.game()) > 0,
            "season {season} played no match"
        );
        session.save_close_and_reopen();
        advance_to_next_season_internal(&session.state).expect("the season rolls over");
        let game = session.game();
        assert!(game.manager.team_id.is_some(), "the manager was dismissed");
        assert!(
            !is_season_complete(&game),
            "the new season starts with fixtures to play"
        );
        assert_eq!(
            own_played(&game),
            0,
            "the new season starts with an empty table"
        );
    }
    let last_year = session.game().clock.current_date.format("%Y").to_string();
    assert!(last_year > first_year);
    session.save_close_and_reopen();
}

/// Sends every idle scout of the user's club to a distinct young player of another club, as the
/// scouting screen's "send scout" does.
fn send_idle_scouts(state: &StateManager) {
    state
        .update_game(|game| {
            let team = user_team_id(game);
            let scouts: Vec<String> = game
                .staff
                .iter()
                .filter(|s| s.team_id.as_deref() == Some(team.as_str()))
                .filter(|s| ofm_core::scouting::is_field_scout(s))
                .map(|s| s.id.clone())
                .collect();
            let mut targets: Vec<String> = game
                .players
                .iter()
                .filter(|p| p.team_id.as_deref().is_some_and(|t| t != team) && !p.retired)
                .map(|p| p.id.clone())
                .collect();
            targets.sort();
            for (scout, target) in scouts.iter().zip(targets) {
                ofm_core::scouting::send_scout(game, scout, &target).expect("the scout is sent");
            }
        })
        .expect("an active game");
}

/// Given a career whose scouts have delivered a report and whose manager shortlisted its player,
/// When the user's match is watched on the 2D screen's path (frames captured), the career is saved
///      and reopened in the middle of it, and the match is played to full time and finalised,
/// Then the scouting dossier and shortlist are identical before the match, after the reload and
///      after full time, the resumed match finishes with the result it is recorded under exactly once,
///      and a second finish is refused without adding a second result.
#[test]
fn a_watched_match_saved_midway_keeps_the_dossier_and_is_finalised_once() {
    let mut session = Session::begin();
    send_idle_scouts(&session.state);
    // Days pass with the match delegated so the scouts' assignments finish; the first user match
    // that is played live comes after the report exists.
    for _ in 0..DAY_GUARD {
        advance_time_with_mode(&session.state, "delegate").expect("a day advances");
        if !session.game().scouting_dossier.reports.is_empty() {
            break;
        }
    }
    let reported = session.game().scouting_dossier.reports.first().cloned();
    let report = reported.expect("a scout delivered a report within the guard");
    shortlist_player_internal(&session.state, &report.player_id).expect("the report is listed");
    // The stored dossier, not the screen's view of it: the view also carries market flags that the
    // load path legitimately refreshes.
    let stored_dossier = |state: &StateManager| {
        let dossier = state.get_game(|g| g.scouting_dossier.clone());
        serde_json::to_string(&dossier.expect("an active game")).expect("serializes")
    };
    let dossier_json = stored_dossier(&session.state);
    assert!(dossier_json.contains(&report.player_id));
    let shown = get_scouting_dossier_internal(&session.state).expect("the screen's view reads");
    assert!(
        shown
            .shortlist
            .iter()
            .any(|row| row.player_id == report.player_id),
        "the shortlisted player is on the screen's shortlist"
    );

    advance_until_user_match(&session.state, "live");
    let completed_before = own_completed(&session.game());
    start_interactive_match_internal(&session.state).expect("the match starts");
    let watch = |state: &StateManager, seconds: u32| {
        advance_interactive_match_internal(
            state,
            AdvanceRequest {
                target: AdvanceTarget::ForSeconds(seconds),
                stop_at_key_events: false,
            },
            0,
            true,
        )
        .expect("the match advances with frames")
    };
    let first = watch(&session.state, 600);
    assert!(!first.frames.is_empty(), "the 2D screen is given frames");

    // Save in the middle of the match and open the file as "load game" does.
    persist_active_game(&session.state, &mut session.saves).expect("a save mid-match succeeds");
    let save_id = session.state.get_save_id().expect("the career has a save");
    let mut reopened = SaveManager::init(session.dir.path()).expect("the folder reopens");
    let stored = reopened.load_game(&save_id).expect("the save loads");
    let stats = reopened.load_stats_state(&save_id).expect("stats load");
    let mut stored = stored;
    ofm_core::ai_hiring::seed_ai_managers(&mut stored);
    ofm_core::season_context::refresh_game_context(&mut stored);
    let resumed = StateManager::new();
    install_career(&resumed, stored, stats, Some(save_id.clone()));
    restore_saved_match(&resumed, &mut reopened, &save_id);
    assert!(
        resumed.with_interactive_match(|_| ()).is_some(),
        "the match under way was restored"
    );
    assert_eq!(
        stored_dossier(&resumed),
        dossier_json,
        "the dossier and shortlist changed across the save and reload"
    );

    // The resumed match carries on, is watched to full time and is finalised.
    start_interactive_match_internal(&resumed).expect("the screen takes the match over");
    let mut ended = false;
    for _ in 0..MATCH_GUARD {
        if watch(&resumed, 900).stop == StopReason::Finished {
            ended = true;
            break;
        }
    }
    assert!(
        ended,
        "the resumed match never reached full time in {MATCH_GUARD} stretches"
    );
    finish_interactive_match_internal(&resumed).expect("the match is finalised");
    let game = resumed.get_game(|g| g.clone()).expect("an active game");
    assert_eq!(own_completed(&game), completed_before + 1);
    finish_interactive_match_internal(&resumed).expect_err("a second finish is refused");
    let game = resumed.get_game(|g| g.clone()).expect("an active game");
    assert_eq!(own_completed(&game), completed_before + 1);
    assert_eq!(
        stored_dossier(&resumed),
        dossier_json,
        "playing the match changed the dossier"
    );
}

// ---------------------------------------------------------------------------------------------
// The whole journey, in one career.

/// A signing the clubs have agreed, with the date the player may be registered.
struct AgreedSigning {
    player_id: String,
    fee: u64,
    registration_date: String,
}

/// Bids for listed players, answering a contract demand, until one is accepted.
fn agree_a_signing(session: &Session) -> AgreedSigning {
    agree_a_signing_from(session, true)
}

/// [`agree_a_signing`], optionally over any player of another club (a window late in the season
/// has sold most of the listed ones).
fn agree_a_signing_from(session: &Session, listed_only: bool) -> AgreedSigning {
    use domain::transfer_terms::TransferTerms;
    use ofm_core::transfers::TransferNegotiationDecision as Decision;

    let game = session.game();
    let user = user_team_id(&game);
    let budget = game
        .teams
        .iter()
        .find(|t| t.id == user)
        .unwrap()
        .transfer_budget;
    let targets: Vec<_> = game
        .players
        .iter()
        .filter(|p| {
            p.team_id.as_deref().is_some_and(|t| t != user) && (p.transfer_listed || !listed_only)
        })
        .map(|p| (p.id.clone(), p.market_value.max(100_000) * 13 / 10))
        .filter(|(_, fee)| (*fee as i64) <= budget)
        .take(if listed_only { 15 } else { 80 })
        .collect();
    assert!(
        !targets.is_empty(),
        "the world lists players the club can afford"
    );
    let cash = |g: &Game| g.teams.iter().find(|t| t.id == user).unwrap().finance;
    let (cash_before, squad_before) = (cash(&game), user_squad(&game).len());
    for (target, fee) in targets {
        let mut response = match make_transfer_bid_internal(
            &session.state,
            None,
            &target,
            fee,
            TransferTerms::default(),
        ) {
            Ok(response) => response,
            Err(error) => {
                assert!(error.starts_with("be.error."), "{error}");
                continue;
            }
        };
        if let Some(demand) = response.player_demand.clone() {
            let terms = TransferTerms {
                player_weekly_wage: demand.weekly_wage,
                player_contract_years: demand.contract_years as u8,
                ..TransferTerms::default()
            };
            response = make_transfer_bid_internal(&session.state, None, &target, fee, terms)
                .expect("the contract terms are answered");
        }
        if response.decision == Decision::Accepted {
            return AgreedSigning {
                player_id: target,
                fee,
                registration_date: response
                    .registration_date
                    .clone()
                    .expect("an accepted deal is dated"),
            };
        }
        let unchanged = session.game();
        assert_eq!(user_squad(&unchanged).len(), squad_before);
        assert_eq!(cash(&unchanged), cash_before);
    }
    panic!("no bid was accepted");
}

/// The manager's own side of an interactive match: the starter who leaves and the outfield
/// substitute who comes on.
fn legal_swap_for_the_manager(
    view: &ofm_core::interactive_match::InteractiveView,
) -> (String, String) {
    let side = if format!("{:?}", view.user_side.expect("the manager has a side")) == "Home" {
        &view.session.home
    } else {
        &view.session.away
    };
    let off = side
        .on_pitch
        .iter()
        .find(|p| !format!("{:?}", p.role).contains("Gk"))
        .expect("an outfield starter");
    let on = side
        .bench
        .iter()
        .find(|p| !format!("{:?}", p.natural_position).contains("Gk"))
        .expect("an outfield substitute");
    (off.id.0.clone(), on.id.0.clone())
}

/// Whether the club's next unplayed fixture is one the league table counts (a friendly is not).
fn next_user_fixture_counts_for_the_table(game: &Game) -> bool {
    let team = user_team_id(game);
    game.competitions
        .iter()
        .flat_map(|c| c.fixtures.iter())
        .filter(|f| f.home_team_id == team || f.away_team_id == team)
        .filter(|f| f.status == domain::league::FixtureStatus::Scheduled)
        .min_by(|a, b| a.date.cmp(&b.date))
        .is_some_and(|f| f.counts_for_league_standings())
}

/// What the books and the calendar must never show twice, whatever the manager did.
fn assert_no_duplicate_bookkeeping(game: &Game, stage: &str) {
    use season_harness::lifecycle::{
        fixture_ids_unique, league_pairings_not_duplicated, standings_match_results,
    };
    assert_eq!(fixture_ids_unique(game), Vec::<String>::new(), "{stage}");
    assert_eq!(
        league_pairings_not_duplicated(game),
        Vec::<String>::new(),
        "{stage}"
    );
    assert_eq!(
        standings_match_results(game),
        Vec::<String>::new(),
        "{stage}"
    );
    assert!(
        ofm_core::finances::journal::journal_matches_cash(game),
        "{stage}: a club's cash is not the sum of its journal"
    );
    let mut ids: Vec<&str> = game.cash_journal.iter().map(|p| p.id.as_str()).collect();
    let posts = ids.len();
    ids.sort_unstable();
    ids.dedup();
    assert_eq!(ids.len(), posts, "{stage}: a cash post exists twice");
}

fn count_posts(game: &Game, club: &str, kind: domain::finance::CashKind) -> usize {
    game.cash_journal
        .iter()
        .filter(|p| p.club_id == club && p.kind == kind)
        .count()
}

/// Given one new career,
/// When the manager does everything the alpha promises in order: sets the squad, tactics and
///      training, hands work to the assistant and answers a proposal, sends scouts and shortlists a
///      report, promotes a youth player, signs a player, advances the calendar, plays the match with
///      a tactical order and a substitution, saves in the middle of it and reopens the save, plays
///      on to full time and finishes, completes the season, rolls over, and saves and reloads in the
///      next season,
/// Then every step took effect once: the squad, the books, the table and the calendar are
///      consistent after each, and nothing (a result, a fixture, a cash post) exists twice.
#[test]
fn the_whole_alpha_journey_runs_in_one_career() {
    use domain::finance::CashKind;
    use domain::player::SquadRole;
    use domain::team::PlayStyle;
    use ofm_core::interactive_match::plan::TacticalChange;
    use ofm_core::interactive_match::{UserCommand, UserOrder};

    use crate::application::interactive_match::{
        set_interactive_pause_internal, submit_match_command_internal,
    };
    use crate::commands::squad::{set_training_internal, set_training_schedule_internal};

    // 1. New career, club selected.
    let mut session = Session::begin();
    let opening = session.game();
    let user = user_team_id(&opening);
    assert_no_duplicate_bookkeeping(&opening, "new career");

    // 2. Squad, tactics, training.
    apply_tactic_preset_internal(&session.state, "4-3-3", "HighPress").expect("a preset applies");
    let eleven = eleven_for(&session.game(), "4-3-3");
    set_starting_xi_internal(&session.state, eleven.clone()).expect("an eleven is set");
    set_training_internal(&session.state, "Technical", "Medium").expect("training is set");
    set_training_schedule_internal(&session.state, "Balanced").expect("a schedule is set");
    let team_of = |g: &Game| g.teams.iter().find(|t| t.id == user).cloned().unwrap();
    assert_eq!(team_of(&session.game()).formation, "4-3-3");
    assert_eq!(team_of(&session.game()).starting_xi_ids, eleven);
    assert_eq!(
        team_of(&session.game()).training_focus,
        domain::team::TrainingFocus::Technical
    );

    // 3. Staff: the assistant is given the work with approval, leaves a proposal, the manager
    //    accepts it, then takes control back for the match.
    mutate_active_game(&session.state, |game| {
        set_mode(game, DelegationMode::Approval)
    })
    .expect("an assistant takes the work");
    let (listed_player, proposal) = queue_listing_proposal(&session);
    answer_proposal(&session, &proposal, true);
    assert!(is_listed(&session.game(), &listed_player));
    assert!(session.game().delegation.proposals.is_empty());
    mutate_active_game(&session.state, |game| {
        set_mode(game, DelegationMode::Manual)
    })
    .expect("manual control is always available");

    // 4. Scouting and shortlist: the match days that pass are simulated for the manager.
    send_idle_scouts(&session.state);
    for _ in 0..DAY_GUARD {
        advance_time_with_mode(&session.state, "delegate").expect("a day advances");
        if !session.game().scouting_dossier.reports.is_empty() {
            break;
        }
    }
    let report = session
        .game()
        .scouting_dossier
        .reports
        .first()
        .cloned()
        .expect("a scout delivered a report");
    shortlist_player_internal(&session.state, &report.player_id).expect("the report is listed");
    let stored_dossier = |state: &StateManager| {
        let dossier = state.get_game(|g| g.scouting_dossier.clone());
        serde_json::to_string(&dossier.expect("an active game")).expect("serializes")
    };
    let dossier_json = stored_dossier(&session.state);

    // 5. Youth development and promotion.
    let prospect = session
        .game()
        .players
        .iter()
        .find(|p| {
            p.contract_club_id() == Some(user.as_str())
                && p.squad_role == SquadRole::Youth
                && !p.retired
        })
        .map(|p| p.id.clone())
        .expect("the academy has a prospect");
    set_player_squad_role_internal(&session.state, &prospect, "Senior").expect("a place is free");
    assert!(get_academy_review_internal(&session.state)
        .expect("the review reads")
        .is_some());

    // 6. Transfer negotiation, and its financial effect, once.
    let fee_posts_before = count_posts(&session.game(), &user, CashKind::TransferFeeOut);
    let cash_before = team_of(&session.game()).finance;
    let squad_before = user_squad(&session.game()).len();
    let signing = agree_a_signing(&session);
    assert!(
        !user_squad(&session.game())
            .iter()
            .any(|p| p.id == signing.player_id),
        "the player joined before his registration date"
    );
    for _ in 0..40 {
        if user_squad(&session.game())
            .iter()
            .any(|p| p.id == signing.player_id)
        {
            break;
        }
        advance_time_with_mode(&session.state, "delegate").expect("a day advances");
    }
    let signed = session.game();
    assert!(user_squad(&signed)
        .iter()
        .any(|p| p.id == signing.player_id));
    assert!(
        user_squad(&signed).len() > squad_before,
        "the signing is in the squad"
    );
    assert!(
        team_of(&signed).finance < cash_before,
        "the signing cost money"
    );
    assert_eq!(
        count_posts(&signed, &user, CashKind::TransferFeeOut),
        fee_posts_before + 1,
        "the fee of {} was booked exactly once",
        signing.fee
    );
    assert_no_duplicate_bookkeeping(&signed, "after the signing");

    // 7-8. Calendar to match day, match preparation (a full eleven is set again: the squad moved).
    // The pre-season friendlies sit in the league's fixture list but not in its table; they are
    // played through quickly so the interactive match is the first one the table counts.
    loop {
        advance_until_user_match(&session.state, "live");
        if next_user_fixture_counts_for_the_table(&session.game()) {
            break;
        }
        play_interactive_match(&session.state);
    }
    let eleven = eleven_for(&session.game(), "4-3-3");
    set_starting_xi_internal(&session.state, eleven).expect("the eleven is set for the match");
    let completed_before = own_completed(&session.game());
    let played_before = own_played(&session.game());

    // 9. Interactive match: watch, pause, tactical order and substitution.
    start_interactive_match_internal(&session.state).expect("the match starts");
    let watch = |state: &StateManager, seconds: u32| {
        advance_interactive_match_internal(
            state,
            AdvanceRequest {
                target: AdvanceTarget::ForSeconds(seconds),
                stop_at_key_events: false,
            },
            0,
            true,
        )
        .expect("the match advances with frames")
    };
    let first = watch(&session.state, 600);
    assert!(!first.frames.is_empty());
    let paused = set_interactive_pause_internal(&session.state, true, 0).expect("the match pauses");
    let view = paused.view;
    let tactics = submit_match_command_internal(
        &session.state,
        UserCommand {
            command_id: "journey-tactics".into(),
            expected_revision: view.session.revision,
            order: UserOrder::Tactics(TacticalChange {
                style: Some(PlayStyle::Attacking),
                ..Default::default()
            }),
        },
        0,
    )
    .expect("the tactical order is taken");
    assert!(tactics.receipt.accepted, "{:?}", tactics.receipt);
    let (off, on) = legal_swap_for_the_manager(&tactics.snapshot.view);
    let swap = submit_match_command_internal(
        &session.state,
        UserCommand {
            command_id: "journey-swap".into(),
            expected_revision: tactics.snapshot.view.session.revision,
            order: UserOrder::Substitute {
                player_off_id: off.clone(),
                player_on_id: on.clone(),
            },
        },
        0,
    )
    .expect("the substitution is taken");
    assert!(swap.receipt.accepted, "{:?}", swap.receipt);
    set_interactive_pause_internal(&session.state, false, 0).expect("the match resumes");

    // 10. Save in the middle of the match; exit; reload; the match is waiting.
    persist_active_game(&session.state, &mut session.saves).expect("a save mid-match succeeds");
    let save_id = session.state.get_save_id().expect("the career has a save");
    let mut reopened = SaveManager::init(session.dir.path()).expect("the folder reopens");
    let mut stored = reopened.load_game(&save_id).expect("the save loads");
    let stats = reopened.load_stats_state(&save_id).expect("stats load");
    ofm_core::ai_hiring::seed_ai_managers(&mut stored);
    ofm_core::season_context::refresh_game_context(&mut stored);
    let resumed = StateManager::new();
    install_career(&resumed, stored, stats, Some(save_id.clone()));
    restore_saved_match(&resumed, &mut reopened, &save_id);
    assert!(
        resumed.with_interactive_match(|_| ()).is_some(),
        "the match under way was restored"
    );
    assert_eq!(
        stored_dossier(&resumed),
        dossier_json,
        "the dossier changed on reload"
    );
    assert_eq!(
        own_completed(&resumed.get_game(|g| g.clone()).unwrap()),
        completed_before,
        "a match in progress is not a result"
    );
    session.state = resumed;
    session.saves = reopened;

    // 11. Play to full time; finish exactly once.
    start_interactive_match_internal(&session.state).expect("the screen takes the match over");
    let mut ended = false;
    let mut last_view = None;
    for _ in 0..MATCH_GUARD {
        let out = watch(&session.state, 900);
        last_view = Some(out.snapshot.view.clone());
        if out.stop == StopReason::Finished {
            ended = true;
            break;
        }
    }
    assert!(ended, "the resumed match never reached full time");
    let end = last_view.expect("a view of the end");
    let side = if format!("{:?}", end.user_side.expect("a side")) == "Home" {
        &end.session.home
    } else {
        &end.session.away
    };
    assert!(
        side.on_pitch.iter().any(|p| p.id.0 == on),
        "the substitute is on"
    );
    assert!(
        side.used.iter().any(|p| p.id.0 == off),
        "the starter has gone off"
    );
    finish_interactive_match_internal(&session.state).expect("the match is finalised");
    finish_interactive_match_internal(&session.state).expect_err("a second finish is refused");
    let after_match = session.game();
    assert_eq!(
        own_completed(&after_match),
        completed_before + 1,
        "the result counts once"
    );
    assert_eq!(
        own_played(&after_match),
        played_before + 1,
        "the league match moved the club's table row once"
    );
    assert_no_duplicate_bookkeeping(&after_match, "after the match");

    // 12-14. Season completion, rollover, and the next season after a reload.
    play_season_delegated(&session.state);
    let finished = session.game();
    assert_no_duplicate_bookkeeping(&finished, "end of season");
    session.save_close_and_reopen();
    keep_the_board_content(&session.state);
    advance_to_next_season_internal(&session.state).expect("the season rolls over");
    let next = session.game();
    assert!(next.manager.team_id.is_some(), "the manager was dismissed");
    assert!(!is_season_complete(&next));
    assert_eq!(
        own_played(&next),
        0,
        "the new season starts with an empty table"
    );
    assert_no_duplicate_bookkeeping(&next, "after the rollover");
    for _ in 0..30 {
        advance_time_with_mode(&session.state, "delegate").expect("a day advances");
    }
    session.save_close_and_reopen();
    assert_no_duplicate_bookkeeping(&session.game(), "next season after a reload");
}

// ---------------------------------------------------------------------------------------------
// GAMEPLAY9 / CAREER10: the two windows of a season, and the senior list, through the commands.
// ---------------------------------------------------------------------------------------------

fn window(game: &Game) -> domain::season::TransferWindowContext {
    game.season_context.transfer_window.clone()
}

/// Advances one delegated day at a time until `done` holds for the game.
fn advance_until(session: &Session, what: &str, done: impl Fn(&Game) -> bool) {
    for _ in 0..DAY_GUARD {
        if done(&session.game()) {
            return;
        }
        advance_time_with_mode(&session.state, "delegate").expect("a day advances");
    }
    panic!("{what} did not happen in {DAY_GUARD} days");
}

/// A manager with money to spend: the scenario is about the windows, not about what the club can
/// afford after a summer of delegated spending.
fn fund_the_club(session: &Session) {
    mutate_active_game(&session.state, |game| {
        let user = user_team_id(game);
        let team = game.teams.iter_mut().find(|t| t.id == user).unwrap();
        // The budget only: cash is the sum of the club's journal and is never set by hand.
        team.transfer_budget = team.transfer_budget.max(60_000_000);
        Ok(())
    })
    .expect("the club is funded");
}

fn transfer_fee_posts(game: &Game, club: &str) -> usize {
    count_posts(game, club, domain::finance::CashKind::TransferFeeOut)
}

/// Given a career at the start of its first summer
/// When the manager lets the summer window close, agrees a signing while the market is shut (a
///      duplicate click on the same bid included), saves and reopens the game before the winter
///      window, and plays through January
/// Then the deal is dated for the day the winter window opens, one agreement waits (not two), the
///      player joins once on that day and the fee is paid once, the reloaded career keeps the same
///      windows, a bid made after the winter deadline waits for the next summer, and the season
///      that follows begins with one new registration season, not two.
#[test]
fn a_manager_crosses_the_summer_deadline_and_the_winter_window_without_a_duplicated_payment() {
    use domain::season::{TransferWindowKind, TransferWindowStatus};
    use domain::transfer_terms::TransferTerms;

    let mut session = Session::begin();
    let opening = window(&session.game());
    assert_eq!(opening.kind, Some(TransferWindowKind::Summer));
    assert_eq!(opening.status, TransferWindowStatus::Open);
    let anchor = session.game().transfer_calendar_anchor.clone();
    assert!(
        anchor.is_some(),
        "the career pinned its calendar at the start"
    );
    let first_season_began = opening.season_started_on.clone();

    // The summer deadline passes: the market is shut and the next window is the winter one.
    advance_until(&session, "the summer window to close", |g| {
        window(g).status == TransferWindowStatus::Closed
    });
    let shut = window(&session.game());
    assert_eq!(shut.kind, Some(TransferWindowKind::Winter));
    assert_eq!(shut.following_kind, Some(TransferWindowKind::Summer));
    assert_eq!(
        shut.season_started_on, first_season_began,
        "the summer deadline does not start a new registration season"
    );
    let winter_opens = shut
        .opens_on
        .clone()
        .expect("the winter window has an opening day");

    // A signing is agreed with the market shut: it waits for the winter window.
    let user = user_team_id(&session.game());
    fund_the_club(&session);
    let fees_before = transfer_fee_posts(&session.game(), &user);
    let agreed = agree_a_signing_from(&session, false);
    assert_eq!(
        agreed.registration_date, winter_opens,
        "an agreement made in the shut market registers when the next window opens"
    );
    let pending = |g: &Game| {
        g.players
            .iter()
            .find(|p| p.id == agreed.player_id)
            .map_or(0, |p| {
                p.transfer_offers
                    .iter()
                    .filter(|o| {
                        o.status == domain::player::TransferOfferStatus::PendingRegistration
                    })
                    .count()
            })
    };
    assert_eq!(pending(&session.game()), 1);
    // The same click again (a stale screen, a double click): nothing is agreed twice.
    let again = make_transfer_bid_internal(
        &session.state,
        None,
        &agreed.player_id,
        agreed.fee,
        TransferTerms::default(),
    );
    let _ = again;
    assert_eq!(
        pending(&session.game()),
        1,
        "a duplicate click created a second agreement"
    );
    assert_eq!(
        transfer_fee_posts(&session.game(), &user),
        fees_before,
        "no money moved at agreement"
    );

    // Save, close and reopen: the agreement and the calendar are what they were.
    session.save_close_and_reopen();
    assert_eq!(session.game().transfer_calendar_anchor, anchor);
    assert_eq!(pending(&session.game()), 1);
    assert_eq!(window(&session.game()).opens_on, shut.opens_on);

    // January: the player joins on the day the window opens, once.
    advance_until(&session, "the winter window to open", |g| {
        window(g).status != TransferWindowStatus::Closed
    });
    advance_until(&session, "the signing to register", |g| {
        user_squad(g).iter().any(|p| p.id == agreed.player_id)
    });
    let joined = session.game();
    let joined_on = joined.clock.current_date.format("%Y-%m-%d").to_string();
    assert!(
        joined_on >= winter_opens && joined_on <= window(&joined).closes_on.clone().unwrap(),
        "he joined on {joined_on}, outside the winter window"
    );
    assert_eq!(window(&joined).kind, Some(TransferWindowKind::Winter));
    assert_eq!(
        transfer_fee_posts(&joined, &user),
        fees_before + 1,
        "the fee is paid once"
    );
    assert_no_duplicate_bookkeeping(&joined, "after the winter signing");

    // The winter deadline passes; a bid now waits for the next summer, and nothing else moves.
    advance_until(&session, "the winter window to close", |g| {
        window(g).status == TransferWindowStatus::Closed
    });
    let after_deadline = session.game();
    assert_eq!(
        window(&after_deadline).kind,
        Some(TransferWindowKind::Summer)
    );
    let next_summer = window(&after_deadline).opens_on.clone().unwrap();
    fund_the_club(&session);
    let second = agree_a_signing_from(&session, false);
    assert_eq!(second.registration_date, next_summer);
    assert_eq!(
        transfer_fee_posts(&session.game(), &user),
        fees_before + 1,
        "an agreement after the deadline moved no money"
    );
    assert_eq!(
        window(&session.game()).season_started_on,
        first_season_began,
        "the registration season is still the first one"
    );

    // Complete the season, roll over: exactly one new registration season begins, and the saved
    // agreement for the new summer survives.
    play_season_delegated(&session.state);
    advance_to_next_season_internal(&session.state).expect("the season rolls over");
    let next = session.game();
    assert_no_duplicate_bookkeeping(&next, "after the rollover");
    advance_until(&session, "the next summer window to open", |g| {
        window(g).status != TransferWindowStatus::Closed
    });
    let summer = window(&session.game());
    assert_eq!(summer.kind, Some(TransferWindowKind::Summer));
    assert_ne!(
        summer.season_started_on, first_season_began,
        "a new registration season began"
    );
    assert_eq!(
        summer.opens_on,
        Some(next_summer),
        "the summer window opened on the date it promised"
    );
}

/// Given the manager's own senior list
/// When he leaves a spare outfield player off it, registers him again, and keeps leaving
///      goalkeepers off until the squad floor refuses
/// Then each accepted change takes effect once, the refusal is a translation key that changes
///      nothing, and the unregistered player is out of his saved eleven.
#[test]
fn the_manager_can_leave_a_player_off_the_list_register_him_again_and_is_refused_at_the_floor() {
    use domain::player::SquadRole;

    let session = Session::begin();
    let game = session.game();
    let user = user_team_id(&game);
    let roles_of = |g: &Game| -> Vec<(String, SquadRole)> {
        user_squad(g)
            .iter()
            .map(|p| (p.id.clone(), p.squad_role))
            .collect()
    };
    let spare = user_squad(&game)
        .iter()
        .filter(|p| {
            p.squad_role == SquadRole::Senior
                && p.position.to_group_position() != domain::player::Position::Goalkeeper
        })
        .min_by_key(|p| p.ovr)
        .map(|p| p.id.clone())
        .expect("a senior outfield player");

    set_player_squad_role_internal(&session.state, &spare, "Unregistered")
        .expect("left off the list");
    let left_off = session.game();
    assert_eq!(
        left_off
            .players
            .iter()
            .find(|p| p.id == spare)
            .unwrap()
            .squad_role,
        SquadRole::Unregistered
    );
    assert!(
        !left_off
            .teams
            .iter()
            .find(|t| t.id == user)
            .unwrap()
            .starting_xi_ids
            .contains(&spare),
        "an unregistered player cannot stay in the saved eleven"
    );
    // Registering a second time is not a second change, and he is registered again afterwards.
    set_player_squad_role_internal(&session.state, &spare, "Senior").expect("registered again");
    let back = session.game();
    assert_eq!(
        back.players
            .iter()
            .find(|p| p.id == spare)
            .unwrap()
            .squad_role,
        SquadRole::Senior
    );

    // Keep leaving goalkeepers off the list: the floor refuses before the club has none.
    let keepers: Vec<String> = user_squad(&back)
        .iter()
        .filter(|p| {
            p.squad_role == SquadRole::Senior
                && p.position.to_group_position() == domain::player::Position::Goalkeeper
        })
        .map(|p| p.id.clone())
        .collect();
    let mut refusal = None;
    for keeper in &keepers {
        let before = roles_of(&session.game());
        match set_player_squad_role_internal(&session.state, keeper, "Unregistered") {
            Ok(_) => {}
            Err(error) => {
                assert!(error.starts_with("be.error."), "{error}");
                assert_eq!(
                    roles_of(&session.game()),
                    before,
                    "a refused change altered the list"
                );
                refusal = Some(error);
                break;
            }
        }
    }
    assert!(
        refusal.is_some(),
        "the floor never refused: the club ended with no goalkeeper"
    );
    let seniors_keepers = user_squad(&session.game())
        .iter()
        .filter(|p| {
            p.squad_role == SquadRole::Senior
                && p.position.to_group_position() == domain::player::Position::Goalkeeper
        })
        .count();
    assert!(seniors_keepers >= ofm_core::squad_floor::MIN_PLAYERS_PER_GROUP[0].1);
}

/// DATA17: the managed club's Champions League night in the imported world, in every way a match
/// day can be advanced.
mod champions_league_night {
    use super::*;
    use domain::finance::CashKind;
    use domain::league::FixtureStatus;
    use ofm_core::fast_forward::{FastForwardRequest, InterruptPolicy};
    use std::collections::BTreeMap;

    const REAL_MADRID: &str = "fm-c-1113";

    fn today(game: &Game) -> String {
        game.clock.current_date.format("%Y-%m-%d").to_string()
    }

    fn continental_today(game: &Game) -> Option<String> {
        let date = today(game);
        game.competitions
            .iter()
            .filter(|c| c.id == "eu-ucl")
            .flat_map(|c| &c.fixtures)
            .find(|f| {
                f.date == date
                    && f.status == FixtureStatus::Scheduled
                    && (f.home_team_id == REAL_MADRID || f.away_team_id == REAL_MADRID)
            })
            .map(|f| f.id.clone())
    }

    /// The club's fixture results, its Champions League table row, and its prize posts.
    fn ledger(game: &Game) -> (BTreeMap<String, bool>, u32, usize) {
        let results = game
            .competitions
            .iter()
            .flat_map(|c| &c.fixtures)
            .filter(|f| f.home_team_id == REAL_MADRID || f.away_team_id == REAL_MADRID)
            .map(|f| (f.id.clone(), f.status == FixtureStatus::Completed))
            .collect();
        let played = game
            .competitions
            .iter()
            .find(|c| c.id == "eu-ucl")
            .and_then(|c| c.standings.iter().find(|s| s.team_id == REAL_MADRID))
            .map_or(0, |s| s.played);
        let prizes = count_posts(game, REAL_MADRID, CashKind::PrizeMoney);
        (results, played, prizes)
    }

    fn assert_the_night_counted_once(before: &Game, after: &Game, fixture: &str, path: &str) {
        let (results_before, played_before, prizes_before) = ledger(before);
        let (results_after, played_after, prizes_after) = ledger(after);
        let newly: Vec<&String> = results_after
            .iter()
            .filter(|(id, done)| **done && results_before.get(*id) != Some(&true))
            .map(|(id, _)| id)
            .collect();
        assert_eq!(
            newly,
            vec![fixture],
            "{path}: exactly this match was completed"
        );
        assert_eq!(
            played_after,
            played_before + 1,
            "{path}: the table counts it once"
        );
        let result = after
            .competitions
            .iter()
            .flat_map(|c| &c.fixtures)
            .find(|f| f.id == fixture)
            .and_then(|f| f.result.clone().map(|r| (f.clone(), r)))
            .expect("a result");
        let (f, r) = result;
        let (own, other) = if f.home_team_id == REAL_MADRID {
            (r.home_goals, r.away_goals)
        } else {
            (r.away_goals, r.home_goals)
        };
        let owed = usize::from(own >= other);
        assert_eq!(
            prizes_after,
            prizes_before + owed,
            "{path}: a win or a draw pays once, a defeat nothing ({own}-{other})"
        );
        println!("D17|mode|{path}|{fixture}|{own}-{other}|prizePosts+{owed}");
    }

    fn session_on(game: &Game) -> Session {
        let dir = tempfile::tempdir().expect("a temporary folder");
        let mut saves = SaveManager::init(dir.path()).expect("a save folder");
        let id = saves
            .create_save_with_stats(game, &StatsState::default(), "night")
            .expect("save");
        let state = StateManager::new();
        install_career(&state, game.clone(), StatsState::default(), Some(id));
        Session { state, saves, dir }
    }

    fn reread(session: &mut Session) -> Game {
        persist_active_game(&session.state, &mut session.saves).expect("save");
        let id = session.state.get_save_id().expect("a save");
        SaveManager::init(session.dir.path())
            .expect("the folder reopens")
            .load_game(&id)
            .expect("the save loads")
    }

    /// The career's facts without their order: an imported world holds its national teams in
    /// build order, a reload in name order, and each international match has its own dice.
    fn sorted_facts(game: &Game) -> Vec<String> {
        let mut lines: Vec<String> = fingerprint(game).lines().map(str::to_string).collect();
        lines.sort_unstable();
        lines
    }

    /// Given a new Real Madrid career in the corrected imported world, on the day of its first
    /// Champions League match,
    /// When the day is played live, as a spectator, delegated, instantly and by fast-forward,
    /// Then every way completes exactly that match, once, in the table and the books, closes the
    /// session, and the result survives a reload.
    #[test]
    #[ignore = "needs APFM_WORLD_JSON=<corrected FM24 world>; run with --release -- --ignored"]
    fn a_champions_league_night_is_played_in_every_match_mode() {
        let path = season_harness::fm24::world_path_from_env().expect("APFM_WORLD_JSON");
        let game = season_harness::fm24::build_fm24_career(&path, REAL_MADRID, 3)
            .expect("the career builds");
        let career = session_on(&game);
        let mut days = 0;
        let fixture = loop {
            if let Some(id) = continental_today(&career.game()) {
                break id;
            }
            advance_time_with_mode(&career.state, "delegate").expect("a day advances");
            days += 1;
            assert!(days < 200, "no Champions League night in 200 days");
        };
        let eve = career.game();
        println!("D17|night|{fixture}|{}", today(&eve));
        for path in ["live", "spectator", "delegate", "instant", "fast-forward"] {
            let mut session = session_on(&eve);
            match path {
                "live" | "spectator" => {
                    let response =
                        advance_time_with_mode(&session.state, path).expect("the day starts");
                    assert_eq!(response.action, "live_match", "{path}");
                    play_interactive_match(&session.state);
                }
                "fast-forward" => {
                    let next = (eve.clock.current_date + chrono::Duration::days(1))
                        .format("%Y-%m-%d")
                        .to_string();
                    crate::application::fast_forward::fast_forward(
                        &session.state,
                        &FastForwardRequest {
                            target_date: next,
                            policy: InterruptPolicy::ToTargetDate,
                        },
                        &mut |_| {},
                    )
                    .expect("fast-forward");
                }
                mode => {
                    advance_time_with_mode(&session.state, mode).expect("the day advances");
                }
            }
            assert!(
                session.state.with_live_match(|_| ()).is_none(),
                "{path}: a live session was left open"
            );
            let after = session.game();
            assert_the_night_counted_once(&eve, &after, &fixture, path);
            let reloaded = reread(&mut session);
            assert_eq!(ledger(&reloaded), ledger(&after), "{path}: after a reload");
            assert!(
                sorted_facts(&reloaded) == sorted_facts(&after),
                "{path}: the reloaded career differs from the saved one"
            );
        }
    }
}
