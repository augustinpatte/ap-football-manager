import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { beforeAll, beforeEach, describe, expect, it, vi } from "vitest";

import i18n, { i18nReady } from "../../i18n";
import type { WorldDatabaseInfo } from "../../services/worldDatabaseService";
import WorldDatabaseStep from "./WorldDatabaseStep";

const listWorldDatabases = vi.fn();
const findFm24WorldSource = vi.fn();
const installFm24World = vi.fn();
const getFm24InstallStatus = vi.fn();
vi.mock("../../services/worldDatabaseService", () => ({
  listWorldDatabases: () => listWorldDatabases(),
  findFm24WorldSource: () => findFm24WorldSource(),
  installFm24World: (path?: string) => installFm24World(path),
  getFm24InstallStatus: () => getFm24InstallStatus(),
}));

let pickedFile: string | null = null;
vi.mock("@tauri-apps/plugin-dialog", () => ({
  open: () => Promise.resolve(pickedFile),
}));

beforeAll(async () => {
  await i18nReady;
  await i18n.changeLanguage("en");
});

const demo: WorldDatabaseInfo = {
  id: "random",
  name: "be.world.random.name",
  description: "",
  team_count: 440,
  player_count: 9680,
  history_mode: "generated",
  base_year: null,
  snapshot_date: null,
  source: "builtin",
  path: "",
  world_id: "",
  competitions: [],
  start_date: null,
};

const fm24: WorldDatabaseInfo = {
  ...demo,
  id: "file:/data/databases/apfm-fm24-2026.json",
  name: "AP Football Manager — FM24 2026/27",
  team_count: 240,
  player_count: 10137,
  history_mode: "hybrid",
  base_year: 2026,
  source: "user",
  path: "/data/databases/apfm-fm24-2026.json",
  world_id: "apfm-fm24-2026",
  competitions: ["Ligue 1", "Premier League"],
  start_date: "2026-06-01T00:00:00+00:00",
};

function renderStep(onNext = vi.fn()) {
  render(<WorldDatabaseStep onNext={onNext} onBack={vi.fn()} onClose={vi.fn()} />);
  return onNext;
}

