# PLAYTEST16 — delegated squad management and transfer-market intelligence

> **Historical report.** Moved from `docs/APFM_PLAYTEST16_DELEGATED_SQUAD_AND_MARKET.md` by the repository reorganisation (see `docs/development/path-migration.md`). Commands, file names and results below are as they were when this report was written; they are kept unchanged as evidence.

Written for: the owner and the independent auditor of this mission.

Baseline `f8d09a8d1a1047d1ca139e08dd6d55421a87ccd0` on `apfm/main`. Driven only by the owner's native playtest with Real
Madrid. No 3D, no change to the M12 engine, no change to the financial law, no schema migration. **The native macOS
window was not operated in this mission**; screenshots are a headless browser on the page harness with mocked commands.

## 0. Verdict

| Area | Verdict | Reason |
|---|---|---|
| The reproduced defect (delegation strips the squad and cannot rebuild it) | **FIXED, GO** | five root causes found and removed (§2); 6/6 Real Madrid seeds end the summer with 24–25 registered (baseline 17–18) |
| Owner's existing save | **GO, with one thing to know** | continued from a copy it signs three forwards in January; the 13 players already sold are not restored (§4) |
| Selling and buying policies | **GO for effect; two weak spots** | stances separate cleanly on identical offers; in market runs flexible and balanced are not separable, and very firm sells nothing (§5) |
| Registration integrity and finances | **GO** | 0 clubs over 30, by registration or by commitments, in every snapshot of every run; a pre-existing 31st-senior hole in loans closed (§6) |
| Best-eleven strength at the richest clubs | **CONDITIONAL** | Real Madrid's season-end best eleven is 0.7 points **lower** than the baseline's (80.2 against 80.9); the squad is 25 deep instead of 18 and the best eighteen is equal (§3.2) |
| Two behaviour changes to know | **owner call** | a club under its preferred size now sells almost nobody on its own; a loan, your own included, needs a free senior place (§11) |
| Native owner acceptance | **NOT VERIFIED** | the owner's playtest is the next evidence |

## 1. What the owner met (reproduced)

Inputs, all copies; the originals were never opened for writing and their hashes are unchanged:
the installed FM24-derived world (`apfm-fm24-2026.json`, SHA-256 `7cec6bb4…1f7d`), `world.db`
(`36b6908c…439f7`) and the owner's Real Madrid save (`3aeb30bb…91ef`, game date 22 November 2026).

### 1.1 The save

| | value |
|---|---|
| Registered seniors | **17** |
| Places held for seniors out on loan | **12** (11 to Real Madrid Castilla or a smaller side, 1 to Fiorentina; rated 56–66, aged 19–21) |
| Seniors out on loan with no place held | 6 |
| Loaned in / unregistered / academy / owned | 0 / 0 / 35 / 70 |
| Pending purchases or loans (agreed, not completed) | none |
| **Usable senior places** | **1** |
| By position (count @ mean of the best) | GK 2 @ 78.0, DEF 6 @ 73.8, MID 7 @ 77.8, **FWD 2 @ 83.0** |
| Cash / transfer budget | 375.3 M / 269.4 M |
| Wage budget / bill | 5.08 M / 4.20 M a week; no pending fee or wage commitment |
| Delegation | all eleven duties delegated, none "ask me", Total authority; four staff proposals waiting; no player proposal |

The summer, read from the movement ledger: **13 sales for about 480 M** (Mendy, Oppong, Asencio, Fernández, Espí,
Huijsen, Dumfries, Endrick, Rodrygo, Diomande, Alexander-Arnold, Cucurella, Camavinga), one release, and **3 purchases
for about 383 M** (Timber, Rice, Saliba). No loan or free agent came in. The assistant also put Tchouaméni on the
transfer list and took him off again **every week**.

### 1.2 Why he could not get past about 19 seniors

**There is no limit of 19, and the screens were not stale.** The gate counts registered seniors, plus places held for
loan returns, plus agreed arrivals, against 30. In the save that is 17 + 12 + 0 = 29. At the opening of a career it
was **18 registered + 12 held = 30: no usable place at all, with eight first-team professionals left off the list**
(Dumfries 68, Huijsen 67, Mendy 64, Fernández 64, Asencio 64, Oppong 61, Endrick 69, Espí 66). No screen named the
held places, so the figure looked like a fixed ceiling.

### 1.3 Rejected recruitment opportunities (baseline, seed 1, first 200 days, instrumented and then reverted)

Of the candidates the baseline recruiter weighed in full:

