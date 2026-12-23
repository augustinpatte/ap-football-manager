# RC32: final product closure

Written for: the owner, who plays this build next, and whoever later decides whether anyone else gets it.

Branch `audit/rc32-final-product-closure`, from `d653830c` (RC31.2). No merge, tag, release or engine push.
Each criterion is **PASS**, **FAIL**, **BLOCKED** or **NOT RUN**. A missed target is written as FAIL with its number.

## 1. Verdicts

| | Verdict | Why |
|---|---|---|
| **The owner's own play** | **GO** | Every native row passed on the final package, no known defect loses a career or blocks play, and three speed or memory targets are missed, all better than or equal to the build you have. You are the first person to look at it on a real screen |
| **Anyone else** | **NOT READY** | Ad-hoc signature and no notarisation; rights not confirmed; the engine's source is private while the app is GPL-3.0; no CI job that compiles Rust can run without the engine token; nobody has looked at the 2D picture on a real screen; owner approval not given. [One-page checklist](../development/public-release-checklist.md) |

What changed for the player:

1. **The bid form says, before you commit, whether the player can be registered**: places registered, held and usable, why they are held, the earliest registration day, and a way to free one without losing the offer.
2. **Width is a choice.** Wide crosses, Narrow goes inside, and each has a defence that answers it. Before, Wide was simply better.
3. **A replay plays.** It moves in real time, pauses, seeks, jumps to the next goal, and the schedule says which matches still have one.
4. **An ordinary day in an imported career is about a fifth faster**, and the game process peaks at about half the memory in a run of matches.
5. **Quitting from the Dock saves** when Auto-Save is on; leaving a match at half time takes two presses fewer and no longer ends in an error message.

## 2. Provenance

| Item | Value |
|---|---|
| Baseline | audit head `d653830c`, runtime `fecad793`, release-L DMG `2beb8b24b5cbb1ede0931e927e7467990711b917033b18043e659bbcbf1c8b5d` |
| Final runtime commit | `f127d13e63f915205031c02d288bdaf34a3ee382` (later commits are documents only) |
| Package | `~/apfm-scratch/rc320/release-M/AP-Football-Manager_0.3.0_arm64.dmg`, 19,401,074 bytes |
| DMG SHA-256 | `b9fcd619320a3cc92760b662255e823a5de1aba3c06d4a4d50f3b11f2ce0dbb3` |
| Executable SHA-256 | `d400a15afcb2fda9c83791023ed9dc00ef1f53f1d2affa88ebb55b71c252f832`, arm64, ad-hoc signature valid, DMG checksum valid |
| Private 2D engine | `e950fd95548f3ffdf699891dbdc15f6b8c62d223`, unchanged |
| Save schema | v081, unchanged |
| FM24 world for source-backed tests | rev 11, `fb3204e7c27db03312a5ce059d2b4be5830bb71b04b54a3ff29e10d29f73e354`, read from a copy |
| Machine | Apple M4, 16 GB, macOS 27 |
| Rollback | release-L, then K and J, all untouched |

Size of the change against the baseline: about 160 files, of which a large part is the third-party notices text.

## 3. A: registration is known before the commitment

| Criterion | Verdict | Evidence |
|---|---|---|
| Places, reservations by reason, usable now, registration day, whether one must be freed | PASS | Backend query `get_signing_place` built on the same gate that refuses; React repeats no rule |
| Own reservation not counted twice; last place between two contenders; zero seniors; loan return; incoming loan; free agent; youth; future window; stale offer | PASS | Named Rust scenarios beside the gate, plus the form's own tests |
| Refusal leaves the game unchanged | PASS | Whole-game comparison before and after |
| Reaching the held places keeps the typed offer; the consequence of giving one up is stated | PASS | Test and native run |
| Every route stays gated, assistant and MCP included; the 30 limit holds | PASS | Assistant's bid with a full list is refused, game unchanged |
| 12 languages, keyboard, screen reader | PASS | Locale suites, component tests |

