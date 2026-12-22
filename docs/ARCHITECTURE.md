# Architecture

OpenFoot Manager is a desktop football management simulation built with **Tauri** (Rust backend) and **React** (TypeScript frontend). This document describes the project structure, key architectural decisions, and how the pieces fit together.

---

## Technology Stack

| Layer | Technology | Purpose |
|-------|-----------|---------|
| **Desktop shell** | Tauri v2 | Native window, IPC, file system access |
| **Backend** | Rust | Game logic, simulation, persistence |
| **Frontend** | React + TypeScript | UI rendering, user interaction |
| **Styling** | Tailwind CSS | Utility-first CSS framework |
| **State (frontend)** | Zustand | Lightweight stores for game and settings |
| **i18n** | i18next + react-i18next | Internationalization (7 locales) |
| **Build** | Vite | Frontend bundler and dev server |

---

## Project Structure

```
openfootmanager/
├── src/                          # Frontend (React + TypeScript)
│   ├── components/               # Reusable UI components
│   │   ├── match/                # Match day sub-components
│   │   └── ui/                   # Design system primitives (Badge, ThemeToggle)
│   ├── context/                  # React contexts (ThemeContext)
│   ├── i18n/                     # Internationalization config + locale files
│   │   └── locales/              # en.json, de.json, es.json, fr.json, it.json, pt.json, pt-BR.json
│   ├── lib/                      # Shared utilities (helpers.ts, countries.ts)
│   ├── pages/                    # Route-level pages
│   ├── services/                 # Frontend Tauri/invoke wrappers
│   ├── store/                    # Zustand stores (gameStore, settingsStore)
│   ├── utils/                    # Frontend helpers and i18n adapters
│   ├── App.tsx                   # Router setup
│   └── main.tsx                  # Entry point
├── src-tauri/                    # Backend (Rust + Tauri)
│   ├── src/
│   │   └── lib.rs                # Tauri commands, app setup, settings
│   ├── crates/
│   │   ├── domain/               # Pure data types (no logic)
│   │   ├── engine/               # Match simulation engine
│   │   ├── ofm_core/             # Game logic, state, turn processing
│   │   └── db/                   # Save/load persistence
│   ├── data/                     # External definition files (names, teams JSON)
│   └── databases/                # Bundled world database files
├── docs/                         # Documentation
├── public/                       # Static assets
└── images/                       # Branding assets
```

---

## Crate Architecture

The Rust workspace holds seven packages — four library crates, two binaries, and the Tauri
application itself — with these dependency boundaries:

Listed rather than drawn, because the previous box diagram put `engine` on top of `domain` — the
one edge this codebase forbids — and put `db` below `ofm_core`, which is backwards. Each arrow
below is a `path` dependency in that crate's own `Cargo.toml`, and
`src-tauri/tests/architecture.rs` fails the build if the two leaves ever gain one.

```text
  Tauri commands          src/commands/, src/application/, src/mcp_server/
                          → domain, engine, ofm_core, db

  db                      SQLite persistence
                          → domain, ofm_core

  ofm_core                game logic, state, turn processing
                          → domain, engine

  engine                  match simulation          → nothing in this workspace
  domain                  pure data types           → nothing in this workspace

  ofm-cli                 standalone CLI binary     → ofm_core
  sim-bench               balance benchmark harness → engine
  season-harness          multi-season invariant gate → domain, ofm_core
```

Two things about this graph are worth stating plainly, because both have been documented backwards
before:

- **`engine` and `domain` are independent leaves.** Neither depends on anything else in the
  workspace — `engine`'s only dependencies are `log`, `rand` and `serde`. `engine` in particular
  does *not* sit on `domain`; see "Engine Isolation" below for why that is deliberate.
- **`db` depends on `ofm_core`, not the other way round.** Persistence sits *above* game logic
  here. That is a layering inversion against how the crates are usually described, and it is
  recorded because it is true, not because it is the intended design.

### `domain` — Pure Data Types

Contains only structs and enums with no game logic. All other crates depend on it.

- **`player.rs`** — `Player`, `PlayerAttributes` (19 attributes), `Position`, `PlayerTrait` (20 traits), `PlayerSeasonStats`, `Injury`, `TransferOffer`
- **`team.rs`** — `Team`, `PlayStyle`, `TrainingFocus`, `TrainingIntensity`, `TrainingSchedule`, `TeamColors`
- **`staff.rs`** — `Staff`, `StaffRole` (4 roles), `CoachingSpecialization` (7 specializations), `StaffAttributes`
- **`manager.rs`** — `Manager`, `ManagerCareerStats`, `ManagerCareerEntry`
- **`league.rs`** — `League`, `Fixture`, `StandingEntry`, `MatchResult`, `GoalEvent`
- **`message.rs`** — `InboxMessage`, `MessageCategory` (15 categories), `MessagePriority`, `MessageAction`, `ActionType`
- **`news.rs`** — `NewsArticle`, `NewsCategory` (8 categories), `NewsMatchScore`

**Design decision**: Domain types use `#[serde(default)]` extensively on newer fields for backward compatibility with old save files.

### `engine` — Match Simulation

Self-contained simulation engine, deliberately **decoupled from `domain`**. Defines its own mirror types (`PlayerData`, `TeamData`, `Position`, `PlayStyle`) so it can be tested and evolved independently.

