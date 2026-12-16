# Game Systems

This document describes the major gameplay systems in OpenFoot Manager beyond match simulation (which is covered in [MATCH_SIMULATION.md](MATCH_SIMULATION.md)).

---

## Table of Contents

- [Turn Processing](#turn-processing)
- [Training System](#training-system)
- [Staff System](#staff-system)
- [Dressing Room](#dressing-room)
- [Player Traits](#player-traits)
- [League & Schedule](#league--schedule)
- [Inbox Messages](#inbox-messages)
- [News System](#news-system)
- [World Generation](#world-generation)
- [Finances](#finances)
- [Transfers](#transfers)
- [The Squad Floor](#the-squad-floor)
- [The Senior List and Unregistered Players](#the-senior-list-and-unregistered-players)
- [Youth Intake](#youth-intake)
- [Career memory, development readings, scouting estimates and the season review](#career-memory-development-readings-scouting-estimates-and-the-season-review)
- [Analysis, comparison and export](#analysis-comparison-and-export)

---

## Turn Processing

The game advances one day at a time via `process_day()` in `ofm_core/turn.rs`. Each day follows this sequence:

```
process_day(game)
├── Is there a match today?
│   ├── YES → simulate_matchday()
│   │         ├── For each fixture: build engine teams, simulate, apply results
│   │         ├── Update standings (points, goal difference)
│   │         ├── Update player season stats (goals, assists, cards, rating)
│   │         └── Generate match result news articles
│   └── NO  → process_training(game, weekday)
│             └── check_squad_fitness_warnings(game)
├── generate_pre_match_messages(game)
└── clock.advance_days(1)
```

### Match Day Processing

On match days, `simulate_matchday()`:

1. Finds all scheduled fixtures for today in the active competitions
2. For each fixture, plays it as an unwatched live-engine session, with an AI manager on both
   touchlines: `live_match_manager::play_unwatched_fixture` kicks off through the squad floor's
   gate, builds both sides with `turn::squad::build_team_with_bench` (an eleven and a bench, fit
   players first), and each manager makes substitutions and tactical changes as the match goes.
   Knockout ties play extra time and, if still level, a penalty shootout. A side nobody can field
   at all is settled by scoreline instead, and logged. The player's own fixture, when delegated,
   goes through the same function.
3. Takes the finished match's `MatchReport`
4. Updates fixture status to `Completed` with the `MatchResult`
5. Updates `StandingEntry` for both teams (points: 3/1/0 for win/draw/loss)
6. Calls `apply_player_stats()` to update individual `PlayerSeasonStats`
7. Generates match report `NewsArticle` and match result `InboxMessage`

### Live Match Integration

When the user chooses to play a match live:

1. `advance_time_with_mode("live")` detects the fixture and returns `action: "live_match"` instead of simulating
2. The frontend navigates to `/match`, the user plays through the match interactively
3. On completion, `finish_live_match()` is called:
   - Applies the match report to standings and player stats
   - Simulates all other matches for that day (via `simulate_other_matches()` with `skip_fixture`)
   - Calls `finish_live_match_day()` to generate news, messages, and advance the clock

---

## Training System

Training is processed daily on non-match days. The system is controlled by three settings per team:

### Training Focus

| Focus | Attributes Trained | Notes |
|-------|-------------------|-------|
| **Physical** | pace, stamina, strength, agility | Full gain on all 4 |
| **Technical** | passing; shooting/dribbling (outfield) or handling/reflexes (GK) | Full gain on all 3 |
| **Tactical** | positioning, vision, decisions, composure | Full gain on all 4 |
| **Defending** | tackling/defending (outfield) or handling/reflexes (GK), plus strength/positioning (half gain) | Mixed defensive |
| **Attacking** | shooting, dribbling + pace (half gain) | Mixed offensive |
| **Recovery** | — (no attribute gains) | Maximum condition recovery |

### Training Intensity

| Intensity | Gain Multiplier | Condition Cost |
|-----------|----------------|----------------|
| **Low** | 0.5× | 3 stamina |
| **Medium** | 1.0× | 6 stamina |
| **High** | 1.5× | 10 stamina |

### Training Schedule

| Schedule | Training Days | Rest Days | Days/Week |
|----------|-------------|-----------|-----------|
| **Intense** | Mon–Sat | Sun | 6 |
| **Balanced** | Mon, Tue, Thu, Fri | Wed, Sat, Sun | 4 |
| **Light** | Tue, Thu | Mon, Wed, Fri, Sat, Sun | 2 |

Rest days provide generous condition recovery (10 base, boosted by physio) with no training cost and no attribute gains.

### Attribute Gain Formula

Each training session, for each relevant attribute:

```
gain = 0.15 × intensity_mult × age_factor × coaching_mult × specialization_mult
```

The gain is **probabilistic**: a gain of 0.3 means a 30% chance of +1 to that attribute. Attributes are capped at 99.

### Age Factor

| Age | Factor | Description |
|-----|--------|-------------|
| ≤ 21 | 1.5× | Young players develop fastest |
| 22–25 | 1.2× | Prime development |
| 26–29 | 1.0× | Standard |
| 30–33 | 0.6× | Declining growth |
| 34+ | 0.3× | Minimal growth |

### Condition & Recovery

- **Training days**: condition depleted by cost, then partially recovered (base 3, boosted by physio)
- **Rest days**: no cost, the most recovery of any day (base 10, boosted by physio)
- **Recovery focus**: no cost, highest recovery (base 9, boosted by physio)
- **Injured players**: receive 50% of base recovery, skip training

Recovery is further modified by each player's stamina attribute:
```
recovery = base × (0.5 + stamina/100 × 0.5)
```

### The near-match taper

No squad does a full session two days before a game, so this is not left to the
manager. A club within `MATCH_TAPER_DAYS` (2) of its next fixture — in *any*
competition — runs today's session one step lighter than its standing intensity,
and a tapered session that lands on Low counts as recovery work rather than a load.

A club facing two or more fixtures inside the coming week goes further: every
session is recovery work, whatever its standing intensity. One step down from High
is Medium, which still costs more than it restores, and a club that trained
through a two-match week reached the second match with its squad below 80.

The club's stored focus, intensity and schedule are **not** rewritten: the plan on
the Training tab stays the manager's, and the taper is applied on top of it, per
day. It applies to every club, the player's included.

### The fatigue guard

Below `FATIGUE_GUARD_CONDITION` (40) an individual player is rested regardless of
the team's plan. Team intensity is one setting for a whole squad but the condition
cost is per player, so without this an individually exhausted player in an
otherwise-healthy squad keeps net-losing condition and never climbs out.

This applies to every club too. It was AI-only until it turned out to be the
difference between a squad that stabilises and one that reaches condition 2 within
two months of the season starting.

### Fitness Warnings

After training each day, `check_squad_fitness_warnings()` evaluates the user's squad:

- **Critical** (3+ players below 25% condition): Urgent priority message from Physio/Assistant Manager with schedule-specific advice
- **Warning** (average < 50% or 4+ players below 40%): High priority message

Messages are deduplicated per day via `fitness_warn_{date}` IDs. The sender is the team's Physio if one is hired, otherwise the Assistant Manager.

---

## Staff System

Each team can employ staff in 4 roles:

| Role | Training Effect | Notes |
|------|----------------|-------|
| **Assistant Manager** | Coaching quality | Counts as coaching staff for training calculations |
| **Coach** | Coaching quality + specialization bonus | Primary training contributor |
| **Scout** | — | Scouting reports (see [Scouting](#scouting-and-the-academy-review)) |
| **Physio** | Recovery multiplier | Boosts condition recovery for all training |

### Staff Attributes

| Attribute | Range | Effect |
|-----------|-------|--------|
| `coaching` | 0–100 | Training quality multiplier: 0→0.85×, 100→1.35× |
| `judging_ability` | 0–100 | (Future: player evaluation accuracy) |
| `judging_potential` | 0–100 | (Future: potential assessment) |
| `physiotherapy` | 0–100 | Recovery bonus: 0→1.0×, 100→1.4× |

### Coaching Bonuses

Computed per team before each training session:

- **No coaching staff**: 0.8× penalty (worse than having any coach)
- **Coaching multiplier**: `0.85 + (avg_coaching / 100) × 0.5` → range 0.85–1.35×
- **Specialization bonus**: 1.25× if any coach's specialization matches the training focus
- **Physio recovery**: `1.0 + (avg_physiotherapy / 100) × 0.4` → range 1.0–1.4×

### Coaching Specializations

| Specialization | Boosts Focus |
|----------------|-------------|
| Fitness | Physical |
| Technique | Technical |
| Tactics | Tactical |
| Defending | Defending |
| Attacking | Attacking |
| GoalKeeping | (Future: GK-specific) |
| Youth | (Future: youth development) |

### Hiring & Releasing

- **Hire**: Assigns an unattached staff member to the user's team. The staff's wage is recorded as an expense.
- **Release**: Removes the staff member from the team (becomes unattached again).

The world generates 12 unattached free-agent staff at game start, plus 4 staff per team (AssistantManager, Coach, Scout, Physio).

---

## Dressing Room

The dressing room (beside Squad) keeps apart five things: **morale** (how a player feels now), **trust** (what he thinks of the manager), **cohesion** (how well the side knows each other), **influence** (his standing in the room) and **partnerships** (recorded starts together). Nothing is invented: influence comes from the armband, leadership, teamwork, recorded tenure and matches played for the club; a new arrival is a newcomer whatever his attributes. Appearances are counted from the day the game began counting them, so an older save reads as neutral.

The manager can hold a team meeting, talk before and during a match, and welcome a recent arrival once. A Monday look records what changed and writes to the inbox only when the squad's mood or cohesion moves to another band. A manager who leaves a club takes his promises with him. How morale, cohesion and words bear on a match: [MATCH_SIMULATION.md](MATCH_SIMULATION.md#mindset-dressing-room-psychology).

---

## Player Traits

Traits are automatically computed from a player's attributes and position by `compute_traits()` in `domain/player.rs`. They are recalculated whenever a `Player` is created via `Player::new()`.

### 20 Defined Traits

**Physical:**
| Trait | Requirement |
|-------|------------|
| Speedster | pace ≥ 85 |
| Tank | strength ≥ 85 AND stamina ≥ 75 |
| Agile | agility ≥ 85 |
| Tireless | stamina ≥ 90 |

**Technical:**
| Trait | Requirement |
|-------|------------|
| Playmaker | passing ≥ 80 AND vision ≥ 80 |
| Sharpshooter | shooting ≥ 85 |
| Dribbler | dribbling ≥ 85 |
| BallWinner | tackling ≥ 80 AND aggression ≥ 70 |
| Rock | defending ≥ 85 AND positioning ≥ 75 |

**Mental:**
| Trait | Requirement |
|-------|------------|
| Leader | leadership ≥ 85 AND teamwork ≥ 75 |
| CoolHead | composure ≥ 85 AND decisions ≥ 80 |
| Visionary | vision ≥ 85 |
| HotHead | aggression ≥ 85 AND composure < 50 |
| TeamPlayer | teamwork ≥ 85 |

**Goalkeeper:**
| Trait | Requirement |
|-------|------------|
| SafeHands | handling ≥ 85 (GK only) |
| CatReflexes | reflexes ≥ 85 (GK only) |
| AerialDominance | aerial ≥ 85 |

**Special/Combo:**
| Trait | Requirement |
|-------|------------|
| CompleteForward | Forward: shooting ≥ 75, dribbling ≥ 75, pace ≥ 70, strength ≥ 70 |
| Engine | Midfielder: stamina ≥ 85, pace ≥ 70, teamwork ≥ 75 |
| SetPieceSpecialist | passing ≥ 80, shooting ≥ 75, vision ≥ 75 |

### Trait Effects in Simulation

Traits provide multiplicative bonuses during match simulation. See [MATCH_SIMULATION.md — Player Traits](MATCH_SIMULATION.md#player-traits) for the full bonus table.

### Trait Display

On the frontend, traits are rendered as colored badges (`TraitBadge.tsx`) with:
- Lucide icons specific to each trait
- Color classes by category (physical = blue, technical = green, mental = purple, etc.)
- Tooltips with descriptions
- Squad tab shows max 2 badges + overflow count

---

## League & Schedule

### Schedule Generation

The league uses a **double round-robin** format generated by the circle method (`schedule.rs`):

1. Fix team index 0, rotate the rest for `n-1` rounds (first leg)
2. Repeat with reversed home/away for `n-1` rounds (second leg)
3. Total matchdays: `2 × (n-1)` where `n` is the number of teams

Each matchday is spaced 7 days apart from `start_date`.

For 16 teams: 30 matchdays, 240 total fixtures (8 per matchday).

### Standings

`StandingEntry` tracks per team:
- Played, Won, Drawn, Lost
- Goals For, Goals Against, Goal Difference
- Points (3 for win, 1 for draw, 0 for loss)

Standings are sorted by: Points → Goal Difference → Goals For.

### Fixture Lifecycle

```
Scheduled → InProgress (during live match) → Completed
```

Each completed fixture stores a `MatchResult` with home/away goals and goal scorer details.

---

## Inbox Messages

The inbox system provides contextual communication from in-game characters. Message *text* is built by `ofm_core/messages.rs` and its siblings; the generators that decide when to send live across the game modules (`turn/`, `player_events/`, `random_events/`, `finances.rs`, `end_of_season/`, `world_cup.rs`, and more). Every one of them sends through `ofm_core/inbox.rs`.

### Message Categories

| Category | Sender | Trigger |
|----------|--------|---------|
| Welcome | Board of Directors | Game start (team selection) |
| LeagueInfo | League Office | League setup |
| MatchPreview | Scout / Asst. Manager | Three days before a fixture |
| MatchResult | Asst. Manager | After each fixture |
| Training | Physio / Asst. Manager | Fitness warnings (daily) |
| BoardDirective | Chairman | Board objectives, warnings, dismissal, and hiring welcome messages |
| JobOffer | Board of Directors | Vacancy-driven approaches and application replies for unemployed managers |
| Finance | (Future) | Budget updates |
| Transfer | (Future) | Transfer offers |
| Injury | After a club match that injures one of your players | The head physio's report: the injury and the expected time out (`be.msg.matchInjury.*`) |
| Contract | (Future) | Contract negotiations |
| ScoutReport | Scout | The scout's report on a player or a youth search; the report itself is kept in the scouting dossier |
| Media | (Future) | Press stories |
| System | System | Technical messages |

### Message Structure

Each `InboxMessage` has:
- **Subject, body, sender, sender_role, date**
- **Category** and **Priority** (Low, Normal, High, Urgent)
- **Actions**: Interactive buttons (Acknowledge, NavigateTo, ChooseOption, Dismiss)
- **Context**: References to teams, players, fixtures, match results
- **Optional i18n metadata**: backend subject/body/sender keys plus interpolation params for localized rendering

### Message Variations

Messages use randomized templates — for example, the welcome message has 3 variations randomly selected at game start. Match preview messages have different phrasings for home vs away matches, and incorporate rival/confident/underdog tones based on team reputation.

### The sent-ledger

Every message goes into the inbox through `ofm_core/inbox.rs` — `emit`, `emit_once`, or `emit_all`.
Nothing pushes to `game.messages` directly.

The reason is that **the inbox is not a record of what has been sent.** It is the player's mailbox:
they read it, delete from it, bulk-delete from it, and clear it. Generators used to guard themselves
by scanning it for their own message id, which answers "is this still in the inbox" rather than "did
we already send this" — so deleting a message invited the generator to send it again. That is issue
#520: a nation would win the World Cup and the player would be told about it, delete the message,
and be told again the next day.

`Game::emitted_events` is the ledger instead. It is a set of keys, it is persisted with the save, it
is never pruned, and nothing outside `inbox.rs` writes to it. A key is also the message id, so the
two can never disagree.

**Choosing a key chooses how often the event may recur.** A key naming only an entity —
`morale_talk_{player_id}` — means once per save, ever. If the event is a condition that can come
back, the key needs the scope it recurs on:

| Event | Key | Recurs |
|---|---|---|
| World Cup champion | `world_cup_champion_{year}` | once per tournament |
| Promotion / relegation | `promotion_{season}` | once per season |
| Player morale talk | `morale_talk_{player}_{season}` | once per player per season |
| Contract concern | `contract_concern_{player}_{contract_end}_{stage}` | once per contract stage |
| Fitness warning | `fitness_warn_{date}` | once per day |

A message may not be dated later than the game clock. Anything the player has yet to reach is not in
their inbox: `slices::inbox::message_is_visible` hides such a message and keeps it out of the unread
badge, mirroring the same rule for news, and a test in `turn_tests.rs` fails if a generator stamps
one.

A side effect that belongs to a message — the morale hit a contract warning carries — must be gated
on the `bool` these functions return, never on the message's presence in the inbox.

---

## News System

The news system generates public-facing articles about league events, displayed in the News tab. Articles are generated by `ofm_core/news.rs`.

### News Categories

| Category | Trigger | Content |
|----------|---------|---------|
| **MatchReport** | After each fixture | Score, scorers, commentary variations |
| **LeagueRoundup** | After each matchday | Summary of all results |
| **StandingsUpdate** | After each matchday | Current league positions |
| **TransferRumour** | Weekly digest (Monday) | Gossip/speculation about notable AI players |
| **TransferRoundup** | Weekly digest (Monday) + major completed transfers | Confirmed major move announcements and roundup coverage |
| **InjuryNews** | When a notable player (market value ≥ €500K or starting XI) suffers a training injury | Injury duration and impact report |
| **ManagerialChange** | Manager firing or vacancy fill | Public dismissal and appointment coverage |
| **SeasonPreview** | End of season / preseason rollover | Preseason analysis and contenders |
| **Editorial** | Weekly storylines, season awards, weekly digest | Opinion pieces, standings narratives |

### Article Structure

Each `NewsArticle` has:
- **Headline, body, source, date, category**
- **Team/player IDs**: Referenced entities for linking
- **Match score**: Optional score context for match reports
- **Read status**: Tracks whether the user has read it
- **Optional i18n metadata**: headline/body/source keys plus interpolation params for localized rendering

### Article Generation

Match reports use randomized commentary templates (3 variations per article). They include:
- Result description (win/loss/draw phrasing)
- Scorer details with minutes
- Contextual commentary about league implications

League roundup articles summarize all matchday results with scores, standings update articles report the current top positions, managerial-change articles cover firings and appointments, and season preview articles frame the new campaign before kickoff.

**Transfer rumours** are generated every Monday (alongside the weekly digest). Up to 2 notable AI-team players — those with a market value ≥ €800K, an expiring contract (≤ 12 months), or low morale — are picked and receive a speculative gossip article attributed to tabloid-leaning sources (Transfer Intelligence, Sports Gazette, or The Football Herald). These rumours do not correspond to actual pending transfer offers; they are flavour-driven speculation.

### Match injuries

The match engine records an injury event when a player is hurt on the pitch. `turn/match_injuries.rs` turns each one into a real injury on that player when the result is applied: one injury per player, never on someone already injured, and never one the engine did not produce. The injury comes from `player_wear::roll_injury`, shared with national-team friendlies: a severity band by weight, then a name and a number of days within it. The weights are the UEFA Elite Club Injury Study's injuries per team per season by days of absence (19 slight under 3 days, 15 minor 3-7, 14 moderate 8-28, 7 major over 28, out of 55). The roll is seeded from the day, the fixture and the player. An injury to a player of the user's club sends one physio message through the sent-ledger, keyed by fixture and player, so a deleted message is never resent.

**Injury news** articles are generated whenever a notable player suffers a training-ground injury. Notability is defined as a market value ≥ €500K or membership of the user club's starting XI. The article reports the injury duration and is attributed to a factual source (League Wire, The Football Herald, or Match Day Press).

---

## World Generation

World generation creates the initial game state: teams, players, staff, and league. See [DEFINITIONS.md](DEFINITIONS.md) for the file format.

### Generation Flow

```
generate_world(data_dir)
├── Load names definition (JSON or hardcoded fallback)
├── Load teams definition (JSON or hardcoded fallback)
├── For each team template:
│   ├── Create Team with randomized reputation and finances
│   ├── Generate 22 players (2 GK, 7 DEF, 7 MID, 6 FWD)
│   │   └── For each player:
│   │       ├── Pick nationality (60% team country, 40% random)
│   │       ├── Pick name from nationality pool
│   │       ├── Generate attributes by position
│   │       ├── Compute traits
│   │       └── Set contract, wage, market value
│   └── Generate 4 staff (AssistantManager, Coach, Scout, Physio)
├── Generate 12 unattached free-agent staff
├── Generate league schedule (double round-robin)
└── Return Game with all entities
```

### Player Generation

- **Nationalities**: 60% weighted toward team country, 40% from any pool
- **Names**: Picked from nationality-specific pools (first + last names)
- **Attributes**: Randomized by position with different ranges:
  - GK: high handling/reflexes/aerial, lower outfield stats
  - DEF: high defending/tackling/strength, lower shooting
  - MID: balanced, higher passing/vision/stamina
  - FWD: high shooting/pace/dribbling, lower defending
- **Age**: 17–35, with attribute ranges scaled by age (younger = lower ceiling, older = higher but declining)
- **Condition**: Starts at 75–100

### Definition Files

Two definition files drive generation, and either can be overridden by dropping
your own copy in `<app-data>/data/`:
- `default_names.json` — name pools keyed by country code
- `default_nations.json` — the nations generation builds a world from: city
  pools, naming style, division count and strength per nation

If neither an override nor the bundled copy is found — or a file has a parse
error — the generator falls back to the same files compiled into the binary, so
generation always has a working set. See [DEFINITIONS.md](DEFINITIONS.md).

---

## Finances

Each team tracks financial state:

| Field | Description |
|-------|-------------|
| `finance` | Current balance (can be negative) |
| `wage_budget` | Weekly wage allowance |
| `transfer_budget` | Available for transfers |
| `season_income` | Cumulative income this season |
| `season_expenses` | Cumulative expenses this season |

### Income Sources
- Match day revenue (future)
- Prize money (future)
- Sponsorship (future)

### Expenses
- Staff wages (recorded on hire)
- Player wages (weekly)
- Transfer fees (future)

The `FinancesTab` displays an overview with cards for balance, wage budget, transfer budget, and a payroll table.

### How an AI club keeps its wage bill (Run F5.3)

The board's wage policy (`contract_wage_policy`) lets a bill rise to 110 % of the budget and, for a club
already over it, a further `max(3 %, 25,000)` a week **at every decision**. That is right for one
decision a manager takes and wrong for the dozen a club makes in a year: it let the poorest clubs of the
shipped world grow their bills by a third a year on a revenue that does not grow (174 of 440 clubs in debt
after thirty seasons). An AI club therefore answers to a second rule (`ai_finance_guard`):

- its own signings and renewals stop at **the budget** (`AI_WAGE_CEILING_PCT`), and a club past it adds
  nothing: a renewal at the wage he is paid or a cheaper replacement is the only decision it can take;
- **a renewal is offered what fits** (`ai_contracts::affordable_renewal_wage`): the ask, held to the room
  under the ceiling; a player not content with less leaves. A club in debt raises no wage at all. A club
  with room also pays a player whose pay has fallen behind his value up to half as much again
  (`contracts::quality_wage_catch_up`), so money in the bank buys quality;
- **a free agent is bid for what the club can carry**, never below the line he would take as an insult
  (`free_agent_bid`); a club short of its squad floor still signs, at the lowest bid;
- **a recruit asking more than the youth minimum must fit the books too**; at the minimum he is taken
  whatever the books say, so an academy is never emptied by a first team that spends what it has.

The player's own club keeps the board's policy; nothing here applies to it. The instrument is
`season-harness`'s `finance_study` (`tests/thirty_season_finance_study.rs`, measurement) and the regression is
`tests/financial_stability.rs`; see `docs/archive/runs-f/f5-3-finances-and-pressing.md`.

---

## Transfers

The transfer system provides a market for buying, selling, and loaning players.

### The two transfer windows (GAMEPLAY9)

One schedule (`ofm_core::transfer_windows`) lays out every window of a career; the AI market, the
manager's negotiations, loans, delegated recruitment, the deadline screen and the dashboard all read
the `TransferWindowContext` it fills (`season_context::refresh_game_context`). The dates are a
**model** of a European season, not an official calendar of any association.

* **Summer window**: opens 42 days before the career's pinned season-start date (it opened 30 days
  before until GAMEPLAY9: a career starting on 1 July now begins inside the window) and closes 30
  days after it.
* **Winter window**: the calendar month five months after the month the season starts in (January
  for an August start), 31 days.
* The **anchor** is pinned once (`Game::transfer_calendar_anchor`, `game_meta.transfer_calendar_anchor`,
  migration v074) from the user league's published season start, then carried forward a year at a time.
  A postponed opening round, a change of managed club to a league on another calendar and a reload
  cannot move a window. An old save pins itself on its first refresh from its league as before.
* `season_started_on` is the registration season's first day (its summer opening): the boundary the
  MARKET7.1 academy-reassignment allowance counts from, so January is not a new season. It moves once
  a year.
* A deal agreed while the market is shut registers on the next window's opening day (summer or
  winter); one agreed inside a window registers within days and never after its last day.
* **January is a repair window.** AI clubs shop only for a real hole (the squad model's urgent needs,
  a long injury, thin cover) or when the table puts them under pressure (the top two and bottom three
  of a domestic league once 35% of it is played, on 35% of days); a balanced mid-table club does
  nothing, and the market's daily deal ceiling is 0.6 of August's (`transfers::winter`).

### Player Transfer Status

Each player has:
- `transfer_listed: bool` — Whether the player is available for transfer
- `loan_listed: bool` — Whether the player is available for loan
- `transfer_offers: Vec<TransferOffer>` — Pending offers

### Transfer Views (Frontend)

The `TransfersTab` provides 4 views:
- **My List** — Players you've listed for transfer/loan
- **Market** — Available players from other teams
- **Loans** — Loan-listed players
- **Offers** — Incoming and outgoing transfer offers

### Market value over time (REALISM3B)

A player's `market_value` is an estimate of what he is worth, not money: it is read by negotiations that
begin after it changes (asking prices, offers, renewal wages) and by nothing that moves cash. It is
**carried** on the world's value scale (`ofm_core::value_scale`), not recomputed from a formula.

- Each player remembers the state his value was last set against, a `ValueBasis`
  (`domain::player`): the value, rating, ceiling and age then, the calendar year of the season's end that last revalued him and
  the model (the scale's version) in force. It is anchored, never repriced, when a career begins, when a
  legacy save loads (so an old career opens with every value it had), when a youth recruit joins and when
  a registry player is signed.
- At each season's end, in the one pass of `aging::apply_seasonal_aging`, after development has moved
  rating, ceiling and age, `revaluation::revalue_after_season` carries the value from the basis to the new
  state with `ValueScale::carry` and replaces the basis. A season's end revalues once; a basis of another
  model, or one his value no longer matches, is re-anchored without a ratio.
- The scale belongs to the career: `Game::value_scale`, taken from the world's metadata when the career
  begins and saved in `game_meta.value_scale`. A native (generated) world carries none and uses the
  native formula. A career never reads a scale from an installed file.
- Contracts, wages, pending offers, completed fees, loans, cash and budgets are not rewritten by a
  revaluation. A stepping-stone promise is the one standing term that reads the live value: its fee floor
  is a share of `market_value` at the time of the offer, so it moves with a revaluation. A recruit from a generator that prices on the native formula takes the price of players
  like him on the world's scale (`revaluation::enter_the_market`).

Measured results are in `docs/archive/2026-11-continental-and-market/active-valuation-audit.md`.

### Squad Intelligence (Run F5.4)

One reading of a squad, used by every club that manages one: the AI clubs' market, listing and renewal
reviews, and the manager's assistant. Code: `ofm_core/src/squad_intelligence/`.

**The squad is a side that plays a formation.** For a club's formation (`formation_slots`, eleven
granular slots) each senior has a rating in each slot: his stored `ovr` less the game's own penalty for
playing that slot instead of his natural one (`positional_fit_for_assignment` against `natural_ovr`;
compatibility, footedness, what each slot is rated on). The best eleven is an optimal assignment of
players to slots (Hungarian algorithm; the lineup picker's slot-order walk spends a striker on attacking
midfield before it reaches the forwards), a natural keeper first in goal, and a natural keeper counts as an
emergency body at best away from goal. The bench covers the starters: each bench player covers at most two
slots, a slot nobody is left to cover is played by an emergency body (rating 25), and a starter's chance of
being absent (0.10 plus injury, suspension and fitness) weights his cover into the expected strength of the
slot. The same is done for the squad one and two seasons on (`squad_outlook`'s growth, decline and
retirement rules), and a club's value of a squad is the weighted sum, the weights being its appetite (a
contender looks less far ahead than a developing club; a constrained club prices money higher). Nothing here
is a bonus on a rating: a signing is worth what he changes in the side the model would field.

| Question | Answer |
|---|---|
| What is the squad short of? | `needs()`: slot by slot, in expected rating points below the club's own standard, as **starter** (a weak first choice), **cover** (a weak replacement) or **succession** (a first choice leaving or declining). |
| What would a signing add? | `Marginal`: the change in weighted expected strength, whether he starts and where, and whether it is the eleven, the depth or the future. Priced against the club's cash and wage budget by its appetite; worth making if it adds at least 0.12 of a rating point to the side (1.3 across the eleven) and the price does not eat it. |
| What would a sale cost? | `SaleCase`: the loss with nobody coming, and **net of the cheapest replacement a club can sign** (a player no better than the club's average starter less 12). A loss under 0.03 is surplus; over 0.35 is critical: nobody replaces him. |

Two readings of availability: *today* (a short injury or suspension raises a player's chance of a miss;
what signings and needs are judged by) and *planning* (the ordinary chance for everyone; what a player is
worth to his club, so that his status does not change with every knock). A long injury (45 days or more)
takes a player out of the present's side in both.

**AI clubs.** The buy side of `evaluate_transfer_market` asks `BuyerView` (a club's squad, its strategy
profile, and what each target adds, kept while neither changes) instead of "is he above my first cover in
his broad group": a club buys what improves the side by more than the money is worth to it, or fills a
hole in its depth. A player's status for the sell side (`Indispensable` ... `Unwanted`, which sets
willingness and asking price) comes from what his sale costs the side; a club also sells an important
player for an exceptional fee (125 % of his value) when the money would mend more elsewhere than he is
worth, and never one nobody replaces. The weekly listing review and the renewal review use the same
costs; the squad floor and the planned depth (22 seniors) stay as hard rules around them.

**Cost.** Marginals are kept by the fingerprint of the squad and of the candidate (a pure function of its
key, whole-number ratings, availability in twentieths); a candidate is added to the solved squad as one
chain of moves through the eleven slots (exact, because the squad's own side is optimal); a squad's sale
costs are kept while its fingerprint holds, and a member who neither starts nor covers anyone costs nothing
to lose without being evaluated.

### Delegation: Prudent and Total (Run F5.4)

`DelegationMode::Approval` is **Prudent** and `Full` is **Total** (the identifiers are unchanged so saves
and callers are). Prudent: every major decision is a proposal the manager can read (what the player adds
to the side, the fee, the wage, the weakness it mends) and answer; the assistant never repeats a refused
one for months. Total: the assistant conducts recruiting, negotiation, renewals, hiring, selling, listing
and releasing within the club's finances, and carries `DelegationLimits::finance_bound`: a delegated
spend is authorised by the books (`authorize_in_books`: cash for the fee, wage room under the budget, the
staff budget; the board's wage policy, affordability, registration and the player's consent apply to the
step itself as to the manager's), not by a per-deal ceiling. Selling, countering and listing need Total
(`authorize_sale`); turning down an insult or a protected player's offer is routine and is the assistant's
in any mode. `finance_bound` is set only by choosing the mode (the limits command preserves it) and is
false in every state saved before it existed, so nobody is given authority they did not ask for.

The manager's own instructions stand: a **protected** player (`set_player_protected`) is never sold,
listed or proposed; a lineup, tactic or training the manager changed is left alone for a few days; a
player the manager listed or de-listed is not touched; a refused proposal shelves the player. Everything the
assistant does is in the history with the reason and the figures (and the `Approved` outcome for what the
manager approved), and nothing is done twice (`SalesMemory` records each offer it has acted on; it is
saved with the career).

### Duty owners and delegated training (I9)

Every duty has one **owner**: the staff member whose rating the duty is judged with. The default is
the assistant manager (what every saved game means by it); the manager can name another member whose
post fits (`staff_system::delegation_owner::eligible_posts`: a first-team or fitness coach for
training, the head of scouting for scouting, the head of youth or a youth coach for the academy). A
duty has exactly one owner (one setting per duty), the owner leaves the duty to the assistant with one
note in the history if he goes, and a duty nobody in post can run cannot be handed over. The owner's
rating is the eye of the duty: how much of the squad's condition he reads for the training plan, which
needs the advice and the academy he notices.

Delegated training uses the plan every AI club uses (`ai_training::plan_for_team`) and adds what the
staff really are (`staff_system/delegation_training.rs`): two matches in the coming week make the
stored plan recovery work (the session `training` would run anyway), the Wednesday slot is the session
the coaching staff teach best (by the same `coaching_mult x specialization_mult` `training` applies; the
other four sessions keep the club's style, so development does not become one-dimensional), and an
owner rated below 35 never asks for a High session. Easing the load is done at once; raising it is
the step that costs fitness, so under "ask me" it is a proposal (refused: not asked again for a month, and an approval covers further raises for a month,
and the plan stands back). `Duty::supports_approval` says which duties have a step to ask about; the
lineup, tactics, match preparation and scouting act at once in every mode.

The Training tab shows `training::training_outlook`: today's session after the near-match taper and
the congested-week rule, the week's fixtures, the coaching and recovery effects of the staff, the
likely starters' condition and who sets the plan. A youth or goalkeeping coach rated below average no
longer slows the academy or the keepers more than an empty seat would (floored at neutral).

How sharp the assistant is shows continuously: his foresight (the weight he gives the next two seasons,
40 % to 100 % of the club's own), his reading of a player he has not signed (a bounded, deterministic error
of up to 6 rating points, halved for a player a scout has reported on, none for his own), the share of the
club's price he turns down (50 % to 75 %) and the premium he asks for a first choice (none at 30 and below,
30 % at 100) all move smoothly with his rating.

---

### The delegated squad plan and the market policy (PLAYTEST16)

Delegated buying, selling and the academy read one plan (`staff_system::delegation_plan`). From the
manager's **preferred senior squad size** (20–30, default 25) it sets a target per position group
(25 is 3 goalkeepers, 8 defenders, 8 midfielders, 6 forwards), and counts the squad the club will
have: agreed arrivals and departures, loans ending within two months, and long injuries.

* **Before buying**, the assistant registers a useful unregistered player, promotes a good enough
  youngster (if the youth duty is delegated) or, when the list is full of promises, gives up the
  return place of a loanee who would be a fringe player (alone only under Total authority).
* **Recruitment** fills badly short groups first, then groups under target, then upgrades, from
  transfers, scouted free agents and, for a badly short group, loans. It paces itself at three new
  approaches a month (six when badly short). It reads players through the assistant's scouting
  knowledge only, and every step goes through the manager's own transfer, free-agent or loan path.
* **Selling:** a first-team or core player, or one whose group would be short, is let go only if his
  equal is already in, or a replacement can really be had *and* there is a reason to risk it (an
  exceptional offer with the window open, replacements not required first, a contract being let run
  out). Books in trouble can force a sale. Offers and the transfer list ask the same question.
* **Stances** (`staff_system::delegation_stance`) change prices only. Balanced is what every career
  negotiated with before the setting existed.

## The Squad Floor

A club never runs out of players. `ofm_core::squad_floor` holds the one rule: every club keeps at
least **15 senior players** registered (`MIN_SENIOR_PLAYERS`), and within them at least **2
goalkeepers, 4 defenders, 4 midfielders and 2 forwards** (`MIN_PLAYERS_PER_GROUP`). Injured players
count; players out on loan count for their borrower; academy players do not — they are what a
short club promotes.

**The game never creates a player, or money, for a club** — the one way a player comes into the
world is the season-end [youth intake](#youth-intake), into academies. A club short of the floor is
filled only from players who exist: its own academy first, then the free-agent market, on wages the club pays
even if its balance goes negative. When neither has anyone, the gap is reported (logged for an AI
club, an inbox message for the player's club) and the day still finishes.

Every way a club can lose a player answers to the floor:

| Source | What happens |
|---|---|
| Sale, loan, contract termination | Refused if it would take the club below the floor, in the player's group or in all (`be.error.squadFloor.wouldLeaveShort`, `…wouldLeaveSeniorsShort`). Checked before an offer is marked agreed, and again when a scheduled deal falls due — a deal struck with players to spare lapses if the club has since lost them. The AI market does not shortlist a player whose club cannot sell him. An academy player can always leave. |
| Contract expiry | AI clubs renew their own players first (`ai_contracts`, on each club's weekly review day, through the same offer and acceptance rules as the player's renewals). |
| Ordinary AI squad planning | On the same review day an AI club graduates academy players past the academy age (`roster::YOUTH_ACADEMY_MAX_AGE`), then keeps one senior above the minimum in each group and 18 seniors in all (`PLANNING_TARGET_SENIORS`) — promoting from its academy first, then signing free agents the board lets it pay. This is what keeps the emergency below from ever firing. |
| Expiry, retirement, loan returns — anything that cannot be refused | Once a day, after those steps, an AI club still below the floor is topped up — the emergency, recorded in the runtime-only `Game::squad_floor_top_ups`. The player's club is **not** filled for: it gets an inbox warning per shortage, once per season, shortage and count. |
| Kick-off | Every club fixture passes `live_match_manager::prepare_kick_off` (the player's own matches through `kick_off_live_match`). An AI club still short is topped up and logged. The player's club is topped up only if it cannot field a side at all (fewer than eleven seniors, or no senior goalkeeper), and is told who came in and what nobody could fill. |
| Loading a save, building a world | The same repair: AI clubs topped up, the player's club warned — unless it plays today, when kick-off handles it. |

The board's wage policy yields in exactly one case (`contract_wage_policy::wage_policy_verdict`):
when the club would be below the floor without the player. That rule is shared by the manager's
renewals and free-agent signings, the assistant's delegated renewals, AI renewals and planning, and
the top-up; the manager is told when it applied.

## The Senior List and Unregistered Players

A club registers at most **30 seniors** (`MAX_SENIOR_SQUAD`). The registration gate
(`transfers::registration::signing_place_refusal`) counts a club's registered seniors (loanees from
other clubs included), the places it holds for **its own seniors out on loan**
(`ActiveLoan::return_place_held`) and the places promised to purchases and loans **agreed and
waiting to register**. Every route that takes a senior place asks it: a purchase, a free-agent
signing, an academy promotion, a loan, a loan return.

These are different facts and the game keeps them apart: contractual ownership
(`Player::contract_club_id`), the club he plays for (`team_id`), his place on the senior list
(`squad_role`), an active loan, the place held for his return, and a deal waiting to register.

`SquadRole` has three values. `Senior` is on the list. `Youth` is in the academy, under its age
limit (`roster::YOUTH_ACADEMY_MAX_AGE`). **`Unregistered`** is a contracted player of senior age the
club's 30 places leave out: he keeps his contract, wage and value, the club still owns him, and he
is visible in the squad table (marked *Not registered*), but he is not in the match-day pool (nor an
emergency call-up), the squad floor and the squad model do not count him, he can be sold, and the
club re-registers him ahead of an academy player or a free agent when it needs depth and has a place.
He never becomes an academy player.

**Opening registration** (`opening_registration`) settles a world's lists once, when a career is
built from an imported world (`normalize_imported_world_for_career_start`), never on a save load: a
source squad that does not fit leaves its weakest players `Unregistered`, protecting the saved eleven,
the squad floor's depth in every position group, the strongest eighteen and then the depth a club
plans for. The places left go **on merit**, to the club's own surplus and to the places held for its
seniors out on loan ranked together: no player is left off the list so that a weaker one can have a
place waiting (PLAYTEST16: an imported reserve side's loans held the places of better first-team
players). Ties are broken by rating, ceiling and id. A club that cannot hold every return place
gives up the weakest *places*, not a loan or a registration. It is not a movement: no fee, news
item, ledger entry or academy-reassignment allowance.

The manager sees every place and may give up or take back a return place
(`senior_places::set_return_place`).

A loan return registers the player only if the club has a place: otherwise he comes home
`Unregistered`. The manager can leave a registered senior off the list, or register an unregistered
one, with `set_player_squad_role` (`Senior`, `Youth`, `Unregistered`); the same place gate, the squad
floor and the loanee rule apply.

**The AI club's list review** (`registration_review`, GAMEPLAY9): every 14 days, on its review
weekday, an AI club reconsiders who is registered. It changes at most one place, in one of two ways: a
free place (counting what the gate counts) goes to the best unregistered player if he is no worse than
the weakest registered player of his group, or on a full list the two exchange places when he is better
by at least four points of *usefulness* (rating, a young player's ceiling, long injury, age, a contract
about to end). Same group only, never the saved eleven, a loanee, a deal waiting to register or the
manager's club. It is a registration change, not a transfer: no club, fee, ledger entry, news or
academy event, and the margin makes it one-way. The sales sweep does not list for sale an unregistered
player the review would register. A manager who takes over a club with players off its list gets one
inbox notice (who, places used, held and free, how to register), keyed through the saved sent ledger.
Legacy saves are never normalised on load. Unregistered professionals train and develop exactly as
registered ones (tested) and never appear in a match line (`season_harness::eligibility`).

## Youth Intake

Every club, the player's included, takes new youngsters into its academy at each season's end
(`ofm_core::youth_intake`). Without it a world only loses players: retirements outrun graduations,
the academies the generator seeds are empty within a few seasons, and the free-agent pool drains
after them.

The rule is one pure function of a club's academy, `youth_intake::plan_for`: a club takes what it
lacks of an academy of **1 goalkeeper, 2 defenders, 2 midfielders and 1 forward**
(`ACADEMY_TARGET_PER_GROUP`), never fewer than **one** youngster a season (`MIN_INTAKE`) nor more
than **three** (`MAX_INTAKE`). A keeper comes first when the academy has none; after that the
thinnest groups. The plan says how many and where they play, with no randomness, so an academy
cost can be attached to it later. No money moves today.

`apply_youth_intake` then takes each club's intake (`take_youth_intake`, one club at a time). The
youngsters are drawn at 15–17 (a birth late in the year makes some 14 by the 1 July count) from
the save's own seed (`Game::rng_for("youth-intake/<club>", date)`), so a replayed season end takes
in the same youngsters and two careers from one package do not. Each joins on a contract that
starts that day, recorded in his history as a signing from no club, with a free shirt number. It
runs last in the season end's squad turnover, after aging, retirements and every AI club's rebuild,
so the rebuild cannot promote a youngster on the day he joins.

**The board decides what a recruit is paid**, by the one wage rule every contract a club offers goes
through, for the player's club and AI clubs alike (`contract_wage_policy::joining_wage_policy_verdict`,
which counts a recruit's whole wage as new to the bill). He is offered what he asks, then the youth
minimum of 500 a week; if the board will not pay even that, he is not taken, and neither is the rest
of that club's plan. Nothing is created to fill the gap and no money moves. The player's club is told
who joined, and when the board turned any away (`be.msg.youthIntake`).

Measured on a three-nation pyramid of 80 clubs over five seasons and three seeds
(`tests/youth_intake_wages_probe.rs`, ignored, run in release): the board turned away none of 2,240
planned recruits. From the second season on, every club sits over its wage budget on the policy's
25,000-a-week grace, which is allowed per decision, so a recruit at the minimum cannot be refused.
(Run F5.3: the same grace let a recruit in at whatever he asked, so an AI club's recruit who asks more than
the minimum must also fit the club's books; one at the minimum is still never refused.)
`tests/squad_floor_seasons.rs` fails if a solvent AI club ever goes two season ends running without
a youngster.

Measured on a seeded compact world with a league: the world opens below the intake's equilibrium,
grows for about a dozen seasons, and then holds at about a fifth above its opening size, with around
six academy players and seven free agents per club. `tests/squad_floor_seasons.rs` asserts that
band over twelve seasons on three seeds.

## Scouting and the academy review

Full design and measurements: [`docs/archive/integration/i7-scouting-and-youth.md`](archive/integration/i7-scouting-and-youth.md).

A scout sent to a player (2 to 5 days by his judging, 2 more for a player outside the manager's
division) writes a **report of ranges**, not of hidden values: a range for current ability and, for a
scout who can judge it, a wider one for potential. The truth is always inside a range but the centre
is not the truth; a better scout gives a narrower range, and a second report in the same season is
narrowed against the first (`ofm_core::scouting_dossier`). Reports and the manager's **shortlist**
(at most 30) are the *scouting dossier*, saved with the game (migration v070). The profile's
attribute snapshot is what the scout read, each attribute off by up to his error.

The screens read one projection (`scouting_view`): the player's public facts, the club's report, a
development outlook, what the I4A squad model says he would add *as the club believes him to be*
(starter, cover, nothing), whether the fee fits the budget and the wage fits the board's policy, and
the recruitment risks. Players are compared side by side from the shortlist or the reports; a bid or
free-agent offer goes through the existing transfer flows.

**What the manager may read of a rating** (`ofm_core::rating_view`, one rule for every screen): his own
players and players at clubs in his division read exactly (his staff see them every season); a player a
scout reported on reads as the scout's **ability range**, with its confidence, marked *old* when the
report predates the season and never refreshed silently when the player changes; everyone else reads as
a **public standing** (limited, average, good, strong, elite: cut where the game's tiers already cut, 62,
70, 77 and 81), never a number. Sorting by rating orders by what is readable (a standing sorts at the middle of
its span, so two players in one standing keep name order), and a rating bound keeps whoever *could* be
inside it, so neither can be used to find a hidden rating. Potential and attributes are never given for
an unscouted player. The estimate is `scouting_dossier`'s own; nothing here is a second estimator.

The delegated **scouting duty** sends idle scouts first to the manager's shortlisted players without a
current report, then to players for the positions the squad model says are weak (ranked on public
ratings, never on hidden potential), and shortlists each new report that would start or cover for the
side at a price the club can pay, once.

The **academy review** (`academy_review`) puts each academy player in one of four verdicts: ready for
the senior squad (the same pathway question the AI clubs ask when they promote), a loan candidate,
keep developing, or unlikely to progress, with the reasons. It never changes a player. The manager is
never given a youngster's `potential`: his youth staff assess the ceiling as a band (6, 12 or 24 rating
points wide by the youth department's rating) that always holds it, and the verdict, the reasons and the
order are all decided on that band, so none of them can show the number. Each row also says whether
promoting, a loan, staying and a contract renewal are advised, possible or blocked, and why. Rules, numbers
and limits: [`docs/archive/2026-11-alpha/youth-academy-and-decision-quality.md`](archive/2026-11-alpha/youth-academy-and-decision-quality.md).

## Free-agent negotiations

A manager's offer to a player without a club is a *talk*, not a signing: the player answers one to three game
days later, weighing the pay against what he can command, the club's standing and squad level against his own,
the place he would have in the side, the length of the contract, how long he has been out of work and any rival
offers; he accepts, asks for other terms (a counter-offer that stands three days), or refuses. AI clubs bid for
the best free agents through the same talks, and every signing — negotiated, rival or squad-floor — ends in
`contracts::sign_free_agent`, which refuses a player who already has a club and closes every other open talk.
The daily step is `contracts::process_free_agent_talks`. Rules, numbers, before/after scenarios and limits:
[`docs/archive/runs-1-4/free-agent-negotiations.md`](archive/runs-1-4/free-agent-negotiations.md).

## Suspensions

A sending-off keeps a player out of his club's next matches: three for a straight red card, one for a
second yellow (`ofm_core::suspension`). The ban is set from the card events of the match report, whichever
engine played it, counted down by the club's matches (not by days, so it runs through a quiet fortnight and
into the next season), and read by every squad selection through `Player::can_play()`, the same predicate
that keeps an injured player out. It is stored as `players.suspended_matches` (migration v065) and shown
as a badge in the squad and tactics lists. Rules, numbers and limits: [`docs/archive/runs-f/f4-2-football-intelligence.md`](archive/runs-f/f4-2-football-intelligence.md).

### Where the fouls come from (Run F4.3)

A foul is something a player does, never an event drawn to reach a rate. Two sources exist in the engine.
A tackle on the carrier is judged when the bodies touch, as before. New in F4.3: a defender who has been
beaten (behind a carrier who is running at goal and still within an arm's reach) decides whether to stop
the attack by holding him. The decision rises with how promising the attack is (distance to goal,
defenders goal-side, the carrier's speed) and with the defender's aggression, and falls when the foul
would be a penalty, would deny an obvious chance (a sending-off) or would be a second caution. The referee
then reads the act on the ordinary scale (careless, reckless, excessive force); a booked player's
borderline second caution is read more leniently, as a referee would. Cards, bans and
`Player::can_play()` are unchanged. Numbers, references and limits:
[`docs/archive/runs-f/f4-3-final-balance.md`](archive/runs-f/f4-3-final-balance.md) section 8.

## Career memory, development readings, scouting estimates and the season review

Four systems that keep and show what a career has been. None of them draws a random number, changes a
rating, a contract or a result, or is part of the copy of the game the screens receive; each has its own
query. Evidence, measurements and limits: [`career-immersion-and-scouting.md`](validation/career-immersion-and-scouting.md).

**Career memory** (`ofm_core::career_memory`, migration v077). A ledger of facts the rest of the game
would forget about the people and clubs the manager follows: a debut, a first goal, appearance and goal
landmarks, a hat-trick, a major injury and the first match he plays after it, an academy arrival and the
promotion to the senior squad, a trophy, a division's individual award, a retirement, and the manager's
first match, first win, landmarks and club changes. It is written by three read-only observers: the stage
every club fixture ends in (so every match mode writes through the same code), the end of each day, and the
retirement archive. A fact has a stable key and is recorded once. Coverage is stated, not implied: the
memory starts on the day it first looks (`tracking_since`), a player's recorded past at a club prevents a
"first", a season the world generator made up never counts, a loan belongs to the playing club, an unused
substitute has no debut, a friendly is not competitive, and a trophy goes to a player who played for the
winner in that edition. Transfers, loans and returns to a club are not copied: the profile reads them from
the movement ledger. Recording is separate from telling: notable milestones reach the inbox at most one a
day and four a fortnight, most significant first, once each (the sent-ledger, not the mailbox, remembers).

**Development readings** (`ofm_core::development_history`). One compact reading a month, and one on arrival,
of every player whose contract the club holds (its loanees out included, players on loan *to* it not): rating,
the three attribute groups, every attribute, season minutes, appearances and injured days, market value, and
for a youngster the youth staff's *assessed* ceiling band. Never the ceiling itself. A day is read once, the
past is not rewritten, and a gap is a gap.

**Scouting estimates** (`ofm_core::scouting_observation`). A scout's reading is the latent value plus a bias
persistent for that scout and that player plus noise of this report; the shown range is the 80 % plausible
interval as whole points, so the truth is outside it about one time in five. A better scout is wrong by
less, a youngster's ceiling is harder to read, a second report from the same scout narrows only the noise,
another scout narrows more, and readings that disagree widen the range (nothing is intersected). The youth
staff's ceiling assessment uses the same model with a smaller error (3, 5 and 8 points for strong, average and
weak departments) and is drawn once per player, club, tier and season so that changing staff cannot be used
to solve for the true ceiling. Reports from before the model stay as they were and are labelled.

**Season review** (`ofm_core::season_review`). One record per club and season, captured inside the rollover
once the table is final and before the statistics reset, sealed after the competitions are renewed and never
rewritten: the league line, cups and continental results, board objectives, the club's leaders, the biggest
win, the season's milestones, the registered moves with their agreed fees (loans in neither side of the net),
the squad change and the previous season. A manager who joined mid-season gets a scoped review, and a part
the game could not establish is named in `unavailable`, not made up.

The close season belongs to the season that follows. A review's money and moves start where the club's
previous review stopped, including what was posted later that same day (the rollover does not move the
clock; the review records what it counted). Without a previous review of the club they start in the 92
days before the first league match, never before the career began or before the manager's last review
at another club.

## Analysis, comparison and export

Everything here reads what the game already recorded (`ofm_core::analysis`); nothing is written, no
random number is drawn and no decision changes. Details, evidence and limits:
[`football-analytics-and-sharing.md`](validation/football-analytics-and-sharing.md).

**What is recorded.** A match a match engine played writes a line for each side and each player,
with the competition it belonged to (schema v078). A match of the dormant world writes none, so its
clubs have only their results. Lines from before v078 are placed in a competition only when a live
competition or an archived edition holds that exact fixture; otherwise they are not compared by
competition. Detail older than five seasons is folded into totals and no longer attributed to a
season or club. There is no expected-goals, pass-map or shot-location data.

**Analysis tab.** *Team*: results, points (league only), measured detail, home and away, form, ranks
and a table of the clubs of the **same division and edition** (or, chosen explicitly, every
recorded club), a shot-volume against goals plot, and each match's analysis. *Players*: recorded
performance per player for the club he played for that day, per-90 rates from 270 minutes,
percentiles among players of the same broad position in the same competition (450 minutes and ten
players). *Opponent*: form, record, league place, registered formation, ranks, late goals, the
players who have decided its matches, and optional suggestions — only from matches before kickoff
and public information.

**Match analysis** (from the Analysis tab and after a match). What was recorded, one cautious
reading of it, and optional suggestions are kept apart; no statement says a choice caused a result.
A match without measured detail shows its goals and says so.

**Comparison** (from a profile, the players table or scouting). Two to four players, with the
profile's visibility rules: attributes only for your own players and those a scout reported on,
ranges as the scouts gave them, never a hidden ceiling. Differences are marked per figure when every
player has a comparable one; no overall winner is named.

**Export.** Tables and summaries copy to the clipboard as Markdown or save as CSV or Markdown
through the system's save dialog. They hold what the screen shows, with its filters and a date;
a blank or dash is *unknown*, never zero; a text a spreadsheet would run as a formula is kept as
text.
