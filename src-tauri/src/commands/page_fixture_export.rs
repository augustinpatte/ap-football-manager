//! FINAL15 C2: the answers of the commands whose projections live in this crate, for the
//! frontend's page harness (`src/dev/pageHarness`).
//!
//! `ofm_core/examples/page_fixture.rs` generates the harness career, but it cannot call this crate,
//! so the staff overview, the staff candidates and the player's advanced statistics were never
//! rendered by the visual audit. This test reads the *same career* back from the committed fixture
//! (its `gameState` is the serialised `Game`), calls the same functions the commands call, and
//! writes their answers next to it. Ignored unless asked for, like the replay export:
//!
//! ```text
//! APFM_WRITE_COMMAND_FIXTURE=1 cargo test --manifest-path src-tauri/Cargo.toml --lib \
//!     export_the_command_answers_for_the_page_harness -- --ignored
//! ```
//!
//! The one thing it sets by hand is each player's season totals (a fresh career has played no
//! match), so the advanced-statistics card has something to lay out; the percentile and peer-group
//! logic is the command's own.

use std::fmt::Write as _;

use domain::player::PlayerSeasonStats;
use ofm_core::game::Game;
use ofm_core::state::StateManager;
use serde::Serialize;

const FIXTURE: &str = "../src/dev/pageHarness/fixture.generated.ts";
const OUTPUT: &str = "../src/dev/pageHarness/fixture.commands.generated.ts";

/// The `gameState` literal of the committed fixture, back into a `Game`.
fn fixture_game() -> Game {
    let source = std::fs::read_to_string(FIXTURE).expect("the committed page fixture");
    let start = source
        .find("export const gameState = ")
        .expect("the fixture exports gameState")
        + "export const gameState = ".len();
    let end = source[start..]
        .find(" satisfies GameStateData;")
        .expect("the fixture types gameState")
        + start;
    serde_json::from_str(&without_trailing_commas(&source[start..end]))
        .expect("gameState is a serialised Game")
}

/// The fixture is a TypeScript literal, which allows a comma before a closing bracket; JSON does
/// not. Commas inside strings are left alone.
fn without_trailing_commas(literal: &str) -> String {
    let chars: Vec<char> = literal.chars().collect();
    let mut out = String::with_capacity(literal.len());
    let (mut in_string, mut escaped) = (false, false);
    for (index, &ch) in chars.iter().enumerate() {
        if in_string {
            out.push(ch);
            match (escaped, ch) {
                (true, _) => escaped = false,
                (false, '\\') => escaped = true,
                (false, '"') => in_string = false,
                _ => {}
            }
            continue;
        }
        if ch == ',' {
            let next = chars[index + 1..].iter().find(|c| !c.is_whitespace());
            if matches!(next, Some('}' | ']')) {
                continue;
            }
        }
        if ch == '"' {
            in_string = true;
        }
        out.push(ch);
    }
    out
}

fn write_export<T: Serialize>(module: &mut String, name: &str, ty: &str, value: &T) {
    let json = serde_json::to_string(&serde_json::to_value(value).expect("a value")).expect("json");
    writeln!(module, "\nexport const {name} = {json} satisfies {ty};").expect("write");
}

/// A season of plausible totals for the player at `index`, so a card with percentiles has data.
fn played_season(index: usize) -> PlayerSeasonStats {
    let n = u32::try_from(index % 9).unwrap_or(0);
    PlayerSeasonStats {
        appearances: 18 + n,
        minutes_played: (18 + n) * 80,
        detail_minutes_played: (18 + n) * 80,
        goals: n % 5,
        assists: n % 4,
        avg_rating: 6.4 + n as f32 / 10.0,
        rated_appearances: 18 + n,
        shots: 20 + n * 3,
        shots_on_target: 9 + n,
        passes_completed: 400 + n * 20,
        passes_attempted: 500 + n * 20,
        tackles_won: 12 + n,
        interceptions: 8 + n,
        fouls_committed: 10 + n % 6,
        ..Default::default()
    }
}

