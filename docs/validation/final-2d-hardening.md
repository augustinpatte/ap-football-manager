# BETA13 — final 2D hardening: economic policy, continental reliability, visual coverage, interface and synchronisation

> **Historical report.** Moved from `docs/APFM_BETA13_FINAL_2D_HARDENING.md` by the repository reorganisation (see `docs/development/path-migration.md`). Commands, file names and results below are as they were when this report was written; they are kept unchanged as evidence.

Written for: the owner and the independent source auditor of BETA13 + RELEASE14.

Baseline `bfe0c978cd640b002b85cafa029b56e4e1ff2c73` on `apfm/main` (BALANCE11 + PLAYTEST12). Source FM database
`~/apfootballmanager/data/world.db` SHA-256 `36b6908caa90f57e6e4bb758cec724f05123eaefe8a5b8dec5efc0dda27439f7`, identical at the start and at the
end of this mission (checked again in RELEASE14 §1). Every career ran from the scratch world JSON
`~/apfm-scratch/alpha6-world/apfm-fm24-2026.json` (read-only) or from a generated world, in `~/apfm-scratch/beta13/`; no personal save and no
installed world was opened. Hardware: Apple M4, 10 cores, 16 GB. Careers ran 4–6 at a time (load average 3–12): timings are comparable
within a table, not benchmarks.

**No 3D work was done, researched, designed or discussed.** The M12 engine and the 2D match architecture are untouched.

## 0. Summary