See [MATCH_SIMULATION.md](MATCH_SIMULATION.md) for full details.

- **`engine.rs`** — Instant full-match simulation (`simulate()`, `simulate_with_rng()`). Reached only by the tools now — `sim-bench` and the `sim_lab` command — since every fixture in an actively simulated competition goes through `live_match`
- **`live_match.rs`** — Step-by-step `LiveMatchState` with phase management, commands, substitutions. The path every match in an active competition takes, watched or not. Dormant competitions and national-team fixtures use their own cheaper models
- **`ai.rs`** — AI manager decisions (`AiProfile`, `ai_decide()`)
- **`types.rs`** — Engine-specific data types and `MatchConfig`
- **`event.rs`** — `MatchEvent` + `EventType` (22 variants)
- **`report.rs`** — `MatchReport`, `TeamStats`, `PlayerMatchStats`, `GoalDetail`

### `ofm_core` — Game Logic

The core game loop — ties domain, engine, and all game systems together.

- **`game.rs`** — `Game` struct (the root game state: clock, manager, teams, players, staff, messages, news, league)
- **`clock.rs`** — `GameClock` with date tracking and day advancement
- **`state.rs`** — `StateManager` with `Mutex<Option<Game>>` and `Mutex<Option<LiveMatchSession>>` for thread-safe Tauri access
- **`turn.rs`** — Day processing: match simulation, domain↔engine conversion, stats application, news generation
- **`training.rs`** — Training system: attribute gains, condition management, staff bonuses, fitness warnings
- **`schedule.rs`** — Round-robin league schedule generation (circle method)
- **`generator.rs`** — World generation: name/team definition loading, player/staff/team creation
- **`live_match_manager.rs`** — `LiveMatchSession` wrapping the engine's `LiveMatchState` with RNG, AI profiles
- **`messages.rs`** — Inbox message generation (welcome, match previews/results, board directives, etc.)
- **`job_offers.rs`** — Vacancy-backed job opportunities, direct applications, offer responses, and offer expiry
- **`firing.rs`** — Board warning/firing flow and managerial-change dismissal news
- **`ai_hiring.rs`** — AI manager seeding, vacancy aging, and delayed replacement hires
- **`board_objectives.rs`** — Board objective messages and objective tracking
- **`news.rs`** — News article generation (match reports, league roundups, standings, season previews, managerial appointments)

### `db` — Persistence

Save/load functionality:

- **`save_manager.rs`** — Save slot orchestration, load/save flows, and round-trip tests
- **`game_persistence.rs`** — `Game` serialization/deserialization between runtime state and storage records
- **`repositories/`** — SQLite repositories for saves, metadata, news, and related persistence records
- Persistence policy: repository queries use static SQL with bound parameters for runtime values, and save writes are committed transactionally to avoid partial persistence.

---

## State Management

### Backend State

The `StateManager` (in `ofm_core/state.rs`) holds the active game and live match session behind `Mutex` locks:

```rust
pub struct StateManager {
    pub active_game: Mutex<Option<Game>>,
    pub live_match: Mutex<Option<LiveMatchSession>>,
}
```

This is registered as Tauri managed state and accessed by all commands via `State<StateManager>`.

**Key pattern**: Commands acquire the mutex, clone the `Game` for return, and release the lock. Mutations happen inside the lock scope.

### State revision (ordering of answers)

Two commands can both succeed on the backend in the order A, B and their answers still reach the
screen as B, A. The screen must not end on A. Every `Game` the backend sends therefore carries
`career_token` (which installed career it is) and `state_revision` (how many writes that career
has had), and `gameStore.setGameState` refuses an older picture:

* `StateManager::update_game` advances `Game::state_revision` by one **before** its closure runs, under
  the game lock, so a snapshot taken inside the closure (`ui_clone`) already carries the revision of
  the state it shows, and a closure that swaps the whole `Game` cannot rewind it. A write that finds
  nothing to do still advances it; only the order matters.
* `update_game_when` is the same for a change that may be refused: when the closure's answer is a
  refusal (or a replay), the revision is put back, so a refusal leaves the game byte for byte as it
  was. `run_transaction` and `advance_to_next_season_internal` use it.
* `set_game` assigns the revision itself: the same career continues its count (+1, even when the
  argument is an older clone), a different career starts at 1. A new career always has a new
  `career_token` (never reused in a process, increasing), so revisions are never compared across
  careers: a higher token is a newer career, a lower one is a career that was replaced.
* The revision is not saved (a load is a new install). It is a field of `Game` with
  `#[serde(default)]`; no SQLite column, and the transaction ledger holds no snapshot.
