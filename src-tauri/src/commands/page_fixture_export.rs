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

/// The club's next scheduled match as `(competition id, fixture index, fixture id)`.
fn next_fixture_of(game: &Game, club: &str) -> (String, usize, String) {
    game.competitions
        .iter()
        .find_map(|competition| {
            competition
                .fixtures
                .iter()
                .position(|fixture| {
                    fixture.status == domain::league::FixtureStatus::Scheduled
                        && (fixture.home_team_id == club || fixture.away_team_id == club)
                })
                .map(|index| {
                    (
                        competition.id.clone(),
                        index,
                        competition.fixtures[index].id.clone(),
                    )
                })
        })
        .expect("the club has a scheduled match")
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

    let (competition_id, fixture_index, fixture_id) = next_fixture_of(&game, &club);
    let state = StateManager::new();
    state.set_game(game);
    // The senior list place by place and the recruiter's status, as their cards read them.
    let senior_places =
        super::squad_management::get_senior_places_internal(&state).expect("the senior places");
    let recruitment_status = super::squad_management::get_recruitment_status_internal(&state)
        .expect("the recruitment status");
    // Match preparation: the engine's own snapshot of the club's next fixture, as the match screen
    // is handed it when a match is started.
    let snapshot = super::live_match::start_live_match_internal(
        &state,
        fixture_index,
        "live",
        false,
        Some(&competition_id),
        Some(&fixture_id),
    )
    .expect("the match is prepared");
    // Whether each club has a league the game can play, as Home and the club choice ask it.
    let club_playability: std::collections::BTreeMap<String, super::jobs::ClubPlayabilityView> =
        state
            .get_game(|game| {
                game.teams
                    .iter()
                    .map(|team| team.id.clone())
                    .collect::<Vec<_>>()
            })
            .expect("a live game")
            .into_iter()
            .map(|team_id| {
                let view = super::jobs::club_playability_internal(&state, &team_id)
                    .expect("the club's playability");
                (team_id, view)
            })
            .collect();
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
         import type { MatchSnapshot } from \"../../components/match/types\";\n\
         import type { PlayerAdvancedStatsSummary } from \"../../components/playerProfile/PlayerProfile.helpers\";\n\
         import type { ClubPlayability } from \"../../services/jobService\";\n\
         import type { RecruitmentStatus, SeniorPlaces } from \"../../services/squadManagementService\";\n",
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
    write_export(&mut module, "matchSnapshot", "MatchSnapshot", &snapshot);
    write_export(
        &mut module,
        "matchRoute",
        "{ fixtureIndex: number; competitionId: string; fixtureId: string }",
        &serde_json::json!({
            "fixtureIndex": fixture_index,
            "competitionId": competition_id,
            "fixtureId": fixture_id,
        }),
    );
    write_export(
        &mut module,
        "playerStatsOverviews",
        "Record<string, PlayerAdvancedStatsSummary>",
        &stats,
    );
    write_export(
        &mut module,
        "clubPlayability",
        "Record<string, ClubPlayability>",
        &club_playability,
    );
    write_export(&mut module, "seniorPlaces", "SeniorPlaces", &senior_places);
    write_export(
        &mut module,
        "recruitmentStatus",
        "RecruitmentStatus",
        &recruitment_status,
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
    let (competition_id, fixture_index, fixture_id) = next_fixture_of(&game, &club);
    let replay = ofm_core::spatial_runner::build_selected_fixture_replay(
        &game,
        fixture_index,
        &competition_id,
        &fixture_id,
    )
    .expect("the real M12 engine plays the match");
    std::fs::write(out, replay.replay_json).expect("the replay is written");
}

/// FINAL15.1: the answer `simulate_spatial_match` gives for the harness career's next match, played
/// by the real M12 engine and finalised through the same path the command takes: the career after
/// the match, the score and the engine's own events. The post-match page is mounted on it in a
/// browser (`scripts/post-match-audits/post-match-audit.mjs`). Written to `APFM_POSTMATCH_OUT`, outside the
/// repository because it carries the whole career.
#[test]
#[ignore = "writes a file: set APFM_POSTMATCH_OUT to the destination"]
fn export_a_real_post_match_answer_of_the_harness_career() {
    let Some(out) = std::env::var_os("APFM_POSTMATCH_OUT") else {
        eprintln!("APFM_POSTMATCH_OUT is not set: nothing was exported");
        return;
    };
    let game = fixture_game();
    let club = game.manager.team_id.clone().expect("a club");
    let (competition_id, fixture_index, fixture_id) = next_fixture_of(&game, &club);
    let state = StateManager::new();
    state.set_game(game);
    super::live_match::start_live_match_internal(
        &state,
        fixture_index,
        "live",
        false,
        Some(&competition_id),
        Some(&fixture_id),
    )
    .expect("the match is prepared");
    let prepared = state
        .get_game(|game| {
            ofm_core::spatial_runner::build_selected_fixture_replay(
                game,
                fixture_index,
                &competition_id,
                &fixture_id,
            )
        })
        .expect("the career is open")
        .expect("the real M12 engine plays the match");
    let finalized =
        crate::application::live_match::finish_spatial_match(&state, prepared.report.clone())
            .expect("the match is finalised");
    let answer = super::spatial_match::SpatialMatchResponse::of(prepared.report, finalized.game);
    // What the two analysis buttons around this match ask: the report on the opponent before it
    // and the analysis of it afterwards.
    let opponent = answer
        .game
        .competitions
        .iter()
        .flat_map(|competition| &competition.fixtures)
        .find(|fixture| fixture.id == fixture_id)
        .map(|fixture| {
            if fixture.home_team_id == club {
                fixture.away_team_id.clone()
            } else {
                fixture.home_team_id.clone()
            }
        })
        .expect("the played fixture");
    let mut written = serde_json::to_value(&answer).expect("json");
    written["harnessAnalysis"] = serde_json::json!({
        "get_opponent_report": super::stats::get_opponent_report_internal(&state, Some(&opponent))
            .expect("an opponent report"),
        "get_match_analysis": super::stats::get_match_analysis_internal(&state, &fixture_id)
            .expect("a match analysis"),
    });
    std::fs::write(out, written.to_string()).expect("written");
}

/// ANALYTICS26: what the analysis screens receive for a real saved career, so the page harness can
/// render them with real volumes and names (`?page=analysis&answersSrc=<url>`), and the time each
/// command takes on it. The save is read from a copy (`APFM_ANALYSIS_SAVE=<saves dir>:<save id>`,
/// loading migrates the file) and the answers written to `APFM_ANALYSIS_OUT`, outside the
/// repository.
#[test]
#[ignore = "writes a file from a saved career: set APFM_ANALYSIS_SAVE and APFM_ANALYSIS_OUT"]
fn export_the_analysis_answers_of_a_saved_career() {
    let (Some(source), Some(out)) = (
        std::env::var("APFM_ANALYSIS_SAVE").ok(),
        std::env::var_os("APFM_ANALYSIS_OUT"),
    ) else {
        eprintln!("APFM_ANALYSIS_SAVE and APFM_ANALYSIS_OUT are not set: nothing was exported");
        return;
    };
    let (dir, id) = source.rsplit_once(':').expect("<saves dir>:<save id>");
    let provenance = serde_json::json!({ "source": "a saved career", "saveId": id });
    export_the_answers_of_a_save(
        std::path::Path::new(dir),
        id,
        std::path::Path::new(&out),
        provenance,
    );
}

/// A disposable career, made for this and for nothing else: a generated world (the gate's, seed 1),
/// the user's club played forward on delegation until it has real fixtures, results, a dressing
/// room and statistics, saved, and read back through the same commands the screens use. Written to
/// `APFM_HARNESS_CAREER_OUT` (outside the repository: it carries a whole career). It is what
/// `?answersSrc=` names for the analysis and dressing-room pages of the layout gate, so that no page
/// is judged on an answer somebody typed in.
#[test]
#[ignore = "writes a file: set APFM_HARNESS_CAREER_OUT to the destination"]
fn export_the_answers_of_a_disposable_played_career() {
    use crate::application::career::install_career;
    use crate::application::saving::persist_active_game;
    use crate::application::time_advancement::advance_time_with_mode;
    use season_harness::worlds::WorldSpec;

    let Some(out) = std::env::var_os("APFM_HARNESS_CAREER_OUT") else {
        eprintln!("APFM_HARNESS_CAREER_OUT is not set: nothing was exported");
        return;
    };
    const SEED: u64 = 1;
    const DAYS: u32 = 60;
    let game = WorldSpec::gate(SEED).build().expect("a generated world");
    let dir = tempfile::tempdir().expect("a temporary folder");
    let mut saves = db::save_manager::SaveManager::init(dir.path()).expect("saves");
    let id = saves
        .create_save_with_stats(&game, &domain::stats::StatsState::default(), "harness")
        .expect("the opening save");
    let state = StateManager::new();
    install_career(
        &state,
        game,
        domain::stats::StatsState::default(),
        Some(id.clone()),
    );
    let mut played = 0;
    for _ in 0..DAYS {
        if advance_time_with_mode(&state, "delegate").is_err() {
            break;
        }
        played += 1;
    }
    persist_active_game(&state, &mut saves).expect("the career is saved");
    let provenance = serde_json::json!({
        "source": "a disposable generated career",
        "world": "season_harness WorldSpec::gate",
        "seed": SEED,
        "daysPlayed": played,
        "saveId": id,
    });
    export_the_answers_of_a_save(dir.path(), &id, std::path::Path::new(&out), provenance);
    // The same career's next match, played by the real M12 engine, for the live match page: the
    // player ids in it are this career's, so the names the viewer shows can be checked against it.
    if let Some(replay_out) = std::env::var_os("APFM_HARNESS_REPLAY_OUT") {
        let mut saves = db::save_manager::SaveManager::init(dir.path()).expect("saves");
        let game = saves.load_game(&id).expect("the save loads");
        let club = game.manager.team_id.clone().expect("a club");
        let (competition_id, fixture_index, fixture_id) = next_fixture_of(&game, &club);
        let replay = ofm_core::spatial_runner::build_selected_fixture_replay(
            &game,
            fixture_index,
            &competition_id,
            &fixture_id,
        )
        .expect("the real M12 engine plays the match");
        std::fs::write(replay_out, replay.replay_json).expect("the replay is written");
    }
}

/// What every page the layout gate mounts on a saved career asks of the backend, answered by the
/// backend's own functions, with the career they came from and what is known of where it came from.
fn export_the_answers_of_a_save(
    dir: &std::path::Path,
    id: &str,
    out: &std::path::Path,
    mut provenance: serde_json::Value,
) {
    use super::stats;
    use ofm_core::analysis::cohort::Benchmark;
    use ofm_core::analysis::players::{PlayerStatsQuery, SortKey};
    use ofm_core::analysis::team::AnalysisQuery;
    use ofm_core::analysis::CompetitionScope;

    let mut saves = db::save_manager::SaveManager::init(dir).expect("saves");
    saves.load_saves().expect("index");
    let game = saves.load_game(id).expect("the save loads");
    let lines = saves.load_stats_state(id).expect("its statistics load");
    let club = game.manager.team_id.clone().expect("a club");
    let latest = lines
        .team_matches
        .iter()
        .rev()
        .find(|line| line.team_id == club)
        .map(|line| line.fixture_id.clone())
        .expect("a recorded match");
    let compared: Vec<String> = [
        game.players
            .iter()
            .find(|p| p.team_id.as_deref() == Some(club.as_str())),
        game.players
            .iter()
            .filter(|p| p.team_id.as_deref() == Some(club.as_str()))
            .nth(9),
        game.players
            .iter()
            .find(|p| p.team_id.as_deref().is_some_and(|team| team != club)),
    ]
    .into_iter()
    .flatten()
    .map(|p| p.id.clone())
    .collect();
    let state = StateManager::new();
    let wire = serde_json::to_value(game.ui_clone()).expect("the wire game");
    state.set_game(game);
    state.set_stats_state(lines);

    let team = |benchmark| AnalysisQuery {
        team_id: club.clone(),
        competition: CompetitionScope::League,
        benchmark,
        ..AnalysisQuery::default()
    };
    let players = PlayerStatsQuery {
        team_id: club.clone(),
        competition: CompetitionScope::League,
        limit: 25,
        ..PlayerStatsQuery::default()
    };
    let top = PlayerStatsQuery {
        limit: 3,
        sort: SortKey::Contributions,
        ..players.clone()
    };
    let mut answers = serde_json::Map::new();
    let mut read = |key: &str, answer: &dyn Fn() -> serde_json::Value| {
        let mut millis: Vec<f64> = Vec::new();
        let mut value = serde_json::Value::Null;
        for _ in 0..21 {
            let start = std::time::Instant::now();
            value = answer();
            millis.push(start.elapsed().as_secs_f64() * 1000.0);
        }
        millis.sort_by(f64::total_cmp);
        println!(
            "A26-COMMAND {key} median={:.2}ms p95={:.2}ms bytes={}",
            millis[10],
            millis[19],
            value.to_string().len()
        );
        answers.insert(key.to_string(), value);
    };
    let json = |v: &dyn erased::Answer| v.json();
    read("get_team_analysis", &|| {
        json(&stats::get_team_analysis_internal(&state, &team(Benchmark::Competition)).expect("ok"))
    });
    read("get_team_analysis:worldwide", &|| {
        json(&stats::get_team_analysis_internal(&state, &team(Benchmark::Worldwide)).expect("ok"))
    });
    read("get_player_statistics", &|| {
        json(&stats::get_player_statistics_internal(&state, &players).expect("ok"))
    });
    read("get_player_statistics:top", &|| {
        json(&stats::get_player_statistics_internal(&state, &top).expect("ok"))
    });
    read("get_opponent_report", &|| {
        json(&stats::get_opponent_report_internal(&state, None).expect("ok"))
    });
    read("get_match_analysis", &|| {
        json(&stats::get_match_analysis_internal(&state, &latest).expect("ok"))
    });
    read("compare_players", &|| {
        json(&stats::compare_players_internal(&state, &compared).expect("ok"))
    });
    // DYNAMICS27: the dressing room, the profile's standing and a team meeting.
    read("get_dressing_room", &|| {
        json(&crate::commands::dynamics::get_dressing_room_internal(&state).expect("ok"))
    });
    for id in &compared {
        read(&format!("get_player_stats_overview:{id}"), &|| {
            json(&stats::get_player_stats_overview_internal(&state, id).expect("ok"))
        });
    }
    let meeting = crate::application::interactions::Request {
        kind: domain::interactions::InteractionKind::TeamMeeting,
        competition_id: None,
        fixture_id: None,
    };
    read("get_interaction_offer:teamMeeting", &|| {
        json(&crate::application::interactions::offer(&state, &meeting).expect("ok"))
    });
    let offered = crate::application::interactions::offer(&state, &meeting).expect("ok");
    if let Some(topic) = offered.topics.first() {
        let choice = domain::interactions::Choice {
            topic: topic.id.clone(),
            option: topic.options[0].clone(),
        };
        let (outcome, _) =
            crate::application::interactions::commit(&state, &meeting, &[choice], false)
                .expect("held");
        answers.insert(
            "commit_interaction:teamMeeting".to_string(),
            serde_json::to_value(outcome).expect("json"),
        );
    }
    // What the shell around every page asks for the user's own club, answered for this career.
    answers.insert(
        format!("get_finance_snapshot:{club}"),
        json(&super::finances::get_finance_snapshot_internal(&state, Some(&club)).expect("ok")),
    );
    answers.insert(
        format!("get_club_league_standing:{club}"),
        state
            .get_game(|game| {
                serde_json::to_value(ofm_core::slices::teams::query_club_league_standing(
                    game, &club,
                ))
                .expect("json")
            })
            .expect("a live game"),
    );
    // Whether each club has a league the game can play: what Home and the club choice ask.
    let clubs: Vec<String> = state
        .get_game(|game| game.teams.iter().map(|team| team.id.clone()).collect())
        .expect("a live game");
    for team_id in &clubs {
        answers.insert(
            format!("get_club_playability:{team_id}"),
            json(&crate::commands::jobs::club_playability_internal(&state, team_id).expect("ok")),
        );
    }
    let (career_token, state_revision, date, manager) = state
        .get_game(|game| {
            (
                game.career_token,
                game.state_revision,
                game.clock.current_date.to_rfc3339(),
                format!("{} {}", game.manager.first_name, game.manager.last_name),
            )
        })
        .expect("a live game");
    provenance["careerToken"] = career_token.into();
    provenance["stateRevision"] = state_revision.into();
    provenance["gameDate"] = date.into();
    provenance["manager"] = manager.into();
    provenance["club"] = club.clone().into();
    provenance["commands"] = answers.keys().cloned().collect::<Vec<_>>().into();
    let document = serde_json::json!({
        "gameState": wire,
        "answers": answers,
        "provenance": provenance,
    });
    std::fs::write(out, serde_json::to_string(&document).expect("json")).expect("written");
}

/// Any serialisable answer as a value, so the reads above can share one timing loop.
mod erased {
    pub trait Answer {
        fn json(&self) -> serde_json::Value;
    }

    impl<T: serde::Serialize> Answer for T {
        fn json(&self) -> serde_json::Value {
            serde_json::to_value(self).expect("a value")
        }
    }
}