**Native replay of the Real Madrid case on the final package** (a copy of the owner's save, 22 November 2026):

| Step | Seen |
|---|---|
| Start | 17 of 30 registered, 12 held, 1 usable |
| Forster, €0.7M | "would take the last usable place", registers 1 January 2027; agreed; 13 held, 0 usable |
| Zubimendi, €110.3M | "No senior place is free (to free first: 1)". The clubs agree the fee; the contract button stays off |
| Give up one held place inside the form | 12 held, 1 usable; the agreement is still there; the contract is signed |
| Save, quit from the Dock, reopen, play to 5 January | Both are in the squad; budget €269.4M to €158.4M, exactly the two fees |
| The saved file | One transfer entry each, dated 1 January 2027, at the agreed fee; both registered; integrity check ok |
| Bayern copy, 22 registered, 7 usable | No warning |

**Found by that run and fixed:** the form promised "you can still agree a fee", but the backend refused the fee itself. The place is now asked for where something is signed or reserved: the contract. Red first (three scenarios), then green.

## 4. B: width

| Criterion (frozen before the change, holdout seeds read once) | Batch | Live | Verdict |
|---|---|---|---|
| Goals per match within 3 % | -1.0 % | -0.8 % | PASS |
| Shots within 4 % | -0.4 % | -0.6 % | PASS |
| Home advantage within 0.04 points | -0.006 | -0.008 | PASS |
| A side six better / six worse within 0.05 points | +0.005 / -0.010 | +0.014 / -0.002 | PASS |
| Wide beats Normal for a wing-and-air side against a compact block, by 0.05 or more | +0.069 [0.057, 0.081] | +0.069 [0.057, 0.081] | PASS |
| Narrow beats Normal for a central side against a stretched block | +0.068 [0.056, 0.080] | +0.068 [0.056, 0.081] | PASS |
| Neither is best everywhere (level sides, 9 cells) | Wide 5, Narrow 4 | Wide 4, Narrow 3 | PASS |
| No width best in more than 18 of 27 cells | 15 / 2 / 10 | 14 / 2 / 11 | PASS |

Both five-zone paths share `src-tauri/crates/engine/src/attack_route.rs`. There is no bonus to the score. An explicit Normal equals the default exactly. The private 2D engine showed no proved defect here and was not changed.

Honest limit: Normal is the best width in only 2 of 27 cells. It is a safe middle, rarely the best answer.

## 5. C: speed and memory

Same machine, release packages, alternating runs. A day is timed from the press to the recap on screen, over 20 days without a match of ours. "L" is release-L.

**Imported career (Real Madrid copy)**

| Build of this branch | L median / p95 | New median / p95 | Median change |
|---|---|---|---|
| Early build, pair 1 | 0.571 / 0.611 s | 0.457 / 0.479 s | -20 % |
| Early build, pair 2 | 0.565 / 0.600 s | 0.450 / 0.485 s | -20 % |
| Early build, pair 3 | 0.572 / 0.612 s | 0.444 / 0.477 s | -22 % |
| Before the allocator change, pair 1 (machine still busy) | 0.627 / 0.730 s | 0.567 / 0.813 s | -10 % |
| Before the allocator change, pair 2 | 0.584 / 0.611 s | 0.460 / 0.489 s | -21 % |
| Before the allocator change, pair 3 | 0.567 / 0.592 s | 0.462 / 0.481 s | -19 % |
| Final code, pair 1 (trial package of the same source) | 0.569 / 0.697 s | 0.443 / 0.568 s | -22 % |
| Final package, pair 2 | 0.587 / 0.715 s | 0.473 / 0.485 s | -19 % |
| Final package, pair 3 | 0.581 / 0.607 s | 0.464 / 0.487 s | -20 % |

**Generated career, first summer**

| | L | New |
|---|---|---|
| Day, median / p95 | 0.448 / 0.466 s | 0.475 / 0.501 and 0.486 / 0.507 s |
| 90-day run | 88.0 s | 83.8 and 84.1 s |

| Target | Verdict | Number |
|---|---|---|
| Median day at least 20 % faster, imported career | PASS, at the line | final code, 60 days a side: 0.581 to 0.464 s, **-20.1 %**; p95 -21 % |
| Absolute 0.38 to 0.39 s | **FAIL** | 0.46 s |
| 90-day run about 74 s | **FAIL** | 84 s in a generated first summer, 5 % better than L. About 90 % of it is the AI clubs' transfer market, already cached; the little left to gain there touches decisions. An imported career takes about 10 s |
| Generated day not worse than 10 % | PASS | +6 % and +8 % |
| p95 not worse than 10 % | PASS | generated +8 % and +9 %; imported better, except the busy pair 1 above |
| Load | PASS | no slower than L in the settled pairs |
| Main process peak at least 25 % lower, 15-minute match and replay loop | PASS | 2,278 to 1,158 MB, **-49 %** (mean 1,510 to 1,010 MB) |
| Main and web view together at least 20 % lower | **FAIL** | same loop: peak 3,896 to 3,361 MB, -14 %; mean -7 %. The web view collects late, and in the new build its replays really open |
| No growth over a long session | PASS | 65 minutes, 65 matches: main process mean by thirds 1,097, 598, 662 MB; peak 1,377 MB |

What was done, without changing what is stored, its order or its durability:

* the daily save writes only the rows that changed;
* the viewer receives 4.9 MB for a match instead of 77 MB, and decoding one peaks at 108 MB instead of 670 MB;
* **the memory a day frees goes back to macOS.** A long session of the previous build still peaked at 2,337 MB. Sampling it showed a steady 0.4 GB in use and over 1 GB already freed but kept by the system allocator. The app now uses mimalloc (MIT) on macOS, pinned to an established version. Its cost: the average in the replay loop is 1,010 MB, against 839 MB without it.

## 6. D: replay

| Criterion | Verdict | Evidence |
|---|---|---|
| Real-time clock, pause, seek, speeds, clamp at the end, keyboard | PASS | Component tests; native: 0:02 to 0:11 in 8.6 s, still while paused |
| Jump to an event shows the right state | PASS | Native: 9:29, 25:29, then the goal at 44:55 with the score turning 0-1, and back |
| Repeated use | PASS | 16 replays in one run of the final code and 4 more on the final package, each advancing and jumping |
| Schedule tells available, never recorded, removed and unreadable apart | PASS | Tests; the limit of five is stated on the page |
| No re-simulation | PASS | Reads the stored recording only |
| Extra time and penalties | PASS | `scripts/release-gate/real-replay.sh` on two real replays from the pinned engine |
| **How the pitch looks** | **NOT RUN by a person** | Checked in a headless browser only. Owner's check |

## 7. E: everything else

| Item | Verdict | Evidence |
|---|---|---|
| Repeated loan request in a long run is one line with its dates | PASS | Test |
| "Saved" shown only while the file holds the screen | PASS | Test |
| Quit from the Dock, logout: the career is saved if Auto-Save is on | PASS | Native, after a day, before a match, in a match and at half time |
| Fewer presses, managed match saved at half time and resumed | PASS on redundant presses | 12 to 10. Both presses called redundant in RC31.2 are gone; of all presses that is -17 % |
| Fewer presses, buying a player with a full list | PASS on redundant presses | 12 to 10, counting the two days that follow. The place is freed inside the offer, so the trip to the Transfers page after the deal is gone |
| **Error over the main menu after "Save and return to menu"** | Fixed | Found natively: "No active game session" in a system alert, which also held up a quit. Red, green, and native on the final package |
| A wage shown as a bare "168000" in the talks | Fixed | Red, green |
| Independent review of the changed code (four read-only reviewers) | Done | No P0. Every P1 and material P2 fixed and tested. Not repeated for the small fixes that native testing led to afterwards |

**An interrupted long run can lose more than a day.** The file is written about every 30 seconds of a run. An imported career covers half a season in that time: a run killed in April 2029 reopened, intact, in October 2028.

## 8. F: security, packaging, rights

| Item | Verdict | Evidence |
|---|---|---|
| Known vulnerabilities | PASS | `cargo audit` 3 to 0, `npm audit` 10 to 0. 13 notices about unmaintained or Linux-only unsound crates remain, all through Tauri |
| Licences, sources, unused code | PASS | cargo-deny, cargo-machete, knip |
| Third-party notices in the app | PASS | 390 packages, checked by `npm run check:notices` |
| Package holds no save, database, local path, credential, FM data or engine source | PASS | File list and strings of the final package |
| A build that offers only the generated world | PASS | `APFM_WORLD_IMPORT=off`; both release workflows set it. Not packaged here |
| Release workflows | Reviewed | Least privilege kept, engine access added, nothing relaxed. **BLOCKED** to run: no engine token |
| No telemetry | PASS | Nothing added; the inherited bug report stays off |

## 9. G: gates on the final source

| Gate | Result |
|---|---|
| Rust, default features | 6,918 passed, 0 failed, 188 ignored (see below) |
| Rust, with MCP | 6,984 passed, 0 failed, 188 ignored |
| `cargo fmt`, clippy with warnings as errors, both feature sets | PASS |
| Frontend tests | 4,159 passed, 13 skipped (real-replay suites, run by their own gate) |
| Build, format, lint, knip, notices, docs links | PASS |
| Layout, 144 cases, now also failing on a page that scrolls behind its panels | 144 of 144 |
| Source-backed FM24 suites | 9 of 10 groups PASS. **1 FAIL, known and unchanged in kind**: 170 of 272 transfers cross a border, above the historical target; it was 175 at the baseline |
| Real replays, extra time and penalties | PASS: 11 checks on each. The 2 shown as skipped only run when a replay is missing |

All of these ran on the final runtime commit. In the default run, 84 test programs of `season-harness` could not start: their build files had disappeared from the disk in the meantime, together with about 50 GB of other build output, and not by an action of this mission. That crate was run again in full: 85 programs, 266 passed, 0 failed.

## 10. Native matrix, on the final package

Driven through the accessibility interface on copies, never on the owner's files.

| Row | Verdict | Evidence |
|---|---|---|
| Length and matches | PASS | One 65-minute session, 65 matches, 22 November 2026 into 2028, a season rollover included |
| Modes | PASS | 14 watched, 14 quick, 10 managed, 16 delegated, 4 classic, 7 as a spectator |
| Error alerts in it | None | |
| Bid, contract, reservation, registration | PASS | Section 3 |
| Managed match saved at half time, app quit from the Dock, reopened, finished | PASS | Same score and half-time screen; no error over the menu |
| Replay with a seek | PASS | Section 6 |
| Long run killed | PASS | Killed on 20 September 2027, reopened on 13 August 2027, the last day written; integrity ok |
| The file cannot be written | PASS | The game says so; after the folder is repaired, *Save* works and the day survives a restart |
| Job switch | PASS | Two refusals, one appointment (Brussels FC to Deportivo Valladolid), a month played |
| Bayern copy | PASS | A match, save, quit, reopen on the same day |
| Real Madrid copy | PASS | The same, in section 3 |
| Going back to L | PASS | L opened the career this build saved, played a match and saved; this build opened it again |
| Owner's originals | PASS | Both saves hash as before: `3aeb30bb…91ef`, `21924b19…5fa20` |

## 11. Known and accepted

| | Item |
|---|---|
| P2 | Interrupted long run: up to about 30 seconds of play, which can be half a season |
| P2 | Combined memory and the first summer of a generated career miss their targets (section 5) |
| P2 | 62 % of transfers cross a border in the market diagnostic (64 % before): not decomposed, the test is kept as strict as it was |
| P3 | The match set-up page has no way back to the dashboard |
| P3 | Two engine functions exceed the 100-line rule |
| | Exchanging a player for another through the assistant stays switched off |

## 12. Your acceptance check

Seven steps, about twenty minutes: [Installing, updating and rolling back, section 6](../user-guide/installation.md#6-a-short-acceptance-check).
