# GAMEPLAY28.1 confirmation protocol (written before any result was read)

Committed before the studies below were run. Results go into
[final-gameplay-polish.md](final-gameplay-polish.md) (closure section). Any change after a result has
been read is listed there as a deviation, and the affected study is rerun on a fresh namespace.

The model under test is the DYNAMICS27 psychology model, **unchanged**: morale weight 0.15, calm band
45–80, no settled bonus, talk reactions and limits as shipped, engine span 8 %. Nothing in this protocol
tunes it. The private engine pin is `ca04f05d4536f1b02484cab5e047a4ae5f5d0ccd`.

## Study A: ten seasons, paired against the original pre-psychology baseline

| Item | Fixed value |
|---|---|
| Baseline | `c64204f2` (before DYNAMICS27), the `dynamics_aggregates` example as built then (`base_aggregates.bin`) |
| Candidate | the `dynamics_aggregates` example built from the APFM tree named in the results (functional tree at freeze: `87a1275b`) |
| World and club | the imported FM24 world (revision 11), AFC Bayern (`fm-c-528`), the harness manager, unattended (the **no-interaction** arm) |
| Seeds | **101–148, 48 pairs.** None was used before (DYNAMICS27 used 1–16 and 933–996 and careers 23, 29, 57, 17, 11) |
| Horizon | 10 seasons per run, every run on both builds |
| Unit | the seed. One paired difference per seed and metric. Intervals: Student t on 47 degrees of freedom |
| Stopping | fixed N. No optional stopping, no seed added, dropped or replaced. A crashed run is rerun on the same seed; a run that fails a season invariant is reported and **kept** |

**N is chosen from disclosed old variance.** Paired differences at the tenth season of the final model on
seeds 9–16 (n = 8): morale below 45, sd 0.066 (margin 0.05); won by three or more, sd 0.026 (margin 0.015);
goals per match, sd 0.105 (margin 0.10). With the observed means, half-widths no larger than the room left
in the margin need about 15, 21 and 12 pairs at t ≈ 2. Eight seeds estimate an sd poorly (its upper 95 %
bound is about 1.6 times the estimate), so 21 becomes about 55 in the worst case. 48 pairs is the largest
number that fits the machine in one overnight run and covers 21 with a factor 2.3.

**Criteria** (the DYNAMICS27 amendment, unchanged): the 95 % interval of the paired difference
(candidate minus baseline) lies inside the margin, **both at the tenth season and as the mean of the ten**,
for: share of senior players below 45 morale (±0.05), above 80 (±0.05), matches won by three or more
(±0.015), goals per match (±0.10), standard deviation of league points (±8 % of the baseline mean).
Verdict per cell: PASS (interval inside), FAIL (interval wholly outside, or beyond the margin on one side
with the point estimate beyond it), INCONCLUSIVE (otherwise). The other six metrics of the original study
(home share ±0.02, draws ±0.02, shots ±3 %, yellows ±5 %, dismissals ±15 %, injuries ±10 %) are judged the
same way as the mean of ten seasons.

A noisy INCONCLUSIVE cell is reported with its interval and the number of pairs that would be needed; it is
conditional, not a blocker, unless its **point estimate** lies beyond the margin. A FAIL on a reproducible
drift is a blocker and is reported as such.

### Interaction arm (anti-exploit)

The `dynamics_career` acceptance test (talks before every match, Monday meetings, welcomes; options
rotating so apt and misjudged words are both said) is run on **seeds 101–108** with the same club and world.
Its senior morale shares at the end of each season are compared with the no-interaction candidate run of
the same seed (paired within the candidate; n = 8). Criterion: the interval of (interaction − no
interaction) lies inside ±0.05 for morale below 45 and above 80, at the tenth season and as the mean of ten.
This arm has no baseline counterpart (the baseline has no psychology) and is judged only against margins
set by the original criteria. Season invariants of that test are also required.

## Study B: managed M12 (2D) direct effect

The `dynamics_match_study` example, `m12`, as built from the same tree. Paired on the same fixture, seed,
squads and tactics; only the mindset of the treated side differs. Arms: **neutral** (control), **up** (all
+100), **down** (all −100), **talk+** (all +50, the interaction arm), and **talk−** is not available in
the managed protocol and is not claimed.

| Item | Fixed value |
|---|---|
| Fixtures | generated gate worlds **2001–2006**, the first 200 scheduled competitive fixtures of each (1,200 fixtures; both sides treated: **2,400 fixture-sides per arm**). Fixtures the day cannot field are skipped and counted; if the skip count leaves fewer than 2,400, worlds 2007 then 2008 are run in the same way until the target is met |
| Fresh | worlds 1–4 and 951–954 were used before; none of these |
| Unit | the fixture-side; intervals from paired differences against neutral |

Reported independently, each with its 95 % interval: goal difference, goals for, goals against, shots for,
shots against, win probability, cards. **Criteria:**

1. Neutral identity: the neutral arm is the production session with mindsets cleared; 0 mismatches.
2. Mechanism: shots for of up above neutral above down with intervals excluding zero.
3. Goal effect: reported as detected or **not detected**. Not detecting it is not a blocker. A detected goal
   effect must satisfy the bound.
4. Bound: |Δ goal difference| of up and of down at most 0.30 goals per match (the classic engine showed
   0.19–0.26); |Δ win probability| at most 12 points.
5. Scale: |Δ goal difference| of talk+ is smaller than that of up.
6. No arm contradicts the direction on shots against by more than the interval.

The managed arms are not rerun for a change that does not touch the match inputs.

## Fixed rules for both studies

- The protocol, seeds and margins are not changed after a result is read. If a change to the code affects
  the contract of a study (the match inputs, the morale rules, the daily turn for the managed club), the
  study is rerun on a fresh namespace named in the results.
- Every figure of every seed is published in the report's table or the retained compact logs, not only the
  summary.
- Telemetry and read-only analysis must not change a simulation outcome; the neutral-identity and
  byte-identical matched runs are the evidence.
