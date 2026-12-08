# BALANCE19 — competitive calibration of both match engines

> **Historical report.** Moved from `docs/APFM_BALANCE19_COMPETITIVE_CALIBRATION.md` by the repository reorganisation (see `docs/development/path-migration.md`). Commands, file names and results below are as they were when this report was written; they are kept unchanged as evidence.

Baseline `a06770fe` (REALISM18). World: `apfm-fm24-2026.json`, SHA-256 `fb3204e7…` (revision 11, 310 clubs, 16,420 players, 7,347 recorded careers — verified before any
experiment). Evidence and tools: `~/apfm-scratch/balance19/` (`LEDGER.md`, `ACCEPTANCE_CRITERIA.md`, `report/`, `tools/`).

## 0. Verdicts

| # | Subject | Verdict | In one line |
|---|---|---|---|
| 1 | Five-zone competitive balance | **CONDITIONAL GO — baseline kept, not retuned** | three rounds of scale-invariant candidates, none met the frozen bar in LaLiga; the engine's quality response is gradual and the dominance is mostly the world's strength spread (§5, §6) |
| 2 | M12 competitive balance | **CONDITIONAL GO** | monotone in quality, plausible home effect now; fewer goals and more draws than the five-zone engine, accepted (§8) |
| 3 | Home advantage | **GO** | five-zone: +0.37 points a match (football +0.40); M12: none → +0.33 (§7) |
| 4 | Cross-engine consistency | **CONDITIONAL GO** | compatible aggregates, one measured difference in goal rate (§8) |

## 1. Empirical references (Mission A2)

Football-data.co.uk full-season results, **eleven seasons 2014/15–2024/25, the five leagues, 19,837 matches** (downloaded 7 December 2026, kept in scratch, not committed; script `tools/ref_stats.py`,
output `ref/reference_2014_2025.txt`). Points of 34-match leagues are scaled to 38.

| league | goals/match | H / D / A | 0–0 | 1–1 | clean sheet per team | margin ≥ 3 | ≥ 4 | ≥ 5 | champion pts | champion − runner-up | seasons ≥ 100 pts |
|---|---|---|---|---|---|---|---|---|---|---|---|
| Premier League | 2.81 | .446/.234/.320 | 6.4 % | 10.6 % | 27.2 % | 17.6 % | 6.8 % | 2.4 % | 91.0 | 8.5 | 1 of 11 |
| LaLiga | 2.63 | .454/.260/.286 | 7.7 % | 12.4 % | 28.6 % | 14.7 % | 5.6 % | 1.9 % | 89.8 | 6.8 | 0 |
| Ligue 1 | 2.68 | .440/.254/.307 | 7.3 % | 12.4 % | 27.8 % | 15.5 % | 6.0 % | 2.1 % | 89.7 | 13.1 | 0 |
| Bundesliga | 3.03 | .445/.249/.306 | 6.1 % | 11.7 % | 24.4 % | 19.4 % | 8.3 % | 3.0 % | 90.5 | 12.4 | 1 of 11 |
| Serie A | 2.75 | .424/.260/.316 | 6.8 % | 12.3 % | 26.1 % | 15.0 % | 5.5 % | 1.5 % | 89.1 | 8.7 | 0 |
| **pooled** | **2.77** | **.442/.251/.307** | 6.9 % | 11.9 % | 26.9 % | 16.3 % | **6.4 %** | 2.2 % | | | 2 of 55 (3.6 %) |

Not obtainable from this source, hence **provisional and used only as a diagnostic**: strength measures (opening squad quality) and the probability that the strongest squad is champion.
Note what REALISM18 had from memory: "large margins about 5 %" — the real 4+ share is 5.5–8.3 % (pooled 6.4 %). Draws are 23–26 %, home wins 42–45 %.

## 2. Frozen acceptance criteria (before any evaluation seed)