| outcome | count |
|---|---|
| refused: **list full once held places are counted** (`squadFullHeld`) | **573** |
| refused: fee above the 60 % share one signing may take | 67 |
| refused: opening fee above the assistant's ceiling | 20 |
| refused: seller asking over 150 % of value | 8 |
| accepted as a target | 14 |

Earlier filters removed far more: on a typical search about 1 900 of 2 060 defenders were unknown to the club (no
scout report) and about 760 of 800 goalkeepers; 5–16 per group were on loan and 4–19 too old. **The knowledge filter is deliberate and was not changed.** The age and price
filters were not the cause.

## 2. Root causes

| # | Cause | Where | Fix |
|---|---|---|---|
| R1 | The opening registration held places for loanees **ahead of the club's own surplus**, so a reserve side imported as loans (Castilla) displaced better first-team players | `opening_registration::settle_club` | after the protected core and planned depth, places go **on merit**, own surplus and loan returns ranked together |
| R2 | For the **manager's** club every unregistered player counted as "surplus, costs nothing to lose" (the AI list review that would protect him never runs for it), so the assistant listed and sold exactly the players R1 left off | `ai_squad_sales::ranked_sellable_for` with `registration_review::deserves_a_place` | the assistant asks whether he is about to register him, or whether the manager has a say, before treating him as surplus |
| R3 | Each sale was judged alone; "the money could mend something" was enough, with no replacement, no group count and no squad size | `staff_system/delegation_offers.rs` | one squad plan and one `sale_leave` answer for offers and listing (§7) |
| R4 | Recruitment had no notion of squad size or depth, never re-registered anyone, never gave up a held place, used no free agent or loan, and opened at most one approach a visit | `staff_system/delegation_recruitment.rs` | §7 |
| R5 | Listing and delisting asked **different** questions (net loss under the assistant's reading against a neutral ranking): the weekly list/delist loop. It is still looping in the baseline continuation of the owner's save | `staff_system/delegation_listing.rs` | both ask `sale_leave` |

Found while fixing, and fixed:

* A loan, the manager's own included, **could register a 31st senior** (no place was asked on that path; pre-existing).
* The youth duty could promote a boy the manager had just sent back, or ask again for a promotion he had declined
  (pre-existing).

## 3. Before and after

Matched careers: the same seeds, the same world copy, every duty delegated under Total authority, 420 days, the real
daily turn. Baseline binary built from `f8d09a8d` and kept under its own name. 18 careers each side: Real Madrid seeds
1–6; Manchester City, Paris SG (wealthy), Osasuna, Genoa (middle), Valladolid, Lincoln City (constrained), seeds 1–2.
The harness is `season-harness/examples/playtest16.rs`.

### 3.1 Real Madrid, seed by seed

| seed | build | opening reg / held / unreg | summer bought / sold | registered after summer | GK/DEF/MID/FWD | best XI open > after summer > season end | best 18 after summer > end | season bought / sold | season end registered |
|---|---|---|---|---|---|---|---|---|---|
| 1 | base | 18/12/8 | 2/10 | 18 | 2/6/6/4 | 78.7 > 80.1 > 81.1 | 76.8 > 78.3 | 4/12 | 18 |
| 1 | new | 26/4/0 | 4/5 | 24 | 3/8/8/5 | 78.7 > 80.1 > 80.5 | 77.7 > 78.4 | 6/5 | 27 |
| 2 | base | 18/12/8 | 1/9 | 18 | 2/6/6/4 | 78.7 > 80.1 > 80.5 | 76.8 > 77.5 | 2/10 | 18 |
| 2 | new | 26/4/0 | 5/7 | 25 | 3/8/8/6 | 78.7 > 80.1 > 80.5 | 77.6 > 78.4 | 8/10 | 24 |
| 3 | base | 18/12/8 | 2/11 | 18 | 2/6/6/4 | 78.7 > 80.2 > 81.3 | 76.8 > 78.7 | 4/13 | 17 |
| 3 | new | 26/4/0 | 4/6 | 25 | 3/9/8/5 | 78.7 > 80.2 > 80.6 | 77.3 > 78.0 | 5/6 | 25 |
| 4 | base | 18/12/8 | 1/9 | 17 | 2/5/7/3 | 78.7 > 78.8 > 80.8 | 76.4 > 77.9 | 2/10 | 18 |
| 4 | new | 26/4/0 | 4/5 | 24 | 2/8/8/6 | 78.7 > 79.4 > 79.7 | 76.9 > 77.7 | 4/5 | 25 |
| 5 | base | 18/12/8 | 2/10 | 18 | 2/6/6/4 | 78.7 > 80.1 > 81.2 | 76.8 > 78.3 | 2/11 | 17 |
| 5 | new | 26/4/0 | 4/5 | 25 | 3/8/8/6 | 78.7 > 79.4 > 80.3 | 77.6 > 78.4 | 6/7 | 25 |
| 6 | base | 18/12/8 | 1/8 | 18 | 2/5/7/4 | 78.7 > 80.1 > 80.5 | 76.9 > 77.4 | 1/8 | 18 |
| 6 | new | 26/4/0 | 4/5 | 25 | 3/8/8/6 | 78.7 > 78.9 > 79.4 | 76.9 > 77.6 | 4/5 | 25 |

Best XI is a 1-4-3-3 by rating over registered seniors; a missing shirt counts as zero.

**The opening window of a wealthy club, seed 1** (July–15 September). New: Saliba (84, 98.1 M), Meret (77, 50.0 M),
Vicente (76, 7.8 M) and Asp-Jensen (69, 3.4 M) in; Cucurella, Fernández, Mendy, Espí and Asencio out for 76.5 M. Base:
Saliba (84, 98.1 M) and Carmona (71, 40.8 M) in; ten players out for 208 M, among them Endrick, Cucurella, Dumfries,
Díaz and Huijsen. Across clubs, the new build averages 4.2 (Real Madrid), 5.0 (City) and 5.0 (Paris SG) summer
purchases.

### 3.2 All clubs (means)

| club | build | summer bought | summer sold | registered after summer | season end | forwards | XI end | best 18 end | spent M | income M | cash end M | wage ÷ budget | sales never replaced | median days to replace |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| Real Madrid | base | 1.5 | 9.5 | 17.8 | 17.7 | 3.8 | 80.89 | 78.02 | 239 | 307 | 414 | 0.88 | 43/64 | 178 |
| | new | 4.2 | 5.5 | 24.7 | 25.2 | 5.7 | 80.18 | 78.09 | 185 | 96 | 245 | 0.91 | 14/38 | 94 |
| Manchester City | base | 3.0 | 8.0 | 17.5 | 18.0 | 3.5 | 78.27 | 75.19 | 290 | 408 | 484 | 0.85 | 10/20 | 41 |
| | new | 5.0 | 5.5 | 25.5 | 25.5 | 6.0 | 78.68 | 76.31 | 398 | 390 | 339 | 0.95 | 8/21 | 5 |
| Paris SG | base | 5.5 | 12.0 | 20.0 | 21.0 | 5.0 | 77.68 | 75.31 | 318 | 250 | 252 | 0.83 | 6/27 | 40 |
| | new | 5.0 | 6.0 | 25.0 | 24.5 | 6.0 | 77.36 | 75.84 | 114 | 72 | 265 | 0.87 | 8/22 | 54 |
| Osasuna | base | 3.5 | 7.5 | 19.5 | 19.5 | 7.0 | 70.86 | 69.56 | 68 | 76 | 91 | 0.85 | 6/21 | 183 |
| | new | 4.5 | 3.0 | 23.5 | 24.0 | 6.0 | 71.45 | 70.38 | 30 | 26 | 78 | 0.85 | 7/11 | 184 |
| Genoa | base | 1.0 | 15.0 | 18.0 | 18.0 | 4.0 | 70.27 | 68.56 | 20 | 25 | 58 | 0.83 | 52/61 | 200 |
| | new | 0.0 | 8.0 | 25.0 | 25.5 | 6.0 | 70.04 | 68.64 | 6 | 16 | 62 | 0.87 | 37/46 | 177 |
| Valladolid | base | 6.5 | 10.0 | 23.5 | 23.5 | 6.0 | 68.09 | 66.69 | 22 | 24 | 17 | 0.81 | 13/25 | 26 |
| | new | 6.0 | 9.0 | 24.5 | 25.0 | 6.0 | 68.19 | 66.66 | 18 | 22 | 20 | 0.77 | 9/26 | 19 |
| Lincoln City | base | 5.0 | 8.0 | 23.0 | 22.0 | 6.0 | 66.13 | 64.66 | 7 | 12 | 14 | 0.55 | 7/25 | 169 |
| | new | 5.5 | 7.5 | 25.0 | 25.0 | 6.0 | 65.59 | 64.16 | 3 | 3 | 9 | 0.53 | 4/18 | 46 |

Registration violations (clubs of the whole world over 30 by registered seniors / by full commitments, maximum over
every snapshot): **0 / 0 before and after**.

Reading it honestly:

* Every delegated club now keeps a squad of about 25 with five or six forwards. The baseline shrank every club but the
  smallest.
* **Best XI is not uniformly better.** Real Madrid (−0.7), Paris SG (−0.3), Genoa (−0.2) and Lincoln (−0.5) end lower;
  City (+0.4), Osasuna (+0.6) and Valladolid (+0.1) higher. The baseline's gain at big clubs was bought by selling
  nine or ten players and spending the proceeds on one or two stars, with seventeen seniors left.
* **Genoa bought nobody in the summer** in the new build: it opens with a long list and fills from its own players.
* Real Madrid ends with less cash (245 M against 414 M) because it sells far less: 96 M of sales against 307 M, and
  185 M of purchases against 239 M.

### 3.3 Squad quality by position, arrivals by route

Real Madrid, seed 1: count @ mean rating of the best (2 keepers, 8 defenders, 6 midfielders, 5 forwards).

| point | build | GK | DEF | MID | FWD |
|---|---|---|---|---|---|
| opening | base | 2 @ 78.0 | 5 @ 74.2 | 7 @ 76.2 | 4 @ 78.8 |
| | new | 2 @ 78.0 | 11 @ 71.2 | 7 @ 76.2 | 6 @ 76.8 |
| day 90 | base | 2 @ 78.0 | 6 @ 75.8 | 6 @ 76.0 | 4 @ 78.8 |
| | new | 3 @ 81.5 | 8 @ 72.6 | 8 @ 77.0 | 5 @ 77.0 |
| season end | base | 2 @ 78.5 | 6 @ 77.2 | 7 @ 79.2 | 3 @ 81.3 |
| | new | 3 @ 81.5 | 10 @ 74.8 | 9 @ 78.0 | 5 @ 78.2 |

A mean over more players includes weaker ones; the baseline's higher defender and forward means are over fewer men.

Over all 18 careers (420 days): senior free-agent arrivals 1 (base) and 2 (new); **no incoming loan was agreed in
either**; academy-to-senior moves 9 and 23; unregistered-to-senior 0 and 5. Every agreed purchase had completed by the
season-end snapshot (no pending purchase left, either build). The loan route is covered by tests, not by these careers.

### 3.4 Failed and blocked negotiations (all 18 careers, history lines)

| cause | base | new |
|---|---|---|
| bid or talk could not be made | 18 | 25 |
| player refused | 0 | 2 |
| need had gone | 5 | 2 |
| accepted sale could not be completed (floor, buyer's means, player's refusal) | 56 | 14 |
| counter refused by the buyer | 1 | 0 |
| **new line:** no usable place (at most monthly) | — | 60 |
| **new line:** searched and found nobody, with counts (at most monthly) | — | 32 |

The last two are the transparency the owner asked for, not new failures: the baseline stayed silent in the same
situations (§1.3).

## 4. The owner's save, continued from a copy (240 days)

| | baseline | new |
|---|---|---|
| January window | Díaz sold; two left-backs bought, one resold the same month; **forwards stay at 2** | **Olise (82, 89 M), Soriano (68) and Bardghji (71) signed**; two academy forwards sold |
| Held places | 12 throughout | three Castilla places given up (Diego, Álvaro Ginés, Fettal), each as a signing needed one |
| Vinícius offer (132 M) | refused by the squad floor only | refused: kept until replaced |
| Registered / forwards on 20 February | 17 / 2 | 20 / 5 |
| Best XI on 20 February | 73.6 | 80.9 (most of the gain is the empty third forward shirt filled) |
| Transfer budget left | 223 M | 155 M |
| Tchouaméni | listed and delisted weekly into February | delisted on 26 November, never listed again |
| 20 July 2027 (loans ended) | 18 registered, XI 79.1 | 25 registered (GK 3, DEF 8, MID 8, FWD 6), XI 80.3 |

What an existing career does **not** get: the players already sold stay sold, and the opening registration is never
re-run on a save. The twelve held places stay until the manager gives them up (now possible, §8) or the assistant
needs one in an open window.

## 5. Negotiation policies

### 5.1 Identical offers, same day, same buyer

Every registered senior is offered for in turn, each on its own copy of the career, with only the selling duty
delegated; the buyer is given room and money so that only the seller's answer varies. Replacements required first (the
default).

