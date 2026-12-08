# Continental draw and scheduling reliability

*8 December 2026. Baseline `0138e6be` (CLOSURE21); fix `f0ebe619`. Written for the owner and for whoever maintains the league-phase code next.*

**Verdict: GO for the draw and its scheduling. GO for long-career competition completion (four careers, 120 editions, none missed) with the one caveat that the exact Ligue 3 failure could not be reproduced.**

## 1. The defect

CLOSURE21 reported two complete Champions League editions that were never played, both with `be.error.leaguePhase.draw.searchExhausted`: a Ligue 3 career (seed 3, season 5) and a Real Madrid career (seed 1, season 10). The daily retry drew 29 to 30 times and none was accepted; the edition was recorded as missed and the next season drew normally. Earlier missions (BALANCE11, BETA13) had seen the same refusal. It was the one open P1.

## 2. Reproduction

| Edition | Reproduced? | Evidence |
|---|---|---|
| Real Madrid, revision-11 world, seed 1, season 10 | **Yes, twice, identically** | The same refusal on 22 June 2035 (CLOSURE21's date) with the code at `0138e6be` and with `53afc1c9`, retried daily until the cap of 30 attempts. The 36-club field was dumped at its first refusal (harness change, see §7) |
| Ligue 3, seed 3, season 5 | **No** | The command in CLOSURE21 (`bin/c1_career10 l3_all5 fm24:fm-c-465 5 3 …`) does not reproduce its own log. The saved `c1_career10`, a fresh build of `53afc1c9` with the field dump, and a build of `0138e6be` all run the same trajectory as each other (identical season-1 finance line) and draw season 5's Champions League on the first attempt (16 June 2030). CLOSURE21's candidate log differs from season 1 (`p50=12 p95=168` against `p50=11 p95=159`), so it came from an intermediate build that no saved binary matches. Four other saved binaries (`b2`, `d2`, `orig`, `base`) were run for one season to look for it; none matches either |

**The Ligue 3 field cannot be exported, and this report does not pretend otherwise.** Its log recorded no field (the dump only fired when `draw_attempts <= 1`, and it was first seen at 2). What carries over is the cause (§3), which is independent of the club: the Real Madrid field fails for it, a synthetic field with the same structure fails the same way, and the 20,000 ranked fields in §6 show it is general. A Ligue 3 career is re-run on the fixed build in the matched careers below.

### The Real Madrid field, as a structure

Thirty-six clubs in coefficient order; the labels below are invented, the club and rating data belong to the source database and are not in this repository. `E` has seven clubs, `I` five, `D` and `S` four, `F` and `P` three, `T` and `N` two, and six associations one each. Ranked into four pots of nine: pot 1 `E S I E E E E S E`, pot 2 `S D F D S F E I P`, pot 3 `I D P N O P B I D`, pot 4 `F T N C G U A I T`. The fixture is `SEASON_TEN_RANKING` in `league_phase/draw_corpus_tests.rs`.

| Input to the draw | Value |
|---|---|
| Competition rules | 36 clubs, 4 pots of 9, 2 opponents per pot, at most 2 opponents from one association, home/away balanced per pot |
| Association sizes | 7, 5, 4, 4, 3, 3, 2, 2, 1×6 |
| Ranked pots | pot 1 holds six clubs of the largest association |
| Pots the career drew from (after the old two trades) | pot 1 holds four of its seven clubs, pot 2 three |
| Draw seed, attempts, search budget | seed 1; 24 restarts × 20,000 steps per attempt, up to 30 attempts; 4 escalation trades |
| Failed constraint | no draw exists for those pots (§3) |
| Opening date | 9 September 2035 (retries stopped when it passed) |

## 3. Root cause

The question was whether the field was genuinely infeasible, a feasible field the search could not solve, a weak pot adjustment, a local minimum, over-strict orientation or scheduling. The answer, shown by an exact search that explores every pairing:

**The pots were mathematically undrawable, and the pot adjustment was what failed to see it.**

An association of `n` clubs needs `n × opponents_per_pot` opponents from the clubs of a pot who are *not* in that association (a club never meets its own association), and each of those clubs may meet at most `cap` clubs of that association in all. So a pot holding `a` of its clubs must satisfy `n × opponents ≤ cap × (pot_size − a)`. For England, `n = 7`, opponents 2, cap 2, pot size 9: `a ≤ 2` in **every** pot. The old relaxation checked only a weaker pairwise condition, which allowed 4 and 3.

- With the pots the career drew from, the exact search closes its whole tree in **58,378 nodes (2.1 s) with no draw**: a proof, not a timeout. The old `searchExhausted` was reporting a field that could not be drawn.
- The old escalation then traded clubs by a heuristic that cycled (its fifth trade undid its first), so retrying 30 times could never help.
- It is **not** the local search: 0 of 24 restarts solved it, and no search could.
- It is **not** the matchday scheduling or the home/away orientation: no draw existed to schedule.
- The association distribution itself is feasible: England has 56 opponent slots to fill and the other clubs can offer 58. It is *nearly* tight, which is why only one pot layout family works.

## 4. The fix

All inside the existing league-phase code, no external solver (no new licence to review, no new build dependency).

1. **Pot layout (`pots.rs`, `pots/layout.rs`).** The pots stay exactly as ranked whenever every association is within its limit. Otherwise the layout that respects every limit with the least total movement in rank is taken: a minimum-cost flow (clubs to pots, association-pot capacities from the limit above, cost = rank places from the destination pot). It is the exact optimum, not a greedy one, deterministic, and depends only on ranks and associations. Every club that moves is recorded as an exchange with its **rank displacement** and **reason** (`AssociationLoad`); a layout over three pots is recorded as exchanges replayed in order. The greedy loop and the cycling escalation were deleted. For the field above it moves four English clubs (displacements 2, 5, 23 and 4 for the first four exchanges) and the draw succeeds at once. No club is favoured: the user's club and famous clubs are treated like any other.
2. **Exact fallback (`draw/exact.rs`).** Run only when the local search finds nothing. Most-constrained-pairing first, forward checking, forced pairings taken without branching, include/ban branching so every draw is visited once. It returns a draw, or *proves* none exists, or reports a spent budget (six restarts, 315,000 nodes, about 10 s) and nothing else: a timeout is never reported as impossibility. A proof surfaces as the typed `Infeasible::NoDrawExists`. Deterministic: the budget counts nodes, not time, and the only randomness is the seeded order of equal candidates.
3. **Independent edition check (`edition_check.rs`).** Every built edition is verified from its fixtures alone (the field, the 144 or 108 fixtures, unique ids and pairings, 8 or 6 matches a club, opponents per pot, the association rules, home and away balance per group, one match per club per matchday, dates). An edition that fails is not kept: it is refused with `be.error.leaguePhase.schedule.unverified` (translated in all twelve locales) and the competition stays "not drawn".
4. **Schedulable graphs only.** If the pairings cannot be put on matchdays, another valid graph is drawn from the next stream, up to 8, still deterministic; the first valid graph is not assumed to be playable.
5. **Lifecycle.** Unchanged and kept: a refusal is recorded on the competition, retried daily until the opener, and a miss is recorded when the next season replaces it. Compatibility: pot adjustments gain two `serde(default)` fields (old saves load, tested); `MissedEdition` is unchanged, so existing missed-edition records read as before and no fixtures are invented for a season already passed. A proven-impossible field produces a typed error and nothing else: no fixtures, no table, no prize.

## 5. Where the old code and the new code agree

The fast path is **bit-identical** where nothing else is needed: 18 editions (3 formats × 6 seeds) built by the code at `53afc1c9` and by this code have identical fixture lists (ids, dates, sides, matchdays), asserted by `the_fast_path_builds_the_same_editions_it_built_before_the_fallback_existed` with hashes taken from the old code.

## 6. Evidence

**Independent feasibility.** A feasible field is made backwards: a witness draw is built first (cycles and matchings over shuffled pots, knowing nothing of the search), the clubs are then labelled with associations so the witness breaks no rule, and the witness is checked by a restatement of the rules that shares no code with `draw::verify`. The solver is given only the pots and labels.

| Corpus | Cases | Local search alone | Exact search alone | Combined | Exact fallback needed | Verification failures | Pot adjustments |
|---|---|---|---|---|---|---|---|
| Four pots of nine (Champions League, Europa League shape), flat to heavily crowded, cluster 0–1, largest association 2–7 | **827** | 100% | 100% | **100%** | 0 | **0** | 0 |
| Six pots of six (Conference League shape) | **415** | 100% | 100% | **100%** | 0 | **0** | 0 |

Combined-draw runtime: median 91 µs, p95 112 µs, worst 236 µs (four pots); median 92 µs, p95 199 µs, worst 220 µs (six pots). The exact search alone: median 4.6 ms, p95 6.2 ms, worst 25 ms (four pots). **1,242 feasible cases in all.** Planted fields also need no pot trade, which is asserted (a witness proves the ranked pots drawable).

*What the fallback did not do:* in every corpus the local search solved every feasible field, so the fallback was never the one that drew. It is a proof engine and insurance. It earns its place by turning "search exhausted" into a verdict (§3, and the 63 refusals below), by drawing from scratch every planted field on its own, and by agreeing with plain enumeration (§8). A further sweep (30,000 seeds of crowded shapes, 1,748 of which could be labelled with a witness) found no feasible field the local search could not draw.

**Ranked fields (no witness).** 800 ranked fields (association sizes up to 8 clubs, rankings from independent to fully clustered) built end to end: **737 built** (432 needed recorded pot exchanges), each verified; **63 refused with a proof** (a typed `infeasible`: no draw exists for an association of that size); **0 left unsolved**. A separate sweep of 20,000 ranked fields found 3,169 whose association is too large for any layout (refused honestly, in counts) and 0 where the local search failed after the layout.

**Impossible fields.** One association with 10, 12 or 20 clubs, two of 15, 36 in one, 18 and 18: each refused with a typed, translatable `be.error.leaguePhase.draw.*` key in well under a second, never `searchExhausted`, no fixtures, no table, no prize payments. The pots the Real Madrid career drew from are proved to have no draw by the exact search in bounded time (< 30 s asserted, 2 s measured).

**Historical fields.** The Real Madrid structure (above) is drawn, scheduled and verified, with exchanges recorded. The 2027 field BALANCE11 and BETA13 recorded (`REFUSED_2027_FIELD`) is drawn with **one** exchange, now `AssociationLoad` instead of the old escalation's trade. Normal opening-season fields (18 associations of two) are in the golden test of §5.

**Independent verification.** Negative controls corrupt a valid edition in exactly one way and must be named: a missing fixture, an invalid opponent (self, unknown club), a same-association pairing, a home/away imbalance, a club playing twice on a matchday, a duplicate id, a bad date, a wrong field, pots that disagree with the fixtures. Eight tests covering ten corruptions, all caught.

**Red before green.** With the pot layout neutralised the Real Madrid, five-of-one-association and spread-to-the-limit tests fail (3 red); with the exact fallback disabled the proof test and the exact-search corpus fail (2 red); both were restored.

## 7. Tooling

The career harness (`long_career_study`, formerly `career10`) now writes a `refused_field` line (club, association, reputation, coefficient, the draw salt) at the first sighting of a refused edition. `league_phase_draw_study` is unchanged.

## 8. The exact search is trusted because it was checked

`the_exact_search_agrees_with_plain_enumeration_on_small_fields`: 300 small fields (two pots of four, one opponent per pot, association labellings from all-different to heavily shared, caps 1 and 2). A plain enumeration of every degree-correct pairing, with no association logic shared with the search, is the oracle. They agree on every case, with more than 30 drawable and more than 30 impossible, and the search is never merely "unsolved" at that size. This is what makes an `Impossible` verdict a proof.

## 9. Limits

- The exact budget (315,000 nodes, about 10 s) is a bound on effort. A field that spends it is reported as `searchExhausted` and retried on another stream; none of the 20,000 + 1,242 + 800 fields above did.
- The pot layout minimises total rank displacement; "smallest departure from the ranking" is that metric, and another reasonable metric would choose a different layout among equally valid ones.
- Matchday scheduling's graph variants are tested with an injected scheduler: no real graph the colouring cannot split was found, so the variant loop has never fired in a real draw.
- The Ligue 3 failure could not be reproduced (§2).

## Matched long careers

Revision-11 world, delegated (Total), run with a binary built at the fix commit `f0ebe619`. The later commits (`07364821`, `7e19a7e6`) only share a home/away rule and a rank-distance helper, add tests and discard a refused edition's state; the fast-path golden test, the corpora and the whole workspace pass on the final tree (see [release-acceptance.md](release-acceptance.md)), but the careers themselves were not re-run on it.

| Career (revision-11 world unless noted) | Scope | Seasons | European editions drawn / completed | Draw refusals | Missed editions | Save/reload fingerprints identical | Harness invariant, registration and lifecycle violations | Economic observer |
|---|---|---|---|---|---|---|---|---|
| **Real Madrid, seed 1** (the exact failed career, `fm-c-1113`) | everything | 10 | 30 / 30 | **0** | 0 | 10 / 10 | 0 | PASS (15 observer notes) |
| **Ligue 3 (Cannes), seed 3** (the failed career's club and seed) | everything | 10 | 30 / 30 | **0** | 0 | 10 / 10 | 0 | PASS (13) |
| Elche, seed 2 (mid-table, independent) | default | 10 | 30 / 30 | **0** | 0 | 10 / 10 | 0 | PASS (17) |
| Real Madrid, seed 2 (independent) | default | 10 | 30 / 30 | **0** | 0 | 10 / 10 | 0 | PASS (24) |
| London FC, generated 440-club world, seed 1 | everything | 10 | no European competition in a generated world | n/a | n/a | 10 / 10 | 0 | PASS (47) |

Each European edition is a league phase and its knockout rounds: three competitions (Champions, Europa, Conference League) over ten seasons is 30 editions per career. In the exact Real Madrid career the season-10 Champions League that was never played now draws on 13 June 2035 on its first attempt (`draw_attempts=0`, 144 fixtures) and is completed, its prize money posted once. No career had a missed edition, a refused draw, or an edition without its prize accounting.

At season 10 of the four European careers: 1 to 3 of 310 clubs in debt, wage-to-revenue p95 1.02 (max 1.07 to 1.14), cash journals reconcile, every registered squad within its limit (`clubs_over_by_registration=0`, `clubs_over_by_commitments=0`, `unregistered=0`), no club out of players, and the financial guard from CLOSURE21 unchanged. "Observer notes" are the harness's `unauthorized AI wage increase` lines, which every earlier baseline already has (CLOSURE21 §C); none is a lifecycle, registration or population violation, and the economic verdict is PASS.

**Not run:** the exact Ligue 3 (seed 3, season 5) trajectory of CLOSURE21 does not exist in any saved build (§2), so the matched claim for it is: the same club and seed, ten seasons, on the fixed build, completes every edition. The Ligue 3 *field* cannot be shown to be fixed by the same structure; it is fixed by the same cause because no field of the corpora fails.
