import { describe, expect, it, vi } from "vitest";

import { seniorListMenuItems } from "./seniorListActions";

const t = (key: string) => key;

describe("seniorListMenuItems", () => {
  it("offers to register an unregistered player and moves him to Senior", () => {
    const move = vi.fn();
    const items = seniorListMenuItems(t, { squad_role: "Unregistered" }, move);
    expect(items.map((item) => item.label)).toEqual(["squad.registerOnSeniorList"]);
    items[0].onClick?.();
    expect(move).toHaveBeenCalledWith("Senior");
  });

  it("offers to leave a registered senior off the list and moves him to Unregistered", () => {
    const move = vi.fn();
    const items = seniorListMenuItems(t, { squad_role: "Senior" }, move);
    expect(items.map((item) => item.label)).toEqual(["squad.leaveOffSeniorList"]);
    items[0].onClick?.();
    expect(move).toHaveBeenCalledWith("Unregistered");
  });

  it("offers nothing for an academy player: the academy has its own tab", () => {
    expect(seniorListMenuItems(t, { squad_role: "Youth" }, vi.fn())).toEqual([]);
  });
});