`ACCEPTANCE_CRITERIA.md` (SHA-256 `cb3e225b…` when frozen; three dated addenda were appended later, none after an evaluation seed was read). Per league, pooled over 20 seeds: G1 goals 2.60–3.20; G2 draws 22–28 %; G3 home 40–48 % and away 27–36 %;
G4 margin ≥ 4 at most 7.5 % **and** 25 % below the baseline's value; G5 0–0 4.5–9.5 %; G6 champion points ≤ 96 (38-match equivalent) and at most 10 % of champions above 100; G7 strength–points ρ 0.50–0.90; G8 champion in the top three by strength ≥ 65 %,
the strongest club outside the top four ≤ 12 %, a champion below sixth ≤ 10 %. A set passes if each holds in at least 4 of 5 leagues **and** G2, G4, G6 hold in LaLiga. Controlled cells (two LaLiga clubs, every player rated 78 / 78 + gap, 2,000 matches a venue a cell):
K1 stronger side's points non-decreasing in the gap; K2 gap 20 ≥ 2.30; K3 home − away at gap 0 within 0.20–0.50; K4 gap-0 4+ margins ≤ 7.5 %; K5 the stronger side at gap 10 loses 5–20 %; K6 each group sweep keeps ≥ 70 % of the baseline lift;
K7 tactics keep sign and ≥ 70 % of magnitude. Selection: fewest parameters among the eligible; no eligible candidate means no change; evaluation seeds only for the chosen candidate. Title concentration is a diagnostic, not a gate.

Seeds: development 301–320, 601–620, 701–720; evaluation 401–420 (REALISM18 used 101–120 / 201–220).

## 3. Source audit (Mission A3)

The live shot path (`live_match/zone_resolution.rs`): a ball reaches the box through three ratio contests (midfield, attacking third, possession retention: `att / (att + def)`, each with the home multiplier 1.08), then
`accuracy = 0.29 + (shooter − defence quality) / 200` (clamped 0.15–0.85) and `conversion = 0.36 · line modifier + (shooter − keeper) / 150` (clamped 0.10–0.70); a saved shot is a corner 40 % of the time (the attack keeps the ball).
Every production five-zone path builds its configuration in one place, `live_match_manager::match_config_for` (`MatchConfig::default()`, home advantage 1.0 at a neutral final), so a change to the default reaches the active competition, delegated and instant user matches, the classic live and spectator paths alike
(the old `engine/resolution.rs` instant resolver is not used by any of them). The dormant tier plays no match (`national_team::simulate_scoreline`).

