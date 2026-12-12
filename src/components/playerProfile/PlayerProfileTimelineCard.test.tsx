import { fireEvent, render, screen, within } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import type { PlayerTimeline, TimelineEntry } from "../../services/playerTimelineService";
import { saveExport } from "../../services/exportService";
import PlayerProfileTimelineCard from "./PlayerProfileTimelineCard";

// A translator that shows the key and every figure, so the test sees what the sentence is built from.
const t = (key: string, options?: Record<string, string | number>) =>
  options && Object.keys(options).length > 0
    ? `${key}|${Object.entries(options)
        .map(([k, v]) => `${k}=${v}`)
        .join(",")}`
    : key;

const entry = (
  over: Partial<TimelineEntry> & Pick<TimelineEntry, "key" | "kind">,
): TimelineEntry => ({
  source: "milestone",
  date: "2026-09-01",
  season: 2026,
  precision: "day",
  clubId: "c1",
  competitionId: "",
  fixtureId: "",
  value: 0,
  detail: "",
  ...over,
});

const timeline = (
  entries: TimelineEntry[],
  over: Partial<PlayerTimeline> = {},
): PlayerTimeline => ({
  playerId: "p1",
  trackingSince: "2026-08-01",
  followed: true,
  retired: false,
  movementsKnown: true,
  entries,
  ...over,
});

const render_ = (value: PlayerTimeline | null, status: "loading" | "ready" | "failed" = "ready") =>
  render(
    <PlayerProfileTimelineCard
      playerName="Ada"
      timeline={value}
      status={status}
      clubName={(id) => (id === "c1" ? "Bayern" : "")}
      competitionName={(id) => (id === "league" ? "Bundesliga" : "")}
      formatDate={(date) => `D(${date})`}
      onSelectClub={vi.fn()}
      t={t}
    />,
  );

vi.mock("../../services/exportService", () => ({ saveExport: vi.fn() }));

