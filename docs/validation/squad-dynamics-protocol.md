# DYNAMICS27 experimental protocol (written before any candidate result)

Committed before the psychology study was run. The results are in
[squad-dynamics-and-match-psychology.md](squad-dynamics-and-match-psychology.md). Any change to this
protocol after results are read is listed there as a deviation.

## Model under test

Frozen constants at the time of writing: morale part ±0.5 outside 45..80 (full at 15 and 100),
cohesion -0.45..+0.15, talk ±0.5, sum held to ±1; engine span 8 % on decisions and composure (and
teamwork in the classic engine). Neutral baseline: `c64204f2` (before the mission).

## Study 1: direct match effect (paired, common random numbers)

The same fixture, same seed, same squads and tactics; only the mindset of one side differs. Fixtures
are drawn from generated gate worlds (England two tiers, Portugal, Argentina), both sides of each
fixture taken as the treated side, so home and away, strong and weak are both covered.

Arms (treated side; the other side neutral):

| Arm | Treated side |
|---|---|
| neutral | 0 (control) |
| up | every player +100 |
| down | every player -100 |
| talk+ | every player +50 (a talk everybody took well) |
| talk- | every player -50 |
| leader | only the highest-standing starter +100 |
| fringe | only the lowest-standing starter +100 |
| tired | every starter's condition 25 points lower (scale reference, not psychology) |
| better | every starter's mental and technical attributes +8 (scale reference) |

Sample: classic engine at least 4,000 fixture-sides per arm; the managed 2D engine at least 600
fixture-sides for neutral, up, down and talk+.

Primary metric: paired difference from neutral in the treated side's goal difference per match;
secondary: win, draw and loss probability, goals for and against, shots, cards. 95 % confidence
intervals from the paired differences.

Criteria:

1. **Neutral identity.** A neutral mindset produces the same report as the unmodified input
   (score, events, stats) on every fixture.
2. **Direction (classic).** up > neutral > down in goal difference, with the 95 % interval of up and
   of down excluding zero.
3. **Bound.** |Δ win probability| of up and down at most 12 percentage points; no arm produces a
   treated side that wins more than 95 % or less than 5 % of equal-strength fixtures.
4. **Scale.** |Δ goal difference| of talk+ is smaller than that of tired and of better.
5. **Individual.** |Δ| of leader and fringe is at most half |Δ| of up.
6. **2D engine.** up > down in goal difference; if the interval of up − down includes zero at the
   sample above, that is reported as not detected rather than the sample being grown.

## Study 2: aggregate football (natural play, before against after)

The same generated gate worlds, the whole career turn (every match by the classic engine, as in
unattended careers), `c64204f2` against the candidate, each seed for 3 seasons. Development seeds
1..8; holdout seeds 901..908, run once after the model is frozen.

| Metric (per season, all matches) | Non-inferiority margin (candidate − baseline) |
|---|---|
| goals per match | ±0.10 |
| home win share | ±2.0 points |
| draw share | ±2.0 points |
| share won by 3 or more | ±1.5 points |
| shots per match | ±3 % |
| yellow cards per match | ±5 % |
| red cards (dismissals) per match | ±15 % |
| injuries per match | ±10 % |
| standard deviation of league points (per division) | ±8 % |
| share of senior players at morale > 80 at season end | ±5 points |
| share of senior players at morale < 45 at season end | ±5 points |

A metric passes when the 95 % interval of the seed-paired difference lies inside its margin.
Margins are set from the sampling noise of 3 seasons × 8 seeds and the size of change earlier
balance missions treated as material; a failure is reported and the model not widened to pass it.

The 2D engine's aggregates under natural mindsets are compared with neutral ones on at least 600
fixtures (paired, same margins for goals, home share, draws, cards, injuries).

## Study 3: what speaking is worth

The talk reaction model over the squads of the study worlds: the mean mindset contributed by a talk
whose option is apt, plain, misjudged, and chosen at random, with its spread. Criterion: a random
choice is worth no more than +0.05 of a mindset on average (using the interface is not itself an
advantage); apt words are worth more than misjudged ones.

## Seeds

Development: world seeds 1..8 (study 2) and fixture worlds 1..4 (study 1). Holdout: world seeds
901..908 (study 2) and fixture worlds 951..954 (study 1), unread until the model is frozen and then
run once.

## Amendment: the long horizon (written after the holdout)

The three-season study passed, but ten seasons of the imported world, seeds 1 to 8 paired against
`c64204f2`, showed a slow drift: the share of senior players below 45 morale +4.8 points
[+1.7, +7.9] and matches won by three or more +1.2 points [+0.3, +2.0] at the tenth season. A weaker
mind loses more, and losing lowers morale. This protocol had no long-horizon study, which was its
gap.

Criteria, written before any variant was run: the 95 % interval of the seed-paired difference
(candidate minus `c64204f2`, ten seasons of the imported world) lies inside the margin, both at the
tenth season and as the mean of the ten, for the share of morale below 45 (±5 points), above 80
(±5 points), matches won by three or more (±1.5 points), goals per match (±0.10) and the spread of
league points (±8 %). Development seeds 1 to 8; variants: D, morale weight 0.25 to 0.15; E, lower
edge of the calm band 45 to 35. Among variants that pass, the one with the smaller change in the low
morale share. The chosen model is then read once on seeds 9 to 16, and the three-season study once
more on fresh generated seeds 965 to 996.