Instrumented decomposition (matched seeds, one parameter at a time, `report/k_round1.txt`): the **conversion base** moves the goal rate and draws (0.36 → 0.30: 3.39 → 2.97 goals, draws 23.6 → 24.6 %) and barely the quality response (gap 10: 2.26 → 2.24 points);
**halving corner recycling** and **contest compression** (pulling each contest's probability toward 0.5) do almost nothing to the quality response and compression takes the home edge with it (0.32 → 0.21); the quality response is carried by the finishing and accuracy slopes —
`/150` (shooter against keeper) and `/200` (shooter against defence): widening them to 250 / 300 lowers gap 10 from 2.26 to 2.04 and the large-margin share at gap 20 from 41 % to 24 %. Chance volume is not the problem: shots per match (12.5 home, 10.7 away at equal strength) and the shots-on-target share are football-like.
The keeper enters only through the `/150` term, so any change to that slope changes his importance by the same factor.

## 4. Baseline (Mission A1/A4), three independent sets

| league | goals | H/D/A | 0–0 | margin ≥ 4 | champion pts (share > 100) | ρ | P(strongest champion) [diag.] |
|---|---|---|---|---|---|---|---|
| LaLiga | 3.31 / 3.30 / 3.35 | .467/.173/.360 (eval) | 3.9 % | **12.7 %** | **100.0 (55 %)** | .85 | .70 |
| Premier League | 2.98 | .436/.209/.354 | 5.4 % | 9.8 % | 92.6 (0 %) | .69 | .30 |
| Ligue 1 | 3.31 | .454/.199/.347 | 3.9 % | 10.5 % | 90.0 (5 %) | .72 | .80 |
| Bundesliga | 3.13 | .447/.207/.346 | 4.2 % | 9.2 % | 91.0 (0 %) | .74 | .75 |
| Serie A | 3.06 | .439/.208/.353 | 4.9 % | 9.0 % | 86.0 (5 %) | .78 | .60 |

(Evaluation seeds 401–420, the unchanged baseline, run once. Development sets 301–320, 601–620, 701–720 agree within sampling noise: LaLiga champion 98.9–100.5 points, 40–55 % of seasons above 100.) Against the references the baseline is
too high-scoring (3.0–3.3 against 2.6–3.0), too few draws (17–21 % against 23–26 %), too many large margins (9–13 % against 5.5–8.3 %) and, in LaLiga, a champion above 100 points in about half of the seasons against 0 of 11. Home wins (43.6–46.7 %) and the strength–points correlation are credible.

Controlled cells, baseline (2,000 matches a venue, `k_dev/base_ovr.log`): equal squads 3.39 goals, draws 23.6 %, home 1.48 / away 1.17 points (+0.32); gap 5 / 10 / 15 / 20: stronger side 1.80 / 2.26 / 2.60 / 2.82 points averaged over venues;
the stronger side at gap 10 loses 14 %; 4+ margins 4.9 % (gap 0) and 41 % (gap 20). Shots 12.5 / 10.7 at gap 0, shots on target 4.2 / 3.6. Group sweeps at gap 20 (points above equal): keeper +0.34, defenders +0.56, midfield +1.03, forwards +0.99, midfield + attack +1.36, all eleven +1.49.

## 5. Candidates and results

**Round 1** (dev 301–320; six candidates). Conversion base alone (0.30 / 0.32): goals and draws move into range but LaLiga's champion stays at 100 and 4+ margins at 10 %; adding the shooter/keeper slope 250 helped (A30CS250: LaLiga 92 points, 8.4 % margins, one criterion short).
Exactly one candidate passed G1–G8 (`conv 0.32, slope 250, accuracy slope 300`: goals 2.7–2.9, draws 21–23 %, margins 5.8–7.3 %, LaLiga champion 92.5 points, 5 % above 100) and **failed K6**: with the slope at 250 the keeper's lift at +20 fell to 64 % of the baseline's. Not eligible; nothing adopted.

**Round 2** (new seeds 601–620; keeper slope kept at 150). `conv .32 / accuracy 300`, `conv .31 / accuracy 350`, `conv .32 / accuracy 250 / shooter-only slope 200`: keepers intact (K6 0.84–0.97), goals 2.5–2.9, but LaLiga's champion 94–97 points with 25–30 % of seasons above 100 and 4+ margins 8.2–8.7 %. None eligible.

**Round 3 (the last, announced beforehand).** A shooter-only slope with a pivot at rating 70 was dropped **before any league result was read**: `(shoot − 70)/250 − (gk − 70)/150` is not scale-invariant (a world rated 55 would score more, one rated 85 less), and the engine's scale-invariance is a recorded property (P5).
Remaining scale-invariant levers: `conv .33 / accuracy 300 / compression .85`, `conv .33 / accuracy 350 / .85`, `conv .34 / accuracy 300 / .75` on seeds 701–720: goals 2.6–2.9 and the margins fall to 6–9 %, but LaLiga again fails G2/G4/G6 (champion 95–96, 15–25 % above 100, 4+ margins 8.4–9.0 %, draws 20–22 %). **None eligible.**

Full tables: `report/round1.txt`, `round2.txt`, `round3.txt` (frozen-criteria analysis of every candidate per league), controlled cells `report/k_round1.txt`, `k_groups.txt`.

## 6. Decision: the five-zone engine is not retuned

* The selection rule was frozen first and says no eligible candidate means no change. Three rounds of candidates, a controlled-cell screen before each league run, 20 seasons a league per candidate — and no repeated tuning against one sample: each round used new seeds and was announced before it was read.
* What the candidates show is the trade, not a free fix. **Goal rate, draws and margins respond to the conversion base and the accuracy slope** and reach the references in four of five leagues (round 3: G1 5/5, G5 5/5, G7 5/5), **but LaLiga's dominance does not**: its strongest clubs are 90.1 / 87.5 / 85.9 against a league mean of 79 (DATA17's accepted conversion), and the response that would
  cap them is the keeper-shooter slope, which cannot be flattened without flattening the keeper (K6) or breaking scale-invariance. The cause is the world's strength spread more than the engine's response: against a stronger spread the baseline's response is gradual (a stronger side at gap 10 still loses 14 % of its matches).
