import { fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";

import type { NegotiationPolicy } from "../../store/types";
import NegotiationPolicyCard from "./NegotiationPolicyCard";

vi.mock("react-i18next", () => ({
  useTranslation: () => ({ t: (key: string) => key, i18n: { language: "en" } }),
}));

const policy: NegotiationPolicy = {
  selling: "firm",
  buying: "economical",
  preferred_squad_size: 27,
  secure_replacements: true,
};

describe("NegotiationPolicyCard", () => {
  it("shows the saved policy", () => {
    render(<NegotiationPolicyCard policy={policy} busy={false} onSave={vi.fn()} />);
    expect(
      screen.getByRole("combobox", { name: "staff.delegation.policy.selling" }),
    ).toHaveTextContent("staff.delegation.policy.sellingStance.firm");
    expect(
      screen.getByRole("combobox", { name: "staff.delegation.policy.size" }),
    ).toHaveTextContent("27");
    expect(screen.getByRole("checkbox", { name: "staff.delegation.policy.secure" })).toBeChecked();
  });

  it("saves the whole policy with the one change made", async () => {
    const save = vi.fn();
    render(<NegotiationPolicyCard policy={policy} busy={false} onSave={save} />);
    fireEvent.click(screen.getByRole("checkbox", { name: "staff.delegation.policy.secure" }));
    expect(save).toHaveBeenCalledWith({ ...policy, secure_replacements: false });
  });

  it("reads a career without a policy as balanced, twenty-five, replacements first", () => {
    render(<NegotiationPolicyCard policy={undefined} busy={false} onSave={vi.fn()} />);
    expect(
      screen.getByRole("combobox", { name: "staff.delegation.policy.buying" }),
    ).toHaveTextContent("staff.delegation.policy.buyingStance.balanced");
    expect(
      screen.getByRole("combobox", { name: "staff.delegation.policy.size" }),
    ).toHaveTextContent("25");
  });
});