**Real Madrid** (26 seniors; number sold @ mean price as % of market value)

| stance | 85 % | 95 % | 105 % | 120 % | 140 % | 180 % |
|---|---|---|---|---|---|---|
| flexible | 9 @ 93 | 9 @ 94 | 9 @ 104 | 11 @ 119 | 11 @ 139 | 11 @ 179 |
| balanced | 7 @ 99 | 9 @ 98 | 9 @ 104 | 11 @ 119 | 11 @ 139 | 11 @ 179 |
| firm | 0 | 0 | 9 @ 118 | 9 @ 119 | 11 @ 139 | 11 @ 179 |
| very firm | 0 | 0 | 3 @ 123 | 9 @ 126 | 9 @ 139 | 11 @ 179 |

**Osasuna** (23 seniors)

| stance | 85 % | 95 % | 105 % | 120 % | 140 % | 180 % |
|---|---|---|---|---|---|---|
| flexible | 4 @ 97 | 4 @ 94 | 6 @ 104 | 6 @ 119 | 6 @ 139 | 6 @ 179 |
| balanced | 2 @ 100 | 4 @ 101 | 4 @ 104 | 6 @ 119 | 6 @ 139 | 6 @ 179 |
| firm | 0 | 0 | 4 @ 120 | 4 @ 119 | 6 @ 139 | 6 @ 179 |
| very firm | 0 | 0 | 0 | 4 @ 131 | 4 @ 139 | 6 @ 179 |

