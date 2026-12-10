# Delegated recruitment and manager interactions (PLAYTEST24)

Written for: the owner and the independent auditor of this mission.

Baseline `4f72bbc18053fcabc255eb1756e45549bb1c42f3` on `apfm/main`; engine pin `apfm-match-lab` `06d59fb17a69223f52f71f04fa9e4324321fc4a3` (unchanged, resolved from `Cargo.lock`). No 3D, no change to the match engine, no change to the financial law, the continental draw, registration or competitive balance. **The native macOS window was not operated in this mission.**

## 0. Verdicts

| Area | Verdict | One line |
|---|---|---|
| Ambitious + Firm recruitment | **CONDITIONAL GO** | the owner's "nothing happened" is **not** a reproduced engine defect (§1); the stronger sporting ambition asked for is built and measured (§2), with small effects where no better player exists |
| Squad meetings | **GO (automated), owner playtest required** | §4 |
| Pre-match talks | **GO (automated), owner playtest required** | career effect only; the engine reads no morale (§3.3) |
| Half-time talks | **CONDITIONAL GO** | works in the classic live flow and in the managed 2D match; a career effect only, said so on screen |
| Post-match talks | **GO (automated), owner playtest required** | §4 |
| Press conferences | **GO (automated), owner playtest required** | the exploit in the old path is closed (§3.2) |
| Psychology integrity | **GO** | nine removal checks, each caught by its named test (§5) |
| Season rollover | see §6 | |
| Automated acceptance | see §7 | |
| Local package | see §8 | |

**Native acceptance of every new feature is still the owner's playtest.** Nothing here was seen in the native window: screenshots, where taken, come from the browser page harness with a mocked backend.

## 1. What the owner met (A1)

The brief said the owner's club might not be Real Madrid. It is not.

### 1.1 The save

Inputs were copies (hashes recorded before and unchanged: `owner_original_hashes.txt` in the evidence directory). World `apfm-fm24-2026.json` revision **11**, SHA-256 `678718d7…5e72`.

| | the owner's current save |
|---|---|
| Club | **FC Bayern München** (not Real Madrid); game date 31 October 2026; transfer window **closed** until 1 January |
| Delegation | **Approval** mode, every duty delegated with "ask me" on major steps; **transfer-fee ceiling 0** (every signing is a proposal, never an act) |
| Market policy | buying **Ambitious**, selling **Very firm** (not "Firm"), preferred squad 28, replacements first on |
| Squad | 22 registered seniors, 1 held place, 7 usable places |
| Offers received | 13 offers for Kimmich, Laimer, Davies, Brown, Stanišić (the most 122 M); all answered "keeps a starter" |
| Recruitment | 15 approaches opened between 18 July and 25 September; one proposal lapsed unanswered; the assistant's digest of waiting proposals reached the inbox 49 times (5 to 10 waiting at a time) |

### 1.2 What "no purchases or sales" was

Reproduced on fresh revision-11 Bayern careers with the same settings, 420 days, baseline binary:

| Run | Movements |
|---|---|
| Owner's settings, **proposals never answered** | **0**: a no-place gate at the opening (22 registered + 8 held return places = 30), then every step waits for a yes |
| Owner's settings, proposals answered yes each day | 6 arrivals (Burger, Demirović, Karazor, Dahmen, Sander, Skov); no sales |
| Ambitious + Firm, Total authority | 4 arrivals in the first summer, 8 departures |

So it is **three ordinary behaviours stacked**, not a deadlock: Approval mode with a zero ceiling turns every signing into a proposal that lapses after 35 days; **Very firm sells nothing** by design (documented in the PLAYTEST16 report; 13 offers refused with "keeps a starter"); and the window was shut. The funnel at weekly resolution (`P24|funnel` lines) shows the phases: `noPlace` until a held place is given up (itself a proposal), then talks, then agreed deals waiting for registration.

What was real, and is fixed:

1. **The status could not say any of this.** It listed positions and counts, never the policy in force, never "waiting for your answer", never "searched and found nobody better".
2. **Ambition changed prices only.** `delegation_search::wants` generates a want only for a hole in numbers or for a slot *below the club's own standard*; the upgrade search is also switched off once the squad is within two of its preferred size. A club whose eleven is level (an elite squad) has no weak slot, so *Ambitious* looked for nobody. This is the confirmed mechanism behind "Ambitious does nothing" for a strong squad. (Where a club has real needs, ambition already worked: see the Total-authority row above.)
3. **A better player the list had no place for was thrown away.** `bid_is_possible` refuses a bid on a full list, so a worthwhile upgrade was recorded as "not possible" and never pursued, and the give-up-a-held-place step that exists for holes was never reached for upgrades.
4. **The log buries the answer.** 75 "scout sent" and 20 "shortlisted" lines in the last 120 entries of the owner's capped history pushed every recruitment line out. Not changed (see §9).