* A retune also moves every accepted economy and market study (REALISM18 §4.4) and would need the ten-season regression of Mission D for each adopted constant; with no candidate meeting the bar that cost is not paid.
* **Recorded for a future decision** (not shipped): `goal_conversion_base 0.33`, shot-accuracy span 300 (was 200) and the three ratio contests pulled 15 % toward 0.5 brings goals to 2.6–2.9, draws to 20–23 % and 4+ margins to 6–9 %, with LaLiga's champion at 95–96 points; it costs 14 % of the points a stronger side wins at a ten-point gap (2.26 → 2.12) and leaves the keeper at 0.86 of his baseline effect (`report/k_round3` screen).
* Evaluation seeds 401–420 were run **once, on the unchanged baseline only** (§4): no candidate was selected, so none was evaluated. The pre-registered evaluation set therefore stays clean for the next round of work.

## 7. Home advantage (Mission B)

**Five-zone** `home_advantage 1.08` multiplies every contest: equal squads, 2,000 matches a venue: home 1.48 / away 1.17 points, home win 41.5 / draw 23.8 / away 34.7 % (+0.32 points a match; the football references: +0.40, 44 / 25 / 31 %). Not changed.

**M12.** `config.home_advantage` is documented in the engine repository as `0.0 = neutral venue, 1.0 = strong home advantage` (not a multiplier); AP sent 0.5 and `apfm-match-lab` (pinned `28f34b10`, local checkout verified identical) validated the field and **never read it**.
The correction, in the engine repository (`06d59fb1`, branch `b19/home-advantage`, published and resolvable on the remote): `FootballConfig::full_match_b19` = F5.3 plus `m12.home_duel_shift`: the probability that a defender dispossesses a carrier moves by `shift × home_advantage` in the home side's favour (up for a home challenger, down for an away one), bounded 0.02–0.80 — contested possession only; no speed, no goals.
Calibration on identical teams (`examples/b19_home.rs`, 800 matches a spec, home − away points, standard error ≈ 0.07):

| shift | home wins / draws / away wins | home − away points |
|---|---|---|
| neutral venue (0.0) | 37.4 / 27.9 / 34.7 % | +0.08 |
| 0.12 | 38.0 / 30.4 / 31.6 % | +0.19 |
| 0.15 | 38.9 / 27.8 / 33.4 % | +0.17 |
| 0.20 | 38.5 / 30.2 / 31.2 % | +0.22 |
| **0.30 (shipped)** | **42.5 / 28.6 / 28.9 %** | **+0.41** |
| 0.50 | 42.2 / 30.7 / 27.0 % | +0.46 |

**Contracts shown by tests** (engine repository, 8 new tests, 648 tests in all passing): at a neutral venue B19 plays **byte-identically** to F5.3; F5.3 and every earlier football are unchanged; a configuration written before the field loads with the effect off; the duel shift is symmetric and bounded; a home venue reaches the match and replays deterministically.
Quality gap and venue (500 matches a cell, ratings 62 against 72, shift 0.30): the weak home side takes 0.61 points at a neutral venue and 0.64 at home; the strong home side 2.24 at a neutral venue (see `m12/home_round5.log` for the home cell) — a home venue helps both and does not overwhelm a ten-point difference.
**Neutral-site finals:** the adapter now sends `home_advantage 0.0` for a neutral-venue final (the same `knockout_leg` rule the five-zone engine already used) and 0.5 otherwise; test `a_neutral_venue_tells_the_engine_there_is_no_home_ground`, and `the_instant_path_plays_the_b19_football` proves a neutral fixture plays exactly as F5.3.
AP pins `06d59fb1` (`ofm_core/Cargo.toml`, `Cargo.lock`); the build uses the pinned git revision, no local path override.

