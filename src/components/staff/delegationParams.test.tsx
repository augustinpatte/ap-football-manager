import { renderHook } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";

import { formatDate } from "../../lib/dateFormatting";
import { formatExactMoney } from "../../lib/helpers";
import { useDelegationParams } from "./delegationParams";

vi.mock("react-i18next", () => ({
  useTranslation: () => ({ t: (key: string) => key, i18n: { language: "fr" } }),
}));

const named = (params: [string, string][]) =>
  renderHook(() => useDelegationParams()).result.current(params);

describe("useDelegationParams", () => {
  it("reads wages and prices as money, not as bare digits", () => {
    expect(
      named([
        ["wage", "12000"],
        ["offered", "4500000"],
      ]),
    ).toEqual({
      wage: formatExactMoney(12000),
      offered: formatExactMoney(4500000),
    });
  });

  it("reads what the club paid recently as money, so a sale below it shows a price", () => {
    expect(named([["paid", "35000000"]])).toEqual({ paid: formatExactMoney(35000000) });
  });

  it("reads a date in the player's language, not as the saved string", () => {
    expect(named([["date", "2027-06-30"]])).toEqual({ date: formatDate("2027-06-30", "fr") });
  });

  it("translates the slot of the side a signing is for", () => {
    expect(named([["role", "CenterBack"]])).toEqual({ role: "common.positions.CenterBack" });
  });

  it("leaves a name as it is", () => {
    expect(named([["player", "Güler"]])).toEqual({ player: "Güler" });
  });
});