* The screen (`store/gameSnapshotOrder.ts`, applied in `setGameState`): same career, lower revision →
  dropped; same revision → accepted (the screen's own edit of that state); a lower career token →
  dropped; a snapshot with no stamp (an older backend, a fixture) → accepted. Every path that puts
  a whole game into the store passes this one gate: transactions, `get_active_game` refreshes,
  `game-state-changed` events from MCP, time advancement, fast-forward.

What it does **not** cover: commands that return only a slice of the game (the inbox's
`setMessages`) are not stamped, and after `clearGame` nothing remains to compare against, so a late
answer of the career just left is not recognised by revision (the `careerEpoch` guards cover the
dialogs that matter).

### Frontend State

Two Zustand stores:

- **`gameStore`** — Active game state (`GameStateData`), manager info, `hasActiveGame` flag. Updated after every Tauri command that returns game state, through the ordering gate described above.
- **`settingsStore`** — `AppSettings` (theme, language, currency, match preferences). Loaded once on Settings page mount, persisted via Tauri commands.

---

## Tauri Command Interface (IPC)

All frontend↔backend communication goes through Tauri's `invoke()` mechanism. Commands are defined in `src-tauri/src/lib.rs` and registered in the Tauri builder.

### Game Lifecycle Commands

| Command | Parameters | Returns | Description |
|---------|-----------|---------|-------------|
| `list_world_databases` | — | `Vec<WorldDatabaseInfo>` | Scan for available world databases |
| `start_new_game` | first_name, last_name, dob, nationality, world_source? | — | Create game, generate or load world |
| `validate_manager_dob` | dob, start_year, start_phase | `Option<String>` | The translation key of what is wrong with a manager's date of birth on the day a generated-world career opens (1 June in a World Cup summer, else 1 July, plus 120 days mid-season), or null. The one age rule `start_new_game` applies; the create-manager form shows the answer. A historical package can set its own opening date, so `start_new_game` still has the last word |
| `choose_team` | team_id | `Game` | Assign manager to a team |
| `get_active_game` | — | `GameStateData` | Get current game state |
| `get_career_stage` | — | `awaitingClub` \| `unemployed` \| `employed` | Decided in Rust (`career_stage`): a manager with no club who has never held one is awaiting a club, so the menu and dashboard send them to team selection; a sacked manager stays on the dashboard |
| `advance_time` | — | `Game` | Advance one day |
| `advance_time_with_mode` | mode | `{action, game?, snapshot?}` | Advance with match mode preference |
| `skip_to_match_day` | — | `Game` | Fast-forward to next fixture |
| `fast_forward_to_date` | `request: { target_date, policy }` | `FastForwardResponse` | Play every day up to a date; emits `fast-forward-progress`. See [`FAST_FORWARD.md`](FAST_FORWARD.md) |
| `cancel_fast_forward` | — | `bool` | Stop the running fast-forward at the next day boundary |
| `save_game` | — | — | Persist current game |
| `load_game` | save_id | — | Load a saved game |
| `exit_to_menu` | — | — | Save and clear active game |

### Transfer Transactions and Related Reads

Every command that moves money or players (`make_transfer_bid`, `make_loan_offer`,
`exercise_loan_buy_option`, `respond_to_offer`, `respond_to_loan_offer`, `counter_offer`,
`counter_loan_offer`) takes an optional `request: { id, careerToken }` stamp and runs through
`StateManager::run_transaction` (`ofm_core/src/transactions.rs`): read, change and commit under one
hold of the game lock, all-or-nothing (a refusal after the change has started leaves the game
untouched), and a repeat of the same id replays the first outcome instead of running again.

The protocol that makes a lost answer safe:

* A request is `in_progress` from the moment its command arrives (before it waits for the game
  lock), not only once it has finished, so "unknown" can never mean "still running".
* An id that was never seen is not proof that the command will never arrive. `settle_transaction`
  closes it (`abandoned`): a late delivery is then refused with `be.error.transactions.requestAbandoned`,
  and only then is "it did not run" a fact. The screen retries with a new id.
* An id belongs to one operation (`requestIdReused`) and one career: the stamp carries the
  `Game.career_token` the screen was showing, a command for another career is refused before it
  writes (`careerChanged`), and the ledger is emptied whenever the installed career changes
  (`set_game` with another token, `clear_game`).
* On the first delivery the returned `game` is taken under the same hold of the lock as the commit;
  a replay has no snapshot of that moment and returns the game as it is now.
* The screen (`transactionService.ts`) chases a lost answer with `settle_transaction`, waits while it
  is `in_progress` (about 5 s), and otherwise reports `went-through`, `refused`, `failed` (proved not
  to have run), `in-progress` / `unconfirmed` (do not retry; same id) or `career-changed`.

| Command | Parameters | Returns | Description |
|---------|-----------|---------|-------------|
| `get_transaction_status` | request_id, career_token? | `{state: unknown \| in_progress \| committed \| refused \| abandoned \| career_changed, error?}` | Read-only: what became of a request id. `unknown` is not final |
| `settle_transaction` | request_id, career_token? | same | As above, but an id never seen is closed (`abandoned`) so a late delivery cannot run |
| `get_departure_blockers` | — | `Map<player_id, error key>` | The manager's players the squad floor would not let leave today, each with the refusal a sale, loan or release of his would get; the offers list closes Accept and Counter for them |
| `get_user_schedule` | — | `UserSchedule` | The manager's matches from every competition in the game, in date order, with the next one marked; a projection of the competitions' own fixtures, no calendar of its own |

### Match Commands

| Command | Parameters | Returns | Description |
|---------|-----------|---------|-------------|
| `start_live_match` | fixture_index, mode, allows_extra_time | `MatchSnapshot` | Initialize a live match session |
| `step_live_match` | minutes | `Vec<MinuteResult>` | Advance simulation by N minutes |
| `apply_match_command` | command | `MatchSnapshot` | Send a tactical command |
| `get_match_snapshot` | — | `MatchSnapshot` | Get current match state |
| `finish_live_match` | — | `Game` | Apply results and clean up |
| `start_interactive_match` | — | `InteractiveSnapshot` | Start an M12 session for the live session's fixture (idempotent) |
| `get_interactive_match_state` | event_cursor | `InteractiveSnapshot` | The session as the engine has it, and the key events from the cursor |
| `advance_interactive_match` | request, event_cursor, capture_frames? | `AdvanceSnapshot` | Play on to a target (minutes, seconds or the end), a stop (break, goal, dismissal, injury) or full time; the computer managers act inside. With `capture_frames` the answer carries the frames of the stretch, read from the engine's world for the 2D screen ([`docs/archive/integration/i6-2d-match-experience.md`](archive/integration/i6-2d-match-experience.md)) |
| `submit_match_command` | command, event_cursor | `OrderSnapshot` | An order from the manager (tactics, formation, substitution, cancel), idempotent by command id and checked against a revision |
| `set_interactive_pause` | paused, event_cursor | `InteractiveSnapshot` | Pause or resume the engine clock; a paused match still takes orders |
| `set_interactive_assistant` | active, event_cursor | `InteractiveSnapshot` | Hand the player's side to the assistant (needs the tactics duty delegated) or take it back |
| `finish_interactive_match` | — | `FinishLiveMatchResponse` | Apply a match that reached full time through the one finalisation (`finish_spatial_match`); refused before full time |
| `load_spatial_replay` | competition_id, fixture_id | `{ replay_json }?` | The stored 2D replay of a played match in the shape the viewer draws (`ofm_core::replay_view`); never simulates |
| `list_match_replays` | — | `ReplayAvailability` | Which matches have a stored replay, which had one that was dropped, and how many a career keeps; no document is read |
| `get_resumable_match` | — | `FixtureIdentity?` | The match restored from the save, if the career was saved in the middle of one (the menu then opens it) |
| `take_match_restore_notice` | — | `string?` | One-time translation key: a match saved in progress could not be resumed and will start again from kick-off |

### Team Management Commands

| Command | Parameters | Returns | Description |
|---------|-----------|---------|-------------|
| `get_club_league_standing` | team_id | The club's league table, position and standing, or null | Any club, not only the manager's; in a split season the half the year is on; cups have no table |
| `get_scouted_report` | player_id | The scout's dated attribute snapshot with `out_of_date`, or null | Out of date means scouted before the current season started; decided in Rust |
| `get_scouting_dossier` | — | The club's reports and shortlist as `ScoutingTargetView`s | Estimated ranges (an 80 % plausible interval of a noisy reading, so the true value is outside about one time in five), confidence, whether the scouts disagree, whether the report predates the noisy model, outlook, squad impact, fee and wage fit, risks; never hidden potential. Model: `ofm_core::scouting_observation` |
| `get_scouting_targets` | player_ids | The same view for chosen players (reports optional) | Used by the MCP server and tests; the screens read the dossier |
| `shortlist_player` / `unshortlist_player` | player_id | The updated game | At most 30; refuses the club's own players |
| `cancel_scouting` / `reassign_scouting` | assignment_id (, scout_id) | The updated game | Player jobs; reassignment needs an idle scout |
| `get_academy_review` | — | Each academy player's verdict (`ready_for_senior`, `loan_candidate`, `keep_developing`, `unlikely_to_progress`) with reasons, his exact rating, his **ceiling as the youth staff's estimate** (`RatingView::Estimate`, an 80 % interval that can miss, never the development model's potential), whether promoting, loaning, staying and renewing are `recommended` / `available` / `blocked` and why, his individual training focus, and a summary of the youth department's precision | Advice only; promotion, loan listing, training focus, renewal and release use the existing commands. Built on `ofm_core::academy_assessment` (see [`docs/archive/2026-11-alpha/youth-academy-and-decision-quality.md`](archive/2026-11-alpha/youth-academy-and-decision-quality.md)) |
| `get_player_knowledge` | player_ids | Per player: `own`, `known` (a club in the manager's division), `scouted` (with `scouted_on` and `current`) or `unknown` (a player the club has not scouted); an id that matches no player is omitted from the answer | The one rule for what the manager's club knows about a player (`ofm_core::player_knowledge`); screens hide what it does not know. The serialized `Game` still carries every value |
| `get_player_timeline` | player_id | `PlayerTimeline`: the milestones the game observed for a player the club follows (debut, first goal, landmarks, hat-trick, major injury and return, academy arrival and promotion, trophies, awards, retirement) with the registered moves read from his movement ledger, for an active or a retired player; `followed` and `trackingSince` say how far the record goes | Read-only. `ofm_core::career_memory`; the memory (migration v077) is kept out of the copy the screens receive |
| `get_player_development` | player_id | `PlayerDevelopment`: the club's monthly readings of one of its own players (rating, groups, every attribute, season minutes, injured days, value, and the youth staff's *assessed* ceiling band), owned now or not | Read-only. Only players whose contract the club holds are read; never the true ceiling. `ofm_core::development_history` |
| `get_season_review_seasons` | club_id (optional) | The reviews the career holds, newest first, each with its identity `(club_id, season)`, the club and manager as named then, and whether the tenure was partial. Every club's unless one is named; works while the manager has no club | Read-only |
| `get_season_review` | season, club_id (optional; the current club when absent) | `SeasonReview`: the immutable review of one finished club-season (table, competitions with the furthest round where the archive has rounds, objectives, leaders counted for the club only, biggest win, milestones, registered moves incl. loan purchases and retired players, a finance section from the cash journal, squad change, comparison with the previous season), or `null` | Written inside the rollover (`ofm_core::season_review`): the leaders from the club-season ledger fed by `career_memory::observe_match`, the finances at the seal. A club the manager left mid-season is not reviewed for that season. `unavailable` names what could not be established; reviews more than 12 seasons old keep summary facts and say what detail was compacted |
| `get_team_analysis` | query: team_id, season (optional), competition (`competitive`/`league`/`cup`/`continental`), competitionId (optional), benchmark (`competition`/`worldwide`), venue (`any`/`home`/`away`), last (optional) | `TeamAnalysis`: results and points (league only), goals, clean sheets, engine-measured detail over the measured matches only (with their count), home/away split, a rolling 5-match trend, the newest 40 matches, and a standing with every compared club of the **same competition and edition** (or, asked for, clubs worldwide, ranks only), or the reason there is none; `null` for a club with no recorded match | Read-only, computed in place from the recorded team lines (`ofm_core::analysis::team`); nothing is stored. A lightweight match is never a measured zero. A line recorded before v078 is placed in a competition only by an exact record of its fixture |
| `get_player_statistics` | query: team_id, population (`team`/`competition`), season, competition, competitionId, position, minMinutes, search, sort, ascending, offset, limit (at most 100) | `PlayerStatistics`: recorded performance per player for the club he played for that day, per-90 rates from 270 minutes, percentiles among players of the same position in the same competition (450 minutes and 10 players), or `null` | Read-only (`ofm_core::analysis::players`). No rating of ability is in the answer |
| `get_opponent_report` | team_id (optional: the manager's next opponent) | `OpponentReport`: recent form, home and away record, league place, registered formation and style, ranks in its league, late goals, its most decisive current players, optional suggestions; only matches before kickoff | Read-only, public records only (`ofm_core::analysis::preview`) |
| `get_match_analysis` | fixture_id | `MatchReview`: score, timeline, both sides' figures against their usual, and statements kept apart as observations, readings and optional suggestions; absent figures stay absent | Read-only (`ofm_core::analysis::match_review`) |
| `get_dressing_room` | none | `DressingRoom` for the manager's club, or `null`: mood and cohesion bands with their evidence, standing (leaders to newcomers) with the facts behind it, partnerships, arrivals, grievances, recent events | Read-only (`ofm_core::dynamics::room`); only the manager's own club is ever read |
| `welcome_newcomer` | player_id | the updated `Game` | A recent arrival of the manager's club, once per arrival (`ofm_core::dynamics::actions`) |
| `respond_to_concern` | player_id, response (`listen` \| `explain` \| `discuss` \| `decline`) | the updated `Game` | Answers an influential player's serious concern: validated against his standing, his grievance, the commitments already made to him and a 14-day cooldown; moves his trust by a bounded amount, never his grievance or his morale, and is recorded (`ofm_core::dynamics::actions`) |
| `compare_players` | player_ids (at most 4) | `ComparedPlayer[]`: rating, scout ranges, attributes and recorded season as far as the manager's club may read each; a hidden ceiling is in no field | Read-only (`ofm_core::analysis::comparison`), the profile's visibility rules |
| `save_export` | file_name, contents | `true`, or `false` when cancelled | Opens the native save dialog in the backend, so no path comes from the webview; `.csv` or `.md` only, at most 4 MiB, written atomically |
| `get_player_ratings` | player_ids | Per player: `exact` (his own player, or one at a club in his division), `estimate` (the scout's ability range with `confidence`, `current` and `scouted_on`) or `standing` (`limited` … `elite`, a public band of several rating points, never a number); an id that matches no player is omitted | The one rule for how the manager may read an overall rating (`ofm_core::rating_view`, built on `player_knowledge` and the scouting dossier). Every list, profile, comparison and deal screen reads it; `get_players_page` rows, `ScoutingTargetView.rating`, the rating sort and the rating bounds use the same projection. The serialized `Game` still carries every true value |
| `get_youth_prospect_readings` | message_id | For each prospect a scout proposed in a youth recruitment message: his current rating and his ceiling, as `standing`s until the club signs him and `exact` after | The message carries the generator's true numbers for the signing step; the card reads this |
| `get_senior_places` | — | `SeniorPlaces`: registered, usable and held places (each with player, reason, club and date), places given up, unregistered players | The one projection of the registration gate (`ofm_core::senior_places`); Squad, Academy and Transfers read it |
| `get_signing_place` | `player_id` | `SigningPlace`: places registered, promised (by reason) and usable for this one player, his own reservation excepted, how many must be freed, the day a deal would register and the day a place is known to come free | Read by every offer form before an offer (`ofm_core::signing_place`); tested to agree with the registration gate, which still decides |
| `set_loan_return_place` | player_id, held | `Game` | Give up, or take back, the place held for a senior of the manager's club out on loan; taking one back needs a free place. The loan is untouched |
| `get_recruitment_status` | — | `RecruitmentStatus`: planned against preferred size by group, priorities, talks, money, places, blockers, last search counts | Read from the delegated recruiter's own plan; carries nothing about an unscouted player |
| `set_negotiation_policy` | policy | `Game` | Selling and buying stance, preferred senior squad size (20–30) and replace-before-sale; saved in the delegation state |
| `get_squad` | team_id | Player rows with `match_day_eligible` | Complete club roster with computed match-day eligibility; youth call-ups retain their academy role |
| `set_formation` | formation | `Game` | Change team formation |
| `set_out_of_possession_formation` | formation | `Game` | Change the defensive shape M12 uses while the team is without the ball; the same slot-aligned XI transitions between both shapes |
| `set_play_style` | play_style | `Game` | Change play style |
| `apply_tactic_preset` | formation, play_style | `Game` | Pick a tactic preset: formation + play style, and reset the phase blueprint to that style's default |
| `list_custom_tactics` | - | `CustomTactic[]` | The tactics the player saved (career-scoped, in the save) |
| `save_custom_tactic` | tactic, careerToken | `CustomTactic[]` | Add a saved tactic, or replace the one with the same id; returns the library |
| `delete_custom_tactic` | id, careerToken | `CustomTactic[]` | Remove a saved tactic; returns what is left. All three writes are refused with `be.error.careerChanged` when `careerToken` (`Game.career_token`, stamped by `install_career`) is not the active career's |
| `legacy_tactics_import_pending` | - | `bool` | Whether the old browser library still has to be copied into this career |
| `mark_legacy_tactics_imported` | careerToken | - | Record that it has been copied in; it never is again |
| `get_tactics_blueprint_status` | — | `{ modified }` | Whether the user's phase dials differ from the blueprint their play style implies (`blueprint_for`); feeds the Tactics unsaved-changes badge |
| `set_training` | focus, intensity | `Game` | Set training focus and intensity |
| `set_training_schedule` | schedule | `Game` | Set weekly training schedule |
| `get_training_focus_attributes` | - | `TrainingFocusAttributes[]` | Which attributes each training focus trains, for outfield players and for goalkeepers; the same table the daily gains use |
| `get_rating_tiers` | - | `PlayerTier[]` (100 entries) | The tier (`S` 81+, `A` 77-80, `B` 70-76, `Rest`) of every rating from 0 to 99, from `ofm_core::player_tier`, the one rule. Needs no game, so the package editor reads it too; the frontend colours a rating by looking it up (`useRatingTiers`) |
| `hire_staff` | staff_id | `Game` | Hire an unattached staff member |
| `release_staff` | staff_id | `Game` | Release a staff member |

### Settings Commands

| Command | Parameters | Returns | Description |
|---------|-----------|---------|-------------|
| `get_settings` | — | `AppSettings` | Load settings from disk |
| `save_settings` | settings | — | Persist settings |
| `clear_all_saves` | — | — | Delete all save files |
| `export_world_database` | export_path | `String` | Export world to JSON |
| `collect_diagnostics` | — | `DiagnosticsReport` | App version, platform and webview, for a bug report |
| `export_report_bundle` | output_path, report_text, include_save | `BundleSummary` | Write the redacted report bundle where the player chose |
| `redact_report_fields` | values | `Vec<String>` | Redact free text for anything leaving outside the bundle |
| `suggested_report_file_name` | — | `String` | Dated default name for the save dialog |
| `report_upload_available` | — | `bool` | Whether OFMHub takes reports right now: reads its `/bug-reports/config` (the kill switch). Debug builds honour `OFM_BUG_REPORT_URL` |
| `upload_report_bundle` | request (`reportText`, `fields`, `includeSave`, `consent`, `screenshotPaths`, `packagePaths`) | `UploadReceipt` | With consent, build the bundle privately and send it to OFMHub as multipart ([contract](api/bug-reports.md)); a retry with the same request resends the first build's bytes; records the reference. Rejects with `{kind, key, retry_after_seconds}` |
| `discard_prepared_report` | — | — | The report dialog is gone: remove the held build (which may contain the save). A stale `ofm-upload-*` folder in the cache dir is also swept at startup |
| `list_submitted_reports` | — | `Vec<SubmittedReport>` | Reference codes from `reports.json`, newest first |
| `crash_notice` | — | `Option<CrashNotice>` | When the last session crashed (time and version only), until the player answers the launch prompt |
| `dismiss_crash_notice` | — | — | The launch crash prompt was answered; not offered again this launch |

---

## Data Flow

### New Game Flow

```
MainMenu → Create Manager → Choose World → Choose Team → Dashboard
    │              │               │              │
    │         form input     generate_world   choose_team
    │                        or load JSON      command
    │                             │              │
    │                        ┌────┴────┐    ┌────┴────┐
    │                        │Generator│    │  Game   │
    │                        │  +JSON  │    │ created │
    │                        └─────────┘    └─────────┘
```

### Daily Turn Flow

```
Dashboard → "Continue" button → advance_time_with_mode
                                        │
                           ┌────────────┼────────────┐
                           │            │            │
                      No match     Live match    Delegate
                           │            │            │
                    process_day()  start_live    simulate
                           │       _match()     instantly
                    ┌──────┴──────┐     │            │
                    │ Training    │  Navigate     apply
                    │ + Recovery  │  to /match    results
                    │ + Messages  │     │            │
                    │ + Clock++   │  [interactive]   │
                    └─────────────┘     │      ┌─────┴─────┐
                                   finish_live  Return to
                                   _match()     Dashboard
                                        │
                                   apply results
                                   + news + clock
```

---

## Frontend Architecture

### Routing

| Route | Component | Description |
|-------|-----------|-------------|
| `/` | `MainMenu` | Main menu with new/load/settings |
| `/team-selection` | `TeamSelection` | Choose club to manage |
| `/dashboard` | `Dashboard` | Main game interface |
| `/match` | `MatchSimulation` | Live match simulation |
| `/settings` | `Settings` | App settings |

### Dashboard Component Architecture

The Dashboard is a slim layout shell (~524 lines) with a sidebar, header, and content area. Content is rendered by tab-specific components:

```
Dashboard.tsx (layout shell)
├── Sidebar: NavItem buttons for each tab
├── Header: Back button, tab title, date, search, finances, Continue
└── Content area (conditional rendering by activeTab):
    ├── HomeTab         — Overview, next match, standings, squad summary
    ├── InboxTab        — Two-pane email client with categories
    ├── ManagerTab      — Manager profile, career stats
    ├── SquadTab        — Player roster table
    ├── TacticsTab      — Formation picker, pitch visualization
    ├── TrainingTab     — Focus/intensity/schedule selection, fitness
    ├── StaffTab        — Staff management (hire/release)
    ├── FinancesTab     — Financial overview
    ├── TransfersTab    — Transfer market with 4 views
    ├── PlayersListTab  — Full player database browser
    ├── TeamsListTab    — All teams grid
    ├── TournamentsTab  — League standings and fixtures
    ├── ScheduleTab     — Calendar of fixtures
    ├── NewsTab         — News feed
    ├── PlayerProfile   — Detailed player view (inline)
    └── TeamProfile     — Detailed team view (inline)
```

**Navigation history**: The Dashboard maintains a `navHistory` stack for back navigation when drilling into player/team profiles from any tab.

### Match Day Components

The match simulation uses a multi-stage orchestrator:

```
MatchSimulation.tsx (orchestrator)
├── PreMatchSetup    — Team sheet, formation, set pieces
├── MatchLive        — Live simulation with events, stats, controls
├── HalfTimeBreak    — Team talk, tactical changes
├── PostMatchScreen  — Result summary, scorers, team talk
└── PressConference  — The post-match press stage (a thin shell around InteractionDialog)
```

Flow: `prematch → first_half → halftime → second_half → postmatch → press`

### Design Language

The UI follows a **"Matchday" broadcast-quality** design language:

- **Colors**: Emerald green primary (#10b981), gold accent (#ffd60a), dark navy backgrounds
- **Typography**: Barlow Condensed (headings, uppercase tracking) + Inter (body)
- **Fonts**: Bundled locally via `@fontsource` packages (no CDN)
- **Dark/Light**: Full theme support with system detection

---

## Key Architectural Decisions

### 1. Engine Isolation

The `engine` crate has **no dependency on `domain`**. It defines its own `PlayerData`, `TeamData`, etc. This means:
- The engine can be tested with synthetic data (no need to generate full game worlds)
- Engine types can evolve independently (e.g., adding engine-only fields)
- The `turn.rs` bridge in `ofm_core` handles all type conversion

### 2. `#[serde(default)]` for Backward Compatibility

Every new field added to domain types uses `#[serde(default)]` or a custom default function. This ensures old save files can be loaded without migration scripts. The trade-off is that new features gracefully degrade (e.g., old saves have no traits, empty training schedules) rather than failing.

### 3. Generation Data Lives in Files, Not Rust

Generator definition files (`default_names.json`, `default_nations.json`) live in
`crates/ofm_core/data/` and are resolved through three tiers: the user's
`<app-data>/data/` directory, then the copy bundled beside the installed game,
then the same files compiled in with `include_str!`. This means:
- Users can customize by placing a definition file in their data directory — the
  documented behaviour, which for a long time was documented but not implemented
- The game always works, even from an incomplete install or a dev build with no
  bundled resources
- **There is one copy of the data.** The embedded tier is the *same file* as the
  bundled one, so the compiled-in fallback cannot drift from what ships — which
  is what happened when the fallback was a separate hand-maintained Rust array

Definition files configure *generation*. Hand-authored content — specific clubs,
players, competitions — belongs in `.ofm` packages instead, which merge and
stack. See [DEFINITIONS.md](DEFINITIONS.md).

### 4. Mutex-Based State Management

The backend uses `Mutex<Option<Game>>` rather than `RwLock` or actor patterns. This is simpler and sufficient because:
- Only one game is active at a time
- Commands are sequential from the UI perspective
- Lock contention is negligible (commands are fast)

### 5. `PlayerSnap` Pattern in Engine

The engine uses a "snapshot" pattern (`PlayerSnap`) to work around Rust's borrow checker. Before resolving an action, it clones the relevant player data into a lightweight struct, releasing the immutable borrow on `MatchContext`. This allows event emission (which needs `&mut self`) to happen in the same function.

### 6. Football Identity Codes

The game now distinguishes between general country data and football-facing identity data.
Most countries still use ISO 3166-1 alpha-2 codes (for example, `"ES"`, `"DE"`, `"BR"`), but football-specific identities can use project-owned short codes where the sport diverges from ISO country data, such as `"ENG"`, `"SCO"`, `"WAL"`, and `"NIR"`.

This enables:
- Locale-aware country and football-nation display
- Backward compatibility for legacy demonyms and `GB` saves
- Correct modeling of football nations without forcing a full non-ISO rewrite for the rest of the world

### 7. Frontend Tab Architecture

The Dashboard uses conditional rendering (not routing) for tabs. This means:
- Tab state is preserved when switching between tabs
- No URL changes for tab navigation (clean URLs)
- Profile views (player/team) overlay on top of the current tab with a back-navigation stack

---

## Modding System

OpenFoot Manager supports user-created content through the `.ofm` package format. Packages are ZIP archives containing JSON/YAML entity files and optional image assets.

### Package Loading Pipeline

```
packages/ directory
    │
    ▼
list_world_databases (scan for .ofm files)
    │
    ▼
load_world_package_from_ofm (extract + validate archive)
  or load_world_package (directory)
    │
    ├── load_world_package_files()
    │     Walk recursively → classify by "schema" field
    │     → Parse entity structs → check id uniqueness
    │
    └── Cross-reference validation
          countries → confederations
          teams → countries
          players → teams + countries
          competitions → teams, countries, regions, selector sources
    │
    ▼
merge_world_packages (multiple packages: last-wins by id)
    │
    ▼
Game world (passed to world generator)
```

`ofm_core::generator::package` is the authoritative validator — the same code path runs in the game, the CLI, and the Package Editor Tauri commands.

### `ofm-cli` Binary Crate

`src-tauri/crates/ofm-cli/` is a standalone binary crate that statically links `ofm_core`. It is **not** part of the Tauri app; it compiles to an independent executable.

```
ofm-cli
  └── ofm_core  (shared library: package loading, validation, export)
```

This means CLI validation results are guaranteed to match in-game validation results — they use the same code.

### Package Editor Tauri Commands

Four commands in `src-tauri/src/commands/package_editor.rs` expose package authoring to the React frontend:

| Command | What it does |
|---------|-------------|
| `create_package_project` | `mkdir` + write `package.json` manifest + empty stub files for each entity type |
| `read_package_project` | `load_world_package(dir)` → return `PackageProjectData` (meta, confederations, countries, teams, players, names, competitions, issues) |
| `save_package_project` | Atomically overwrite all entity files: `package.json`, `confederations/`, `countries/`, `teams/`, `players/`, `names/`, `competitions/` (write to temp → rename) |
| `build_ofm` | Save → validate → `export_directory_to_ofm(dir, output)` |

All entity types (`WorldMetaDef`, `ConfederationDef`, `CountryDef`, `TeamDef`, `PlayerDef`, `NamesDefinition`, `CompetitionDefinition`) are passed directly through Tauri's invoke boundary — they are the same types `ofm_core` uses internally, so no translation layer is needed.

### `.ofm` Archive Format

- Standard ZIP with deflate compression
- Size limits: 256 MB compressed, 1 GB uncompressed, 10,000 files
- Security: paths validated against zip-slip attacks and symlinks
- `read_package_manifest_from_ofm()` reads only `package.json` without full extraction (used by `ofm-cli info` and the world selector)


## Manager interactions (squad meetings, match talks, press conferences)

One backend service, `src-tauri/src/application/interactions/`, serves the Squad screen's team meeting, the pre-match, half-time and post-match talks and the pre- and post-match press conferences, for the screens (`get_interaction_offer`, `commit_interaction`) and for agents (`match_team_talk`, `match_press_conference`, which reach the same `commit`).

- A request names an *occasion* (a kind and, for a match, the competition and fixture) and the authored option identifiers chosen. It never carries an effect, a context, a player id or a piece of text.
- `plan.rs` derives the occasion from the game and the live match: whether it is open (matchday, half time, the match just played, the meeting cooldown), which topics the career justifies (`context.rs`: form over the last five matches of every competition, strength gap, table position, grievances), and who hears it.
- `reaction.rs` applies it: the team talk's response rules (personality, trust, grievances, recent treatment) plus a *fit* (apt, plain, misjudged), on a modest scale, scaled down by what the squad has been through in the last three days.
- `domain::interactions::InteractionLedger` (table `manager_interactions`, migration v076) records each occasion once. A repeated call returns the recorded outcome and changes nothing; a decline closes a match occasion and costs nothing.
- Morale moves. A talk before a match, or at half time, also reaches the pitch: the record says which part of the match (`matchEffect`), and `match_effect.rs` re-reads the classic session or sends the managed 2D match one journaled `set_mindset` command, inside the same game lock that recorded the words. The leaders hear a talk first and the others lean their way, once.

Rule table and effect scale: [delegated-recruitment-and-manager-interactions.md](validation/delegated-recruitment-and-manager-interactions.md).