describe("PlayerProfileTimelineCard", () => {
  /** Given a followed player's milestones, when the card renders, then newest comes first and the coverage date is stated. */
  it("lists the newest first and says since when the game has recorded", () => {
    render_(
      timeline([
        entry({ key: "a", kind: "firstAppearance", date: "2026-08-20" }),
        entry({ key: "b", kind: "firstGoal", date: "2026-09-12" }),
      ]),
    );
    const items = within(screen.getByRole("list")).getAllByRole("listitem");
    expect(items[0]).toHaveTextContent("playerProfile.timeline.kind.firstGoal");
    expect(items[1]).toHaveTextContent("playerProfile.timeline.kind.firstAppearance");
    expect(
      screen.getByText(/playerProfile\.timeline\.coverage\|date=D\(2026-08-01\)/),
    ).toBeInTheDocument();
  });

  /** Given an entry the game only saw later, when it renders, then the date reads "by". */
  it("words an observed date as a latest date, not an exact one", () => {
    render_(
      timeline([
        entry({ key: "a", kind: "majorInjury", precision: "observed", detail: "x", value: 40 }),
      ]),
    );
    expect(
      screen.getByText(/playerProfile\.timeline\.dateObserved\|date=D\(2026-09-01\)/),
    ).toBeInTheDocument();
  });

  /** Given a player the game does not follow, then it says so and shows only what it has. */
  it("says an unfollowed player has only registered moves", () => {
    render_(
      timeline([entry({ key: "m", kind: "transfer", source: "archive" })], { followed: false }),
    );
    expect(screen.getByText("playerProfile.timeline.notFollowed")).toBeInTheDocument();
  });

  /** Given a filter, when it is chosen, then only that category lists; and a category with nothing says so. */
  it("filters and explains an empty view", () => {
    render_(timeline([entry({ key: "a", kind: "firstGoal" })]));
    fireEvent.click(screen.getByRole("radio", { name: "playerProfile.timeline.filter.injuries" }));
    expect(screen.queryByRole("list")).not.toBeInTheDocument();
    expect(screen.getByText("playerProfile.timeline.empty")).toBeInTheDocument();
    fireEvent.click(screen.getByRole("radio", { name: "playerProfile.timeline.filter.matches" }));
    expect(screen.getAllByRole("listitem")).toHaveLength(1);
  });

  /** Given a long history, when it renders, then a page shows and the rest comes on request. */
  it("pages a long history", () => {
    const many = Array.from({ length: 30 }, (_, n) =>
      entry({
        key: `k${String(n).padStart(2, "0")}`,
        kind: "appearanceLandmark",
        date: `2026-09-${String((n % 28) + 1).padStart(2, "0")}`,
      }),
    );
    render_(timeline(many));
    expect(screen.getAllByRole("listitem")).toHaveLength(12);
    fireEvent.click(
      screen.getByRole("button", { name: /playerProfile\.timeline\.showMore\|count=18/ }),
    );
    expect(screen.getAllByRole("listitem")).toHaveLength(24);
  });

  /** Given a kind a newer backend invented, then it is not shown and nothing breaks. */
  it("leaves out a kind it cannot word", () => {
    render_(
      timeline([entry({ key: "a", kind: "somethingNew" }), entry({ key: "b", kind: "firstGoal" })]),
    );
    expect(screen.getAllByRole("listitem")).toHaveLength(1);
  });

  /** Given the club of an entry, when its button is used, then the club is opened. */
  it("opens the club of an entry", () => {
    const onSelectClub = vi.fn();
    render(
      <PlayerProfileTimelineCard
        playerName="Ada"
        timeline={timeline([entry({ key: "a", kind: "firstGoal" })])}
        status="ready"
        clubName={() => "Bayern"}
        competitionName={() => ""}
        formatDate={(d) => d}
        onSelectClub={onSelectClub}
        t={t}
      />,
    );
    fireEvent.click(
      screen.getByRole("button", { name: /playerProfile\.timeline\.openClub\|club=Bayern/ }),
    );
    expect(onSelectClub).toHaveBeenCalledWith("c1");
  });

  /** Given loading, a failure and no answer, then each is announced or left out as it should be. */
  it("announces loading and failure and hides when the game has no answer", () => {
    const { unmount } = render_(null, "loading");
    expect(screen.getByRole("status")).toHaveTextContent("playerProfile.timeline.loading");
    unmount();
    const failed = render_(null, "failed");
    expect(screen.getByRole("alert")).toHaveTextContent("playerProfile.timeline.failed");
    failed.unmount();
    const none = render_(null, "ready");
    expect(none.container).toBeEmptyDOMElement();
  });

  /** Given a retired player whose record kept no moves, then the card says they are unknown, not absent. */
  it("says a retired player's moves are unknown when the archive kept none", () => {
    render_(timeline([], { retired: true, movementsKnown: false }));
    expect(screen.getByRole("note")).toHaveTextContent("playerProfile.timeline.movesUnknown");
  });

  /** Given a retired player whose moves were kept, then no such note is shown (the control). */
  it("does not claim the moves are unknown when they were kept", () => {
    render_(timeline([], { retired: true, movementsKnown: true }));
    expect(screen.queryByText("playerProfile.timeline.movesUnknown")).not.toBeInTheDocument();
  });

  /** Given the timeline saved, then every entry is in it under the player's name, in the screen's
   *  sentences. */
  it("exports the timeline", async () => {
    vi.mocked(saveExport).mockResolvedValue(true);
    render_(
      timeline([
        entry({ key: "a", kind: "firstAppearance", date: "2026-08-20" }),
        entry({ key: "b", kind: "firstGoal", date: "2026-09-12" }),
      ]),
    );
    fireEvent.click(screen.getByRole("button", { name: "export.saveCsv" }));
    await screen.findByText("export.saved");
    const [name, csv] = vi.mocked(saveExport).mock.calls[0];
    expect(name).toMatch(/^Ada/);
    // One row a milestone: the date, then the sentence (quoted when it holds a comma).
    expect(csv).toMatch(/2026-09-12,"?playerProfile\.timeline\.kind\.firstGoal/);
    expect(csv).toMatch(/2026-08-20,"?playerProfile\.timeline\.kind\.firstAppearance/);
  });
});
