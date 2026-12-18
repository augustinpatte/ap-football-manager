import { render, screen } from "@testing-library/react";
import { afterEach, beforeAll, describe, expect, it } from "vitest";

import i18n, { changeAppLanguage, i18nReady } from "../../i18n";
import type { PlayerAdvancedStatsSummary } from "./PlayerProfile.helpers";
import PlayerProfileAdvancedStatsCard from "./PlayerProfileAdvancedStatsCard";

const SUMMARY: PlayerAdvancedStatsSummary = {
  percentileEligible: true,
  peerGroup: null,
  seasonRatingRated: false,
  detailRecorded: true,
  metrics: {
    shots: { total: 20, per90: 4, percentile: 2 },
    shotsOnTarget: { total: 10, per90: 2, percentile: null },
    passes: { completed: 80, attempted: 100, accuracy: 80, percentile: null },
    tacklesWon: { total: 9, per90: 1.8, percentile: null },
    interceptions: { total: 6, per90: 1.2, percentile: null },
    foulsCommitted: { total: 5, per90: 1, percentile: null },
  },
};

const DETAIL_NOT_RECORDED =
  "Detailed match statistics are not recorded for matches played in the background.";

describe("PlayerProfileAdvancedStatsCard percentiles", () => {
  beforeAll(async () => {
    await i18nReady;
  });

  afterEach(async () => {
    await changeAppLanguage("en");
  });

  /**
   * Given the game language is Portuguese and a shots percentile of 2
   * When the card renders
   * Then it reads "2.º", not "2nd"
   */
  it("writes the percentile as an ordinal in the game language", async () => {
    await changeAppLanguage("pt");

    render(<PlayerProfileAdvancedStatsCard summary={SUMMARY} t={(key) => key} />);

    expect(screen.getByText("2.º")).toBeInTheDocument();
    expect(screen.queryByText("2nd")).not.toBeInTheDocument();
  });

  /**
   * Given the game language is English
   * When the same card renders
   * Then it reads "2nd"
   */
  it("keeps English suffixes in English", async () => {
    await changeAppLanguage("en");

    render(<PlayerProfileAdvancedStatsCard summary={SUMMARY} t={(key) => key} />);

    expect(screen.getByText("2nd")).toBeInTheDocument();
  });

  /**
   * Given the backend names this season's forwards of the second division as the group
   * When the card renders
   * Then it says which players, which competition and how many the percentiles compare with,
   *      and shows the career totals beside the season's
   */
  it("states the sample the percentiles are measured in, beside the career totals", () => {
    render(
      <PlayerProfileAdvancedStatsCard
        summary={{
          ...SUMMARY,
          peerGroup: {
            competitionId: "div-2",
            competitionName: "Second Division",
            competitionNameKey: null,
            countryId: null,
            season: 2026,
            position: "forward",
            peers: 34,
            minutesRequired: 450,
          },
          career: {
            minutes: 5_000,
            shots: 140,
            shotsOnTarget: 60,
            passSplit: [
              { family: "chain", minutes: 5_000, completed: 900, attempted: 1_100, accuracy: 81.8 },
            ],
            passesUnattributedAttempted: 0,
            tacklesWon: 40,
            interceptions: 30,
            foulsCommitted: 25,
          },
        }}
        t={i18n.t}
      />,
    );

    expect(
      screen.getByText(/^Forwards in Second Division this season\. Players with the 450 minutes/),
    ).toBeInTheDocument();
    expect(screen.getByText("Career: 140")).toBeInTheDocument();
    // The career's passes name their definition: a bare "900 / 1100" would claim they are one thing.
    expect(screen.getByText(/^Career: Classic engine: 900 of 1100 passes/)).toBeInTheDocument();
    expect(screen.queryByText("Career: 900 / 1100")).not.toBeInTheDocument();
  });

  /**
   * Given the backend refuses a percentile because the league has no recorded match yet
   * When the card renders
   * Then it says why, names no comparison group and shows no career line
   */
  it("says why there is no percentile", () => {
    render(
      <PlayerProfileAdvancedStatsCard
        summary={{ ...SUMMARY, noPercentile: "noMatches" }}
        t={i18n.t}
      />,
    );

    expect(screen.getByText(/No match recorded in this season's league yet/)).toBeInTheDocument();
    expect(screen.queryByText(/players have the/)).not.toBeInTheDocument();
    expect(screen.queryByText(/^Career:/)).not.toBeInTheDocument();
  });

  /**
   * Given a player of a club the game simulates in the background (no minute of his season had
   * its shots and passes recorded)
   * When the card renders
   * Then it says so and shows no number, not a row of zeros
   */
  it("shows nothing measured, and says why, when the detail was not recorded", () => {
    const unrecorded: PlayerAdvancedStatsSummary = {
      ...SUMMARY,
      detailRecorded: false,
      metrics: {
        shots: { total: 0, per90: null, percentile: null },
        shotsOnTarget: { total: 0, per90: null, percentile: null },
        passes: { completed: 0, attempted: 0, accuracy: null, percentile: null },
        tacklesWon: { total: 0, per90: null, percentile: null },
        interceptions: { total: 0, per90: null, percentile: null },
        foulsCommitted: { total: 0, per90: null, percentile: null },
      },
    };

    render(<PlayerProfileAdvancedStatsCard summary={unrecorded} t={(key) => key} />);

    expect(screen.getByText(DETAIL_NOT_RECORDED)).toBeInTheDocument();
    expect(screen.queryByText("0")).not.toBeInTheDocument();
    expect(screen.queryByText("0 / 0")).not.toBeInTheDocument();
  });

  /**
   * Given a player whose other detail was recorded but whose passes were not (the 2D engine
   * named no passer)
   * When the card renders
   * Then the passes read as absent, for the season and the career, not as none attempted
   */
  it("shows passes that were not recorded as absent, not as zero", () => {
    render(
      <PlayerProfileAdvancedStatsCard
        summary={{
          ...SUMMARY,
          metrics: {
            ...SUMMARY.metrics,
            passes: { completed: 0, attempted: 0, accuracy: null, percentile: null },
          },
          career: {
            minutes: 900,
            shots: 20,
            shotsOnTarget: 10,
            passSplit: [],
            passesUnattributedAttempted: 0,
            tacklesWon: 9,
            interceptions: 6,
            foulsCommitted: 5,
          },
        }}
        t={i18n.t}
      />,
    );

    expect(screen.queryByText("0 / 0")).not.toBeInTheDocument();
    expect(screen.queryByText("Career: 0 / 0")).not.toBeInTheDocument();
    expect(screen.getByText("Career: 20")).toBeInTheDocument();
  });

  const CAREER_BASE = {
    minutes: 5_000,
    shots: 140,
    shotsOnTarget: 60,
    tacklesWon: 40,
    interceptions: 30,
    foulsCommitted: 25,
  };

  /**
   * Given a career across both engines (classic and managed) with its passes split by definition,
   * When the card renders,
   * Then each definition has its own career line and no pooled count appears anywhere.
   */
  it("shows a career across both engines by definition, never pooled", () => {
    render(
      <PlayerProfileAdvancedStatsCard
        summary={{
          ...SUMMARY,
          career: {
            ...CAREER_BASE,
            passSplit: [
              { family: "chain", minutes: 1_800, completed: 380, attempted: 490, accuracy: 77.6 },
              { family: "spatial", minutes: 900, completed: 180, attempted: 230, accuracy: 78.3 },
            ],
            passesUnattributedAttempted: 0,
          },
        }}
        t={i18n.t}
      />,
    );

    expect(screen.getByText(/^Career: Classic engine: 380 of 490 passes/)).toBeInTheDocument();
    expect(screen.getByText(/^Career: Managed engine: 180 of 230 passes/)).toBeInTheDocument();
    expect(screen.queryByText(/560 \/ 720/)).not.toBeInTheDocument();
  });

  /**
   * Given passes no definition can claim (folded away before definitions were kept),
   * When the card renders,
   * Then they are named as not counted, not added to a definition and not dropped silently.
   */
  it("says how many career passes no definition can claim", () => {
    render(
      <PlayerProfileAdvancedStatsCard
        summary={{
          ...SUMMARY,
          career: {
            ...CAREER_BASE,
            passSplit: [
              { family: "chain", minutes: 90, completed: 20, attempted: 25, accuracy: 80 },
            ],
            passesUnattributedAttempted: 300,
          },
        }}
        t={i18n.t}
      />,
    );

    expect(screen.getByText(/Passes with no recorded definition: 300/)).toBeInTheDocument();
  });

  /**
   * Given a card whose headline passes are withheld because some passes have no definition,
   * Then the scope note says how many, so the missing figure is explained where it is missing.
   */
  it("explains a withheld headline pass figure in the scope note", () => {
    render(
      <PlayerProfileAdvancedStatsCard
        summary={{
          ...SUMMARY,
          metrics: {
            ...SUMMARY.metrics,
            passes: {
              completed: 0,
              attempted: 0,
              accuracy: null,
              percentile: null,
              family: null,
              split: [],
              unattributedAttempted: 100,
            },
          },
        }}
        t={i18n.t}
      />,
    );

    expect(screen.getByText(/Passes with no recorded definition: 100/)).toBeInTheDocument();
  });

  /**
   * Given a season in which the engine recorded passes and the player made none (a measured zero),
   *       and one in which it recorded none,
   * Then the first reads "0 / 0" with no rate and the second reads as absent: unmeasured is not zero.
   */
  it("tells a measured zero from passes that were not recorded", () => {
    const withPasses = (passes: PlayerAdvancedStatsSummary["metrics"]["passes"]) => ({
      ...SUMMARY,
      metrics: { ...SUMMARY.metrics, passes },
    });
    const measured = render(
      <PlayerProfileAdvancedStatsCard
        summary={withPasses({
          completed: 0,
          attempted: 0,
          accuracy: null,
          percentile: null,
          family: "spatial",
        })}
        t={i18n.t}
      />,
    );
    expect(screen.getByText("0 / 0")).toBeInTheDocument();
    measured.unmount();

    render(
      <PlayerProfileAdvancedStatsCard
        summary={withPasses({
          completed: 0,
          attempted: 0,
          accuracy: null,
          percentile: null,
          family: null,
        })}
        t={i18n.t}
      />,
    );
    expect(screen.queryByText("0 / 0")).not.toBeInTheDocument();
  });

  /**
   * The control for the test above: with the detail recorded, the note is absent and the totals
   * show, so the previous test cannot pass for a card that hides everything.
   */
  it("shows the totals and no note when the detail was recorded", () => {
    render(<PlayerProfileAdvancedStatsCard summary={SUMMARY} t={(key) => key} />);

    expect(screen.queryByText(DETAIL_NOT_RECORDED)).not.toBeInTheDocument();
    expect(screen.getByText("20")).toBeInTheDocument();
  });
});
