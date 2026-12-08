# PLAYTEST12 — the 2D experience, audited as far as this environment allows

> **Historical report.** Moved from `docs/APFM_PLAYTEST12_FINAL_2D_EXPERIENCE_AUDIT.md` by the repository reorganisation (see `docs/development/path-migration.md`). Commands, file names and results below are as they were when this report was written; they are kept unchanged as evidence.

Written for: the owner and the independent source auditor of BALANCE11 + PLAYTEST12.

Branch `apfm/main`, baseline `457d97aa`. **The game is 2D only; no 3D work was done.** The owner's step-by-step guide is
`docs/validation/manual-gui-acceptance-checklist.md`.

## 0. Honest scope

**No native macOS window was operated, by me or by any earlier agent.** This environment has no display or assistive access
to the Tauri window (confirmed again: the launcher's `--smoke` can start the binary; nothing can click it). Nothing below is
"verified from the window". The evidence has three grades, used in every table:

* **A — automated**: a named test that fails if the behaviour is absent.
* **H — headless**: the real React components in a real Chrome (headless, `scripts/balance11/tab-audit.mjs` and
  `scripts/page-layout-check.mjs`) against a mocked backend and a generated fixture career; or the real Rust commands through
  `src-tauri/src/application/playable_journey.rs`. Not the Tauri window, not the real IPC.
* **—**: not examined beyond reading the code and the existing tests.

The page harness mounts the dashboard on a fixture career. It has answers for Home, Squad, Finances, Manager and the Global
Market only; every other tab reports the commands it asked for that the fixture cannot answer (§3). Writing those fixtures
(each is a Rust `page_fixture` projection) was not done.

## 1. What was changed (each with a test that was seen failing)

| # | Defect | Evidence | Fix |
|---|---|---|---|
| 1 | **A late answer brought a cleared career back**: after the player left a career, a slow response for it passed the store's ordering gate (nothing shown = nothing to be older than) and put it on screen | `drops_a_late_answer…` failed with the old store | `closedCareerToken`: an answer of a career at or below the newest one the store was cleared of is refused (`f885b5da`) |
| 2 | **Old mail in a new career**: the inbox's mutations answer with a bare message list, patched into the store with no career check | `does_not_put_an_earlier_careers_mail_into_the_career_now_shown` failed before the fix | the call carries the career it was asked in; another career's answer is dropped |
| 3 | A new FM24 career's **standings widget showed a cup** (first listed competition) until its first save and reload | `prefers_the_domestic_league…` failed | the backend's own rule (league first), `8f738367`; root cause in §2 |
| 4 | **Sideways page scroll** of the Squad at 960×640–1024: an absolutely positioned `sr-only` header span escaped the table's scroll box | `page-layout-check` failed at HEAD (1194 > 960) | the box is `relative` (`98c9133d`) |
| 5 | The lead **news article nested team buttons inside its open button** (invalid HTML, ambiguous for keyboard and screen reader) | `keeps_the_team_links…` failed | the headline is the stretched button, the team links sit above it |
| 6 | The Formation & Substitutions panel's controls were disabled with the explanation **outside** the panel | new test | the panel carries the same sentence as a note while orders cannot be given |
| 7 | A new career **re-listed its competitions on first reload**, which changed the news a month of play produced | `reload_order_probe`: re-listing alone changes the simulation | one order, settled when a career begins (BALANCE11 §5) |

## 2. The reload order is a UX defect, not only a determinism one

The frontend derives "the manager's competition" from the first listed competition the club plays in. A new FM24 world lists
cups and the continental competition before the leagues, so West Bromwich's session was `fm-cup-en_facup` until the first
reload (`fm-k-9`, the league, after). The store now follows the backend's rule; the backend now lists in one order from the
start. (Evidence: `reload_order_probe`, BALANCE11 §5.1.)

## 3. B3 — every main destination

| Destination | Data accurate / up to date | Evidence | Findings |
|---|---|---|---|
| Home / dashboard | fixture career | **H** 3 sizes × 2 themes × 2 languages; page tests **A** | clean |
| Squad | fixture career | **H** (as above); `SquadTab`, columns, helpers tests **A** | fixed: sideways scroll at ≤ 1024 (#4). Search + filters + sort are kept when returning from a profile (held since P3); scroll position is not |
| Player profiles | — | tests **A** only | not rendered headless |
| Finances | fixture | **H** (as above) | **P2**: at 1024 wide in French one block ("… €/semaine à risque", "Tout sélectionner") reaches past the right edge |
| Manager | fixture | **H** | clean |
| Global market (transfer search) | fixture registry | **H** + `page-layout-check` at 7 windows | the page leaves two empty `role="alert"` regions: **P3** |
| Inbox | — | **A** (57 tests incl. 2 new); harness: `get_messages_page` unanswered | fixed #2 |
| News | — | **A**; harness: `get_news_feed` unanswered | fixed #5 |
| Tactics | — | **A** (formation, roles, blueprint tests); harness: `get_tactics_blueprint_status`, `list_custom_tactics`, `auto_select_set_pieces` unanswered | not rendered headless |
| Training | — | **A**; harness: `get_training_focus_attributes`, `get_training_outlook` | not rendered |
| Staff | — | **A**; harness: `get_staff`, `get_staff_overview`, `search_staff_candidates` | not rendered |
| Scouting | — | **A**; harness: `get_scouting_dossier`, `get_players_page` | not rendered (§4) |
| Transfers / Transfer centre | — | **A**; playable_journey **A**; harness: `get_transfer_deadline_summary`, `get_players_page` | not rendered (§5) |
| Competitions / Tournaments | — | **A**; harness: `get_competitions_view` | not rendered |
| Calendar / Schedule | — | **A**; harness: `get_schedule`, `get_user_schedule` | not rendered |
| Club management, Youth academy | — | **A**; harness: `get_academy_review`, `get_staff` | not rendered |
| Settings, career save/load | — | **A** (`careerSession`, persistence) | not rendered |
| Match preparation, live 2D match, post-match | — | **A** (45 files in `components/match`, 427 tests) + the Rust journey tests | not rendered; one fix (#6) |

**P2 found headless, not fixed:** when a *read* fails on the scouting, youth, transfers and schedule tabs the page shows the
generic action-failure alert ("The game could not complete this action and cannot confirm whether it went through…"), which is
the wrong sentence for a read ("could not load"). It needs the production failure path, not a fixture; recorded so the owner
can look for it on a real backend error.

**Layout rule status** (`scripts/page-layout-check.mjs`, the repo's own, 16 cases): 12 of 16 pass after #4 (11 of 16 at HEAD).
The four that fail are all the three header buttons ("Save / Simulate 3 months / Continue") running past the edge at 960×640
in German at the extra-large UI scale, and the Global Market at 640 wide, which is below the app's 960 minimum window. P2/P3,
pre-existing, not fixed (the header's action group cannot shrink or wrap).

## 4. B4 — scouting and recruitment

Not driven. What exists and is tested (**A**): the `rating_view` projection (MISSION 2) that makes every surface show known
facts as facts and estimates as ranges, a scouting dossier per assignment, report progress, youth-prospect readings; the
information-integrity rules were preserved (no hidden value was revealed in this mission). The questions the brief lists — what
are my scouts doing now, which report is ready, what is still uncertain, what next — are answered by existing components; whether
they are *understood* is exactly what an owner session must tell. §4 of the checklist is the script.

## 5. B5 — transfers and negotiation

Backend journeys (**A**, `playable_journey.rs`, 14 passing): a signing agreed with the window closed registers on its date and
the money moves once; an over-budget bid is refused with a key and nothing changes; a December loan registers on 1 January
once; a duplicate click after the deadline moves nothing twice; leaving a player off the senior list, re-registering him, and the
refusal at the floor. The window and the date a deal registers are named in all 12 locales (`transferWindowText.ts`). The
sales sweep's shield and the list review now agree (BALANCE11 §2), which removes one contradiction a manager could see (a
prospect neither registered nor sold). Not examined: the screen-by-screen wording of rejection reasons.

## 6. B6 — tactics and the live 2D match

Code and tests only (**A**). Each mode: interactive and spectator matches run the live (M12) engine through the match
session and the live director; delegated and "quick simulation" matches run the batch engine on the user's day; each finalises
the fixture once (`a_live_match_cannot_be_advanced_past_or_finalised_twice`,
`a_delegated_match_day_finalises_the_match_once`); the post-match screen reads the stored result. The Formation & Substitutions
panel keeps the vacated-slot rule (`FormationSubstitutionsPanel` 20 tests: eleven by name in 4-4-2/4-3-3/3-5-2, ten after a
dismissal with the dismissed player listed, queue, allowance, focus) and now says why it is disabled (#6). Orders are accepted
only when the match is paused and the view is at the head (`liveDirector.canOrder`). Not examined: a dismissal and an injury
*live*, the pause/resume feel, the substitution acknowledgement as the owner sees it.

## 7. B7 — state synchronisation

Existing and unchanged: `career_token` + `state_revision` stamps; `isStaleSnapshot` (older revision of the same career, a lower
career token); the transfer-answer reorder test. Added: the cleared-career gate and the career check on inbox-only answers (#1,
#2), with deterministic tests that deliver answers out of order or after a clear (`gameStoreCareerBoundary.test.ts`, 7;
`InboxTab.ordering.test.tsx`, 2). Case by case:

| Case | Status |
|---|---|
| partial-state inbox updates | **A** new (latest request wins; another career's answer dropped) |
| late response after the store was cleared | **A** new |
| response of an earlier career | **A** new (whole game and inbox) |
| out-of-order answers to concurrent actions | **A** existing (`keeps_the_later_commit…`) + new inbox test |
| double click | **A** backend journey tests; frontend operation lock `careerSession.test.ts` |
| save or load while an action is pending | **A** `careerSession.test.ts` (one operation at a time) |
| fast-forward interrupted by a decision | **A** existing `useFastForward` tests; not re-audited |
| repeated match-finalisation | **A** backend (`…finalised_twice`) |

No second state-version system was added. **Not covered:** a refused command racing an accepted one *inside the backend*
(unchanged: updates go through `update_game`).

## 8. B8 — responsiveness and usability

Measured (**H**, dev server, mocked IPC, machine under load): time from navigation to the first content — median over 12 cases each (three sizes, two themes, two languages): Home 100 ms, Squad
84 ms, Finances 99 ms, Manager 114 ms, Global Market 97 ms. These bound what the components cost on the fixture
career; the native window's latency (real IPC, the 310-club world, a 30-player squad × 20 columns) is not measured. Backend
timings from the ten-season careers (release, concurrent runs): a simulated day 80–330 ms median (95th percentile up to 0.9 s),
a transfer-window day 3–5× an ordinary one, rollover 0.7–6 s, save 0.8–2.9 s and load 0.4–1.3 s growing about linearly with the
career; save file 46 → 124 MB over ten seasons (FM24). No bottleneck was identified that justified an optimisation, and none
was made. Narrow windows, light/dark and English/French: the five answerable pages at 1440×900, 1280×800 and 1024×700, both themes, English and French:
no sideways scroll and nothing past the edge except Finances in French at 1024 (§3, §9). The i18n gate (`src/i18n`) passes; no
string was added (the new note reuses `match.liveView.pauseToAct`).

## 9. Browser-audit results (generated)

| page | cases (3 sizes × 2 themes × 2 languages) | layout problems (sideways scroll / past the edge) | median ms to first content | other |
|---|---|---|---|---|
| home | 12 | 0: none | 100 |  |
| squad | 12 | 0: none | 84 |  |
| finances | 12 | 2: 1024x700 fr | 99 |  |
| manager | 12 | 0: none | 114 |  |
| globalMarket | 12 | 0: none | 97 | two empty `role=alert` regions on every case (P3) |

News (twelve cases): only the fixture's missing `get_news_feed` answer; the nested-button warning of the first run is gone.

Screenshots of every case: `~/apfm-scratch/balance11/shots2/` (not committed).

## 10. Verdicts of this document

| Area | Verdict |
|---|---|
| Management UX | CONDITIONAL GO — five screens rendered clean, ten not rendered; two layout P2 |
| Scouting UX | CONDITIONAL GO — tests only; owner session required |
| Transfer UX | CONDITIONAL GO — backend journeys proven; screens not rendered |
| Live 2D match UX | CONDITIONAL GO — tests only; one fix |
| Frontend synchronisation | GO for the cases listed in §7 |
| Native macOS validation | **NO GO — not performed** |
