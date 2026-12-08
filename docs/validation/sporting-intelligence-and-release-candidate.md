# REALISM18 — sporting intelligence, competitive realism and the owner release candidate

> **Historical report.** Moved from `docs/APFM_REALISM18_FINAL_GAMEPLAY_AND_RELEASE.md` by the repository reorganisation (see `docs/development/path-migration.md`). Commands, file names and results below are as they were when this report was written; they are kept unchanged as evidence.

Written for: the owner and the independent auditor of this mission.

Baseline `527df30299d4d248da564d4d0746da1ab2c7e8fc` on `apfm/main`; final functional commit `4e32c808ab2ee5232f7542d481fbc2aba080277d`
(plus `5cd7bfb8`, a lint suppression comment that leaves the built bundle byte-identical); the documentation commit is reported with the push (§15). No 3D, no change to the M12 engine, no change to the five-zone engine's
calibration, no change to the accepted financial law or transfer envelope. **The native macOS window was not operated.**
Every input from the owner's machine was read from scratch copies and hashed before and after (§9).

All numbers below are from `~/apfm-scratch/realism18/` (logs and scripts; nothing from it is in the repository). Every
study ran on the **corrected revision-11 world** of DATA17, checked before use:
`~/apfm-scratch/data17/appdata/databases/apfm-fm24-2026.json`, SHA-256 `fb3204e7c27db03312a5ce059d2b4be5830bb71b04b54a3ff29e10d29f73e354`
(38,957,505 bytes; 310 clubs, 16,420 players, importer revision 11, 7,347 recorded careers; competition-data SHA-256
`71389309…8708d`, `world.db` SHA-256 `36b6908c…439f7`, raw save `70915fb5…8d4e`).

## 0. Verdicts

| # | Area | Verdict | One line |
|---|---|---|---|
| 1 | Sporting realism | **CONDITIONAL GO** | The owner's premise was a misreading (§2): Real Madrid never lost 8–1, it **won** 8–1. On revision 11 it is, if anything, too dominant: 100 league points a season |
| 2 | AI squad selection | **GO** | Delegated eleven is within 0.4 rating points of a position-blind best XI of the same day; no stale, injured or unregistered starter found; one stand-back gap fixed |
| 3 | Tactical intelligence | **GO** | No dominant or ruinous combination: the assistant's high-line possession plan for Real Madrid is points-neutral (2.32 vs 2.33 per game in 2,000 matches), only more open |
| 4 | Competitive balance | **CONDITIONAL GO** | Gradual, monotonic, credible quality response in both engines; draws, large margins and elite title odds miss my pre-registered ranges; M12 has no home advantage (a dependency gap) |
| 5 | Delegated recruitment | **GO** | Buys first, borrows when it cannot (staged crises at three clubs: incoming loans completed); depth and XI preserved on revision 11 |
| 6 | Negotiation policies | **GO, one correction** | Very firm no longer freezes (0 → 5.3–5.7 sales a summer at 111 % of value); flexible and balanced still not separable in market runs (§6.2) |
| 7 | Squad and academy management | **GO** | Registration limit 30 intact over 5-season careers; loaned-out contracts now renewed by their owner (§6.5) |
| 8 | Financial integrity | **GO** | Cash reconciles every season; the economic-health verdict passes; same wage-rise notes on the baseline (§10) |
| 9 | European competitions | **GO** | Real Madrid's league phase on 22 November: 4 played of 4 due, every match once; unchanged by this mission |
| 10 | Match statistics and ratings | **GO** | M12 now produces calibrated marks from what it recorded; marks and possession survive a reload; M12 reports agree with their own timeline in 40 of 40 matches |
| 11 | Historical background presentation | **PARTIAL** | Empty career-history card hidden; invented team and manager histories (F2) and registry adoption (F3) **not done**, with the reason (§8) |
| 12 | World installation | **GO** | Seven installation scenarios on scratch copies behave as specified (§9) |
| 13 | Save integrity | **GO** | No schema change (the stored report gains a defaulted field); five-season careers reload identically every season |
| 14 | Automated acceptance | **GO** | every gate green at `4e32c808` (lint at `5cd7bfb8`); the ten real-replay cases ran on a regenerated replay; five reviewers run, every blocking finding fixed (§11) |
| 15 | Local macOS release | **GO (local, ad hoc)** | arm64 `.app` and DMG from `4e32c808`, signature and image verified, no private or source data, isolated launch clean (§13) |
| 16 | Native owner acceptance | **NOT VERIFIED — owner playtest required** | |

## 1. Inputs and commits

| | |
|---|---|
| Baseline | `527df302` DATA17 |
| M12 | `apfm-match-lab` at the pinned `28f34b10` (local checkout identical, tree not committed by this mission) |
| Commits | listed in §15 |

## 2. A — the "8–1 defeat" (Mission A1)

### 2.1 The scoreline was read the wrong way round

`data17_europe` prints a fixture **home goals first**. DATA17's table wrote `25 Nov (A AEK 1-8)`: AEK at home, 1, Real Madrid
8. The brief reads it as "AEK Athens 8–1 Real Madrid". Reproduced exactly (seed 1, full scope, 25 November, AEK Athens home):

| Date | Fixture as played | Real Madrid's result |
|---|---|---|
| 8 Sep | Real Madrid 3–0 Feyenoord | win |
| 15 Oct | PSV 1–4 Real Madrid | **win 4–1** |
| 21 Oct | Real Madrid 1–2 Porto | loss |
| 4 Nov | Manchester United 0–1 Real Madrid | **win 1–0** |
| 25 Nov | AEK Athens 1–8 Real Madrid | **win 8–1** |
| 9 Dec | Real Madrid 2–0 Manchester City | win |
| 19 Jan | Roma 1–1 Real Madrid | draw |
| 27 Jan | Real Madrid 2–0 Bodø/Glimt | win |