At 180 %, 15 of Real's 26 are still kept: with replacements required first, no price sells a needed player early.

### 5.2 Market careers (first 100 days)

Real Madrid, seeds 1–3: sold / mean fee as % of value / bought / mean fee paid / spent / registered / best XI.

| policy | sold | fee % | bought | paid M | spent M | registered | XI |
|---|---|---|---|---|---|---|---|
| flexible | 5.0 | 91 | 3.7 | 46 | 160 | 25.0 | 79.9 |
| **balanced (default)** | 6.0 | 91 | 4.3 | 36 | 152 | 24.7 | 80.1 |
| firm | 3.7 | 110 | 2.7 | 35 | 94 | 25.0 | 79.2 |
| very firm | **0.0** | — | 1.0 | 7 | 7 | 27.0 | 78.8 |
| buying economical | 5.3 | 91 | 4.3 | **24** | 101 | 25.0 | 78.7 |
| buying ambitious | 4.7 | 93 | 3.3 | **51** | 165 | 24.7 | 79.4 |
| replacements **not** required first | 7.3 | 92 | 3.7 | 22 | 75 | **22.3** | 79.3 |
| preferred size 22 (seed 1) | 7 | 93 | 3 | 23 | 69 | **22** | 78.9 |
| preferred size 28 (seed 1) | 2 | 90 | 3 | 27 | 82 | **27** | 78.8 |

