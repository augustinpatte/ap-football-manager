# CAREER10 — long-career acceptance

> **Historical report.** Moved from `docs/APFM_CAREER10_LONG_CAREER_ACCEPTANCE.md` by the repository reorganisation (see `docs/development/path-migration.md`). Commands, file names and results below are as they were when this report was written; they are kept unchanged as evidence.

Written for: the owner and the independent source auditor of GAMEPLAY9 + CAREER10.

Branch `apfm/main`, baseline `7888b4c6`. Source FM database SHA-256 `36b6908c…439f7` unchanged. No personal save was opened; every career ran
from the scratch world JSON or a generated world, in scratch folders (`~/apfm-scratch/gameplay9/career10/`).

## 0. Scope and what this is not

* Nine careers through the real daily turn and the real rollover (`season_harness::driver::{play_day, roll_season_over}`), all harness invariants
  and the lifecycle rules after every day and rollover (`Invariants`, `Lifecycle`): **invariants clean and lifecycle clean on all nine**. The
  probe (`season-harness/examples/career10.rs`, `scripts/gameplay9/run_career10.sh`, `summarise_career10.py`) reads public state only.
* **Simulation scope.** The FM24 careers run in the game's default scope (the manager's competitions fully simulated, the rest of the world in
  the dormant tier), as a player gets it; the generated careers are the shipped 440-club world. No career used "every league active".
* **Persistence.** Every season ends with a save to a real SQLite file, a complete discard of the game state and a load of that file; the
  careers marked "reload at season 5" also did it mid-season. The comparison is on content (a canonical, order-insensitive fingerprint without the
  never-saved squad-floor top-up log, as the lifecycle suite does); a separate three-season Lens run with the final binary
  (`src-reload-check-lens`) shows `identical=true` at every stage including mid-season.
* **Not covered:** the manager-facing scenarios were run through the application commands (section 5), not a window. No native GUI was operated.
* **Load caveat for timings.** Five to nine careers ran at once on a ten-core machine (load average 6–15): the latencies below are upper-ish
  and comparable within a run, not benchmarks.
* The harness's own manager decides nothing (autonomous) or hands every duty to the assistant (`DelegationMode::Full`, marked delegated).

## 1. The matrix

| career | club (world) | mode | seasons | seed |
|---|---|---|---|---|
| elite | Manchester City, rep 900, 226.7 M (FM24) | delegated | 10 | 11 |
| mid-table | West Bromwich Albion, rep 647, 6.7 M (FM24, Championship) | autonomous | 10 | 12 |
| constrained | Thionville Lusitanos, rep 100, 0.2 M (FM24, Ligue 3) | autonomous | 10 | 13 |
| five-season | Arsenal / RC Lens / Almería (FM24) | autonomous / delegated / autonomous | 5 | 21 / 22 / 23 |
| generated | Liverpool City and two more (440-club world) | autonomous / delegated / autonomous | 10 | 31 / 32 / 33 |

## 2. Economic stability (B3)

* **Reconciliation:** every club's cash equals its journal at the end of every season of every career (`reconciles=true`, 75 season-reads).
* **Insolvency:** none accumulates. Clubs in debt fall from 16–20 in season 2 (the FM24 opening) to 2–4 by season 10; the generated worlds have
  **0** clubs in debt in every season. The wage bill stays at its budget: 95th-percentile wage/budget ratio 1.01–1.05 throughout; clubs over 110% of
  budget 0–7 of 310.
* **Accumulation (open, P2):** the median club's cash multiplies about 4.5× over ten seasons (WBA 12 → 54 M; Liverpool City world 7 → 29 M), the
  95th percentile 4× (169 → 633 M; 23 → 88 M) and the richest club 1 588 M by season 10 in the FM24 world (Manchester City delegated career: 812 →
  1 588 M). Wages do not outrun budgets (ratio flat), so this is income growing faster than spending: no insolvency, a long-run inflation of
  clubs' cash. Not changed ("do not make arbitrary global adjustments"): the policy is the owner's; the data is in the tables.
* **Prices:** fee-to-value median 0.73–0.87 in every season of every career (outliers: maximum 1.08–1.47 for a single deal), contract years
  left median 1.0–2.2 years, renewals every season (e.g. 1 660 in one season of the elite career). No salary collapse.

## 3. Football ecosystem (B4)

* **Registration:** opening unregistered professionals 1 485–1 488 (FM24 worlds) fall to **0** by season 7–8 in every career; the generated worlds
  have none. No club ever has more than 30 registered seniors (`over_limit_clubs=0` in all 75 season-reads).
* **Population:** seniors 7 300–7 760 in the FM24 careers after the opening (8 400+ in season 1 before squads settle), youth 1 040–1 230; the
  retired list grows by archive. The free-agent pool **halves** (FM24: 6 700 at season 4 → 2 600–2 800 at season 10; generated 3 250 → 4 300 and
  stable): see 3.1.
* **Ability and age:** senior ratings p50 72 → 74–75 and p95 83 → 84–85, max 96–98 (FM24); the generated world 66 → 69 median, max 87 flat. Median age 26 →
  27–28 in the FM24 careers (23 → stable in generated). No collapse of the elite tail, no inflation of the median.