Six wins, one draw, one defeat: **19 points, 22 goals for, 5 against** — the best possible league phase bar one match.
The same inversion applied to the domestic list (`1-7` at Villarreal, `0-6` at Santander, `0-5` at Osasuna were wins).

### 2.2 Why the 8–1 is nevertheless examined

Real Madrid's eleven that day: mean rating 90.0, condition 100, 4-4-2 Balanced; AEK 76.2, condition 90. Replaying the fixture
6,000 times with the day-one squads on the engine that played it (five-zone, `play_unwatched_fixture`):
Real Madrid win 78.6 %, score 8 or more in **1.5 %** of matches (about 1 in 68), AEK score at least once in 59 %. An extreme, valid outcome in the
right direction, not a defect; no fallback occurred (the user's club on this path always goes through the five-zone live engine, §4.1).

### 2.3 Matched careers (A2): autonomous / delegated / delegated without transfers

Six seeds each, Real Madrid, full scope, 1 June–30 May, every league match through the production day. "Passive" is the
harness's manager that decides nothing (its saved eleven, default plan): the nearest thing to an autonomous good side.

| Variant | LaLiga points (38 matches), seeds 1–6 | mean | goals for / against | defeats | best-XI gap |
|---|---|---|---|---|---|
| passive saved eleven | 104, 97, 110, 106, 98, 106 | **103.5** | 3.55 / 0.76 | 3.9 % | 0.94 |
| fully delegated | 102, 102, 100, 104, 102, 90 | **100.0** | 4.11 / 0.89 | 7.9 % | 1.30 |
| delegated, transfers off (control) | 101, 99, 103, 100, 96, 108 | **101.2** | 4.11 / 0.95 | 7.5 % | 1.27 |

(`best-XI gap`: the best goalkeeper plus ten best outfield players available that day, less the eleven fielded.)
Delegation costs about 3.5 points a season of a hundred, not significant at six seeds (≈1.6 standard errors), and the
transfer-off control shows it is not recruitment. Section 3 shows it is not the tactical plan either.
Other clubs, three seeds each, league points of the passive saved eleven against full delegation:
Manchester City 94.7 → 87.7, PSG 78.7 → 87.7, Barcelona 60.7 → 83.7 (the passive Barcelona's saved eleven went stale), Athletic Club 58.7 → 66.7.
Delegation is not a systematic handicap; City's −7 at three seeds is within the spread of single seasons (83–98).

**Source of "disappointing" performances.** None of squad construction, selection, tactics, fitness or engine calibration
explains a poor Real Madrid on revision 11. The owner's 6W 3D 4L after 13 matches was played on the revision-4 world,
where the opening best XI was 78.7 against rivals of 77.0, 74.8, … (the corrected figures are 90.1, 87.5, 85.9): near-equal
squads, plausibly unlucky (25–10 on goals). That is natural variance on a wrong world, which is what DATA17 concluded.

## 3. B — selection, tactics, substitutions

### 3.1 Selection paths (B1/B2)

`build_team_with_bench_from` uses the saved eleven for the user's club and an AI policy for every other club; the delegated
assistant writes the saved eleven the day before (`staff_system::delegation_squad::lineup`, through `turn::squad::delegated_eleven`, which is the AI selector with
a floor of 0.6 on its quality). Findings:

* Order: `run_after_day` runs last in the day, so the eleven for tomorrow is written from today's results. At kick-off the
  gate re-checks registration and fitness (`fill_from_the_treatment_room`, tested): across 59 + 55 + 61 previewed fixtures no
  injured, suspended, sold or unregistered player started.
* Quality given up by selection: 0.94 (saved eleven) vs 1.30 rating points (delegated), friendlies included — rotation, not mistakes.
* **Defect found and fixed:** a manager who changed the eleven by hand and then pressed the Total preset again (duty already
  delegated) left the assistant standing back for three more days; `DelegationState::set` clears a stand-back only for a duty that was *not* delegated. Choosing a preset
  (and a resume after a pause) now hands every duty back (`7ab14d6c`, two tests, red first).
* Formation change invalidating slots, bench excluding useful players, elite rest, consecutive matches: existing tests and the
  five-season careers show no case; not changed.

### 3.2 Tactical plan (B3)

The delegated plan for Real Madrid is Possession, short build-up, wide, patient, **high line**, long counter-press, slow
breaks. Same Real Madrid eleven, same opponents, 2,000 five-zone matches per variant (`realism18_tactics`):

| plan | points per match | goals for / against | defeats |
|---|---|---|---|
| default neutral | 2.332 ± 0.025 | 2.72 / 0.98 | 13.5 % |
| assistant's | 2.324 ± 0.026 | 2.95 / 1.13 | 14.0 % |
| assistant's, medium line | 2.351 ± 0.025 | 2.82 / 1.00 | 13.1 % |
| Balanced style, assistant's dials | 2.303 ± 0.026 | 2.89 / 1.13 | 14.7 % |

Barcelona: 1.628, 1.591, 1.573, 1.491 (±0.030). The plan opens the game (+0.23 scored, +0.15 conceded) at no cost in points
for a strong squad and a small one for a weaker one. No tactical combination is dominant or ruinous in these four;
the AI planner already conditions the high line on the squad's pace.

### 3.3 Substitutions (B4)

300 AI-versus-AI five-zone matches with real squads and benches (`realism18_subs`, 568 sides):

* 2.21 substitutions a side; the limit of five is never exceeded; median minute 70; 21 % before the 60th minute; 39 % from the 80th.
* Of 151 injuries before the 88th minute, **145 (96 %)** were replaced; 71 % of those with a player of the same position group (the rest where the bench had none left).
* The goalkeeper was never taken off without an injury; the best player of the squad is taken off 11 % of the time (uniform would be 9 %).
* Forwards on for defenders/midfielders (590) and defenders on for forwards (219) are the chase and see-out branches of `consider_substitution`.
No defect demonstrated; nothing changed.

## 4. C — engines and competitive balance

### 4.1 Engine-path inventory (C1)

| Match | Engine | Entry point | Report |
|---|---|---|---|
| active-scope fixture, AI v AI | five-zone `LiveMatchState`, `MatchMode::Instant`, no user side | `turn::simulate_competition_day_with_capture` → `live_match_manager::play_unwatched_fixture_with` | engine `MatchReport`, applied by `apply_match_report_*` |
| the user's club, delegated or "instant" | the same | `matchday::play_user_matchday_with_capture` → `play_unwatched_fixture` | same |
| classic live / spectator | five-zone, `MatchMode::Live` / `Spectator` | `kick_off_live_match` | live snapshot, then the same report |
| quick simulation, 2D replay, managed 2D match | **M12** (`apfm-match-lab`, F5.3 football) | `spatial_runner::build_fixture_report` / `build_selected_fixture_replay` / `interactive_match` → `spatial_adapter` → `spatial_match_projection::project` | engine `MatchReport` (now with marks) |
| competition outside the active scope (dormant) | **no match simulated**: a scoreline from `national_team::simulate_scoreline` (+0.25 goals per 10 rating points of the best eleven) and a lightweight report | `turn::dormant::simulate_dormant_day` | consequences for the players, no events |
| national teams | `simulate_scoreline` / the same | `national_team` | |

Verified from the code, not the comments. Distinguishing detail from balance: the five-zone engine and M12 differ in detail
by design; they differ in **balance** in two ways that matter, both measured (§4.3).

### 4.2 Controlled sweeps (C2)

Two clubs of LaLiga, every player rated `78 + gap` for the subject and 78 for the reference, home and away alternating, one seed per match. Five-zone: **1,000 matches per
venue per cell** (2,000 per gap); M12: 150 per venue (±0.10 points). Standard errors in the logs.

Stronger side, points per match (home / away):

| gap | five-zone | M12 (n = 150 each) |
|---|---|---|
| 0 | 1.46 / 1.09 | 1.38 / 1.56 |
| 5 | 1.99 / 1.61 | 1.61 / 1.86 |
| 10 | 2.37 / 2.19 | 2.14 / 2.47 |
| 15 | 2.65 / 2.43 | 2.55 / 2.62 |
| 20 | 2.84 / 2.72 | 2.85 / 2.81 |

Five-zone at gap 0/10/20: win share 41/74/93 % at home, 28/67/88 % away; clean sheets 20/34/55 % at home; wins by three or more 10/33/69 %.
Both engines are monotonic and gradual; a stronger side loses 5–15 % of matches at gaps of 10–15.

Sensitivity (five-zone, points per match against equal teams, 1.27): all eleven +20: +1.50; midfield + attack +20: +1.43; midfield +20: +1.08 (0.27 per player);
forwards +20: +1.07 (0.54 per player); defenders +20: +0.61 (0.15 per player); goalkeeper +20: +0.39; condition 80 against 100: −0.59 and 60: −1.06.
Attributes, groups and condition all move results; no group is ignored (my first "mixed" run said it was: the harness matched coarse positions in a world of granular ones and selected nobody — fixed and rerun).

### 4.3 Differences between the engines

* **M12 has no home advantage.** Four independent samples of 200 matches per venue between equal teams (800 per venue):
  subject at home 1.32–1.47 points, away 1.29–1.43; pooled **1.36 vs 1.37**. The five-zone engine gives the home side +0.35 points (home 44 %, draw 23 %, away 32 % between equal squads — real leagues are 41–47 / 22–27 / 29–33).
  Source: AP sends `config.home_advantage = 0.5`; `apfm-match-lab` validates the field and never reads it in the simulation (`src/validate.rs`, `src/input.rs`; only a shoot-out test sets it). The correction belongs to
  `apfm-match-lab` (pinned `28f34b10`), a new modelled effect that needs its own calibration; not attempted (§12).
* Goals: equal squads 3.5 a match (five-zone) against 2.8 (M12); draws 23 % against 28 %.
* M12 is less favourable to the better side at gaps of 5–10 (2.14 vs 2.37 at 10).

### 4.4 League acceptance (C4)

Pre-registered before any evaluation seed (`c4/ACCEPTANCE_CRITERIA.md`, SHA-256 `d9594f32…`): development seeds 101–120, independent evaluation seeds 201–220; one full season of every domestic league
per seed in the screen's "everything" scope, the managed club a Ligue 3 side outside every league judged; opening strength = best goalkeeper + ten best outfield players.
References (searched 6 December 2026, from the search summaries, not downloaded tables): Premier League 2023–24 home/draw/away 46.1/21.6/32.4 % and 3.28 goals a match (futbol24); top-five leagues 2024–25 about 2.6–3.2 goals and 41–47 % home wins (sportytrader); LaLiga champions averaging 91.9 points since 2010–11 and 88.2 since 2018–19 (planetfootball). The large-margin figure (about 5 %) is from memory, not fetched.

Independent evaluation set (20 seasons per league):

| league | goals/match | H/D/A | champion pts (>100) | P(strongest wins) | P(champion in top 3) | strength–points ρ | 4+ goal margins |
|---|---|---|---|---|---|---|---|
| LaLiga | 3.30 | .448/.191/.362 | **99.6** (40 %) | **.80** | 1.00 | .81 | **12.8 %** |
| Premier League | 3.01 | .443/.198/.359 | 91.8 (0 %) | .30 | 1.00 | .68 | 9.9 % |
| Ligue 1 | 3.25 | .445/.208/.347 | 80.7 | .75 | .75 | .68 | 9.9 % |
| Bundesliga | 3.15 | .438/.204/.358 | 85.5 | .80 | 1.00 | .73 | 9.5 % |
| Serie A | 3.05 | .441/.206/.353 | 87.2 | .45 | .60 | .76 | 9.0 % |

Median points of a club 44–51; goal-difference spread 28–38. Development seeds agree to within sampling noise.
**Result against the criteria:** passed in at least four of five leagues and LaLiga — goals per match (2.6–3.4), strength–points correlation (0.55–0.90), the strongest club finishing outside the top four (≤ 12 %), an upset champion ranked below sixth (≤ 10 %).
**Failed:** draw share (target 20–29 %: LaLiga 19.1, Premier League 19.8), title odds of the strongest club (target 25–60 %: LaLiga 80 %), large margins (target ≤ 8 %: 9–13 %), and in LaLiga the champion's points and the strongest club's points.
The cause is partly the world and partly the engine: the strength spread at the top of LaLiga (90.1 / 87.5 / 85.9 against a league mean of about 79) is DATA17's accepted conversion, and the engine's goal rate compounds
through the zones. **Decision: the engine was not retuned.** It is scale-invariant by construction (P5), its quality response is gradual, and a retune moves every accepted economy and market study; it is recorded as P2 (§12) with the measurements a retune would start from.
Upsets exist: Ligue 1, Serie A, Serie B and Ligue 2 produce champions of low strength rank in 5–15 % of seasons; the five principal leagues produce none below sixth.

## 6. D — transfer and squad management

### 6.1 Depth against quality (D1)

Balanced defaults, five clubs × 3 seeds (`playtest16 run`, 120 days from 1 June):

| club | registered, open → day 90 | best XI | best 18 |
|---|---|---|---|
| Real Madrid | 26.0 → 25.0 | 90.1 → 90.2 | 88.2 → 88.4 |
| Barcelona | 24.0 → 24.7 | 87.5 → 87.8 | 86.1 → 86.7 |
| Valencia | 25.0 → 25.0 | 79.5 → 80.0 | 78.7 → 79.8 |
| Osasuna | 23.0 → 24.7 | 80.2 → 80.6 | 79.6 → 79.8 |
| Elche | 23.0 → 24.3 | 76.9 → 78.4 | 76.0 → 77.1 |

Depth kept, XI held or raised, no asset-stripping. No change.

### 6.2 Selling policies (D2)

Matched careers (same clubs and seeds, 120 days; 15 per stance on development seeds 1–3 with five clubs, plus 4 clubs × 2 independent seeds):

| stance | sold a summer | mean fee, % of market value |
|---|---|---|
| flexible | 5.5 | 91.0 |
| balanced | 5.4 | 90.8 |
| firm | 5.7 | 110.0 |
| **very firm (before)** | **0.00** | — |

Bids by AI clubs: median 99 % of market value (p10 90 %, p90 100 %; 5 % at 110–130 %). The cause is in `transfers::bids::buyer_counter_offer_ceiling`: a buyer answers a counter only up to
**120 % of the larger of the club's price and his own bid**; very firm countered at 130 %, firm at exactly 120 %.
Correction (modest, `4e673d19`): the ceiling is a named constant used by the buyer and a test; firm 112/116/105 (was 115/120/108), very firm 120/124/112 (was 125/130/120).

| | development 1–3 (4 clubs) | independent 4–5 |
|---|---|---|
| firm, before → after | 5.75 sold @ 110.2 → 5.50 @ 106.4 | 5.12 @ 110.4 → 5.12 @ 110.3 |
| very firm, before → after | **0 → 5.67 @ 110.9** | **0 → 5.25 @ 110.6** |
| flexible / balanced (unchanged) | 5.83 @ 91.0 / 5.75 @ 90.7 | 6.00 @ 91.5 / 5.38 @ 91.2 |

Best XI at day 90 is equal across stances (82.2–82.3). **Aggregate tendencies, stated plainly:** firm and very firm obtain a clearly higher premium (+16–20 points) as required; **their volume is not lower** than balanced's at these sample sizes
(the buyers' ceiling means a firm seller who asks within it still sells); flexible is not separable from balanced in market runs because every AI bid already clears both thresholds — they differ only on offers below the club's price
(unit-tested, PLAYTEST16 §5.1). Replacement-first protection untouched. Two pinned expectations in `delegation_playtest.rs` were updated to the new asks.

### 6.3 Buying policies (D3)

15 matched careers per policy, same five clubs and seeds:

| policy | bought | mean fee | fees per career | XI gain, open → day 90 | per M spent |
|---|---|---|---|---|---|
| economical | 5.00 | 8.0 M | 39.9 M | +0.24 | 0.0060 |
| balanced | 5.33 | 13.7 M | 73.0 M | +0.56 | 0.0077 |
| ambitious | 5.53 | 12.3 M | 68.0 M | +0.58 | 0.0085 |

PLAYTEST16's "ambition pays more per signing without improving the XI" does **not** reproduce on revision 11: ambitious pays less per signing than balanced and gains marginally more per unit committed. Nothing changed.

### 6.4 Incoming loans and free agents (D4)

No incoming loan and no free-agent signing in any of 105 natural careers: the assistant buys first, borrows only for an `Urgent` want and only from players already loan-listed, and clubs are bound by the 30 registration places (109 `recruitNoPlace` entries),
not by need. The free-agent pool is weak (3,000 players, median rating 62; 240 at 70 or more; best 82).
**Staged crises on the real engine** (`realism18_routes`: the club's best defenders or goalkeepers injured for 200 days, no transfer budget):

| club | crisis | route taken |
|---|---|---|
| Osasuna (LaLiga) | 3 of 6 defenders | `recruitNothingFound`, then **incoming loan** (Boselli, 73, from Getafe, 7 July) |
| Ligue 3 club | both goalkeepers | **two loans** (64 and 63) |
| Ligue 3 club | 4 of 4 defenders | **three loans** (62, 59, 63) |
| Ligue 3 club | 4 of 4 midfielders | **three loans** (67, 64, 65) |
| Elche, Osasuna with money | one or two defenders | permanent signings (preferred) |

The free-agent route was not exercised in any run (only synthetic and world tests cover it): P2.

### 6.5 Contracts of loaned-out players (D5)

Root cause: every renewal trigger of the user's club asked `player.team_id == club`, which for a loanee is the *borrower*:
the delegated assistant's candidate list, `renew_player`, the delegated-renewals batch, the contract-concern messages and the takeover review. His owner was never told and never renewed him; the sweep released him as a free agent.
Fixed at all six sites with the contract-side check the manual route and the AI clubs already used (`c4e02155`), and the symmetric case: a borrower no longer renews, or is warned about, a player whose contract is his parent's.
Tests (red first for three): valuable loanee renewed and still on loan; loanee marked let-expire not renewed; above the wage ceiling → proposal, approval renews; refusing loanee (weak assistant) not renewed; renewed loanee survives save/load with loan intact; loan end after renewal returns him on the new contract; loaned-in player not renewed by the borrower.

### 6.6 Registration and youth protection (D6)

The five-season careers end with `clubs_over_by_registration=0`, `clubs_over_by_commitments=0`; PLAYTEST16's promotion, release, re-registration, academy-return and tactics tests are in the suites run (§11). No change.

## 7. E — marks and statistics

### 7.1 What M12 records (E1)

Probed on real matches (`realism18_m12events`): M12's `rating` is always 0.0; its per-player passes, tackles and interceptions are **zero**; no tackle event is emitted; passes exist only as team totals. It does record minutes, goals, assists, shots, and in the timeline each
shot's outcome, interceptions, fouls, cards, substitutions, goals. A mark therefore reads only those (`ofm_core::spatial_rating`): goals, assists, own goals, shots on and off target, interceptions, fouls, cards, saves (the opposing keeper then on the pitch), goals conceded while a keeper or defender was on, clean sheet (60+ minutes), result edge ±0.3. Players on for under ten minutes or of unknown position stay unrated.
Group level corrections, measured on 100 real matches: keepers 7.16 → **6.60**, defenders 5.87 → 6.20, midfielders 6.10 → 6.20, forwards 6.47 → 6.20 (sd 0.88/0.59/0.50/0.76); after the review fixes (starters rated by their lineup slot, as the five-zone mark does; counts read once from the statistics) the same probe gives 6.60 / 6.17 / 6.21 / 6.31 grouped by natural position, and every winner above every loser in 15 of 83 decided matches. The scale and weights shared with the five-zone mark are imported from `engine::rating`, not restated.
Marks feed morale (−3 below 5.5, +2 above 7.5) and season averages for every M12 match, as they always did for the five-zone engine. Same 100 pairings on both engines, share below 5.5 / above 7.5: defenders 11.0 / 0.2 % (five-zone 9.3 / 0.1), midfielders 6.2 / 1.7 % (5.6 / 1.2), forwards 11.7 / 6.4 % (8.7 / 6.4), **keepers 8.5 / 16.5 % (0 / 0.5)**. Keepers' marks spread more under M12 (saves are recorded; the five-zone keeper mean is 6.19 against 6.60): a net morale drift of about +0.07 a match, documented (P3), not retuned.
Nothing is fabricated: passing and tackling are not credited because they are not recorded; shots on target and interceptions now fill the player statistics from the timeline.

Persistence: the user's matches keep their marks in the stored `CompactMatchReport.player_ratings` (`serde(default)`, empty and not serialised otherwise; AI fixtures store none); the season average still folds each mark once (`record_rating`, guarded by the fixture-open check).
Tests: 12 on the mark itself (each event's weight, the corrections, presence across substitutions and dismissals), 2 through `project`, 3 on the runner (a real M12 match is marked; both projection contexts agree; a starter is rated where he plays), 3 on storage; 7 frontend.

### 7.2 Statistics (E2/E3)

* Possession was shown correctly after a simulation but as 50/50 after a reload. `settleSnapshot` now reads the stored report's possession; a finished match nothing measured shows **"Not recorded"** (all 12 locales) instead of the placeholder; the donut names each club beside its share (a colour-only legend failed for similar kits).
* Consistency audit (`realism18_consistency`): M12, 40 matches, **0 mismatches** between team statistics, player statistics and the timeline (goals, shots, shots on target, fouls, cards, possession range); five-zone, 200 matches: 23 of 400 sides have a team shot count that differs from the shot events (P3).
* Man of the match is the best-rated of the user's side (existing rule); with real marks it now appears.

## 8. F — historical backgrounds

* **F1 done:** a profile with no recorded past and no season played has no career-history card (it used to say "no verified record"); with a recorded past or a played season the card, its coverage notes and the unknown-as-dash rule are unchanged.
* **F2 not done.** Team histories, rivalries and manager awards for real clubs are generated by `generate_past_world_history` (12 years by default). Matched Real Madrid careers with and without that generated past (`R18_HISTORY_DEPTH`) diverge from the thirtieth day, and `job_offers` reads `team.history.last()`: the invented past reaches simulated state, so the
  display cannot be removed by deleting the generation, and there is no per-record marker to filter on without a migration. Needs: a marker on `TeamSeasonRecord` and a world-level source flag, then four screens (team history card, tournaments history, manager awards, rivalries). P2.
* **F3 not done** (adoption of recorded histories for registry arrivals, and keeping a retiree's): secondary by the brief.

## 9. G — world installation

Scratch copies of the owner's inputs (`~/apfm-scratch/data17/inputs/`), the DATA17 install code (`install::install_world`), `~/apfm-scratch/realism18/g/`:

| scenario | result |
|---|---|
| 1 fresh install with histories | revision 11, 7,347 recorded careers, SHA-256 `fb3204e7…354` (= DATA17) |
| 2 fresh install without a history file | revision 11, no histories, SHA-256 `03912086…56b5` (= DATA17) |
| 3 revision-4 world upgraded | marker 4 → 11, outdated → current; world replaced only on success |
| 4 invalid history file | refused (`be.error.fm24.historyInvalid`); previous world and marker **byte-identical** |
| 5 history file built for another `world.db` | refused the same way; previous world kept |
| 6 corrupt `world.db` | refused (`importFailed`); previous world kept |
| 7 reproducibility | second install byte-identical to the first |

The owner's originals — installed world `7cec6bb4…`, `world.db` `36b6908c…` — hashed before and after: unchanged. The world screen already asks before starting from an outdated world and says that a career keeps the world it starts from (DATA17). The history file stays optional.

## 10. H — representative and long careers

Delegated five-season careers through `career10` (real save to SQLite, discard, reload every season), corrected world, final code and the baseline commit built in a separate worktree, same seeds:

| career | build | seasons | reloads identical | cash reconciles | registration overruns at season 5 | economic verdict |
|---|---|---|---|---|---|---|
| Real Madrid, everything scope, seed 1 | baseline `527df302` | 5 | 5 / 5 | 15 / 15 | 0 | PASS, 8 breaches |
| | final | 5 | 5 / 5 | 15 / 15 | 0 | PASS, 18 breaches |
| Elche, seed 2 | baseline | 5 | 5 / 5 | 15 / 15 | 0 | PASS, 8 breaches |
| | final | 5 | 5 / 5 | 15 / 15 | 0 | PASS, 14 breaches |

At season 5 the Real Madrid world holds 7,633 registered seniors, 99 held loan-return places, 22 competitions with every league complete, no duplicate fixture or pairing, no table mismatch, 85 archived editions. A "breach" is an AI club's wage rise past its budget or in debt (`EconomicHealth`), a rule this mission did not touch; the careers diverge from the first change to the user's squad, one seed each, so the count difference is not attributable and is listed P2 for a wider look.
Representative-club evidence is in §2.3 (six clubs, matched), §6.1–6.4 (five clubs × three seeds × every policy) and the European calendar of §2.1. Not run: a ten-season study and the generated-world scope.

## 11. Automated acceptance

All on macOS at `4e32c808ab2ee5232f7542d481fbc2aba080277d`, with `APFM_WORLD_JSON` the corrected world and `APFM_WORLD_DB` a scratch copy of `world.db` with its history file beside it, so the FM24 suites ran on real data (none printed a skip).

| Gate | Result |
|---|---|
| `cargo fmt --all -- --check` | clean |
| `cargo clippy --locked --workspace --all-targets -- -D warnings`, default and `--features mcp` | exit 0, both (first run failed on three study probes: fixed in `af6a54a3`) |
| `cargo test --locked --workspace --no-fail-fast` | **6,143 passed, 0 failed**, 170 ignored |
| the same with `--features mcp` | **6,231 passed, 0 failed**, 170 ignored |
| `cargo test -p fm24-adapter -- --ignored` (source-backed) | **16 passed, 0 failed** |
| `npm test` | **3,701 passed, 0 failed**, 10 skipped (the real-replay cases, run separately next) |
| `APFM_REAL_REPLAY=<regenerated replay> vitest run src/components/match` | **447 passed, 0 skipped** — replay regenerated by the ignored exporter test with the current engine; byte-identical to FINAL15's (SHA-256 `485e0650…`) |
| `npm run build`, `format:check`, `knip`, `vitest run src/i18n` | exit 0 each; 37 i18n tests (12 locales) |
| `npm run lint` | failed on the legend's explicit `role="list"` → reasoned suppression (`5cd7bfb8`), then clean (5 pre-existing infos); the built frontend is byte-identical with and without it |

`GlobalMarketTab` focus flake (DATA17): six isolated runs and the full suite, all green; not reproduced, so nothing changed. A `PressConference` alert test failed once in a run under full CPU load and passed alone three times and in every full run: a load flake, recorded P3.
Not run: the Linux MCP end-to-end suite (needs an X server), the visual acceptance matrices (`page-layout-check`, tab audit: one chart legend changed; screenshots not taken), the native application.

### Reviews

| Reviewer | Findings → outcome |
|---|---|
| `ofm-architecture-reviewer` (at `53f8867c`) | no crate-boundary, layering or save-compatibility violation; numeric limits clean for new code. Acted on: `apply_match_report_in` grown (pre-existing over-length) → the user-club predicate extracted; very-firm comment's break-even corrected (103.4 %); morale-threshold crossings measured on both engines (§7.1). Left: two parallel position tables over two enums (no common owner), lineup slot vs five-zone seat for formations without a named slot (P3) |
| `ofm-test-reviewer` (at `53f8867c`, mutations in disposable worktrees) | **blocking:** no test proved marks on a real runner match (four runner mutations survived); dismissal presence not proved (tolerance too wide); per-event weights, two corrections and the fouls/cards wiring through `project` not pinned. **Also:** away-side user storage, loanee warnings and acknowledgement untested, refusal not distinguishable from omission, very-firm pins vacuous for "it sells", marks-only reload route. **All fixed in `4e32c808`**; each new test seen failing under its mutation (runner groups cleared: 3 red; red card not ending presence: 1 red; warning site back to `team_id` and very firm back to 130: 3 red; marks guard removed: 1 red). Confirmed good: the five loanee regression tests (5 red with the fix removed), stand-back tests, stance unit test, frontend possession and card tests |
| `ofm-dedup-reviewer` | the M12 mark restated the five-zone scale and counted fouls, cards, shots on target and interceptions a second time → shared constants and one source (`53f8867c`); natural instead of deployed position → lineup slot (`53f8867c`); `is_rated` predicate reused; `hand_back` helper; a Tauri test module that no longer compiled → fixed. Left: `squad_safety.rs:72` and `random_events/mod.rs:126` still ask `team_id` for questions near contracts (not renewal decisions; P3), `ActiveLoan` has no test builder (pre-existing, epic #589) |
| `i18n-auditor` | no blocker; `match.possessionUnavailable` genuinely translated in 12 locales with correct gender agreement; `playerProfile.noCareer` now unused (P3) |
| `ui-accessibility-reviewer` | legend list unnamed, swatch shapes not matching the chart, optional unavailable label → fixed (`fd5030ae`: list labelled by the heading, both swatches filled with a border, slices separated, label required). Left: club-colour contrast and long names need a visual check; the donut label is below 12 px (pre-existing) |

The fixes after each review were re-reviewed only by their own new tests (the reviewers were not re-run).

## 12. Open items

**P0:** none known.

**P1**
* The native window was not operated: **Native macOS GUI acceptance: NOT VERIFIED — owner playtest required.**
* The owner's existing revision-4 career cannot gain Europe or current ratings (DATA17); a new career is needed.

**P2**
* Competitive balance against the pre-registered ranges: draws 18–21 % (target 20–29), 9–13 % of matches decided by four or more goals (≤ 8), LaLiga's strongest club champion in 80 % of seasons with about 100 points. A retune of the five-zone goal rate is the lever; it was not attempted because it moves every accepted economy and market study.
* M12 ignores `config.home_advantage` (dependency `apfm-match-lab` `28f34b10`): no home edge in 2D matches; also fewer goals and more draws than the five-zone engine. Fix belongs in the engine repository with its own calibration.
* F2 (invented team/manager histories, rivalries, manager awards shown for real clubs) and F3 (registry and retiree histories) not done; the invented past reaches simulated state, so it needs a per-record marker, not deletion (§8).
* Selling: flexible and balanced are not separable in market runs; firm and very firm sell at a higher price but not less often.
* Free-agent recruitment not exercised in any real or staged career.
* AI wage-rise breaches in five-season careers: 8 → 18 and 8 → 14 on single diverging seeds, verdict PASS on both builds; worth a multi-seed look.
* Delegation for Manchester City: −7 points over three seeds (not significant).
* Per player, defenders move the five-zone result least (+20 on four defenders: +0.61 points a match; on two forwards: +1.07).

**P3**
* Five-zone reports: in 23 of 400 sides the team shot count differs from the shot events.
* 29 % of injury replacements come from another position group when the bench has none of the same left.
* `playerProfile.noCareer` is no longer used (12 locale strings).
* Ten-season and generated-world long careers not run.
* Keepers' M12 marks cross the morale thresholds more often than under the five-zone engine (§7.1).

## 13. Build

Built from `4e32c808` (the final functional commit; later commits are this document) on a tree whose only other file was this untracked report:

```bash
CARGO_TARGET_DIR=~/apfm-scratch/realism18/build-target \
RUSTFLAGS="--remap-path-prefix=$HOME=/build --remap-path-prefix=$HOME/.cargo=/cargo" \
npm run tauri build -- --bundles app
codesign --force --deep -s - "<stage>/AP Football Manager.app" && codesign --verify --deep --strict "<stage>/AP Football Manager.app"
hdiutil create -volname "AP Football Manager" -srcfolder <stage: the .app and an /Applications link> -format UDZO "AP Football Manager_0.3.0_aarch64_realism18.dmg"
hdiutil verify "AP Football Manager_0.3.0_aarch64_realism18.dmg"
```

| | |
|---|---|
| App | `~/apfm-scratch/realism18/release/stage/AP Football Manager.app` (33.6 MB), arm64 only; executable SHA-256 `1733a7622ae81d88535fa6b9863b1af9a580ee8befd009fde746283829facd8d`; per-file list `release/app_files.sha256` |
| DMG | `~/apfm-scratch/realism18/release/AP Football Manager_0.3.0_aarch64_realism18.dmg`, 17,803,096 bytes, UDZO, `hdiutil verify`: **checksum VALID**, SHA-256 `0f8bc1c95660778793d092fbbbb50e61bc917e3205d03503b245aca3e35f7754` |
| Signature | ad hoc: `codesign --verify --deep --strict` valid; `Identifier=com.apfootballmanager.app`, `Signature=adhoc`, sealed resources version 2. Not notarised, not published |
| Contents | `Info.plist`, the executable, `icon.icns`, `data/default_names.json`, `data/default_nations.json`. No `.fm`, `world.db`, history file, save, world JSON or credential; **0** strings containing the build machine's home path (599 remapped to `/build`, `/cargo`); no imported player names or club ids (one generic first name from the bundled name list) |
| Isolated launch | `scripts/gui-validation/run-isolated.sh --binary <bundle executable> --smoke 25 --world-db <scratch copy of world.db>`: wrote only inside its sandbox, no protected folder changed, `world.db` byte-identical |
| Revision 11 | the install code (`fm24-adapter`) is unchanged since the baseline; the §9 scenarios ran it and recorded revision 11, current, 7,347 recorded careers |

**Native macOS GUI acceptance: NOT VERIFIED — owner playtest required.** The window was not operated; a successful sandboxed launch is not acceptance.

## 14. Owner procedure

Nothing below deletes an old career. Quit the app before each file step.

1. **Back up:** `cp -R "$HOME/Library/Application Support/com.apfootballmanager.app" "$HOME/apfm-backup-$(date +%Y%m%d)"`
2. **Install the new app:** open the DMG (§13), drag *AP Football Manager* to Applications, replace the old copy. First launch: right-click → Open (ad-hoc signature, not notarised).
3. **Optional — recorded player careers:** from a checkout of this repository,
   `~/apfootballmanager/importer/.venv/bin/python -I -B scripts/fm-history/extract_career_history.py --save "$HOME/apfootballmanager/data/raw/2026-27 SEASON FREE SAVE GAME.fm" --world-db "$HOME/apfootballmanager/data/world.db" --out "$HOME/apfootballmanager/data/player_history.db" --fmsave "$HOME/apfootballmanager/importer/vendor/fmsave/src"`.
   Skip it and the world installs without histories; nothing else changes.
4. **Update the world:** New game → world step → **Update the world** (choose `world.db` if asked).
5. **Check:** the card says the world is current (revision 11) and, with step 3, *Players with a recorded career: 7347*. If it says *older version*, do step 4 again.
6. **New career:** Real Madrid.
7. **Delegation:** Staff → assistant → **Total** (full delegation).
8. **Policies:** selling *Balanced*, buying *Balanced*, preferred squad size **25**, replacements first (default).
9. **Summer window:** continue day by day or to the next event until 1 September; read the assistant's history (Transfers / delegation log).
10. **Registration and youth:** Squad → registration: at most 30 registered; promote an academy player only if a place is free.
11. **First Champions League match:** 8 September (Feyenoord at home in the reference seed; your draw may differ).
12. **Play or watch it in 2D** (Watch simulation).
13. **Post-match:** Player ratings tab shows marks (no dashes) and a man of the match; Match report shows possession with each club named.
14. **Save, quit, reopen, load:** the same match's ratings and possession are still there.
15. **Continue** the career.

**Rollback:** quit; `mv "$HOME/Library/Application Support/com.apfootballmanager.app" "$HOME/apfm-realism18-appdata"`; copy the backup of step 1 back to that path; reinstall the previous app if you kept it. Old saves opened by the new build carry an extra optional field in stored match reports, which older builds ignore; DATA17's schema v075 is unchanged by this mission.

## 15. Commits

| commit | what |
|---|---|
| `3125db76` | M12 marks; stored marks and possession after a reload; "Not recorded"; named donut legend |
| `c4e02155` | loaned-out contracts renewed, warned about and approved by their owner |
| `5ea3b59a`, `d9f9db57`, `af6a54a3` | study harnesses and probes |
| `7d006aa1` | empty career-history card left out |
| `7ab14d6c` | choosing a preset ends a stand-back |
| `4e673d19` | very firm / firm recalibration; shared buyer-ceiling constant |
| `bae863ca`, `fd5030ae`, `5cd7bfb8` | formatting; legend accessibility; lint suppression |
| `53f8867c`, `b03643cb` | review fixes (shared mark scale, deployed position, single count source, hand-back helper, predicate, comment, threshold probe) |
| `4e32c808` | tests closing the test review's gaps — **final functional commit** |
| (this document) | `docs: REALISM18 — sporting realism, final gameplay corrections and release candidate`; also removes the source database's ability figures and a source id from DATA17's public report |

Reproduction (scratch `S=~/apfm-scratch/realism18`, `APFM_WORLD_JSON` the corrected world):

```bash
cargo run --release -p season-harness --example data17_europe -- fm-c-1113 1 full $S/a1          # the "8-1"
cargo run --release -p season-harness --example realism18_pair -- fm-c-563 fm-c-1113 6000 five    # its probability
cargo run --release -p season-harness --example realism18_diag -- fm-c-1113 <seed> 2027-05-30 [--delegate [--no-transfers]]
R18_SEED_OFFSET=<n> cargo run --release -p season-harness --example realism18_gap -- <five|m12> <ovr|gk|def|mid|fwd|mixed|cond> <n> 78 0,5,10,15,20
cargo run --release -p season-harness --example realism18_league -- fm-c-465 <seed> out.jsonl 1 && python3 -I $S/c4/analyse.py "eval_2*.jsonl"
cargo run --release -p season-harness --example realism18_tactics -- fm-c-1113 2000
cargo run --release -p season-harness --example realism18_subs -- 300
cargo run --release -p season-harness --example realism18_m12ratings -- 100
cargo run --release -p season-harness --example realism18_consistency -- 200 40
cargo run --release -p season-harness --example realism18_routes -- fm-c-1087 3 70 1 3 broke
cargo run --release -p season-harness --example playtest16 -- run <club> <seed> 120 <dir> --selling <stance> | --buying <stance>
cargo run --release -p season-harness --example career10 -- <label> fm24:<club> 5 <seed> <dir> --delegated [--everything]
$S/g_install.sh                                                                                   # installation scenarios
```