City (seeds 1–2): flexible sells 5.0 at 92 %, balanced 5.5 at 90 %, very firm none. Osasuna: 3.0 / 3.0 / none.

Limits of this evidence:

* **Flexible and balanced are not separable in market runs** at three seeds; only the identical-offer table separates
  them.
* **Very firm sells nothing in a summer of AI offers**: AI clubs seldom bid above value and refuse its counters. It
  does sell to unusually high bids (§5.1). If the owner wants it to trade occasionally, its figures need softening.
* **Ambitious pays more per signing and signs fewer; its best XI was not higher** than balanced (79.4 against 80.1).
  Places and pacing, not price, bind at Real Madrid.

## 6. Registration capacity

* One projection, `ofm_core::senior_places`, built from the gate's own predicates (tested equal to it): registered,
  loaned in, each promised place with player, reason, other club and date, places given up, unregistered players,
  academy, usable places.
* **Audit of reservations:** none is counted twice; none is stale (each ends with its loan). They were **unnecessarily
  retained**: an opening promise to a reserve-side loanee outranked a better first-team player (R1).
* The manager may **give up** or **take back** a return place, after being told the consequence (he comes home
  registered if a place is free that day, otherwise off the list). An agreed purchase or loan is a commitment to another
  club and cannot be given up.
* Registration stays 30. **Loans now ask for a place on every route** (the manager's own loan command could register a
  31st senior before).

## 7. How delegation decides now

* **Squad plan** (`delegation_plan.rs`): from the preferred size (20–30, default 25; 25 is 3/8/8/6), counting agreed
  arrivals and departures, loans ending within 60 days, contracts being let run out and injuries of 60 days or more.
* **Before buying:** register a useful unregistered player; promote an academy player who is good enough (youth duty
  delegated); in an open window, give up the held place of a loanee who would be a fringe player (alone only under Total
  authority, otherwise proposed).
* **Buying:** badly short groups first, then groups under target, then upgrades; transfers, scouted free agents, and a
  loan for a badly short group. Six new approaches a month and three open talks when badly short, otherwise three and
  two. Shortlist 30 (was 10), two years' more age allowance when badly short, no more 27-senior stop. Knowledge rules
  unchanged: no unscouted player is read.