## 8. Cross-engine comparison (Mission B3)

The same two LaLiga clubs, every player rated 78 / 78 + gap, home and away alternately; five-zone 2,000 matches a venue (baseline engine, `k_dev`), M12 150 a venue at the pinned `06d59fb1` (B19, `m12cells/`, seed offset 900000; standard error of a mean ≈ 0.10 points).
Points of the stronger side, averaged over both venues (home / away in brackets):

| gap | five-zone | M12 (B19) |
|---|---|---|
| 0 (subject, home / away) | 1.32 (1.48 / 1.17) | 1.34 (1.61 / 1.07) |
| 5 | 1.80 | 1.90 |
| 10 | 2.26 | 2.19 |
| 15 | 2.60 | 2.55 |
| 20 | 2.82 | 2.72 |

Both engines are monotone and agree within sampling error at every gap — the owner does not gain or lose a sporting edge by switching engine. (REALISM18 measured M12 at 1.38 home / 1.56 away at gap 0, i.e. a home side *worse* off at home by chance and no venue effect; the home side now gains 0.5 ± 0.15 points in this sample against a calibrated 0.33.)
Other measures:

* **Goals and draws:** M12 plays fewer goals at equal strength (2.63 against 3.39) and more draws (27 % against 24 %); at gap 20 the stronger side scores 3.1–3.8 in M12 and 3.6–4.1 five-zone. Large margins (≥ 4): equal squads 2.3 % (M12) against 4.9 %, gap 20 35 % against 41 %. M12 is nearer the football references in goals (2.6–2.8) than the five-zone engine and nearer in draws; no change is made to either (§6).
* **Shots:** equal squads 13.6 per side per match (M12, 7.3 on target) against 11.6 (3.9 on target): M12 counts more shots per goal, as it always did.
* **Tactics:** the five-zone tactical sensitivities were measured by REALISM18 (`realism18_tactics`); no tactical code changed in this mission, so they were not re-measured. M12 is unchanged apart from the home effect.
* **Rating distributions and morale:** REALISM18 measured both engines (§7.1 there); this mission changed one rating rule (§10 of the release report: a reserve goalkeeper can no longer be credited with saves, which can only lower an inflated mark) and did not re-measure the distributions.
* **Red cards, injuries, fatigue:** not changed and not re-measured here.
* **Dormant tier and national teams:** `national_team::simulate_scoreline` adds 0.25 goals per ten rating points of the best eleven; it plays no match and was left alone. Its long-term league outcomes were not separately compared with the calibrated engine in this mission; the default-scope long career of §9 is the only run that exercises it.


## 9. Long-term consequences (Mission D)

No match calibration was adopted, so the five-zone engine's effect on prizes, morale, development and finances is exactly what REALISM18 and the earlier long-career studies accepted. What changed in the ten-season behaviour is only what the other corrections touch: the delegated assistant now scouts free agents, a selling stance lists a different number of spares, and a 2D match has a home effect (the unwatched careers never play M12).
Long careers on this code (details and the table: [`docs/validation/final-2d-acceptance.md`](final-2d-acceptance.md) §7): revision-11 Real Madrid for ten seasons, generated everything-scope for ten seasons on two seeds, generated default scope for ten, Elche and a Ligue 3 club for five — all PASS the economic-health verdict, all reload identically at every season end, no registration overrun, no collapse (0 clubs in debt after ten generated seasons).
The candidates of §5 were **not** run through the ten-season regression: with none eligible there was nothing to adopt, and the brief's Mission D3 (reject a candidate that destabilises careers) therefore did not arise.