#[test]
#[ignore = "writes src/dev/pageHarness/fixture.commands.generated.ts: set APFM_WRITE_COMMAND_FIXTURE"]
fn export_the_command_answers_for_the_page_harness() {
    if std::env::var_os("APFM_WRITE_COMMAND_FIXTURE").is_none() {
        return;
    }
    let mut game = fixture_game();
    let club = game.manager.team_id.clone().expect("a club");
    let squad_ids: Vec<String> = game
        .players
        .iter()
        .filter(|player| player.team_id.as_deref() == Some(club.as_str()))
        .map(|player| player.id.clone())
        .collect();
    for (index, id) in squad_ids.iter().enumerate() {
        if let Some(player) = game.players.iter_mut().find(|player| &player.id == id) {
            player.stats = played_season(index);
        }
    }

    let overview = super::staff::staff_overview_of(&game).expect("the staff overview");
    let candidates = super::staff::search_candidates_of(&game, None, 0).expect("candidates");
    let recommendations = ofm_core::staff_system::assistant::recommendations(&game, &club);
    let recommendations = ofm_core::staff_system::assistant::recommendations(&game, &club);

    let state = StateManager::new();
    state.set_game(game);
    let mut stats = std::collections::BTreeMap::new();
    for id in &squad_ids {
        let answer = super::stats::get_player_stats_overview_internal(&state, id)
            .expect("the player's statistics overview");
        stats.insert(id.clone(), answer);
    }

    let mut module = String::from(
        "// Generated by the ignored test `export_the_command_answers_for_the_page_harness`\n\
         // (src-tauri/src/commands/page_fixture_export.rs) from the same career as fixture.generated.ts.\n\
         // Do not edit: regenerate it. Each value `satisfies` the frontend type its command returns.\n\n\
         import type { AssistantRecommendation, CandidateView, StaffOverview } from \"../../services/staffService\";\n\
         import type { PlayerAdvancedStatsSummary } from \"../../components/playerProfile/PlayerProfile.helpers\";\n",
    );
    write_export(&mut module, "staffOverview", "StaffOverview", &overview);
    write_export(
        &mut module,
        "staffCandidates",
        "CandidateView[]",
        &candidates,
    );
    write_export(
        &mut module,
        "assistantRecommendations",
        "AssistantRecommendation[]",
        &recommendations,
    );
    write_export(
        &mut module,
        "playerStatsOverviews",
        "Record<string, PlayerAdvancedStatsSummary>",
        &stats,
    );
    std::fs::write(OUTPUT, module).expect("the fixture is written");
}

/// The next match of the harness career's own club, played by the real M12 engine, as a replay
/// document: the document the live 2D viewer plays, with the career's real player ids, so the
/// page harness can check the names the viewer shows. Written to `APFM_REPLAY_OUT` (outside the
/// repository: it is large).
#[test]
#[ignore = "writes a file: set APFM_REPLAY_OUT to the destination"]
fn export_a_real_match_of_the_harness_career() {
    let Some(out) = std::env::var_os("APFM_REPLAY_OUT") else {
        return;
    };
    let game = fixture_game();
    let club = game.manager.team_id.clone().expect("a club");
    let (competition_index, fixture_index) = game
        .competitions
        .iter()
        .enumerate()
        .find_map(|(competition_index, competition)| {
            competition
                .fixtures
                .iter()
                .position(|fixture| {
                    fixture.status == domain::league::FixtureStatus::Scheduled
                        && (fixture.home_team_id == club || fixture.away_team_id == club)
                })
                .map(|fixture_index| (competition_index, fixture_index))
        })
        .expect("the club has a scheduled match");
    let competition = &game.competitions[competition_index];
    let fixture = &competition.fixtures[fixture_index];
    let replay = ofm_core::spatial_runner::build_selected_fixture_replay(
        &game,
        fixture_index,
        &competition.id,
        &fixture.id,
    )
    .expect("the real M12 engine plays the match");
    std::fs::write(out, replay.replay_json).expect("the replay is written");
}