* **Selling:** a spare player, or one whose equal is already in, may go. A first-team or core player (or one whose group
  would be short) is kept until his replacement is in. He goes first only if a replacement can really be had **and** his
  contract is being let run out, or the manager has switched "replacements first" off (then one hole at a time), or the
  books force a sale (debt or wage bill over budget, which also needs no replacement).
* **The manager's hand is respected:** a player he moved, declined or took a place back for is left alone for months,
  and is not sold as surplus meanwhile.
* **Policies** change prices only (`delegation_stance.rs`). Balanced buying is exactly the old figures (95 % opening,
  110 % ceiling, 150 % overpriced, 60 % share, 5 rounds); balanced selling the old thresholds. Existing careers read as
  balanced, 25, replacements first (`#[serde(default)]`; the delegation state is stored as JSON: **no SQL migration**).

## 8. Player-facing changes

* **Senior registration** summary on Squad, Youth Academy and Transfers, with the places listed on demand and the
  actions above; the academy's "no place" notice leads to it.
* **Market policy** card on the Staff management screen: selling, buying, preferred size, replacements first.
* **Recruitment status** on Staff and Transfers: planned against preferred size by group, priorities, talks, money,
  places, why nobody new is approached, and the last search's refusal counts. History lines are the existing delegation
  log.
* **Promotion to the senior squad from the player profile and the squad menu** for academy players (the academy screen
  already had it; its refusal is only ever "on loan" or "no place", advice never blocks). Return to the academy was
  already there for eligible players. A promotion changes only the registration: contract, training and tactics are
  untouched.
* 87 new strings in all 12 locales. Delegation history now shows wages as money, dates in the player's language and
  positions by name.

Screenshots (page harness, mocked commands, fictional generated career; **not** the native window):
`~/apfm-scratch/playtest16/shots/` — Transfers, Squad, Youth Academy and Staff at 1440×900 (light English, dark French)
and 960×640 (dark German). 11 of 12 clean; the one finding, the academy squad table running past the edge at 960 px in
German, is also present on the baseline (`shots_base/`).

## 9. Reviews and regression evidence

| | outcome |
|---|---|
| `i18n-auditor` | P1 loan proposals showing `{{role}}`/`{{gain}}`; free-agent re-proposal with empty slot; raw dates and wages in history; Turkish register; Indonesian and Spanish wording: **all fixed**. Advisory left: no plural forms in two summary lines |
| `ui-accessibility-reviewer` | focus lost in the registration card; the academy link not opening it; silent read failures; disabled buttons without a reason; unannounced results; policy controls dropping focus; nested label; length and design-system membership: **fixed** |
| `ofm-architecture-reviewer` | 3 high (a left-alone player sold as surplus; youth duty undoing the manager; approved loan registering a 31st), 5 medium, minors: **fixed** with tests |
| `ofm-test-reviewer`, `ofm-dedup-reviewer` | **not run** |
| Fix removed one at a time in a disposable worktree | **16 of 16** named tests fail without their fix; worktree clean afterwards. The two tests added after that run (shut window, youth standard) were seen failing before their fix |
| Scope of the reviews | the three reviewers read the tree at `2e4dbac9`; **later fixes were not re-reviewed** |
| Further defects found by the studies, fixed and re-measured | the held-place rule leaving City blocked with 8 promises; balanced figures stricter than before; an exceptional offer selling a key player despite "replacements first"; departures piling up without it; seven places given up on the owner's save in a shut window |

Existing tests changed, because the behaviour changed on purpose (no assertion was weakened):

* delegation scenarios that intend a 20-man squad now say so (`preferred_squad_size = 20`, replacements not required
  first); one recruitment scenario's "no need" squad was filled to 25;
* `delegation_90_days` (generated club of about 21 seniors): its manager is content with 20. Under the default of 25 the
  assistant sold nobody there in 90 days and signed one player, so the sell-and-replace chain the file exercises never
  arose. All six tests pass with their assertions unchanged;
* `fm24_loans`: the FM24 club it borrows with (Lens) opens with its thirty places taken, so these loans were registering
  a 31st senior. The tests now assert that refusal, give up one held place and borrow;
* one `transfers_tests` loan case's 35-senior borrower was given free places; the academy menu test now expects
  promotion.

The first run of the final gates failed those six harness tests (three in each file, default and MCP alike); they had
not been run earlier in the mission.

## 10. Long careers and gates

### 10.1 Delegated careers over two seasons and into the third (measurement tool, 1 100 days)

