import { invoke } from "@tauri-apps/api/core";
import { beforeEach, describe, expect, it, vi } from "vitest";

import { getMatchAnalysis, getOpponentReport, getPlayerStatistics } from "./analysisService";
import { saveExport } from "./exportService";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));

describe("analysis and export commands", () => {
  beforeEach(() => {
    vi.mocked(invoke).mockReset();
  });

  /** Given a match asked about, then the command and argument the backend registers are used. */
  it("asks for a match's analysis by its fixture", async () => {
    vi.mocked(invoke).mockResolvedValue(null);
    await expect(getMatchAnalysis("f1")).resolves.toBeNull();
    expect(invoke).toHaveBeenCalledWith("get_match_analysis", { fixtureId: "f1" });
  });

  /** Given a player query, then it is sent whole under `query`. */
  it("asks for player statistics with the query", async () => {
    vi.mocked(invoke).mockResolvedValue({ rows: [] });
    const query = { teamId: "mine", limit: 25 } as Parameters<typeof getPlayerStatistics>[0];
    await expect(getPlayerStatistics(query)).resolves.toEqual({ rows: [] });
    expect(invoke).toHaveBeenCalledWith("get_player_statistics", { query });
  });

  /** Given no club picked, then the next opponent is asked for with a null club. */
  it("asks for the next opponent without a club", async () => {
    vi.mocked(invoke).mockResolvedValue(null);
    await getOpponentReport();
    expect(invoke).toHaveBeenCalledWith("get_opponent_report", { teamId: null });
    await getOpponentReport("rival");
    expect(invoke).toHaveBeenLastCalledWith("get_opponent_report", { teamId: "rival" });
  });

  /** Given an export saved, then the name and text go to the save command, and only its `true`
   *  counts as saved. */
  it("saves an export through the dialog command", async () => {
    vi.mocked(invoke).mockResolvedValue(true);
    await expect(saveExport("a.csv", "x")).resolves.toBe(true);
    expect(invoke).toHaveBeenCalledWith("save_export", { fileName: "a.csv", contents: "x" });
    vi.mocked(invoke).mockResolvedValue(false);
    await expect(saveExport("a.csv", "x")).resolves.toBe(false);
  });
});