* **Positions:** the minimum registered seniors of any in-scope AI club by group is 2/4/4/2 or better in every season after the first. In season 1
  of the FM24 careers (`C10_VIOLATION … no senior in a position group`) **out-of-scope clubs** open with one or two seniors (a diagnostic run lists
  eight: `fm-c-299 [0,0,2,0]`, `fm-c-1134 [0,2,2,0]`, all `in_scope=false`); they are filled by the first rollover's planning. Not a gameplay
  defect for a club the player can meet; the probe now prints these clubs and the violation should be restricted to in-scope clubs.
* **Squad-floor repairs:** 179–195 emergency top-ups in the opening season of the FM24 careers (the same dormant clubs), 0–6 a season afterwards; the
  generated worlds 0–1 a season.
* **Newgens:** 660–1 996 new player records a season (youth intake plus generated free agents), steady.
* **The human club is not subjected to unsolicited transactions:** in the six autonomous careers (and the generated ones) 0 permanent
  transfers, loans or academy reassignments involve the manager's club that he did not ask for; the two delegated careers show 89 and 137
  assistant-made moves, as delegation promises. The one-per-club-per-season academy-reassignment allowance holds (45–95 reassignments in nine
  seasons across the whole 310-club world, never two for one club in a season; January does not reset it — unit and journey tests).
* **Strong academies / small clubs:** the world's clubs keep developing: median and 95th-percentile ratings rise slightly with time and the
  Thionville career (rep 100, 0.2 M) ends with cash 4 clubs in debt of 310 and no artificial advantage.

### 3.1 Market volume drift (open, P1/P2)