| career | build | end of season 1: registered / held / best XI / best 18 / GK-DEF-MID-FWD | end of season 2 |
|---|---|---|---|
| Real Madrid, seed 1 | base | 18 / 12 / 81.1 / 78.3 / 2-6-7-3 | 23 / 0 / 80.9 / 78.8 / 2-7-10-4 |
| | new | 27 / 3 / 80.5 / 78.4 / 3-10-9-5 | 26 / 0 / 80.4 / 78.6 / 3-9-9-5 |
| Real Madrid, seed 2 | base | 18 / 12 / 80.5 / 77.5 / 2-6-6-4 | 23 / 0 / 80.2 / 77.7 / 3-7-8-5 |
| | new | 24 / 3 / 80.5 / 78.4 / 3-8-8-5 | 25 / 0 / 80.1 / 78.0 / 3-8-8-6 |
| Manchester City | base | 18 / 12 / 78.4 / 75.3 / 2-7-5-4 | 26 / 0 / 79.0 / 77.3 / 2-8-8-8 |
| | new | 25 / 2 / 79.2 / 76.7 / 3-10-6-6 | 27 / 0 / 80.1 / 78.0 / 2-10-8-7 |
| Osasuna | base | 19 / 6 / 70.4 / 69.1 / 2-6-5-6 | 20 / 0 / 72.4 / 70.8 / 2-7-6-5 |
| | new | 24 / 4 / 71.5 / 70.3 / 2-8-8-6 | 26 / 0 / 73.3 / 72.4 / 3-9-7-7 |
| Valladolid | base | 25 / 4 / 67.6 / 66.2 / 4-7-8-6 | 26 / 0 / 68.5 / 67.2 / 4-7-8-7 |
| | new | 26 / 2 / 68.5 / 66.9 / 3-7-9-7 | 26 / 0 / 68.7 / 67.7 / 3-6-9-8 |

No club of any world over 30 in any snapshot. Group balance drifts over seasons (City 2 keepers and 10 defenders in
season 2): the plan steers buying and selling but does not force sales down to its targets.

### 10.2 The full simulated world, three seasons (`career10`, FM24 world, Real Madrid delegated, seeds 59 and 83)

| | base 59 | new 59 | base 83 | new 83 |
|---|---|---|---|---|
| clubs over 30 (registration or commitments), seasons 1–3 | 0 | 0 | 0 | 0 |
| save, discard and reload identical at every season end | yes | yes | yes | yes |
| **at the opening:** registered seniors / held return places | 5 239 / 1 243 | 5 639 / 843 | 5 239 / 1 243 | 5 639 / 843 |
| at the opening: all commitments / places left to recruit into | 6 482 / 718 | 6 482 / 718 | 6 482 / 718 | 6 482 / 718 |
| held loan-return places after season 1 | 1 235 | 844 | 1 238 | 838 |
| registered seniors after season 1 | 5 684 | 6 054 | 5 681 | 6 043 |
| clubs in debt, seasons 1 / 2 / 3 | 3/10/10 | 5/11/9 | 4/10/9 | 5/8/8 |
| median wage ÷ budget, season 3 | 0.98 | 1.00 | 0.99 | 1.00 |
| verdict (`econ_verdict`) | PASS | PASS | PASS | PASS |
| AI wage rises the observer cannot attribute (FINAL15.1 §B.3 residue) | 4 | 5 | 7 | 6 |

The opening rule (R1) changes AI clubs too, by exactly 400 places across the 240-club world: 400 more own players are
registered and 400 fewer places are held for loan returns, with the total commitments and the room to recruit
unchanged. Debt and wage ratios stay within the run-to-run spread; the median wage ratio is 0.01–0.02 higher in
season 3.

### 10.3 Gates

All on macOS. `APFM_WORLD_JSON` was the scratch FM24 world used by earlier acceptances and `APFM_WORLD_DB` a
byte-identical copy of the owner's `world.db`.

