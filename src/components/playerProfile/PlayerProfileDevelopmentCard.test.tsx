import { fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import type { DevelopmentSample, PlayerDevelopment } from "../../services/playerDevelopmentService";
import PlayerProfileDevelopmentCard from "./PlayerProfileDevelopmentCard";
import { saveExport } from "../../services/exportService";
import { DEVELOPMENT_ATTRIBUTE_ORDER } from "./PlayerProfileDevelopment.helpers";

// The chart is drawn by recharts, which needs layout jsdom does not have; the text alternatives are what is tested.
vi.mock("./PlayerDevelopmentChart", () => ({
  PlayerDevelopmentChart: ({ description }: { description: string }) => (
    <div role="img" aria-label={description} />
  ),
  SERIES_DASHES: ["", "6 3", "2 3", "10 3 2 3"],
}));

vi.mock("../../services/exportService", () => ({ saveExport: vi.fn() }));

const t = (key: string, options?: Record<string, string | number>) =>
  options && Object.keys(options).length > 0
    ? `${key}|${Object.entries(options)
        .map(([k, v]) => `${k}=${v}`)
        .join(",")}`
    : key;

const sample = (
  date: string,
  ovr: number,
  over: Partial<DevelopmentSample> = {},
): DevelopmentSample => ({
  date,
  kind: "monthly",
  clubId: "c1",
  onLoan: false,
  youth: false,
  ovr,
  technical: ovr,
  mental: ovr - 5,
  physical: ovr + 5,
  attributes: DEVELOPMENT_ATTRIBUTE_ORDER.map((_, i) => 40 + i),
  seasonMinutes: 900,
  seasonAppearances: 12,
  seasonInjuredDays: 0,
  marketValue: 1_000_000,
  assessedCeiling: null,
  ...over,
});

const development = (
  samples: DevelopmentSample[],
  over: Partial<PlayerDevelopment> = {},
): PlayerDevelopment => ({
  playerId: "p1",
  trackingSince: "2026-07-01",
  ownedNow: true,
  retired: false,
  samples,
  ...over,
});

const view = (value: PlayerDevelopment | null, status: "loading" | "ready" | "failed" = "ready") =>
  render(
    <PlayerProfileDevelopmentCard
      playerName="Ada"
      development={value}
      status={status}
      clubName={(id) => (id === "c2" ? "Lincoln" : "Bayern")}
      formatDate={(d) => `D(${d})`}
      formatMonth={(time) => String(time)}
      formatValue={(v) => `V${v}`}
      t={t}
    />,
  );

describe("PlayerProfileDevelopmentCard", () => {
  /** Given readings that rose, when it renders, then the change is written out with its sign and word, not a colour. */
  it("states the change between the first and the latest reading in words", () => {
    view(development([sample("2026-07-01", 55), sample("2026-12-01", 62)]));
    expect(
      screen.getByText(
        /playerProfile\.development\.change\|label=common\.ovr,first=55,latest=62,delta=\+7,trend=playerProfile\.development\.trend\.up,date=D\(2026-07-01\)/,
      ),
    ).toBeInTheDocument();
  });

  /** Given one reading only, then no trend is claimed. */
  it("claims no trend from one reading", () => {
    view(development([sample("2026-07-01", 55)]));
    expect(screen.getByText("playerProfile.development.oneReading")).toBeInTheDocument();
    expect(screen.queryByRole("img")).not.toBeInTheDocument();
  });

  /** Given a player the club does not own and has no readings for, then it says why instead of showing an empty chart. */
  it("explains a player the club does not own", () => {
    view(development([], { ownedNow: false }));
    expect(screen.getByText("playerProfile.development.notOwned")).toBeInTheDocument();
  });

  /** Given an owned player with no reading yet, then it says the first is coming. */
  it("says an owned player's first reading is coming", () => {
    view(development([]));
    expect(screen.getByText("playerProfile.development.noReadings")).toBeInTheDocument();
  });

  /** Given an owned loanee who is an academy player with an assessed band, then loan, academy and the band as an estimate are shown. */
  it("shows loan status, the academy and the ceiling as an estimate", () => {
    view(
      development([
        sample("2026-07-01", 55, {
          onLoan: true,
          clubId: "c2",
          youth: true,
          assessedCeiling: [70, 82],
        }),
        sample("2026-08-01", 57, {
          onLoan: true,
          clubId: "c2",
          youth: true,
          assessedCeiling: [70, 82],
        }),
      ]),
    );
    expect(screen.getByText("playerProfile.development.onLoan|club=Lincoln")).toBeInTheDocument();
    expect(screen.getByText("playerProfile.development.academy")).toBeInTheDocument();
    expect(screen.getByText("playerProfile.development.ceilingEstimate")).toBeInTheDocument();
    expect(screen.getByText(/ceilingBand\|low=70,high=82/)).toBeInTheDocument();
  });

  /** Given the club's readings, then the table repeats every value as the chart's text alternative. */
  it("gives the readings as a table", () => {
    view(development([sample("2026-07-01", 55), sample("2026-08-01", 57)]));
    fireEvent.click(screen.getByText("playerProfile.development.tableSummary"));
    expect(screen.getAllByRole("row")).toHaveLength(3);
    expect(screen.getByRole("columnheader", { name: "common.ovr" })).toBeInTheDocument();
  });

  /**
   * Given the series checkboxes
   * Then each is named by a label that points at it with `for` (a label nested inside the
   * primitive's own label leaves the input without a name in a real browser, which a unit test's
   * name computation does not notice).
   */
  it("names every series checkbox by a label that points at it", () => {
    view(development([sample("2026-07-01", 55), sample("2026-08-01", 57)]));
    for (const box of screen.getAllByRole("checkbox")) {
      expect(box.id).not.toBe("");
      expect(document.querySelector(`label[for="${box.id}"]`)?.textContent).not.toBe("");
    }
  });

  /** Given an attribute added to the chart, then its change is written too, and at most four lines are allowed. */
  it("adds one attribute and caps the lines at four", () => {
    view(development([sample("2026-07-01", 55), sample("2026-08-01", 57)]));
    fireEvent.click(screen.getByRole("checkbox", { name: "common.attrGroups.technical" }));
    fireEvent.click(screen.getByRole("checkbox", { name: "common.attrGroups.mental" }));
    fireEvent.click(screen.getByRole("checkbox", { name: "common.attrGroups.physical" }));
    expect(screen.getByRole("checkbox", { name: "common.attrGroups.physical" })).toBeChecked();
    // ovr + three groups = four: nothing more can be switched on.
    expect(
      screen
        .getAllByRole("checkbox")
        .every((box) => (box as HTMLInputElement).checked || (box as HTMLInputElement).disabled),
    ).toBe(true);
  });

  /**
   * Given four lines on the chart
   * When the controls that can add a fifth are disabled
   * Then the card says why, and the disabled controls are described by that note.
   */
  it("says why the controls are disabled once four lines are shown", () => {
    view(development([sample("2026-07-01", 55), sample("2026-08-01", 57)]));
    expect(screen.queryByText(/playerProfile\.development\.seriesLimit/)).not.toBeInTheDocument();
    for (const group of ["technical", "mental", "physical"]) {
      fireEvent.click(screen.getByRole("checkbox", { name: `common.attrGroups.${group}` }));
    }
    const note = screen.getByText("playerProfile.development.seriesLimit|max=4");
    for (const box of screen.getAllByRole("checkbox")) {
      expect(box).toHaveAccessibleDescription(note.textContent ?? "");
    }
  });

  /** Given the readings table behind its summary, then a keyboard user can focus and scroll it. */
  it("lets the readings table be focused as a named region", () => {
    view(development([sample("2026-07-01", 55), sample("2026-08-01", 57)]));
    fireEvent.click(screen.getByText("playerProfile.development.tableSummary"));
    const region = screen.getByRole("region", { name: "playerProfile.development.tableCaption" });
    expect(region).toHaveAttribute("tabindex", "0");
  });

  /** Given loading and failure, then each is announced. */
  it("announces loading and a failure, and hides when the game has no answer", () => {
    const loading = view(null, "loading");
    expect(screen.getByRole("status")).toBeInTheDocument();
    loading.unmount();
    const failed = view(null, "failed");
    expect(screen.getByRole("alert")).toBeInTheDocument();
    failed.unmount();
    expect(view(null, "ready").container).toBeEmptyDOMElement();
  });

  /** Given readings with no assessed ceiling, when saved, then that cell is blank, and every
   *  reading of the period is there. */
  it("exports the readings with an unknown ceiling left blank", async () => {
    vi.mocked(saveExport).mockResolvedValue(true);
    view(development([sample("2026-07-01", 55), sample("2026-12-01", 62)]));
    fireEvent.click(screen.getByRole("button", { name: "export.saveCsv" }));
    await screen.findByText("export.saved");
    const csv = vi.mocked(saveExport).mock.calls[0][1];
    expect(csv).toContain("D(2026-07-01),Bayern,55,900,1000000,\r\n");
    expect(csv).toContain("D(2026-12-01),Bayern,62,900,1000000,\r\n");
  });
});