Not found: stale reservations, unreachable ceilings, or a circular wait of recruitment on a sale. The deadlock scenario (very firm seller, replacements first, a list full of promises) is a test (§2.3), and it passes only because of the fix in (3).

## 2. Ambition as a sporting strategy (A2, A3)

### 2.1 What changed

* **An ambitious buyer scans beyond needs**: every group not already in hand, forwards first, up to 30 including four over the preferred size. A candidate has to add **twice the ordinary floor** (about 2.6 rating points across the eleven; `AMBITION_MIN_GAIN`), repay his price by the club's own appetite, be known to the club (no hidden knowledge), be willing, and fit the money and wage room. Among several, the best deal by gain less price is taken.
* **On a full list** the target is kept and room is made by the means that already existed: a fringe loanee's held return place, given up alone under Total authority and **proposed** otherwise; never a protected player, never a place the manager took back, never a player sold to make room. Without a usable place the status says it is waiting for one.
* **Economical and Balanced are unchanged**: balanced+balanced careers are identical to the baseline in all 21 matched runs (§2.3).
* **The status** (`recruitment_status`) now carries the buying and selling policy in force, the phase (one of ten, always one), signings and offers waiting for the manager, and the exact causes of a search (nobody better / not worth the price / unaffordable / unwilling / not possible). The Staff and Transfers cards show them. Persisted (`SearchSummary` round trip, non-default values).

### 2.2 Scenario tests (`delegation_ambition.rs`, 20)

| Scenario | Result |
|---|---|
| Elite squad, no need, affordable star: ambitious goes for him | pursued |
| Same squad, **balanced waits**; economical waits | not pursued |
| Nobody better exists; a marginal (+2) upgrade; a price beyond the share cap | **no signing** (no quota) |
| Duty not delegated; window shut | nothing |
| Manager asks first (ceiling 0) | a **proposal**, nothing executed; status says "awaiting approval" |
| Full list, very firm seller, replacements first, a fringe loanee's place | place released, star signed, never over thirty on any day |
| Every held place belongs to a player the club needs | no place given up; status "waiting for a place" |
| The manager took the place back by hand | left alone |
| The give-up needs the manager's yes | proposed, not done |

Removal checks (each guard taken out, the named test goes red): place allowance (3 tests), ambition floor, authority (`Auto`), the manager's hand.

### 2.3 Matched careers (A4)

Revision 11 world, the real daily turn, 420 days from 1 June (first window, winter window, rollover, next summer), `delegated_club_squad_study` built from the baseline and from this tree, same seeds; 6 seeds for Real Madrid, 3 for each other club; `economical` was not run (the only change is for ambitious). Means; **three seeds are not a distribution**, and the Bayern Ambitious rows have fewer seeds than the others (see the evidence directory).