| gate (tree `ffb8f54f`) | result |
|---|---|
| `cargo fmt --all -- --check` | clean |
| `cargo clippy --locked --workspace --all-targets -- -D warnings` (default, and `--features mcp`) | exit 0, both |
| `cargo test --locked --workspace --no-fail-fast` | **6 069 passed, 0 failed**, 168 ignored, 183 binaries |
| the same with `--features mcp` | **6 157 passed, 0 failed**, 168 ignored, 183 binaries |
| `cargo test --locked -p fm24-adapter -- --ignored` (source-backed) | **16 passed, 0 failed** |
| `npm test` | 3 677 passed, 10 skipped (the real-replay cases) |
| `npm test` with `APFM_REAL_REPLAY` (FINAL15.1's managed replay) | **3 687 of 3 687, none skipped** (run on the same frontend sources) |
| `npm run build` / `lint` / `format:check` / `knip` | exit 0 each (Biome 2.5.5 from `node_modules`; lint prints 5 informational notes) |
| `vitest run src/i18n` | 10 files, 37 tests |
| `data8_opening_registration` (source-backed measurement, seeds 1–3, run at `45ad66a7`; production code identical) | pass: 0 clubs over 30, no player lost, no contract, wage or value changed |

After `ffb8f54f` one test was added (`731b9e1c`, the automatic loan route). On that tree: format check, both clippy
passes and `cargo test -p ofm_core` (3 981 passed, 0 failed, 18 ignored) were run; the full workspace suites were not
repeated.

Not run: the Linux MCP end-to-end suite (needs an X server), `ofm-test-reviewer`, `ofm-dedup-reviewer`, the native
application.


## 11. Unresolved limitations

* **Native acceptance not done.** The macOS app was not rebuilt in this mission; the bundle on disk is FINAL15.1's.
* **A club under its preferred size lets almost nobody go** on the assistant's own account: every group is under its
  target, so no player counts as spare. It sells through replacements already in, contracts being let run out (or
  replacements not required first, with a real path), and books in trouble. A manager who wants to trim should lower the
  preferred size or sell by hand.
* **Your own loans now need a free senior place** (the registration card shows which promise to give up). The refusal
  sentence is the existing squad-full one and does not name that route.
* Best XI at some rich clubs is slightly lower than the old, asset-stripping behaviour (§3.2).
* Very firm barely trades; ambitious buying does not raise the XI; flexible is not visibly different from balanced in
  market runs (§5.2).
* A senior out on loan whose contract expires is released at the rollover: nobody renews him while he is away
  (pre-existing, both builds: Real Madrid loses several Castilla players that way). P2.
* Free agents are rarely signed by delegation (the club has to have them scouted) and **no study career agreed an
  incoming loan**: the loan route has tests for its proposed and automatic paths, but no career evidence.
* No MCP tools for the four new commands.
* A manual lineup, tactic or training change is handled as before; promotion does not add a player to a training group.
* Functions already over the length ceiling grew by a few lines (`make_loan_offer`, `StaffManagementPanel`, the staff
  recruitment duty); no new function exceeds it.
* Linux MCP end-to-end suite not run (needs an X server).

## 12. Commits and artefacts

| commit | what |
|---|---|
| `f8d09a8d` | baseline (FINAL15.1) |
| `459b29ad` | feat(delegation): one squad plan for buying, selling and the academy; negotiation policy; senior-place projection |
| `e6c95134` | fix(delegation): balanced buying keeps the old figures; a held place gives way to a squad that is short unless its loanee would play |
| `4cbc1a16` | feat(ui): negotiation policy, the senior list place by place, recruitment status, promotion from the player profile |
| `0fc50e92` | fix(delegation): a funded upgrade also earns a fringe loanee's held place; study modes for saves and offers |
| `2e4dbac9` | docs: senior places, the delegated squad plan and the market policy commands |
| `cf8e0c65` | fix(delegation,ui): review findings — proposal reasons and history figures readable, registration card keeps the keyboard |
| `266c146e` | fix(delegation): architecture review — leave the manager's players alone, never a thirty-first senior, ask once per gap |
| `49e08c8c` | fix(delegation): secure replacements holds whatever the price; without it, one hole at a time; very firm stays sellable; collapsible status on Transfers |
| `45ad66a7` | fix(delegation): a held place is given up only when the recruiter can use it; a youngster fills a gap only if good enough |
| `ffb8f54f` | test(harness): the FM24 loan scenarios make room before borrowing; the 90-day delegation world's manager is content with twenty |
| `731b9e1c` | test(delegation): the automatic loan route borrows for a hole nothing can be bought for |
| (this document) | `docs: PLAYTEST16 — delegated squad and market` |

The full gates ran on `ffb8f54f`; after it come one added test (`731b9e1c`) and this document.

| artefact (outside the repository, under `~/apfm-scratch/playtest16/`) | |
|---|---|
| `owner_orig_copy/` (read-only), `inspect/`, `save_BASE/`, `save_CAND/` | the save copies and continuations |
| `baseline/`, `cand3/`, `policy/`, `offers/`, `analysis.md` | study logs and tables |
| `trace.err` | the baseline recruitment trace |
| `careers/` | the three-season careers |
| `shots/`, `shots_base/`, `mutation.log` | screenshots and the fix-removal run |
| `bin/` | the baseline and candidate binaries, each under its own name |

Reproduce: `APFM_WORLD_JSON=<world> cargo run --release -p season-harness --example playtest16 -- run fm-c-1113 1 420 <out>`;
`… continue <copy of a saves folder> <save id> 240 <out>`; `… offers fm-c-1113 1 <out>`.