| Area | What was found | What changed | Status |
|---|---|---|---|
| A1.1 transfer envelope | The only yearly writer was `end_of_season/mod.rs:1058` (15 % of cash, for every club including the manager's), run inside the prize payout and before promotion and relegation | One authoritative module, `transfer_envelope`: `min(15 % of free cash, 20 % of trailing-365-day matchday + sponsorship income)`, set once per club per rollover after the ladder moved | shipped, 20 % |
| A1.2 reserve-responsive wages | Replacing the flat +5 % above one year of reserves by a gradual 0 → +10 % between 0.5 and 2 years changed wage/revenue by +0.02 and system cash by −3 %, with identical player quality | nothing | **discarded** |
| A2 continental lifecycle | `edition_is_finished` answered "may this be replaced?", and a refused edition silently satisfied it | `EditionPhase` (five states), strict `edition_is_completed`, renamed `edition_is_renewable`, `missed_editions` record, a harness rule, a bounded retry | fixed |
| A2 draw recovery | The pot relaxation only ever traded the club nearest a boundary, six times at most: a ranking that clusters an association (a real coefficient order does) was refused. On the real Champions League composition 53 of 150 "tight" and 150 of 150 "clustered" rankings were refused | Every exchange between neighbouring pots is considered, 12 recorded trades at most | fixed for every field with at most five clubs of one association; see §2.4 for the rest |
| A3 layout and wording | Five known defects, one more found (§3) | fixed | fixed |
| A4 visual coverage | The fixture answered 5 of 15 pages | 18 pages × 4 backend states, from real Rust projections; 2 pages with a named gap and 4 screens not mounted | partly closed |
| A5 journeys | Covered by existing tests and the Rust journeys; not re-driven through the window | two guards added | see §5 |
| A6 synchronisation | Every case listed is guarded; no defect found | three tests pin the guards | no defect |

## 1. A1 — the economy

### 1.1 Every path that touches a transfer budget (audit)

| Path | Where | What it does to `transfer_budget` | Changed |
|---|---|---|---|
| World generation | `generator/mod.rs:803` | 15 % of the generated cash | no (no history to plan on) |
| Source-backed opening | `fm24-adapter/src/finance.rs` | the source's own budget when restored, otherwise 15 % of the balance | no |
| Yearly renewal, rollover | `end_of_season::process_end_of_season` | **was** 15 % of cash inside the prize payout, before the ladder moved | **now `transfer_envelope::renew_envelopes`, after `rebase_wage_budgets`** |
| Yearly renewal, a country on its own calendar | `turn/country_renewal.rs` | the same payout function | **same renewal, after the country's movement** |
| Purchase, sale, instalments, sell-on | `transfers/terms.rs::apply_budgets` | buyer −fee −bonus; seller +first instalment −sell-on; beneficiaries +owed | no: this is the "reinvest actual sale proceeds" path |
| Registry purchases | `external_registry.rs:840,1030` | −fee | no |
| Free-agent signing bonus | `contracts/free_agent_talks/workflow.rs:803` | −bonus | no |
| Board support | `finances::request_board_support` | −min(budget, support/2) | no |
| Pending deals | `transfers/terms.rs::fund_block_after`, `pending_fee_commitments` | a bid is judged against budget − pending | no; **the new allowance also nets pending cash (§1.2)** |
| Delegated recruitment, AI buyers | `staff_system/delegation*.rs`, `transfers/buyer_turn.rs`, `strategy.rs` | read `min(budget, cash)` and the pending reservation | no |

Nothing else writes the budget. Nothing in an existing career is altered mid-season and no save is migrated: a loaded career keeps its budgets
until the next rollover, which is when the old rule changed them too.

### 1.2 The policy

`envelope = min( 15 % × (cash − cash promised to agreed deals waiting to register), 20 % × recurring income )`, never negative.

* **Recurring income** = matchday + sponsorship posted to the club in the last 365 days (the journal's own kinds). Transfer fees, loan fees, prizes, board
  support and every one-off are excluded. Prizes were measured (0.39 B of 14.4 B a year, 2.7 %) and left out of the ceiling: they are in the cash, so
  they reach the envelope through the cash allowance without being counted twice.
* **No complete year**: the journal's income is scaled to a year when it covers at least 120 days; with fewer, or with no posts for the club, the
  cash allowance alone applies (the old rule). The first rollover of every career has 360–365 days.
* **Promotion and relegation**: after the ladder has moved, a relegated club is planned on at most 140 % of its new division's median income and a
  promoted one on at least 75 % of it (the constants `division_move` already uses for wage budgets), so neither keeps the old division's income for ever
  and a promotion buys a real opportunity.
* **A wealthy club stays stronger**: the ceiling is proportional to income; envelope per club in the evaluation careers is ordered major > middle > small.
* **Sale proceeds** are untouched; only the yearly allocation is capped. No cash is deducted, no expense invented, no wealth reset, no forced transfer.
* One module (`transfer_envelope.rs`), one constant (`REVENUE_CEILING_PCT`), 12 unit tests (pure policy, journal reading, young-journal scaling, fallback,
  un-renewed clubs untouched, the payout no longer setting the envelope, pending cash netted).

### 1.3 Choice of the ceiling (staged, rule fixed first)

Rule written to `~/apfm-scratch/beta13/POLICY_PREREG.txt` before any evaluation seed was run: reject a candidate that adds a violation, a club-in-debt count
above the baseline's peak, or a reconciliation failure; among the rest prefer the highest ceiling whose permanent transfers in seasons 8–10 are at most 1.5×
those of seasons 3–5; if none, the smallest ratio that passes. Development career only: West Bromwich, seed 12, ten seasons.

| build | permanent transfers, seasons 1–10 | 8–10 / 3–5 | clubs in debt, seasons 1–10 | envelope / revenue, major clubs, seasons 1 · 5 · 10 | system cash, season 10 |
|---|---|---|---|---|---|
| baseline `bfe0c978` (15 % of cash) | 303 264 281 204 252 335 342 372 617 728 | 2.33 | 9 14 **16** 13 12 8 6 5 3 1 | 0.14 · 0.35 · **0.59** | 51.0 B |
| 10 % ceiling | 303 230 183 135 142 142 147 232 375 479 | 2.36 | 9 15 **17** 15 13 12 8 3 3 2 | 0.09 · 0.10 · 0.10 | 50.8 B |
| 15 % ceiling | 303 262 220 160 210 191 206 281 391 544 | 2.06 | 9 14 **19** 15 10 9 8 4 3 2 | 0.13 · 0.14 · 0.14 | 51.2 B |
| **20 % ceiling** | 303 267 223 202 217 189 325 272 451 712 | 2.24 | 9 15 16 14 13 8 7 7 4 4 | 0.14 · 0.19 · 0.20 | 51.0 B |

No candidate met the 1.5× criterion (the late growth of the market is not only the envelope); 10 % and 15 % were rejected by the debt rule (17 and 19
clubs against the baseline's peak of 16); 20 % passed it, so 20 % is the shipped constant. **Said plainly:** the debt rule is a noisy proxy (the runs
diverge, one seed each) and it is what chose 20 over 15; the 15 % build had the best volume ratio. The constant is one line of `transfer_envelope.rs`
if the owner prefers it.

### 1.4 Evaluation (not used to choose; seeds 21 / 23 / 41; baseline = `bfe0c978`, candidate = the 20 % build before A2 and the pending-cash netting)

| career | permanent transfers, season 10 | seasons 8–10 / 3–5 | envelope / revenue, major · middle · small, season 10 | transfer spend / revenue, season 10 | clubs in debt, season 10 | senior ovr p50 / p95 | violations | reloads identical | over-limit clubs | cash identity |
|---|---|---|---|---|---|---|---|---|---|---|
| Manchester City (elite) | 813 → 616 | 2.75 → 2.60 | 0.62 · 0.58 · 0.49 → 0.20 · 0.23 · 0.26 | 0.12 · 0.13 · 0.09 → 0.05 · 0.03 · 0.05 | 2 → 1 | 74 / 84 → 73 / 84 | 0 → 0 | 10/10 | 0 | 10/10 |
| Thionville (constrained) | 721 → 582 | 2.23 → 2.13 | held at the ceiling (≈ 0.2) | | 3 → 6 | 74 / 84 | 0 → 0 | 10/10 | 0 | 10/10 |
| Liverpool City (generated) | 211 → 113 | 0.69 → 0.41 | 0.43 · 0.39 · 0.37 → 0.20 · 0.20 · 0.19 | 0.10 · 0.07 · 0.03 → 0.04 · 0.04 · 0.01 | 0 → 0 | 69 / 77 | 0 → 0 | 10/10 | 0 | 10/10 |

Full season-by-season tables (`scripts/beta13/compare_economy.py`) are retained in `~/apfm-scratch/beta13/` (`base/`, `eval/`).

What the policy does and does not do, from these runs:

* **It does what it was built for:** the envelope is held at about 0.2 of revenue in every class and every season (baseline: 0.14 → 0.62 as cash grew), so
  cash no longer mechanically becomes recruitment capacity. A rich club keeps a larger envelope than a poor one.
* **It does not remove cash and was not asked to:** system cash is identical to the baseline to the decimal (52.2 B in season 10 of the elite career).
  Internal transfers redistribute money; the accumulation remains the documented property of BALANCE11 §3.4.
* **Player quality and development are unchanged** (senior ovr p50 / p95 within one point in every season), **free-agent recruitment is unchanged**
  (1 280–1 530 signings a season in both builds), registration commitments, population flows and the cash journal reconcile in every season.
* **Paid-transfer volume falls**: −24 % (elite) and −19 % (constrained) in season 10, **−46 % in the generated world**, where the baseline's own
  envelope had grown to 0.43 of revenue. That is a consequence, not a target; the volume that remains (113 paid transfers a season among 440 clubs)
  is carried by 4 300 free-agent signings and loans. The market volume still rises in the last three seasons of the FM24 careers (the growth is not only
  the envelope).
* **Clubs in debt**: the peak is 1–3 clubs higher than the baseline in the middle seasons and ends within 1–3 clubs of it; one seed each, not an interval.
* **The wage variant (A1.2)**, evaluated separately on the development career (+ the 20 % envelope): wage/revenue +0.02 (0.59 → 0.61 major), system cash
  −3 % (51.0 → 49.5 B), debt, volume and quality indistinguishable. No demonstrated benefit: **discarded**, no code of it exists in the repository.

## 2. A2 — continental competitions

### 2.1 Lifecycle semantics

| State | Model | `edition_phase` |
|---|---|---|
| Not yet drawn | `Created`, no fixtures, no `draw_error` | `NotDrawn` |
| Draw temporarily refused | `Created`, no fixtures, `draw_error` set, `draw_attempts` counted | `DrawRefused` |
| Scheduled | `LeaguePhaseScheduled` | `Scheduled` |
| In progress | any later stage short of the final | `InProgress` |
| Completed with a champion | `Completed` and `champion_id` | `Completed` |
| Genuinely cancelled or unsupported | **no such state exists in the model**; an edition is replaced, and the miss is recorded (below) | — |

Consumers audited: `edition_is_finished` (renamed `edition_is_renewable` in the four places that ask "may this be replaced?"; the archive step now asks the strict
`edition_is_completed`), `edition_was_played` (unchanged: "has fixtures"), `any_edition_in_progress` (unchanged: it excludes `Created`, `LeaguePhaseScheduled`
and `Completed`), `draw_pending_editions` (initial world only), `retry_unmade_league_phases` (daily retry), continental renewal, the rollover
(`is_regenerated_at_rollover`) and the prize and archive steps (they require fixtures). The completion predicate was **not** made strict: that would have left
a refused edition un-renewable for ever (a permanent loss instead of a one-season loss). The distinction the brief asks to preserve is kept by `edition_has_missed_its_opener`:
before its authored opener a refused edition awaits a retried draw; after it, it has missed it.

What is new: replacing an edition that was never played with a later season records `MissedEdition { season, reason, draw_attempts }` in `LeaguePhaseState`
(`#[serde(default)]`, absent in old saves, carried through every later renewal), logs an error, and fails the harness rule
`continental-editions-are-played` (also on an edition with no fixtures past its opener). The daily retry stops after `MAX_DRAW_ATTEMPTS` = 30.

### 2.2 Draw recovery

`pots::relax` now considers every exchange of two clubs of different associations between neighbouring pots, picks the one that leaves the fewest pot-block violations
(smallest displacement in rank breaking ties), and may make 12 recorded trades (was six, nearest-to-boundary clubs only). `crowded_trade` and its four recorded
escalations after an exhausted search are unchanged. Every trade is recorded in `pot_adjustments`; no association or opponent restriction is relaxed, no club is
replaced, no fixture is made up.

### 2.3 Stress results (draw level, no season played; `league_phase/draw_stress_tests.rs`, red on the old relaxation)

| Field | Before (old relaxation) | After |
|---|---|---|
| Real 2026/27 Champions League composition (5·5·4·4·3·2·2·2·2·1×7), independent ranking, 150 | 0 refused | 0 refused |
| same, loosely clustered ranking, 150 | 0 refused | 0 refused |
| same, tightly clustered ranking, 150 | **53 refused** | 0 refused |
| same, fully clustered ranking, 150 | **150 refused** | 0 refused |
| 240 generated fields (60 random compositions with no association above five clubs, each under four ranking styles, from independent to fully clustered) | fails | all drawn, verified, every club kept once, trades between neighbouring pots only, each in under a second |
| 100 clustered real-composition rankings (CL) | fails | all drawn |
| one association with thirteen of 36 clubs | refused | refused in milliseconds with a typed `Infeasible` error |
| the recorded historical refused 2027 field (`REFUSED_2027_FIELD`) | refused | drawn with one recorded trade (existing test) |

Independent derivation: every drawn field is re-verified by `draw::verify`, which re-reads the rules (no same-association pair, at most two opponents from any
association, two per pot, eight in all) and not the search; the stress test also checks that the pots are a permutation of the qualified field.

### 2.4 What remains

Measured on the new code over compositions with an association of six to eight clubs (never seen in a UEFA edition): 29–40 of 40 draw when the ranking is
independent; with clustered rankings most are refused as `Infeasible` in milliseconds (the pots cannot be repaired within twelve neighbouring trades) and a few are
`SearchExhausted` after about 3.5 s under load. These are reported, recorded and bounded (30 daily retries, then a recorded miss), never skipped silently. If the
owner wants them drawn too, the next step is a multi-pot repair (non-adjacent trades) and a fixture-level exact search; it was not built because no realistic
field needs it.

Not covered: a draw-level test does not replace a season; the final careers (RELEASE14 §2) play every continental edition of ten seasons in three careers.

## 3. A3 — interface corrections

| # | Defect | Fix | Evidence |
|---|---|---|---|
| 1 | Finances overflowed in French at 1024 px (contract-risk row) | the row wraps | `tab-audit` finances 12/12 (was 10/12) |
| 2 | Header controls overflowed in German at extra-large scale | the header and its action group wrap; nothing hidden | `page-layout-check` 16/16 (was 12/16) |
| 3 | Two empty `role="alert"` regions on the Global Market | the assertive live region stays, the alert role is on the error itself | test `exposes_no_alert_while_nothing_has_failed…` |
| 4 | A failed read on scouting, youth, transfers and the schedule said "cannot confirm whether it went through" | `resolveTranslatedReadErrorMessage`: "This information could not be loaded. Nothing was changed… Reference", in 12 locales; applied to the schedule, the scouting dossier, the academy review and the players page | `errorMessage.test.ts` (14 new, every locale), `ScheduleTab.test.tsx` |
| 5 | Scroll position lost after a profile | `useWorkspaceScroll`: the tab's position is remembered while a profile is open and restored; the profile opens at its top; another tab starts at its top | `useWorkspaceScroll.test.tsx` |
| 6 | (found) the Global Market, Transfers and Players tables' sr-only header hints escaped their scrollers (1 px sideways scroll at 960 px, French and German) | the scroller is the containing block | `tab-audit`, `page-layout-check` |
| 7 | (found) the five Settings switches and the back button had no accessible name | labelled `role="switch"` with state and focus ring; the back button is named | `Settings.components.test.tsx` |

Locales: `npm exec --no -- vitest run src/i18n` passes (12 locales); EN, FR and DE were rendered in the audit; the four UI scales were exercised by `page-layout-check` (normal, extra-large) and the harness (`?scale=`).

## 4. A4 — visual testing infrastructure

`page_fixture` now exports, from the same `ofm_core` function each command calls, the answers of inbox, news, competitions, league schedule, the manager's own schedule, staff, players,
training outlook and focus attributes, scouting dossier, academy review, transfer deadline summary, custom tactics, set pieces, ratings and history of the squad. Each is checked against the
frontend type with `satisfies`. **Regenerating the fixture exposed that the committed one was stale** (the backend sends `injured_days`, `draw_salt`, `value_basis`, `transfer_*`, `value_scale`,
`scouting_dossier` and delegation bookkeeping that the frontend types did not declare); the types now declare them (`store/types.ts`).

`?state=` imitates five backends (`populated`, `empty`, `loading`, `failed`, `actionFailed`; `harnessState.ts`, 5 tests). `scripts/balance11/tab-audit.mjs` takes `--states --sizes --themes --langs` and reports: sideways scroll,
elements past the edge, unanswered commands, console errors, alerts on a healthy page, blank content areas, untranslated text, unnamed buttons, images without alt, and (failed state) that the failure is stated.

Pages: home, inbox, squad, tactics, training, staff, scouting, youth, finances, transfers, globalMarket, schedule, tournaments, news, manager, **playerProfile, settings, mainMenu (career loading)**.

| Matrix | Cases | Result |
|---|---|---|
| populated × 960×640 and 1440×900 × light and dark × EN and FR | 144 | **144 of 144 clean** (first run 134: eight were the staff known gap's console noise, two a real 1 px overflow, fixed) |
| empty, loading, failed × 960×640 × light and dark × EN and FR | 216 | **188 clean**; the 28 findings are all `[failed]`: seven pages show the last known data without saying the refresh failed (below) |

Screenshots of every case: `~/apfm-scratch/beta13/matrix/` (not committed).

**Known gaps, named in the audit (never passed):**

* `staff` — `get_staff_overview` and `search_staff_candidates` live in the Tauri command crate, which an `ofm_core` example cannot call: the staff roster and the budget are rendered, the overview is not.
* `playerProfile` — `get_player_stats_overview` (same reason): the advanced-statistics card is not rendered.
* **Not mounted at all**: career creation (team selection), match preparation, the live 2D match and the post-match report. Each reads state the dashboard fixture does not hold (a live session). They remain covered by the 45 component files and 427 tests in
  `components/match`, `TeamSelection*` tests and the Rust journeys (`application/playable_journey.rs`). **They are not visually validated.**
* The main-menu save list is typed by hand (the save list is built by the command crate), with club and manager names as long as real ones.

Findings of the matrix (P2, not fixed): when a read fails, **Squad, Tactics, Training, Competitions, News, Manager and Staff** keep showing the last known data without saying the refresh failed (Squad even shows "0 starter" beside 19 players); Home and Inbox, the player profile, Settings and the main menu degrade silently by design (their warnings, verdicts and secondary cards are simply absent). Nothing blank and nothing wrong is shown; the player is just not told. Median time from navigation to first content in the mocked browser on the dev server: 71–121 ms on all 18 pages (`~/apfm-scratch/beta13/matrix2-populated.log`).

## 5. A5 — journeys (what was and was not driven)

Driven through the extended harness: scouting, transfers, schedule, competitions, youth, training, staff (partial) and settings render with realistic state in every audited combination. **Not driven end to end in a
browser:** the scouting → shortlist → negotiation journey, a purchase / sale / loan / renewal, and the live 2D match with pause, tactical change, substitution, injury and dismissal — those need clicks through a backend that answers
writes consistently, which the harness imitates only as "fails". The backend halves are the 14 `playable_journey` tests and the existing 427 match-component tests (which include the vacated-slot rule, ten men after a dismissal, an injury
replacement, the queue, the allowance and the disabled-with-a-reason note). A double-click test for the formation change was written and removed: the test review showed the button is disabled by the draft reset before the in-flight guard is reached, so it pinned nothing; that guard is covered by `liveDirector.test.ts` only. No hidden attribute was revealed to make any screen easier.

## 6. A6 — synchronisation

| Case | Status |
|---|---|
| scouting / transfer-search / players answers from a previous career | the hook drops an answer whose effect was cleaned up; `usePlayersPage`: a late failure of an older query changes nothing (1 new test, which does fail when the guard is removed; an unmount test written for the "screen is gone" case was removed after the test review showed it could not fail) |
| save/load while another command is pending | one operation at a time (`careerSession.test.ts`, existing) |
| refused commands racing accepted ones | inside the backend every update goes through `update_game` (unchanged) |
| repeated match orders / out-of-order tactical updates | orders are accepted only while no call is in flight (`liveDirector.canOrder`), quoted against the engine's revision; double-click: the button disables itself after the first click (not separately tested) |
| double-clicked negotiations | backend journey tests (`a_duplicate_click_after_the_deadline_moves_nothing_twice`) |
| rapid navigation during requests | `cancelled` flags in every read effect; the profile scroll hook is keyed by tab |

No confirmed synchronisation defect; no second versioning system was added.

## 7. Verdicts of BETA13

| Area | Verdict | Why |
|---|---|---|
| Economic policy | **GO** | one authoritative implementation, the envelope bounded at ~0.2 of revenue in every class, reconciled, unchanged quality; the volume consequences (−19 to −46 %) are bounded and described |
| Long-term market equilibrium | **CONDITIONAL GO** | the envelope-to-cash link is cut; the market volume still rises late in the FM24 careers, so the envelope was not the whole cause; cash accumulates as before by design |
| Continental competition integrity | **GO** | no edition can be skipped silently; every realistic field is drawn; fields beyond the model (six or more clubs of one association) are refused loudly and boundedly |
| Frontend reliability | **GO** | |
| Visual coverage | **CONDITIONAL GO** | 18 pages × 4 states rendered (360 cases); staff overview, advanced stats, career creation, match preparation, live match and post-match report are not |

## 8. One finding outside the brief's list, with its evidence

The active-league control the brief asks RELEASE14 to include (`--everything`, generated world, every competition simulated in full: the "simulated regions" choice of the new-game screen) shows an economic collapse that **pre-dates this mission**:
baseline `bfe0c978` and the final build agree (clubs in debt per season, baseline: 0 0 3 35 122 189 223 241 265 294; final: 0 0 2 37 121 184 221 247 277 297 of 440; the median club pays 3.2 times its wage budget by season 10 (baseline 2.7 in season 9); the
world's wage bill goes 3.0 B → 10.3 B on a flat revenue of 6.4 B; system cash 4.4 B → −6.7 B; paid transfers fall to 7–13 a season because indebted clubs have no envelope). In the default scope (20 clubs simulated in full, the rest dormant) the same generated world holds wage/budget at 1.00 and ends with no club in debt.
The harness has no solvency invariant, so it reports `violations=0`. The envelope policy neither causes nor cures it. **Not fixed** (a wage-policy defect of the full-simulation tier, not a layout or a lifecycle one; the root cause was not isolated). It is listed as a P1 for that configuration in RELEASE14 §8.
