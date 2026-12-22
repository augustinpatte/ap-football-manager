import { act, fireEvent, render, screen } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import type { ReplayAvailability } from "../../services/matchReplayService";

const service = vi.hoisted(() => ({ listMatchReplays: vi.fn(), loadMatchReplay: vi.fn() }));
vi.mock("../../services/matchReplayService", () => service);
vi.mock("react-i18next", () => {
  const t = (key: string, options?: { count?: number }) =>
    options?.count === undefined ? key : `${key}|${options.count}`;
  return { useTranslation: () => ({ t }) };
});

import { ReplayOffer, ReplayRetentionNote } from "./ReplayOffer";
import { useStoredReplays } from "./useStoredReplays";

const LISTED: ReplayAvailability = {
  limit: 5,
  replays: [
    { competition_id: "league", fixture_id: "kept", kept: true },
    { competition_id: "league", fixture_id: "dropped", kept: false },
  ],
};

function Calendar({ revision = 1 }: { revision?: number | null }) {
  const replays = useStoredReplays(revision);
  return (
    <>
      <ReplayRetentionNote replays={replays} />
      {["kept", "dropped", "never"].map((id) => (
        <div key={id} data-testid={id}>
          <ReplayOffer replays={replays} competitionId="league" fixtureId={id} />
        </div>
      ))}
      <div data-testid="other-competition">
        <ReplayOffer replays={replays} competitionId="cup" fixtureId="kept" />
      </div>
      <output>{replays.replayJson ?? replays.error}</output>
    </>
  );
}

const settle = () => act(async () => void (await Promise.resolve()));
const watch = () => screen.getByRole("button", { name: "match.reviewMatch" });

describe("the calendar's 2D replays", () => {
  beforeEach(() => {
    service.listMatchReplays.mockReset().mockResolvedValue(LISTED);
    service.loadMatchReplay.mockReset();
  });

  /** Given one kept, one dropped and one never recorded, when shown, then only the kept one offers a replay and the others say why not. */
  it("offers a replay only where one is stored and says why elsewhere", async () => {
    render(<Calendar />);
    await settle();
    expect(screen.getAllByRole("button")).toHaveLength(1);
    expect(screen.getByTestId("kept")).toContainElement(watch());
    expect(screen.getByTestId("dropped")).toHaveTextContent("schedule.replay.expired");
    expect(screen.getByTestId("never")).toHaveTextContent("schedule.replay.none");
    expect(screen.getByTestId("other-competition")).toHaveTextContent("schedule.replay.none");
    expect(screen.getByText("schedule.replay.kept|5")).toBeInTheDocument();
    expect(service.listMatchReplays).toHaveBeenCalledOnce();
  });

  /** Given the list cannot be read, when shown and tried again, then no match claims anything until it is, and then it does. */
  it("claims nothing when the list cannot be read, and tries again on request", async () => {
    service.listMatchReplays.mockRejectedValueOnce(new Error("locked"));
    render(<Calendar />);
    await settle();
    expect(screen.getByRole("alert")).toHaveTextContent("schedule.replay.unknown");
    expect(screen.getByTestId("never")).toBeEmptyDOMElement();

    fireEvent.click(screen.getByRole("button", { name: "common.retry" }));
    await settle();
    expect(screen.queryByRole("alert")).not.toBeInTheDocument();
    expect(watch()).toBeInTheDocument();
  });

  /** Given a match played while the calendar is open, when the career changes, then the list is read again. */
  it("reads the list again when the career has moved on", async () => {
    const { rerender } = render(<Calendar />);
    await settle();
    rerender(<Calendar revision={2} />);
    await settle();
    expect(service.listMatchReplays).toHaveBeenCalledTimes(2);
  });

  /** Given an answer that arrives after a newer one was asked for, when it lands, then it is ignored. */
  it("ignores a list that answers late", async () => {
    let answerLate: (value: ReplayAvailability) => void = () => {};
    service.listMatchReplays.mockReturnValueOnce(
      new Promise<ReplayAvailability>((resolve) => {
        answerLate = resolve;
      }),
    );
    const { rerender } = render(<Calendar />);
    rerender(<Calendar revision={2} />);
    await settle();
    await act(async () => answerLate({ limit: 5, replays: [] }));
    expect(watch()).toBeInTheDocument();
  });

  /** Given a double click, when the replay is read, then it is read once and shown. */
  it("reads a replay once however often it is pressed", async () => {
    service.loadMatchReplay.mockResolvedValue({ replay_json: "the film" });
    render(<Calendar />);
    await settle();
    const button = watch();
    fireEvent.click(button);
    fireEvent.click(button);
    await settle();
    expect(service.loadMatchReplay).toHaveBeenCalledOnce();
    expect(service.loadMatchReplay).toHaveBeenCalledWith("league", "kept");
    expect(screen.getByText("the film")).toBeInTheDocument();
  });

  /** Given a reading that fails, when it is pressed again, then the second one opens it. */
  it("can be tried again after a failed read", async () => {
    service.loadMatchReplay
      .mockRejectedValueOnce(new Error("damaged"))
      .mockResolvedValueOnce({ replay_json: "the film" });
    render(<Calendar />);
    await settle();
    fireEvent.click(watch());
    await settle();
    expect(screen.getByText("match.replayUnavailable")).toBeInTheDocument();
    fireEvent.click(watch());
    await settle();
    expect(screen.getByText("the film")).toBeInTheDocument();
    expect(screen.queryByText("match.replayUnavailable")).not.toBeInTheDocument();
  });

  /** Given a career with no matches, when shown, then nothing is read or said. */
  it("asks nothing without matches", async () => {
    render(<Calendar revision={null} />);
    await settle();
    expect(service.listMatchReplays).not.toHaveBeenCalled();
    expect(screen.getByTestId("never")).toBeEmptyDOMElement();
  });
});