describe("WorldDatabaseStep", () => {
  beforeEach(() => {
    listWorldDatabases.mockReset();
    findFm24WorldSource.mockReset();
    installFm24World.mockReset();
    getFm24InstallStatus.mockReset();
    getFm24InstallStatus.mockResolvedValue({
      installed: true,
      outdated: false,
      revision: 2,
      currentRevision: 2,
    });
    pickedFile = null;
  });

  /** Given an installed FM24 world, when the step opens, then it is selected and its scope, start date and leagues are shown. */
  it("shows the installed FM24 world with its scope, start date and leagues", async () => {
    listWorldDatabases.mockResolvedValue([demo, fm24]);

    renderStep();

    expect(await screen.findByText("240 clubs · 2 leagues · 10137 players")).toBeInTheDocument();
    expect(screen.getByText("June 1, 2026")).toBeInTheDocument();
    expect(screen.getByText("Available leagues: 2")).toBeInTheDocument();
    expect(screen.getByText("Selected")).toBeInTheDocument();
    expect(screen.getByText("Local data")).toBeInTheDocument();
  });

  /** Given an installed FM24 world, when continuing, then the file world is handed on with its base year. */
  it("hands the FM24 file and its base year to the flow", async () => {
    listWorldDatabases.mockResolvedValue([demo, fm24]);
    const onNext = renderStep();
    await screen.findByText("Selected");

    fireEvent.click(screen.getByText("Continue"));

    expect(onNext).toHaveBeenCalledWith({
      kind: "file",
      path: "/data/databases/apfm-fm24-2026.json",
      baseYear: 2026,
    });
  });

  /** Given only the demo world, when the step opens, then it offers the install and keeps the demo selectable. */
  it("offers to install the FM24 world when it is absent and still allows the demo", async () => {
    listWorldDatabases.mockResolvedValue([demo]);
    const onNext = renderStep();

    expect(await screen.findByText("Install the FM24 world")).toBeInTheDocument();
    fireEvent.click(screen.getByText("Continue"));

    expect(onNext).toHaveBeenCalledWith({ kind: "demo" });
  });

  /** Given a game that finds the world.db itself, when installing, then no file picker is needed and the new world is selected. */
  it("installs from the source the game found and selects the new world", async () => {
    listWorldDatabases.mockResolvedValueOnce([demo]).mockResolvedValue([demo, fm24]);
    findFm24WorldSource.mockResolvedValue("/data/world.db");
    installFm24World.mockResolvedValue({});
    renderStep();

    fireEvent.click(await screen.findByText("Install the FM24 world"));

    await waitFor(() => expect(installFm24World).toHaveBeenCalledWith("/data/world.db"));
    expect(await screen.findByText("Selected")).toBeInTheDocument();
  });

  /** Given no world.db anywhere and a cancelled picker, when installing, then nothing is installed. */
  it("installs nothing when the player cancels the file picker", async () => {
    listWorldDatabases.mockResolvedValue([demo]);
    findFm24WorldSource.mockResolvedValue(null);
    renderStep();

    fireEvent.click(await screen.findByText("Install the FM24 world"));

    await waitFor(() => expect(screen.getByText("Install the FM24 world")).toBeEnabled());
    expect(installFm24World).not.toHaveBeenCalled();
  });

  /** Given a backend refusal, when installing, then the player reads the translated reason. */
  it("shows the translated reason when the install is refused", async () => {
    listWorldDatabases.mockResolvedValue([demo]);
    findFm24WorldSource.mockResolvedValue("/data/world.db");
    installFm24World.mockRejectedValue("be.error.fm24.checksFailed");
    renderStep();

    fireEvent.click(await screen.findByText("Install the FM24 world"));

    expect(await screen.findByRole("alert")).toHaveTextContent("failed its integrity checks");
  });

  /** Given a world installed by an older version, when the step opens, then it says so and offers the update as the main action. */
  it("flags an outdated world and offers to rebuild it", async () => {
    listWorldDatabases.mockResolvedValue([demo, fm24]);
    getFm24InstallStatus.mockResolvedValue({
      installed: true,
      outdated: true,
      revision: null,
      currentRevision: 2,
    });

    renderStep();

    expect(await screen.findByRole("status")).toHaveTextContent("built by an older version");
    expect(screen.getByText("Update the world")).toBeInTheDocument();
    expect(screen.queryByText("Rebuild from world.db")).not.toBeInTheDocument();
  });

  /** Given an up-to-date world, when the step opens, then no warning is shown. */
  it("shows no warning for a current world", async () => {
    listWorldDatabases.mockResolvedValue([demo, fm24]);

    renderStep();

    await screen.findByText("Rebuild from world.db");
    expect(screen.getByRole("status")).not.toHaveTextContent("built by an older version");
  });

  /** Given an outdated world, when updating, then the world is rebuilt from the found source and the warning clears. */
  it("clears the warning once the world is rebuilt", async () => {
    listWorldDatabases.mockResolvedValue([demo, fm24]);
    getFm24InstallStatus
      .mockResolvedValueOnce({
        installed: true,
        outdated: true,
        revision: null,
        currentRevision: 2,
      })
      .mockResolvedValue({ installed: true, outdated: false, revision: 2, currentRevision: 2 });
    findFm24WorldSource.mockResolvedValue("/data/world.db");
    installFm24World.mockResolvedValue({});
    renderStep();

    fireEvent.click(await screen.findByText("Update the world"));

    await waitFor(() => expect(installFm24World).toHaveBeenCalledWith("/data/world.db"));
    await waitFor(() =>
      expect(screen.getByRole("status")).not.toHaveTextContent("built by an older version"),
    );
  });

  /** Given a world.db found automatically, when choosing another file, then the picker opens and that file is installed. */
  it("lets the player pick another world.db even when one was found", async () => {
    listWorldDatabases.mockResolvedValue([demo, fm24]);
    findFm24WorldSource.mockResolvedValue("/data/world.db");
    pickedFile = "/elsewhere/world.db";
    installFm24World.mockResolvedValue({});
    renderStep();

    fireEvent.click(await screen.findByText("Choose another world.db…"));

    await waitFor(() => expect(installFm24World).toHaveBeenCalledWith("/elsewhere/world.db"));
    expect(findFm24WorldSource).not.toHaveBeenCalled();
  });

  /** Given an install in progress, when it runs, then the buttons are disabled, a progress label shows, and Continue waits. */
  it("shows the build in progress and blocks Continue meanwhile", async () => {
    listWorldDatabases.mockResolvedValue([demo]);
    findFm24WorldSource.mockResolvedValue("/data/world.db");
    let finish: (value: unknown) => void = () => {};
    installFm24World.mockReturnValue(new Promise((resolve) => (finish = resolve)));
    renderStep();

    fireEvent.click(await screen.findByText("Install the FM24 world"));

    expect(await screen.findByText("Building the world…")).toBeInTheDocument();
    expect(screen.getByText("Continue")).toBeDisabled();
    finish({});
    await waitFor(() => expect(screen.getByText("Continue")).toBeEnabled());
  });

  const outdatedStatus = { installed: true, outdated: true, revision: 4, currentRevision: 11 };

  /**
   * Given the outdated world selected
   * When the player continues
   * Then no career starts yet: a dialog says what a career from it would lack, and only the
   * explicit choice to start anyway hands the old world on.
   */
  it("asks before starting a career from an outdated world", async () => {
    listWorldDatabases.mockResolvedValue([demo, fm24]);
    getFm24InstallStatus.mockResolvedValue(outdatedStatus);
    const onNext = renderStep();
    await screen.findByText("Update the world");

    fireEvent.click(screen.getByRole("button", { name: "Continue" }));

    const dialog = screen.getByRole("dialog", { name: "Start with the old world?" });
    expect(dialog).toHaveTextContent("European competitions");
    expect(onNext).not.toHaveBeenCalled();
    fireEvent.click(within(dialog).getByRole("button", { name: "Start with the old world" }));
    expect(onNext).toHaveBeenCalledWith({
      kind: "file",
      path: "/data/databases/apfm-fm24-2026.json",
      baseYear: 2026,
    });
  });

  /**
   * Given the dialog about an outdated world
   * When the player chooses to update
   * Then the world is rebuilt, the dialog closes and no career starts.
   */
  it("rebuilds the world from the dialog without starting a career", async () => {
    listWorldDatabases.mockResolvedValue([demo, fm24]);
    getFm24InstallStatus.mockResolvedValue(outdatedStatus);
    findFm24WorldSource.mockResolvedValue("/data/world.db");
    installFm24World.mockResolvedValue({});
    const onNext = renderStep();
    await screen.findByText("Update the world");
    fireEvent.click(screen.getByRole("button", { name: "Continue" }));

    fireEvent.click(
      within(screen.getByRole("dialog")).getByRole("button", { name: "Update the world" }),
    );

    await waitFor(() => expect(installFm24World).toHaveBeenCalledWith("/data/world.db"));
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
    expect(onNext).not.toHaveBeenCalled();
  });

  /**
   * Given an outdated FM24 world but the demo selected
   * When the player continues
   * Then the demo starts without a question.
   */
  it("asks nothing when the outdated world is not the one selected", async () => {
    listWorldDatabases.mockResolvedValue([demo, fm24]);
    getFm24InstallStatus.mockResolvedValue(outdatedStatus);
    const onNext = renderStep();
    await screen.findByText("Update the world");
    fireEvent.click(screen.getByRole("button", { name: /Demo world/ }));

    fireEvent.click(screen.getByRole("button", { name: "Continue" }));

    expect(onNext).toHaveBeenCalledWith({ kind: "demo" });
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
  });

  /**
   * Given a current world with recorded careers, then one without
   * When the step opens
   * Then the card says how many players have one, or how to get them.
   */
  it.each([
    [7347, "Players with a recorded career: 7347"],
    [null, "No recorded player careers"],
  ])("says what recorded careers the installed world holds (%s)", async (players, text) => {
    listWorldDatabases.mockResolvedValue([demo, fm24]);
    getFm24InstallStatus.mockResolvedValue({
      installed: true,
      outdated: false,
      revision: 11,
      currentRevision: 11,
      historyPlayers: players,
    });

    renderStep();

    expect(await screen.findByText(new RegExp(text))).toBeInTheDocument();
  });

  /**
   * Given the dialog about an outdated world
   * When the player cancels
   * Then it closes, no career starts and nothing is rebuilt.
   */
  it("can be cancelled without starting a career or rebuilding", async () => {
    listWorldDatabases.mockResolvedValue([demo, fm24]);
    getFm24InstallStatus.mockResolvedValue(outdatedStatus);
    const onNext = renderStep();
    await screen.findByText("Update the world");
    const proceed = screen.getByRole("button", { name: "Continue" });
    proceed.focus();
    fireEvent.click(proceed);

    fireEvent.click(within(screen.getByRole("dialog")).getByRole("button", { name: "Cancel" }));

    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
    expect(document.activeElement).toBe(proceed);
    expect(onNext).not.toHaveBeenCalled();
    expect(installFm24World).not.toHaveBeenCalled();
  });

  /**
   * Given a keyboard user on Continue who chooses to update from the dialog
   * When the build runs
   * Then the build is announced in the status line, and that line holds the focus instead of the
   * page body.
   */
  it("announces the build and keeps the focus after updating from the dialog", async () => {
    listWorldDatabases.mockResolvedValue([demo, fm24]);
    getFm24InstallStatus.mockResolvedValue(outdatedStatus);
    findFm24WorldSource.mockResolvedValue("/data/world.db");
    installFm24World.mockReturnValue(new Promise(() => {}));
    renderStep();
    await screen.findByText("Update the world");
    const proceed = screen.getByRole("button", { name: "Continue" });
    proceed.focus();
    fireEvent.click(proceed);

    fireEvent.click(
      within(screen.getByRole("dialog")).getByRole("button", { name: "Update the world" }),
    );

    const status = screen.getByRole("status");
    await waitFor(() => expect(status).toHaveTextContent("Rebuilding from your world.db"));
    expect(document.activeElement).toBe(status);
  });

  /**
   * Given an install status that cannot be read
   * When the step opens
   * Then nothing is claimed about recorded careers either way.
   */
  it("claims nothing about recorded careers when the status cannot be read", async () => {
    listWorldDatabases.mockResolvedValue([demo, fm24]);
    getFm24InstallStatus.mockRejectedValue("be.error.fm24.writeFailed");

    renderStep();

    await screen.findByText("Rebuild from world.db");
    expect(screen.queryByText(/recorded/i)).not.toBeInTheDocument();
  });

  /**
   * Given no installed world yet
   * When the player installs it
   * Then the same status line, there before the click, announces the build and then the result.
   */
  it("keeps one status line through a first install so it is announced", async () => {
    listWorldDatabases.mockResolvedValueOnce([demo]).mockResolvedValue([demo, fm24]);
    findFm24WorldSource.mockResolvedValue("/data/world.db");
    let finish: (value: unknown) => void = () => {};
    installFm24World.mockReturnValue(new Promise((resolve) => (finish = resolve)));
    getFm24InstallStatus.mockResolvedValue({
      installed: true,
      outdated: false,
      revision: 11,
      currentRevision: 11,
      historyPlayers: 7347,
    });
    renderStep();
    const install = await screen.findByText("Install the FM24 world");
    const status = screen.getByRole("status");

    fireEvent.click(install);

    await waitFor(() => expect(status).toHaveTextContent("Rebuilding from your world.db"));
    finish({});
    await waitFor(() => expect(status).toHaveTextContent("7347"));
    expect(screen.getByRole("status")).toBe(status);
  });
});
