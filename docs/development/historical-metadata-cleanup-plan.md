# Historical contributor metadata: assessment and plan (not executed)

Status: **a plan for the owner to review. Nothing in it has been run.** No history was rewritten, no branch or tag was deleted or moved, and nothing was force-pushed. Every step that changes published history needs the owner's separate, explicit approval after reading this page.

## What GitHub is actually counting

Measured on 8 December 2026, from `git log` and the repository's public contributor list.

| Fact | Value |
|---|---|
| Commits in the OpenFoot Manager history that this repository inherits (up to the boundary `f908c2e5`) | 3,919 |
| Commits made in the APFM range (after the boundary) | 644 |
| APFM commits whose **primary author** is `Claude <noreply@anthropic.com>` | **38** (31 Oct to 2 Nov 2026, all from the early runs) |
| APFM commits whose primary author is the owner | 606 |
| Inherited upstream commits whose primary author is `Claude <noreply@anthropic.com>` | **10** (the upstream project's own history) |
| APFM commits carrying an optional `Co-Authored-By: Claude …` trailer | 551 (545 naming Sonnet 5.5, 6 naming Opus 5.5) |
| APFM commits carrying a `Claude-Session:` trailer (a link to the coding session, not an author) | 38 (the same 38 commits: each links its coding session; the links are private to the owner's account and are not required by any licence) |
| Contributors the GitHub API lists for the default branch `apfm/main` | `claude`: **48**, `augustinpatte`: 602 |

`48 = 38 + 10`: GitHub lists `claude` for the commits whose **author** is that identity. The 551 co-author trailers are not what produces the entry (the owner's 602 is within four of the 606 commits they authored; trailers would have added hundreds to `claude`). So:

- The **38 APFM-range commits** are the cause that belongs to this project.
- The **10 upstream commits** are OpenFoot Manager's own history, authored by the same identity there. They are inside the protected upstream boundary and must not be touched.
- The **551 trailers** are an optional line added by the coding tool; they do not create a contributor entry.

Nothing requires the attribution: the GPL-3.0 asks for the copyright notices of the people who hold copyright in the code and for the licence text; a tool's trailer is neither. Whether a tool's trailer or author identity is *appropriate* is a policy choice for the owner, not a legal duty.

## What is already done (supported, non-destructive)

Future commits no longer carry the optional trailer: `.claude/settings.json` sets `attribution.commit` and `attribution.pr` to empty (commit `9b9b857f`). It changes nothing already published. Authorship stays the owner's Git identity. See [repository-maintenance.md](repository-maintenance.md#future-commits).

## What a historical cleanup would take

Removing `claude` from the contributor list requires changing the **author** of the 38 commits. Dropping the trailers alone would change nothing visible.

Changing a commit's author changes its SHA, and so the SHA of every commit after it:

| Effect | Size |
|---|---|
| Commits that get new SHAs (the first Claude-authored commit `68578d8c` to the tip) | **597 of 644** APFM commits, including 26 merges |
| Remote branches affected | all 34 that contain those commits |
| Local backup branches and tags | 51 local branches and 255 local tags would keep the old history unless rewritten too |
| Forks, stars, open pull requests | none today (0 forks, 0 stars); 6 open issues are unaffected |
| Existing reports | the baseline and final commit ids they cite (and `docs/validation/*`) would no longer resolve in the rewritten history. They would have to stay as written, with a table mapping old to new ids |
| Pinned dependency | `apfm-match-lab` is pinned by its own revision, not ours: unaffected. Nothing pins this repository's SHAs |
| GitHub's cached statistics | the contributor graph is cached and recomputed lazily; the entry may take days to change and **may not change** (GitHub may keep attributing commits it already counted). **A result cannot be guaranteed** |

Which identity would replace `Claude` is the owner's decision and has to be honest. The commits were produced in the owner's repository, at the owner's direction, and are published under the owner's account; setting the author to the owner is a statement the owner can make. Inventing a different person, or leaving the commits attributed to no one, is not acceptable. If the owner prefers to leave the identity as it is, the alternative is to **do nothing**: the entry is accurate (the tool did author those commits).

`.mailmap` is **not** a substitute: it changes how `git log` and `git shortlog` print names locally, but GitHub's contributor list does not read it.

## The plan, if the owner approves

**Scope.** Rewrite author (and committer, where it is `Claude`) of exactly the 38 commits listed in the appendix, replacing the identity with the owner's existing Git identity, keeping the message and the `Co-Authored-By` lines as they are (they are history, not metadata the owner asked to erase) or removing them only if the owner says so. No other field changes. Commits at or before the upstream boundary `f908c2e5de66` are **never** rewritten.

**Protected boundary.** `git merge-base HEAD upstream/develop` is `f908c2e5de66`. Verify before and after that every commit up to and including it has an unchanged SHA, so the upstream history, its copyright notices and its contributors are untouched.

**Method.** `git filter-repo --commit-callback` limited by an explicit list of the 38 commit SHAs (not a name match), run in a **fresh mirror clone** (`git clone --mirror`), never in the working checkout. No history rewrite is performed in `~/apfm-migration/apfm-main`.

**Backup before anything.**
1. `git clone --mirror` of the current remote into a dated directory outside any repository, plus `git bundle create … --all`.
2. Record `git ls-remote origin` and the SHA of every branch and tag.
3. Keep both for as long as the owner wants a way back.

**Verification (all must pass before any push).**
1. `git diff --stat OLD_TIP NEW_TIP` is empty: the **source trees are byte-identical** at the tip, and `git rev-parse OLD^{tree} NEW^{tree}` match for every rewritten commit.
2. `LICENSE.md`, `NOTICE-APFM.md` and every file that carries a copyright notice are unchanged (`git diff` empty, and `git log --follow` shows the same content hashes).
3. `git log f908c2e5de66` is identical old and new (upstream boundary).
4. The count of commits is unchanged (4,563), 38 fewer authored by `Claude`, 606 + 38 by the owner.
5. A mapping file old SHA → new SHA is written and committed to `docs/development/`.

**Publishing.** Only after the owner explicitly approves: `git push --force-with-lease` of each rewritten branch **by the owner**, never the default branch last-minute without a second backup. Because that is a force-push of published branches, it is the owner's command, not this tooling's.

**Recovery.** `git push` the mirror's saved refs back (`git push --mirror` from the backup clone) restores the original history exactly. Reports keep their old ids, which resolve again after recovery.

**What it will not do.** It will not remove the 10 upstream commits, will not hide anything from GitHub's cache, will not delete the repository or its pull requests or issues, and will not touch the GitHub App or access controls.

## Appendix: the 38 commits

| Commit | Date | Subject |
|---|---|---|
| `b2cb184b` | 2026-11-02 | feat(fm24): a player's level follows his FM Current Ability; attribute scale is detected |
| `39701531` | 2026-11-02 | fix(match): the matchday bench is capped at the M12 maximum instead of rejecting the match |
| `58a6e79c` | 2026-11-02 | docs: Run F1 report (root causes, fixes, tests, limits) |
| `e47401ca` | 2026-11-02 | test(transfers): cover registration with the accepted contract and competing offers; adapt exhaustive matches |
| `fd1b923f` | 2026-11-02 | fix(contracts): a contract alert that was dealt with stops interrupting the advance every day |
| `87c34e3a` | 2026-11-02 | feat(transfers): the player has a visible step before a paid transfer the manager makes completes |
| `69203423` | 2026-11-02 | feat(squad): senior squad list capacity is counted once and the refusal gives its numbers |
| `49cce5f6` | 2026-11-02 | fix(market): national-squad fillers and over-rated opening free agents no longer flood the market |
| `2ba76b67` | 2026-11-02 | fix(match): 2D replay no longer fails on shirt numbers, and failures say why |
| `19606b9d` | 2026-11-02 | feat(transfers): player consent for paid moves and delegated player recruitment |
| `77d8caa8` | 2026-11-02 | feat(ui): advance until date |
| `917d3fe3` | 2026-11-02 | test(time): fast-forward equals single days; benchmark 7/30/90 days and a season |
| `be6b701f` | 2026-11-02 | feat(time): fast-forward the career to a date |
| `209ef1b1` | 2026-11-02 | perf(turn): price a club's wages without reading every player's contract |
| `f2ae4c7b` | 2026-11-02 | chore(store): drop unused FreeAgentTalkStatus re-export |
| `9f7824b4` | 2026-11-02 | fix(data): collapse nested if in identity dedup; keep provenance doc independent of generated names |
| `d06eae17` | 2026-11-02 | feat(delegation): assistant coach that executes delegated decisions within limits |
| `729e8676` | 2026-11-02 | fix(data): distinct generated identities, flagged synthetic careers, roster integrity audit |
| `e8599b45` | 2026-11-02 | feat(transfers): free agents are negotiated with, not signed on the spot |
| `2556b1aa` | 2026-11-02 | feat(match): make 2D watch, quick simulation and stored replay discoverable and explicit |
| `6cb44a0d` | 2026-11-01 | feat(gui-validation): opt-in isolated data root for GUI testing |
| `6997ea98` | 2026-11-01 | test(a11y): cover the keyboard, dialog and menu behaviour changed by the Biome fixes |
| `80a1e975` | 2026-11-01 | fix(a11y): resolve remaining Biome a11y diagnostics; drop dead DISCORD_INVITE_URL |
| `68298221` | 2026-11-01 | fix(a11y): make clickable rows, cards and backdrops keyboard-operable |
| `cf9260e2` | 2026-11-01 | fix(a11y): associate form labels with their controls |
| `55714d84` | 2026-11-01 | refactor(ui): remove non-null assertions in production code and tests |
| `61364eb3` | 2026-10-31 | fix(persistence): stable inbox/news order, load no longer moves matches, safer Run 2 repair |
| `34ddc136` | 2026-10-31 | merge: integrate Run 4 season engine into the Run 1-3 integration |
| `306d4fa4` | 2026-10-31 | feat(seasons): four-season lifecycle gate, SQLite reload checks, milestone summary |
| `97939e4b` | 2026-10-31 | test(db): repair Run 2 dev saves, cover both migration paths and combined transfer+tactics careers |
| `69737e8d` | 2026-10-31 | merge: integrate Run 2 tactics with Run 1 transfers |
| `6ac31fe2` | 2026-10-31 | feat(ui): deal terms in the bid form, signing bonus for free agents, in all locales |
| `f80b3233` | 2026-10-31 | fix(transfers): settle sell-on clauses on loan buy-options, keep inbox answers atomic |
| `8c8c6b57` | 2026-10-31 | feat(transfers): signing bonuses, fee instalments, sell-on clauses, player consent, inbox answers |
| `2f7e0c50` | 2026-10-31 | docs: record run 1 scope, limitations and verification environment |
| `00b06d4a` | 2026-10-31 | feat(ui): deadline panel, promise toggle and promise status, in all locales |
| `0699b36a` | 2026-10-31 | feat(commands): expose the promise on free-agent offers and the deadline summary |
| `68578d8c` | 2026-10-31 | feat(transfers): stepping-stone promise and deadline-day expiry |
