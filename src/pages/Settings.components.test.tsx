import { fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";

import { Toggle } from "./Settings.components";

describe("Toggle", () => {
  /**
   * Given a settings switch with a label
   * When a screen reader or the keyboard meets it
   * Then it is a switch with that name and its state, and it flips the value when activated.
   */
  it("is a named switch that reports and changes its state", () => {
    const onChange = vi.fn();
    render(<Toggle checked={false} onChange={onChange} label="Show match commentary" />);

    const control = screen.getByRole("switch", { name: "Show match commentary" });
    expect(control).toHaveAttribute("aria-checked", "false");
    fireEvent.click(control);
    expect(onChange).toHaveBeenCalledWith(true);
  });

  it("reports an on switch as checked", () => {
    render(<Toggle checked onChange={vi.fn()} label="Auto-save" />);
    expect(screen.getByRole("switch", { name: "Auto-save" })).toHaveAttribute(
      "aria-checked",
      "true",
    );
  });
});
