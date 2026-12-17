# GAMEPLAY28.1 ambitious-exchange evaluation protocol (written before any new outcome was read)

The exchange (`ofm_core/src/staff_system/delegation_replacement.rs`) lists an own senior to make
room for a better player and buys him only once the place is free. GAMEPLAY28 showed it completes
and cancels safely but could not show it is worth having. This protocol decides that, on seeds
nobody has looked at, and says in advance what ends in "switch it off".

## What the diagnostic seeds already showed (and are not reused as evidence)

Burnley (`fm-c-339`), seeds 1–3, 420 days, Total authority, ambitious buying, balanced selling,
baseline `56c82dd0` against the GAMEPLAY28 build. Seeds 1 and 2 planned the same exchange: the
midfielder Maouassa (74, age 28) for the midfielder Trésor (76, age 27), "gain 6". The eleven's true
rating was the same on the day after (78.36 and 78.36 on seed 1) and the best eighteen was lower
than without the plan (77.39 against 77.44, and 77.61 against 77.72). The model's gain is a
multi-year forecast; the matches are played this season. The change made before this protocol:
an exchange must also add to the side today (`now_gain` at least the ordinary floor) and the
incoming player must start (`is_worth_making`). Seeds 1–3 are development seeds and stay that.

## Design

| Item | Fixed value |
|---|---|
| World | the imported FM24 world (revision 11), `APFM_WORLD_JSON`; Total authority, ambitious buying, balanced selling (the owner's settings) |
| Builds | **baseline** `56c82dd0` (the study binary of GAMEPLAY28, `study_base`); **candidate** the functional tree named in the results |
| Clubs | Burnley `fm-c-339` (the club where exchanges are feasible), Bayern `fm-c-528` (elite), Luton `fm-c-388` (constrained). Chosen on the diagnostic seeds, not on these |
| Seeds | **101–112, 12 pairs per club.** Never used before |
| Horizon | 420 days through the real daily turn and the rollover, as before |
| Unit | the seed; paired difference per metric; 95 % interval Student t, 11 degrees of freedom |
| Controls | Balanced and Economical buying, Burnley and Bayern, seeds 101–103: outcome lines must be byte-identical between builds (the change touches the ambitious path only) |

Burnley's three clubs' seeds are different worlds; a plan in one is not a plan in another. The
seed is the unit of analysis for horizon outcomes; the exchange is the unit for transaction
outcomes.

## Measures

Horizon (day 420, paired, candidate minus baseline):

| Metric | Non-inferiority margin | Why this size |
|---|---|---|
| Eleven's mean true rating | −0.25 | The 28.0 matched careers differed by 0.09–0.27 with chaos alone; earlier balance missions treated a quarter of a rating point of the eleven as material |
| Best eighteen's mean true rating | −0.25 | The same |
| Permanent departures from the club (count) | −25 % of the baseline mean | The seed-to-seed spread of ordinary sales is about a third of the mean; a quarter is the part a rule could plausibly suppress |
| Permanent arrivals (count) | −25 % of the baseline mean | The same |
| Registered seniors, wage bill, cash | registered within ±2; wage bill within +5 %; cash not below −10 % of baseline | The delegation's own ceilings, not a goal |
| Squad integrity | 0 clubs over 30, 0 over commitments, 0 invariant violations, the squad floor kept | A hard criterion, not a margin |

Transaction (per completed exchange, the club's true best eighteen and eleven on the day before the
outgoing player left and on the day after the incoming player is registered, read from the
`P28|qual` trace): the mean change over all completed exchanges, the worst single change, and
the share of exchanges that raised the best eighteen.

Frequency: plans per run, completed registered exchanges, cancellations by reason, proposals made
to the manager (Approval), listings made and taken back, the plan stage when a run ended.

## Decision rule (written now)

* **GO**: at least 5 completed registered exchanges across the 36 runs; the mean transaction change
  of the best eighteen is positive (lower bound of its interval above 0 where there are 8 or more,
  otherwise every one of them non-negative); no single completed exchange lowers the best eighteen
  by more than 0.15; every horizon metric non-inferior; integrity holds.
* **CONDITIONAL GO**: the exchange is rare (fewer than 5) but every completed one raised or kept the
  best eighteen, nothing is harmed beyond the margins, and integrity holds. Reported as a safe
  conditional opportunity, with its frequency.
* **SWITCH OFF**: any completed exchange lowers the best eighteen by more than 0.15 *and* the
  cause is not a one-off; or the mean transaction change is not positive with 5 or more
  completed; or a horizon metric is beyond its margin with an interval wholly outside; or integrity
  fails. Then only the exchange (the plan, its listing and its purchase) is disabled, behind a
  documented constant, nothing else is weakened, and the report says the feature is **not
  delivered**.

The diagnostic seeds, the chaotic divergence after a first plan and the matched-world noise are not
a reason to move a margin after the fact. If the chaos makes the horizon metrics inconclusive, that
is reported with its interval and the decision rests on the transaction measure and integrity.