| club | stances (buy+sell) | build | bought | sold | fees in / out (M) | XI gain | best 18 gain | registered | wage ÷ budget | violations |
|---|---|---|---|---|---|---|---|---|---|---|
| Manchester City (rival) | ambitious+balanced | base | 7.3 | 15.7 | 166 / 139 | +0.91 | +1.11 | 25.7 | 0.77 | 0 |
| | | **new** | 5.0 | 10.3 | 152 / 57 | **+1.18** | **+1.56** | 27.3 | 0.84 | 0 |
| | ambitious+firm | base | 6.7 | 10.3 | 141 / 80 | +0.85 | +1.06 | 26.7 | 0.78 | 0 |
| | | **new** | 5.0 | 8.3 | 150 / 54 | **+1.06** | **+1.39** | 27.7 | 0.86 | 0 |
| | balanced+balanced | base = new | 8.3 | 16.0 | 204 / 154 | +0.88 | +1.09 | 25.7 | 0.78 | 0 |
| Real Madrid (6 seeds) | ambitious+balanced | base / new | 4.5 / 4.7 | 10.7 / 10.2 | 105 / 106 → 102 / 96 | −0.41 / −0.44 | +0.15 / +0.15 | 27.7 / 28.0 | 0.78 / 0.77 | 0 |
| | ambitious+firm | base / new | 4.8 / 5.3 | 10.2 / 10.7 | 112 / 129 → 121 / 126 | −0.42 / −0.38 | +0.16 / +0.21 | 27.3 / 27.7 | 0.77 / 0.77 | 0 |
| | balanced+balanced | base = new | 5.0 | 11.0 | 128 / 111 | −0.33 | +0.30 | 27.8 | 0.78 | 0 |
| Bayern (the owner's club; 3 seeds) | ambitious+firm | base / new | 6.3 / 6.7 | 8.0 / 8.0 | 114 / 89 → 126 / 89 | +0.69 / +0.69 | +1.33 / +1.37 | 27.3 / 27.7 | 0.87 / 0.88 | 0 |
| | ambitious+very firm | base / new | 6.0 / 6.0 | 6.0 / 5.7 | 136 / 71 → 127 / 85 | +0.63 / +0.63 | +1.46 / +1.42 | 28.3 / 28.3 | 0.89 / 0.87 | 0 |
| | balanced+balanced | base = new | 5.7 | 8.0 | 101 / 82 | +0.81 | +1.49 | 27.0 | 0.86 | 0 |
| Osasuna (mid-table) | ambitious+firm | base / new | 9.7 / 9.7 | 7.0 / 8.0 | 51 / 42 → 60 / 47 | +0.61 / +0.73 | −0.31 / −0.11 | 26.3 / 26.0 | 0.61 / 0.59 | 0 |
| Valladolid (constrained) | ambitious+firm | base / new | 6.7 / 5.3 | 8.0 / 8.0 | 11 / 13 → 9 / 14 | +2.00 / +1.82 | +2.39 / +2.15 | 26.7 / 25.7 | 0.81 / 0.72 | 0 |
| Lincoln City (constrained) | ambitious+balanced | base / new | 4.0 / 3.3 | 6.0 / 5.7 | 2 / 2 → 1 / 1 | +1.21 / +1.52 | +1.28 / +1.49 | 25.0 / 25.3 | 0.80 / 0.86 | 0 |

Reading it honestly:

* **Where a better player exists and is affordable (City) the new Ambitious buys fewer players, sells far fewer (10 against 16) and ends with a better eleven and best eighteen** (+1.18 against +0.91; +1.56 against +1.11), for a similar spend. The cost is wage growth (0.84 against 0.77 of the budget), still inside the limit.
* **At Real Madrid it changes almost nothing** (±0.05 on the eleven). Real Madrid's eleven is already the best known; there is no clearly better affordable player to find. That is the "legitimate inactivity" the brief asked to tell apart from a deadlock, and the status says it (`noBetterPlayer`).
* Valladolid, a constrained club, is mixed (XI +1.82 against +2.00, wage ratio lower): fewer signings, no benefit measured. Not claimed as a gain.
* **At the owner's own club the change is also negligible** (Bayern's eleven +0.69 on both builds): no clearly better affordable player was found. So even a correct Ambitious setting would not have made his save busier; the stronger ambition is real where better players exist, and nowhere else.
* **Balanced+balanced is byte-identical** to the baseline in every matched run (21 of 21): no unintended drift.
* No club exceeded thirty by registration or by commitments in any snapshot of any run.

The owner's exact setup (Bayern, Approval, ceiling 0, Very firm + Ambitious): with answered proposals both builds make the same six signings and the new status names the phase every week (`windowClosed` 37, `awaitingApproval` 4, `negotiating` 2, `registration` 2, `noSuitableCandidate` 6 of 51 weeks); unanswered, both build make none, **by design**. If he wants activity in Approval mode he has to answer, or raise the fee ceiling.

## 3. How talks and press conferences were found and replaced (B, C, D)

### 3.1 Audit of the old paths

| Finding | Where |
|---|---|
| The tone and the context ("winning/losing/drawing") came from the **client**; the backend trusted both | `apply_team_talk` |
| It moved the morale of **every player with the club's id**: academy players, unregistered players, loaned-in players | `application/team_talk.rs` |
| No phase check, no one-per-match check; a repeat only wore a diminishing memory | same |
| A spectator's manager could talk to his own club in a match he was only watching | same |
| The press conference's effect came from the **answer's name** (`praise`, `confident`…) whatever the question; the quote text was **typed by the client** into the news | `submit_press_conference` |
| Its repeat guard was the article id of *the day*, and "the match" was the most recent result **whatever its age**: **one conference a day, forever, about a match weeks old, for up to +8 morale to the whole squad** | same |
| Player-focus question chosen by `Math.random()` in the client | `PressConference.tsx` |
| A second, private implementation of all of it for the MCP tools | `mcp_server/tools_impl/live_match.rs` |

### 3.2 The replacement

One backend service (`application/interactions/`), one ledger (`manager_interactions`, migration **v076**, no shipped migration edited), thin commands (`get_interaction_offer`, `commit_interaction`), and the MCP tools reaching the same `commit`. The old commands and the second implementation are deleted, not wrapped.

