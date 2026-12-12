import { describe, expect, it } from "vitest";

import { toCsv } from "../../lib/exports/toCsv";
import type { PlayerRow, PlayerStatistics } from "../../services/analysisService";
import type { AnalysisQuery, Summary, TeamAnalysis } from "../../services/teamAnalysisService";
import { PLAYER_COLUMNS } from "./playerColumns";
import { playersExport } from "./playersExport";
import type { AnalysisNames } from "./shared";
import { teamExport } from "./teamExport";

const t = (key: string) => key;
const names: AnalysisNames = {
  club: (id) => `club:${id}`,
  competition: (id) => `competition:${id}`,
  date: (date) => date,
};

/** The row of the CSV that starts with `first`, split at its commas. */
const rowOf = (csv: string, first: string) =>
  csv
    .split("\r\n")
    .find((line) => line.startsWith(`${first},`))
    ?.split(",");

describe("playersExport", () => {
  /** Given a player with no measured match, then every figure nobody recorded is a blank cell,
   *  never a zero, and the recorded ones are there. */
  it("leaves unrecorded figures blank", () => {
    const unmeasured = Object.fromEntries(
      PLAYER_COLUMNS.map((column) => [column.key, null]),
    ) as unknown as PlayerRow;
    const row = {
      ...unmeasured,
      playerId: "p",
      name: "Kane",
      position: null,
      teamIds: ["a"],
      appearances: 2,
      minutes: 180,
      goals: 1,
      assists: 0,
      ratedMatches: 0,
      detailMinutes: 0,
      averageRating: null,
      goalsPer90: null,
      assistsPer90: null,
      shots: null,
      shotsPer90: null,
      passAccuracy: null,
      tacklesWon: null,
      tacklesPer90: null,
      interceptions: null,
      interceptionsPer90: null,
      cleanSheets: null,
    } as PlayerRow;
    const statistics = {
      measuredMatches: 0,
      matches: 2,
      per90MinMinutes: 270,
    } as PlayerStatistics;
    const csv = toCsv(
      playersExport(statistics, [row], { title: "T", filters: "F" }, names, "today", t),
    );
    const cells = rowOf(csv, "Kane") ?? [];
    const at = (key: string) => cells[3 + PLAYER_COLUMNS.findIndex((c) => c.key === key)];
    expect([at("goals"), at("minutes")]).toEqual(["1", "180"]);
    for (const key of ["rating", "shots", "passAccuracy", "tackles", "interceptions"]) {
      expect(at(key), key).toBe("");
    }
  });
});

describe("teamExport", () => {
  /** Given a selection nobody measured, then the summary's measured figures are blank cells. */
  it("leaves the unmeasured summary figures blank", () => {
    const summary = {
      played: 3,
      wins: 1,
      draws: 1,
      losses: 1,
      goalsForPerMatch: 1,
      goalsAgainstPerMatch: 1,
      pointsPerLeagueMatch: null,
      detail: {
        measuredMatches: 0,
        shotsPerMatch: null,
        conversion: null,
        accuracy: null,
        possession: null,
        passAccuracy: null,
      },
    } as unknown as Summary;
    const analysis = {
      teamId: "a",
      season: 2026,
      matches: [],
      summary,
      home: summary,
      away: summary,
      standing: null,
    } as unknown as TeamAnalysis;
    const query: AnalysisQuery = { teamId: "a", competition: "league", venue: "any" };
    const csv = toCsv(teamExport(analysis, query, names, "today", t));
    expect(rowOf(csv, "analysis.split.played")).toEqual(["analysis.split.played", "3", "3", "3"]);
    for (const key of [
      "analysis.rankings.points",
      "analysis.detail.shotsPerMatch",
      "analysis.export.possessionPercent",
      "analysis.export.passAccuracyPercent",
    ]) {
      expect(rowOf(csv, key), key).toEqual([key, "", "", ""]);
    }
  });
});

describe("teamExport tackles and interceptions", () => {
  /** Given measured tackles and interceptions, then both have their row. */
  it("carries them when they were measured", () => {
    const summary = {
      played: 1,
      wins: 1,
      draws: 0,
      losses: 0,
      goalsForPerMatch: 1,
      goalsAgainstPerMatch: 0,
      pointsPerLeagueMatch: 3,
      detail: {
        measuredMatches: 1,
        shotsPerMatch: 10,
        conversion: 0.1,
        accuracy: 0.5,
        possession: 55,
        passAccuracy: 80,
        tacklesPerMatch: 14.5,
        interceptionsPerMatch: 9,
      },
    } as unknown as Summary;
    const analysis = {
      teamId: "a",
      season: 2026,
      matches: [],
      summary,
      home: summary,
      away: summary,
      standing: null,
    } as unknown as TeamAnalysis;
    const query: AnalysisQuery = { teamId: "a", competition: "league", venue: "any" };
    const csv = toCsv(teamExport(analysis, query, names, "today", t));
    expect(rowOf(csv, "analysis.detail.tacklesPerMatch")?.[1]).toBe("14.5");
    expect(rowOf(csv, "analysis.detail.interceptionsPerMatch")?.[1]).toBe("9");
  });
});
