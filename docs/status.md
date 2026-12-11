# Project status

*As of 10 December 2026.* AP Football Manager is a **local playtest candidate**. It is built and tested on the author's machine; it has not been validated by anyone else, is not notarised, and has no public installer.

## What works (tested)

The Rust workspace and the frontend suites pass at the tested commit ([release-acceptance.md](validation/release-acceptance.md) lists every gate with its result). Careers of ten seasons run through the real daily turn, save and reload with identical fingerprints, and keep every financial, registration and population invariant. The three European club competitions are drawn, scheduled and verified every season (see [continental-draw-reliability.md](validation/continental-draw-reliability.md)).

## Recruitment and manager interactions (PLAYTEST24)

An ambitious buyer now looks for a clearly better player even in a squad with no need, the recruitment status says which phase it is in and why, and the manager can hold a squad meeting (Squad screen), give pre-match, half-time and post-match talks and take pre- and post-match press conferences, all through one validated backend path. The old talk and press commands, which trusted the client and let a conference be held every day for a squad-wide morale gain, are gone. Words move morale only: **the match engines read no morale, so no talk changes a result**. Evidence, root causes and open items: [delegated-recruitment-and-manager-interactions.md](validation/delegated-recruitment-and-manager-interactions.md). **Native acceptance of all of it: NOT VERIFIED — owner playtest required.**

## Analytics and sharing (ANALYTICS26, partly done)

Season reviews are now kept for every club the manager has worked at and can be reopened at a former club
or while unemployed; their leaders are counted match by match for the club (never from a player's
season totals), and they carry the season's money from the cash journal. Scouting ranges now report a
disputed ceiling apart from a disputed ability, ignore readings months old, and never show a point. An
**Analysis** tab shows the club's results and the detail the match engine measured (a match it did not
measure is "not measured", never a zero). Not done: pre- and post-match analysis, player comparison,
export, the Players and Opponent analysis sections, rendered or native acceptance, a new package.
Evidence, trials and limits: [football-analytics-and-sharing.md](validation/football-analytics-and-sharing.md).

## What has not been done

- **The native macOS window has not been operated** by an automated run. A packaged app was launched in isolation and exercised through its backend and a browser fixture only. **Native macOS GUI acceptance: NOT VERIFIED — owner playtest required.**
- No platform other than Apple Silicon macOS has been built or run for this project.
- No public release, notarisation, or distribution. A public build would first need the private match engine published under GPL-compatible terms ([why](development/repository-maintenance.md#the-private-match-engine-m12)).

## Known issues and limits

The complete, severity-ranked list is in [release-acceptance.md](validation/release-acceptance.md#remaining-issues). In short:

- Competitive balance of the five-zone engine is as calibrated; the rejected variants are kept as evidence ([competitive-calibration.md](validation/competitive-calibration.md)) and balance was not reopened.
- An old career cannot gain a competition it never had or the opening ratings of a newer world.
- Some archived reports cite commands by names that have since changed; [the migration map](development/path-migration.md) translates them.

## Where to look next

[Documentation index](README.md) · [Installing and rolling back](user-guide/installation.md) · [Repository maintenance](development/repository-maintenance.md)