* The client names an occasion and **authored option identifiers**. Never an effect, a number, a context, a player id or a text.
* The backend derives the situation (`context.rs`): form over the last five matches *of every competition* with a minimum sample; strength gap by the mean of the best eleven (never a club's name); the table position, with a minimum share of the season; the matches coming up; real unresolved grievances; the heavy defeat. A topic is offered only when that justifies it; "keep focus" is always there.
* Occasions: a **meeting** (outside a match, **seven days** apart, `MEETING_COOLDOWN_DAYS`; one limited exception for a new heavy defeat, once per defeat), a **pre-match talk** (today's match, before kick-off), a **half-time talk** (regulation half time of the manager's own match, to those in the dressing room who are registered seniors), a **post-match talk** (the match just played, within two days, to those who played), and **pre/post-match press** (three or five questions; the player a question is about is chosen by the backend from the match's marks).
* Each occasion has a stable identity and is recorded once. **A repeat returns what was recorded and changes nothing**; a decline closes a match occasion and costs nothing; closing a dialog changes nothing; a refused request mutates nothing.
* Press effects are by the **stance** of each authored answer, individual (a leader, a distrustful player, one who cannot carry expectation respond differently), capped at ±4 per conference per player, scaled by what was said lately. A named player is judged on how he played: unfair public criticism of a man who played well costs more than a deserved one.
* The post-match article is filed once, quoting the authored answers by their translation keys, in the reader's language.

### 3.3 What reaches the game, mode by mode

**The match engine takes no morale.** M12's input has a `morale` field and nothing in its simulation reads it (`grep` of the pinned source: only the model and a placeholder `morale_delta: 0`); the classic engine has no morale either. So a talk or a conference **cannot change a match result** in any mode, and none was engineered to. What morale does move in this game is recovery, contract and renewal willingness, transfer consent, news, random events: that is what the words reach.

| Mode | Pre-match | Half-time | Post-match | Press |
|---|---|---|---|---|
| Classic live (manager plays) | yes, before kick-off | yes, at half time | yes | yes |
| Managed 2D match (M12) | yes, before start | **yes, at half time, career effect only**: the dialog says it does not change this match | yes | yes |
| Spectator / quick simulation / 2D replay | refused (not the manager's occasion) | refused | the ordinary post-match flow offers it | per match, optional |
| Unattended days and delegated matches | never interrupted; nothing is automatic | none | none | none |

An assistant that gives the talks was **not** built: it would have meant AI clubs gaining morale in bulk; skip is the default everywhere.

## 4. Effect scale

Fixed before the evaluation (`reaction.rs`): a good reception **+1 to +3** morale points; exceptional up to **+5** (a strong roll on apt words); unmoved **0**; poor **−1 to −3**; exceptional down to **−5** (a strong roll on misjudged words). Every figure is then scaled by what the squad has been through in the last three days (100 %, 75 %, 50 %, 25 %), held under what a player's unresolved grievance allows (serious ones allow no gain: words do not cure unpaid wages), and morale stays within 10 to 100. Trust moves by one on a strong positive and two on a strong negative reception only.

The shown result is a mood word and a band per player (a mark and a word, never colour alone), never a figure.

## 5. Anti-exploit evidence

35 scenario tests (`interactions/tests.rs`, 32 default + 3 agent-parity under `mcp`), plus unit tests of the situation rules and the ledger. Each guard removed in turn, the named test fails:

| Guard removed | Tests that fail |
|---|---|
| idempotency | meeting applies once; pre-match talk once; press conference once and one article |
| validation of the chosen options | invalid choice changes nothing; press takes only the answers it offered |
| shared diminishing returns | stacking does not farm morale |
| half-time audience filter | half-time talk reaches only those present |
| spectator refusal | half-time talk only for the manager's match at half time |
| grievance cap | words do not cure a serious grievance |
| meeting cooldown | meetings wait seven days; heavy-defeat exception |
| post-match window | post-match talk is for the match just played |
| the fit (apt / misjudged) | an apt word beats a misjudged one on average without being guaranteed |

Over 40 seeds a heavy defeat answered with an apt word and a misjudged one: the apt word is better on average by more than half a point, **and neither is a guaranteed boost or penalty** (an apt word can still land badly on a player who distrusts the manager; a misjudged one can still land well on a loyal one).

Not covered by an automated test, and said plainly: concurrent calls (the single `update_game` closure serialises them; no race test), a full-game save/reload through the production persistence path of a recorded ledger (the repository round trip is tested, the game-level one is not), and the interface-level journey against the real backend.

## 6. Season rollover and long careers

*(filled in after the final run, §7)*

## 7. Gates, reviewers and the exact tested tree

*(filled in after the final run)*

## 8. Package

*(filled in after the build)*

## 9. Known limits and owner instructions

* Native window not operated; every new screen is untested there.
* The history of the assistant is capped at 120 entries and scouting fills it; recruitment lines scroll out quickly. Unchanged (a separate filter would be a UI change to a shared log).
* A pre-match **press** conference files no article (only the post-match one does).
* The dashboard link to the team meeting was not added; the Squad screen has it.
* Existing careers get the new table when the new build opens them; **back up first** ([installation guide](../user-guide/installation.md)). A career saved by the new build does not open in an older one.
