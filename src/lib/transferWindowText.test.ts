import { describe, expect, it } from "vitest";
import type { TFunction } from "i18next";

import type { TransferWindowContextData } from "../store/types";
import { agreedDealsLine, nextWindowLine, transferWindowBadgeText } from "./transferWindowText";

/** A translator that shows the key and its params, so the test reads which text was chosen. */
const t = ((key: string, params?: Record<string, string>) =>
  params ? `${key}|${JSON.stringify(params)}` : key) as unknown as TFunction;

function windowContext(overrides: Partial<TransferWindowContextData>): TransferWindowContextData {
  return {
    status: "Closed",
    opens_on: null,
    closes_on: null,
    days_until_opens: null,
    days_remaining: null,
    ...overrides,
  };
}

describe("transfer window text", () => {
  /** Given an open winter window / When the badge is read / Then it names the window. */
  it("names the open window in the badge", () => {
    const text = transferWindowBadgeText(t, windowContext({ status: "Open", kind: "Winter" }));
    expect(text).toContain("season.transferWindowKindStatus.Open");
    expect(text).toContain("season.windowKind.Winter");
  });

  /** Given a closed market / When the badge is read / Then it says the window is closed. */
  it("says closed when no window is open, whatever the next one is", () => {
    expect(transferWindowBadgeText(t, windowContext({ status: "Closed", kind: "Winter" }))).toBe(
      "season.transferWindowStatus.Closed",
    );
  });

  /** Given a context from before windows had a kind / Then the plain wording stands. */
  it("keeps the plain status for a context without a kind", () => {
    expect(transferWindowBadgeText(t, windowContext({ status: "Open" }))).toBe(
      "season.transferWindowStatus.Open",
    );
  });

  /** Given an open summer window followed by a winter one / Then the next line is the winter one. */
  it("points at the following window while one is open", () => {
    const line = nextWindowLine(
      t,
      windowContext({
        status: "Open",
        kind: "Summer",
        following_kind: "Winter",
        following_opens_on: "2027-01-01",
      }),
      "en",
    );
    expect(line).toContain("season.windowNext");
    expect(line).toContain("season.windowKind.Winter");
  });

  /** Given a closed market waiting for the summer window / Then the next line is that window. */
  it("points at the window a closed market is waiting for", () => {
    const line = nextWindowLine(
      t,
      windowContext({ status: "Closed", kind: "Summer", opens_on: "2027-07-01" }),
      "en",
    );
    expect(line).toContain("season.windowKind.Summer");
  });

  /** Given an open window / Then deals register before it closes; given a closed one / Then they
   *  wait for the next opening. */
  it("tells whether an agreed deal completes now or at the next opening", () => {
    expect(
      agreedDealsLine(t, windowContext({ status: "Open", closes_on: "2027-01-31" }), "en"),
    ).toContain("season.windowDealsRegisterBy");
    expect(
      agreedDealsLine(
        t,
        windowContext({ status: "Closed", kind: "Winter", opens_on: "2027-01-01" }),
        "en",
      ),
    ).toContain("season.windowDealsRegisterOn");
    expect(agreedDealsLine(t, windowContext({ status: "Closed" }), "en")).toBeNull();
  });
});