In the FM24 careers the permanent transfers per season **triple** over a career (West Bromwich: 268 in season 3 → 950 in season 10; Thionville and
City delegated the same shape), and the **winter window converges on the summer one** (season 10: 408 against 542; in the first three seasons
the winter window was 11–25% of the summer's: 43/281, 30/245, 52/216). The free-agent pool shrinks at the same time. The generated worlds do not
show it (winter ≈ 35% of summer for ten seasons, 5–84 per season, flat total). The winter gate only narrows who goes looking, so it does not
create the volume: the likely driver is the shrinking free-agent pool turning filler needs into purchases, but it was **not root-caused** and
the pre-mission code was not run for ten seasons (the example could not be built on the baseline), so it is **not shown whether this drift
pre-dates this mission**. The market-volume per-day cap is unchanged. Reported as an open P1/P2 with the reproduction
(`run_career10.sh`, the FM24 mid-table career).

## 4. Competition integrity (B5)

Per season and career: every league complete (`leagues_not_complete=0`), 0 duplicate fixture ids, 0 duplicated league pairings, 0 table-versus-results
mismatches, 0 postponements that moved backward, 0 unplayed clashes inside the three-day rest rule; promotion/relegation, cup completion, the European
competitions and the archive passed `Lifecycle`/`Invariants` on every rollover (`archive_editions` grows 9 → 85 over five seasons). Cash posts
exist exactly once (reconcile above). Financial rewards: the per-kind journal totals of every season are in the logs; cash reconciling with the journal and no duplicated cash post (the journey test asserts unique post ids) are the checks made, not a per-competition prize audit.
Division changes carry into the next season's squads and finances (the club-year readers of the harness; no violation).

## 5. Manager-facing scenarios (B6)

Executed through the application command boundaries (`src-tauri/src/application/playable_journey.rs`, 14 passing, 2 ignored — the ignored two
are old-save fixtures that need files not in the repo), mapping the 15-step matrix:

1–2 create a career, inspect squad: `squad_and_tactic_choices…`, journey step 1; 3 register an unregistered professional:
`the_manager_can_leave_a_player_off_the_list_register_him_again_and_is_refused_at_the_floor` (**new**); 4 eleven and tactics: journey and
`squad_and_tactic_choices…`; 5–7 play a match (interactive and delegated paths), legal tactical change and substitution, final score, stats, table, calendar:
`the_whole_alpha_journey…`, `a_live_match_cannot_be_advanced_past_or_finalised_twice`, `a_delegated_match_day_finalises_the_match_once`; 8–9 offer, sale or
signing: `a_transfer_is_scheduled_on_acceptance…`, `a_bid_above_the_transfer_budget_is_refused_and_changes_nothing`; 10 loan negotiation and
registration: ofm_core `loan_negotiation_tests`, `loans.rs` (new: a December loan registers on 1 January once); 11 delegate and read the
explanation: `an_accepted_proposal_acts…`, `a_rejected_proposal…`; 12–13 fast-forward across the transfer deadline and **cross the winter
window**: `a_manager_crosses_the_summer_deadline_and_the_winter_window_without_a_duplicated_payment` (**new**, includes a duplicate click, a refused
post-deadline registration and no money moved at agreement); 14 save, close, reload: every journey, plus the real-SQLite reloads in all nine careers;
15 complete a season and begin the next: the whole-journey and `a_reloaded_career_completes_two_seasons`. Refused actions are checked as carefully as
accepted ones: a refusal returns a `be.error.*` key and the roles/books are unchanged (floor refusal, over-budget bid, stale/duplicate
click). Localization: the new strings are in all 12 locales (i18n gates pass); the one-time registration notice is keyed through the sent ledger.
**Not done:** stale-snapshot races across the IPC boundary beyond the existing `career_token`/revision tests, and any native macOS GUI smoke (not
available here; steps in the GAMEPLAY9 document, section 8).

## 6. Performance and reliability (B7)

Medians across the nine careers (concurrent runs, see 0): a simulated day 100–250 ms median, 430–1 200 ms 95th percentile, 3.5–9 s worst day (a
rollover-adjacent day under load); **transfer-window days cost about 3.5–5× an ordinary day** (generated: 400–1 200 ms against 180–400 ms;
FM24: 230–630 ms against 80–250 ms), which is the market sweep; rollover 1.0–6.4 s; save 0.7–0.9 s → 1.7–2.9 s and load 0.4–0.5 s → 0.8–1.3 s from
season 1 to 10; save file 46–50 MB → 82–84 MB after five seasons, 108–124 MB (FM24) and 168 MB (generated) after ten; resident memory 570–640 →
550–800 MB (FM24) and 126 → 520 MB (generated). Growth with the career is **linear, not superlinear** (file size, save and load time all grow by
about the same factor 2–3.5×; day-time medians fall in the FM24 careers as dormant clubs settle). No speculative optimisation was made; the only
performance change is the behaviour-neutral depth memo (GAMEPLAY9 section 5).

## 7. Corrective policy (B8)

P0 (data corruption, save incompatibility): **none found.** The persistence checks are clean; the one reload difference is the order of the
competition list on the first reload of an FM24 career (content identical; reported P2, not fixed: it does not change content and stabilises after
one reload).

Defects found and fixed in this mission, each with a failing reproduction and a regression: a single window derived from a user league that a change
of club or a postponement could shift and that would have handed back an allowance in January (guarantees 1–8 of GAMEPLAY9 §1.3); AI clubs never
reconsidering their senior list and listing the player they were about to register (§3); the saved-eleven naming an unregistered player
(`ai_formation::adopt`); undrawn cup rounds predicted on a different rule from the draw (§4). Test fragility removed with reasons stated: the
delegation scenario's per-seed floors (a one-day shift of the window re-rolled seed 3) and the journey's dependence on a seeded sacking.

Open and **not** fixed (P1/P2, with reproductions): the market-volume drift and the free-agent pool shrinkage in FM24 careers (3.1); cash
accumulation 4–4.5× in ten seasons (2); competition order on first reload (P2); season-1 skeleton squads of out-of-scope clubs (P2);
LaLiga's maximum postponement rose in the calendar study (P2, GAMEPLAY9 §4).

## 8. Per-season tables

Columns: cash percentiles over all clubs (M), clubs in debt, clubs over 110% of wage budget, p95 wage/budget, journal reconciles, registered seniors /
academy / unregistered / free agents, retirements the harness read that season, new player records, cumulative squad-floor top-ups, senior rating
p50/p95/max, median senior age, minimum seniors per group of any AI club (GK/DEF/MID/FWD), permanent transfers in the summer/winter window, day
latency p50/p95 (ms), window-day p50 (ms), rollover (s), save-load (s), save file (MB). (Season 1 `min grp 0/0/0/0` is the out-of-scope skeleton squads
of §3; the `retired` column shows 0 because the harness reads it before the rollover that archives retirements.)

### src-elite-mancity-delegated
Source-backed, elite: Manchester City (rep 900, 226.7 M), full delegation, real save/reload at season 5 and every season end, seed 11, 10 seasons.
 spec=fm24:fm-c-389 seed=11 seasons=10 club=fm-c-389 Manchester City (rep 900, finance 226.7M) clubs=310 players=16609 competitions=22 startup_s=32.14 delegated=true everything=false anchor=Some("2026-08-21")
| s | cash p5/p50/p95/max M | debt | >110% | wage p95 | recon | seniors/youth/unreg/FA | retired | new | topups | ovr p50/p95/max | age p50 | min grp | perm (sum/winter) | dayms p50/p95 | win-day p50 | roll s | save s/load s | MB |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 1 | 2/12/162/453 | 10 | 8 | 1.04 | true | 8474/3826/1479/2830 | 0 | 0 | 0 | 72/83/96 | 26 | 0/0/0/0 | 275s/40w | 352.2/680.3 | 473.8 | 6.14 | 0.93-0.54 | 48.54 |
| 2 | -0/16/246/643 | 17 | 4 | 1.04 | true | 8504/2840/662/3710 | 0 | 661 | 201 | 73/83/96 | 26 | 2/4/5/2 | 236s/26w | 281.8/936.1 | 671.3 | 5.32 | 1.35-0.61 | 66.90 |
| 3 | -0/20/279/812 | 16 | 4 | 1.04 | true | 8198/2014/284/6103 | 0 | 1871 | 2 | 74/84/96 | 26 | 2/4/4/2 | 186s/44w | 249.4/864.7 | 630.1 | 4.48 | 2.40-0.80 | 75.04 |
| 4 | -0/25/340/881 | 16 | 1 | 1.02 | true | 7759/1159/55/6744 | 0 | 1180 | 2 | 75/85/96 | 26 | 2/5/4/2 | 137s/98w | 213.8/769.8 | 570.7 | 0.90 | 2.09-0.89 | 83.21 |
| 5 | 1/30/378/995 | 14 | 1 | 1.02 | true | 7529/1151/12/5563 | 0 | 784 | 0 | 75/85/96 | 26 | 2/4/5/2 | 198s/130w | 154.2/869.3 | 492.4 | 3.90 | 1.54-0.83 | 91.24 |
| 6 | 2/36/416/1221 | 10 | 6 | 1.04 | true | 7543/1123/2/4105 | 0 | 677 | 0 | 75/85/96 | 26 | 2/4/5/2 | 203s/201w | 99.1/437.7 | 306.9 | 3.15 | 1.81-0.96 | 98.47 |
| 7 | 2/40/522/1250 | 8 | 3 | 1.03 | true | 7463/1124/1/4731 | 0 | 1996 | 1 | 75/85/96 | 27 | 2/5/4/2 | 235s/194w | 98.6/381.0 | 273.4 | 3.15 | 1.86-1.08 | 104.52 |
| 8 | 4/44/565/1264 | 6 | 1 | 1.01 | true | 7422/1042/0/4351 | 0 | 1310 | 0 | 74/85/96 | 27 | 3/5/5/2 | 308s/263w | 96.5/444.7 | 296.5 | 3.95 | 1.99-1.16 | 109.48 |
| 9 | 6/48/584/1471 | 5 | 0 | 1.02 | true | 7506/1111/0/3342 | 0 | 800 | 0 | 74/84/96 | 27 | 3/5/5/3 | 331s/415w | 92.6/599.0 | 316.9 | 3.15 | 2.04-1.26 | 115.80 |
| 10 | 9/52/650/1588 | 2 | 1 | 1.02 | true | 7610/1114/0/2804 | 0 | 654 | 0 | 73/84/96 | 27 | 3/5/5/2 | 449s/445w | 82.3/493.3 | 272.6 | 3.06 | 1.94-1.28 | 124.09 |



### src-mid-westbrom-autonomous
Source-backed, mid-table: West Bromwich Albion (rep 647, 6.7 M), autonomous, seed 12, 10 seasons.
 spec=fm24:fm-c-439 seed=12 seasons=10 club=fm-c-439 West Bromwich Albion (rep 647, finance 6.7M) clubs=310 players=16609 competitions=22 startup_s=112.07 delegated=false everything=false anchor=Some("2026-08-14")
| s | cash p5/p50/p95/max M | debt | >110% | wage p95 | recon | seniors/youth/unreg/FA | retired | new | topups | ovr p50/p95/max | age p50 | min grp | perm (sum/winter) | dayms p50/p95 | win-day p50 | roll s | save s/load s | MB |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 1 | 2/12/169/418 | 8 | 7 | 1.02 | true | 8472/3809/1488/2840 | 0 | 0 | 1 | 72/83/96 | 26 | 0/0/0/0 | 281s/43w | 327.0/839.7 | 682.2 | 5.92 | 0.91-0.50 | 46.61 |
| 2 | 0/17/237/554 | 15 | 3 | 1.05 | true | 8492/2825/658/3760 | 0 | 662 | 179 | 73/83/96 | 26 | 2/4/5/2 | 245s/30w | 217.0/788.1 | 627.7 | 5.55 | 1.44-0.61 | 63.46 |
| 3 | -2/21/270/725 | 18 | 2 | 1.04 | true | 8266/2026/281/6001 | 0 | 1844 | 2 | 74/84/96 | 26 | 2/4/4/3 | 216s/52w | 214.6/796.4 | 592.2 | 4.74 | 2.27-0.68 | 70.15 |
| 4 | 0/26/338/889 | 15 | 3 | 1.02 | true | 7741/1180/54/6720 | 0 | 1203 | 6 | 75/85/96 | 26 | 2/5/4/3 | 141s/127w | 194.8/720.7 | 560.3 | 0.88 | 1.94-0.78 | 76.92 |
| 5 | 1/30/387/1017 | 11 | 5 | 1.02 | true | 7495/1181/11/5597 | 0 | 809 | 0 | 75/85/96 | 27 | 2/4/4/2 | 203s/123w | 107.5/674.7 | 414.8 | 3.90 | 1.48-0.74 | 85.34 |
| 6 | 3/36/450/1152 | 8 | 5 | 1.03 | true | 7400/1193/4/4232 | 0 | 639 | 1 | 75/85/97 | 27 | 3/5/5/2 | 180s/138w | 97.3/385.9 | 288.8 | 3.89 | 1.72-0.88 | 89.51 |
| 7 | 5/42/492/1278 | 7 | 3 | 1.03 | true | 7369/1126/2/4602 | 0 | 1796 | 0 | 75/85/98 | 27 | 3/5/5/2 | 222s/201w | 96.6/400.4 | 295.5 | 4.05 | 1.77-0.95 | 94.55 |
| 8 | 5/47/523/1412 | 8 | 5 | 1.02 | true | 7306/1166/0/4146 | 0 | 1273 | 1 | 75/85/98 | 27 | 2/4/5/2 | 278s/293w | 91.3/387.6 | 274.1 | 3.03 | 1.89-1.02 | 98.37 |
| 9 | 7/47/577/1554 | 4 | 4 | 1.03 | true | 7397/1155/0/3207 | 0 | 731 | 1 | 75/85/98 | 28 | 3/5/5/2 | 376s/384w | 82.1/393.1 | 263.2 | 3.88 | 1.89-1.11 | 103.51 |
| 10 | 11/54/633/1729 | 1 | 4 | 1.03 | true | 7564/1207/0/2618 | 0 | 668 | 0 | 74/84/98 | 28 | 2/5/5/2 | 542s/408w | 75.1/308.4 | 246.0 | 2.98 | 1.68-1.12 | 110.49 |



### src-low-thionville-autonomous
Source-backed, lower division / financially constrained: Thionville Lusitanos (Ligue 3, rep 100, 0.2 M), autonomous, seed 13, 10 seasons.
 spec=fm24:fm-c-39927 seed=13 seasons=10 club=fm-c-39927 Union Sportive Thionville Lusitanos (rep 100, finance 0.2M) clubs=310 players=16609 competitions=22 startup_s=83.50 delegated=false everything=false anchor=Some("2026-08-01")
| s | cash p5/p50/p95/max M | debt | >110% | wage p95 | recon | seniors/youth/unreg/FA | retired | new | topups | ovr p50/p95/max | age p50 | min grp | perm (sum/winter) | dayms p50/p95 | win-day p50 | roll s | save s/load s | MB |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 1 | 2/11/165/429 | 8 | 3 | 1.01 | true | 8454/3805/1485/2865 | 0 | 0 | 0 | 72/83/96 | 26 | 0/0/0/0 | 294s/43w | 357.5/747.4 | 591.5 | 4.71 | 0.82-0.49 | 46.23 |
| 2 | -1/15/233/564 | 20 | 7 | 1.05 | true | 8517/2870/667/3656 | 0 | 663 | 195 | 73/84/96 | 26 | 2/4/5/2 | 312s/33w | 214.4/822.6 | 606.5 | 4.91 | 1.41-0.60 | 63.17 |
| 3 | -1/21/298/699 | 19 | 5 | 1.04 | true | 8240/2079/277/5972 | 0 | 1836 | 1 | 74/84/96 | 26 | 2/4/5/2 | 245s/50w | 218.1/694.2 | 549.2 | 4.40 | 2.39-0.71 | 69.78 |
| 4 | -1/26/340/831 | 19 | 2 | 1.02 | true | 7778/1212/56/6678 | 0 | 1185 | 4 | 75/85/96 | 26 | 2/4/4/2 | 206s/96w | 193.8/578.8 | 466.1 | 5.18 | 1.94-0.75 | 75.85 |
| 5 | 2/31/381/957 | 9 | 3 | 1.04 | true | 7474/1189/7/5632 | 0 | 765 | 2 | 75/85/96 | 27 | 3/4/5/2 | 204s/96w | 141.0/528.8 | 407.4 | 3.90 | 1.62-0.69 | 81.53 |
| 6 | 4/36/412/1114 | 7 | 4 | 1.05 | true | 7447/1156/2/4237 | 0 | 633 | 1 | 75/85/96 | 27 | 2/4/5/2 | 218s/169w | 91.0/334.1 | 252.7 | 3.94 | 1.76-0.83 | 87.94 |
| 7 | 6/41/465/1250 | 7 | 4 | 1.04 | true | 7356/1185/0/4583 | 0 | 1796 | 1 | 75/85/95 | 27 | 2/5/5/2 | 279s/227w | 89.3/312.9 | 234.9 | 3.92 | 1.86-0.92 | 93.22 |
| 8 | 8/47/533/1348 | 6 | 5 | 1.02 | true | 7297/1229/0/4094 | 0 | 1239 | 0 | 75/85/96 | 27 | 2/5/4/2 | 332s/296w | 89.1/297.2 | 231.3 | 3.88 | 1.86-0.98 | 96.56 |
| 9 | 10/49/595/1434 | 6 | 4 | 1.03 | true | 7418/1131/0/3215 | 0 | 687 | 1 | 74/85/96 | 28 | 3/5/5/2 | 351s/294w | 82.1/316.0 | 254.9 | 3.83 | 1.89-1.03 | 101.06 |
| 10 | 11/56/659/1555 | 4 | 3 | 1.02 | true | 7564/1139/0/2678 | 0 | 667 | 1 | 74/84/96 | 28 | 3/5/4/2 | 493s/359w | 81.9/284.0 | 221.0 | 3.88 | 1.93-1.13 | 107.75 |



### src-5s-arsenal-autonomous
Source-backed, five seasons: Arsenal, autonomous, seed 21.
 spec=fm24:fm-c-321 seed=21 seasons=5 club=fm-c-321 Arsenal (rep 884, finance 183.7M) clubs=310 players=16609 competitions=22 startup_s=12.65 delegated=false everything=false anchor=Some("2026-08-21")
| s | cash p5/p50/p95/max M | debt | >110% | wage p95 | recon | seniors/youth/unreg/FA | retired | new | topups | ovr p50/p95/max | age p50 | min grp | perm (sum/winter) | dayms p50/p95 | win-day p50 | roll s | save s/load s | MB |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 1 | 2/11/173/378 | 10 | 5 | 1.04 | true | 8465/3808/1488/2848 | 0 | 0 | 0 | 72/83/96 | 26 | 0/0/0/0 | 240s/48w | 267.3/560.2 | 410.1 | 4.11 | 0.88-0.51 | 46.58 |
| 2 | 1/16/237/560 | 15 | 7 | 1.05 | true | 8504/2841/662/3715 | 0 | 660 | 203 | 73/83/95 | 26 | 2/5/4/2 | 246s/26w | 278.6/860.5 | 674.7 | 5.55 | 1.52-0.62 | 63.62 |
| 3 | 1/21/288/711 | 15 | 2 | 1.03 | true | 8250/1995/282/6135 | 0 | 1915 | 5 | 74/84/96 | 26 | 2/4/5/2 | 195s/61w | 248.8/824.3 | 647.0 | 5.34 | 2.36-0.73 | 70.20 |
| 4 | 3/26/325/838 | 11 | 1 | 1.02 | true | 7719/1155/53/6824 | 0 | 1186 | 1 | 75/85/95 | 26 | 2/4/4/2 | 135s/114w | 213.6/793.9 | 611.2 | 0.91 | 2.27-0.79 | 76.82 |
| 5 | 2/30/384/1022 | 12 | 4 | 1.02 | true | 7515/1147/10/5596 | 0 | 805 | 1 | 75/85/95 | 26 | 2/5/4/2 | 190s/135w | 165.9/703.2 | 490.5 | 4.96 | 2.18-0.91 | 82.51 |



### src-5s-lens-delegated
Source-backed, five seasons: RC Lens, delegated, seed 22.
 spec=fm24:fm-c-501 seed=22 seasons=5 club=fm-c-501 RC Lens (rep 813, finance 45.5M) clubs=310 players=16609 competitions=22 startup_s=21.17 delegated=true everything=false anchor=Some("2026-08-21")
| s | cash p5/p50/p95/max M | debt | >110% | wage p95 | recon | seniors/youth/unreg/FA | retired | new | topups | ovr p50/p95/max | age p50 | min grp | perm (sum/winter) | dayms p50/p95 | win-day p50 | roll s | save s/load s | MB |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 1 | 2/11/167/414 | 11 | 4 | 1.03 | true | 8474/3818/1485/2832 | 0 | 0 | 0 | 72/83/96 | 26 | 0/0/0/0 | 281s/63w | 299.7/652.2 | 447.7 | 6.26 | 0.96-0.52 | 46.86 |
| 2 | -0/16/234/595 | 17 | 6 | 1.04 | true | 8518/2827/645/3735 | 0 | 659 | 206 | 73/83/96 | 26 | 2/4/4/2 | 228s/37w | 271.3/923.7 | 660.6 | 4.74 | 1.53-0.66 | 64.26 |
| 3 | -1/20/287/752 | 18 | 6 | 1.04 | true | 8238/2014/260/6084 | 0 | 1894 | 3 | 74/84/96 | 26 | 2/5/5/2 | 232s/53w | 246.4/838.1 | 600.0 | 5.56 | 2.30-0.73 | 71.28 |
| 4 | 1/25/344/885 | 13 | 4 | 1.03 | true | 7770/1171/53/6765 | 0 | 1230 | 3 | 75/85/96 | 26 | 3/4/5/2 | 163s/125w | 212.9/742.9 | 554.5 | 0.94 | 2.24-0.79 | 78.19 |
| 5 | 3/28/391/1027 | 7 | 2 | 1.03 | true | 7541/1179/12/5548 | 0 | 777 | 1 | 75/85/96 | 26 | 3/5/4/2 | 194s/141w | 165.0/739.5 | 500.5 | 4.47 | 1.83-0.83 | 83.80 |



### src-5s-almeria-autonomous
Source-backed, five seasons: Almería, autonomous, seed 23.
 spec=fm24:fm-c-1073 seed=23 seasons=5 club=fm-c-1073 U.D. Almería (rep 645, finance 5.8M) clubs=310 players=16609 competitions=22 startup_s=48.36 delegated=false everything=false anchor=Some("2026-08-14")
| s | cash p5/p50/p95/max M | debt | >110% | wage p95 | recon | seniors/youth/unreg/FA | retired | new | topups | ovr p50/p95/max | age p50 | min grp | perm (sum/winter) | dayms p50/p95 | win-day p50 | roll s | save s/load s | MB |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 1 | 2/11/165/499 | 8 | 4 | 1.03 | true | 8479/3813/1485/2832 | 0 | 0 | 0 | 72/83/96 | 26 | 0/0/0/0 | 260s/55w | 327.9/753.6 | 450.4 | 5.74 | 0.90-0.51 | 46.41 |
| 2 | 0/17/231/674 | 15 | 4 | 1.04 | true | 8490/2836/651/3756 | 0 | 663 | 134 | 73/83/95 | 26 | 2/5/4/2 | 255s/28w | 259.8/862.9 | 606.9 | 5.36 | 1.39-0.62 | 63.35 |
| 3 | -1/22/279/804 | 16 | 4 | 1.04 | true | 8226/2019/262/6060 | 0 | 1848 | 2 | 74/84/96 | 26 | 2/4/5/3 | 223s/49w | 235.1/812.4 | 567.5 | 5.08 | 2.14-0.70 | 70.06 |
| 4 | 1/26/328/991 | 13 | 3 | 1.03 | true | 7694/1186/52/6738 | 0 | 1177 | 1 | 75/85/96 | 26 | 2/5/4/3 | 151s/107w | 185.4/691.4 | 546.2 | 0.96 | 2.36-0.80 | 76.43 |
| 5 | 2/31/357/1081 | 10 | 2 | 1.02 | true | 7483/1185/7/5513 | 0 | 767 | 1 | 75/85/95 | 26 | 2/5/5/2 | 167s/108w | 152.6/563.0 | 433.0 | 3.97 | 1.89-0.78 | 82.02 |



### gen-a-autonomous
Generated world (440 clubs), Liverpool City, autonomous, seed 31, 10 seasons, reload at season 5.
 spec=generated seed=31 seasons=10 club=ca68ea15-4823-4d9a-9d5b-7fc899043f9b Liverpool City (rep 834, finance 6.3M) clubs=440 players=13867 competitions=45 startup_s=0.18 delegated=false everything=false anchor=Some("2033-08-01")
| s | cash p5/p50/p95/max M | debt | >110% | wage p95 | recon | seniors/youth/unreg/FA | retired | new | topups | ovr p50/p95/max | age p50 | min grp | perm (sum/winter) | dayms p50/p95 | win-day p50 | roll s | save s/load s | MB |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 1 | 3/7/23/37 | 0 | 1 | 1.04 | true | 9872/742/0/3253 | 0 | 0 | 0 | 66/77/87 | 25 | 2/5/5/3 | 49s/5w | 197.8/1901.7 | 429.8 | 1.28 | 0.74-0.42 | 50.20 |
| 2 | 4/10/33/62 | 0 | 0 | 1.04 | true | 10576/1115/0/2613 | 0 | 1379 | 0 | 66/76/87 | 24 | 2/5/5/3 | 54s/3w | 362.2/2122.7 | 1147.7 | 1.94 | 2.15-0.86 | 73.27 |
| 3 | 5/13/43/83 | 0 | 1 | 1.04 | true | 10945/1093/0/2772 | 0 | 1199 | 0 | 66/76/87 | 23 | 3/5/5/3 | 241s/13w | 208.8/1416.6 | 818.4 | 1.01 | 2.04-0.55 | 89.90 |
| 4 | 6/16/53/97 | 0 | 1 | 1.04 | true | 10936/1231/0/3567 | 0 | 1712 | 1 | 67/77/87 | 23 | 3/5/5/2 | 342s/24w | 218.0/2035.6 | 709.6 | 5.22 | 4.18-1.97 | 102.84 |
| 5 | 7/18/60/108 | 0 | 1 | 1.04 | true | 10886/1416/0/3878 | 0 | 1445 | 0 | 67/77/87 | 24 | 3/5/5/2 | 284s/18w | 392.5/2093.8 | 1209.5 | 1.35 | 2.78-0.88 | 117.70 |
| 6 | 7/19/65/121 | 0 | 0 | 1.03 | true | 10614/1654/0/3951 | 0 | 1123 | 1 | 68/77/87 | 24 | 2/5/5/2 | 240s/51w | 175.5/810.7 | 628.5 | 1.07 | 2.52-0.93 | 126.05 |
| 7 | 9/22/73/137 | 0 | 1 | 1.02 | true | 10250/1654/0/4216 | 0 | 958 | 1 | 68/77/87 | 23 | 3/5/5/2 | 212s/77w | 198.1/857.1 | 646.3 | 1.37 | 2.65-0.98 | 136.91 |
| 8 | 9/24/78/136 | 0 | 1 | 1.02 | true | 10544/1616/0/4738 | 0 | 1967 | 0 | 68/77/87 | 23 | 2/5/5/3 | 157s/84w | 196.8/965.8 | 721.1 | 1.37 | 2.61-1.11 | 147.31 |
| 9 | 9/28/85/143 | 0 | 1 | 1.02 | true | 10505/1732/0/4710 | 0 | 1548 | 1 | 69/77/87 | 23 | 3/5/5/2 | 224s/72w | 219.7/983.1 | 727.3 | 1.30 | 2.75-1.23 | 158.20 |
| 10 | 10/29/88/139 | 0 | 2 | 1.03 | true | 10447/1775/0/4292 | 0 | 987 | 1 | 69/77/87 | 23 | 3/5/5/2 | 202s/75w | 183.4/894.8 | 694.1 | 1.08 | 2.91-1.31 | 167.67 |



### gen-b-delegated
Generated world, delegated, seed 32, 10 seasons.
 spec=generated seed=32 seasons=10 club=6de236df-7561-4523-b031-6b64393aee0f Manchester United (rep 862, finance 4.2M) clubs=440 players=13929 competitions=45 startup_s=0.19 delegated=true everything=false anchor=Some("2033-08-01")
| s | cash p5/p50/p95/max M | debt | >110% | wage p95 | recon | seniors/youth/unreg/FA | retired | new | topups | ovr p50/p95/max | age p50 | min grp | perm (sum/winter) | dayms p50/p95 | win-day p50 | roll s | save s/load s | MB |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 1 | 3/8/22/32 | 0 | 0 | 1.04 | true | 9821/791/0/3317 | 0 | 0 | 0 | 66/77/88 | 25 | 2/5/5/4 | 58s/19w | 209.1/2044.9 | 439.8 | 1.31 | 0.73-0.43 | 50.38 |
| 2 | 4/11/31/54 | 0 | 0 | 1.05 | true | 10551/1152/0/2584 | 0 | 1401 | 1 | 66/77/87 | 24 | 3/5/5/3 | 40s/8w | 375.2/2332.6 | 1214.2 | 1.93 | 2.11-0.92 | 73.64 |
| 3 | 5/14/40/73 | 0 | 0 | 1.04 | true | 10923/1124/0/2836 | 0 | 1195 | 1 | 66/77/87 | 23 | 3/5/5/3 | 247s/21w | 216.9/1108.2 | 705.4 | 0.78 | 1.93-0.56 | 90.14 |
| 4 | 6/17/50/84 | 0 | 0 | 1.03 | true | 10988/1242/0/3630 | 0 | 1760 | 2 | 67/77/87 | 24 | 3/5/5/3 | 338s/25w | 253.9/1599.3 | 704.2 | 6.37 | 3.85-1.84 | 103.63 |
| 5 | 7/19/59/94 | 0 | 2 | 1.03 | true | 10978/1352/0/3984 | 0 | 1499 | 2 | 67/77/87 | 24 | 3/5/5/2 | 252s/18w | 437.3/2050.0 | 1054.0 | 1.60 | 3.10-0.87 | 115.87 |
| 6 | 7/21/64/100 | 0 | 1 | 1.03 | true | 10646/1606/0/4059 | 0 | 1135 | 2 | 68/77/87 | 24 | 3/5/5/2 | 229s/60w | 184.0/791.6 | 565.1 | 1.06 | 2.45-0.90 | 126.55 |
| 7 | 8/24/68/107 | 0 | 1 | 1.02 | true | 10303/1642/0/4234 | 0 | 995 | 4 | 68/77/87 | 23 | 3/5/5/2 | 191s/65w | 204.7/782.6 | 559.4 | 0.90 | 2.53-0.96 | 137.46 |
| 8 | 9/27/77/118 | 0 | 1 | 1.02 | true | 10530/1661/0/4781 | 0 | 1997 | 2 | 68/77/87 | 23 | 3/5/5/2 | 156s/57w | 205.1/918.7 | 643.4 | 1.14 | 2.54-1.20 | 147.83 |
| 9 | 9/29/83/130 | 0 | 0 | 1.02 | true | 10501/1723/0/4789 | 0 | 1493 | 2 | 69/77/86 | 23 | 2/5/5/2 | 181s/94w | 230.0/997.4 | 667.0 | 1.28 | 3.53-1.23 | 158.19 |
| 10 | 10/30/87/133 | 0 | 2 | 1.02 | true | 10544/1646/0/4344 | 0 | 1005 | 1 | 69/77/87 | 23 | 3/5/5/2 | 185s/86w | 189.8/885.9 | 633.4 | 0.85 | 2.60-1.21 | 167.41 |



### gen-c-autonomous
Generated world, autonomous, seed 33, 10 seasons.
 spec=generated seed=33 seasons=10 club=b5a14ad8-4386-433d-bbdb-5e8c6abdb47f London FC (rep 844, finance 7.3M) clubs=440 players=13838 competitions=45 startup_s=0.18 delegated=false everything=false anchor=Some("2033-08-01")
| s | cash p5/p50/p95/max M | debt | >110% | wage p95 | recon | seniors/youth/unreg/FA | retired | new | topups | ovr p50/p95/max | age p50 | min grp | perm (sum/winter) | dayms p50/p95 | win-day p50 | roll s | save s/load s | MB |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 1 | 3/7/23/39 | 0 | 1 | 1.04 | true | 9871/737/0/3230 | 0 | 0 | 0 | 66/77/87 | 25 | 2/5/5/3 | 44s/8w | 190.9/1911.0 | 428.3 | 1.29 | 0.78-0.40 | 50.08 |
| 2 | 4/10/32/67 | 0 | 2 | 1.04 | true | 10575/1142/0/2618 | 0 | 1383 | 0 | 66/77/87 | 24 | 3/5/5/3 | 47s/4w | 362.8/1965.4 | 1178.6 | 1.93 | 1.90-0.92 | 73.00 |
| 3 | 5/13/42/84 | 0 | 0 | 1.04 | true | 10888/1163/0/2743 | 0 | 1197 | 0 | 66/77/87 | 23 | 3/4/5/2 | 250s/11w | 207.2/1382.5 | 800.5 | 0.66 | 1.81-0.58 | 89.93 |
| 4 | 6/17/52/93 | 0 | 1 | 1.04 | true | 11001/1262/0/3576 | 0 | 1785 | 1 | 67/77/87 | 24 | 3/5/5/2 | 342s/27w | 531.1/2093.0 | 748.3 | 5.16 | 3.71-1.61 | 103.27 |
| 5 | 7/19/60/114 | 0 | 1 | 1.03 | true | 10986/1394/0/3922 | 0 | 1487 | 2 | 67/77/87 | 24 | 3/5/5/2 | 258s/23w | 307.4/1870.7 | 838.4 | 1.49 | 2.97-0.80 | 115.45 |
| 6 | 8/21/64/119 | 0 | 2 | 1.02 | true | 10548/1685/0/3973 | 0 | 1128 | 1 | 68/77/87 | 24 | 2/5/5/2 | 226s/51w | 165.1/728.4 | 584.0 | 1.14 | 2.27-0.86 | 125.71 |
| 7 | 8/23/71/126 | 0 | 0 | 1.01 | true | 10304/1615/0/4142 | 0 | 944 | 0 | 68/77/88 | 23 | 2/5/5/2 | 190s/60w | 195.1/743.4 | 589.4 | 0.82 | 2.47-1.01 | 136.75 |
| 8 | 9/26/77/131 | 0 | 1 | 1.03 | true | 10485/1676/0/4807 | 0 | 2053 | 1 | 69/77/88 | 23 | 3/5/5/2 | 171s/84w | 204.2/918.3 | 668.6 | 0.86 | 3.13-1.17 | 147.04 |
| 9 | 9/29/81/141 | 0 | 0 | 1.03 | true | 10449/1686/0/4834 | 0 | 1549 | 1 | 69/77/88 | 23 | 3/5/4/2 | 152s/79w | 224.0/917.8 | 706.4 | 0.91 | 2.63-1.24 | 157.57 |
| 10 | 9/30/85/144 | 0 | 1 | 1.02 | true | 10423/1732/0/4352 | 0 | 1032 | 0 | 69/77/88 | 23 | 2/5/5/2 | 164s/104w | 186.8/875.8 | 682.4 | 0.70 | 2.20-1.16 | 167.62 |


