import { fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import ReplayPlaybackBar from "./ReplayPlaybackBar";

const END = 90 * 60_000;

function renderBar(clockState: Record<string, unknown> = {}, props: Record<string, unknown> = {}) {
  const clock = {
    time: 600_000,
    playing: true,
    speed: 1,
    setSpeed: vi.fn(),
    toggle: vi.fn(),
    seek: vi.fn(),
    hold: vi.fn(),
    moved: false,
    ...clockState,
  };
  render(
    <ReplayPlaybackBar
      clock={clock}
      speeds={[1, 2, 16]}
      start={0}
      end={END}
      minute="10'"
      previous={295_000}
      next={undefined}
      finishing={false}
      finishLabelKey="match.backToSchedule"
      onFinish={vi.fn()}
      {...props}
    />,
  );
  return clock;
}

const timeline = () => screen.getByRole("slider", { name: "match.replayTimeline" });

describe("ReplayPlaybackBar", () => {
  /** Given the timeline has the focus, when each key is pressed, then the replay moves by a step a viewer can see. */
  it.each([
    ["ArrowRight", 610_000],
    ["ArrowLeft", 590_000],
    ["PageUp", 900_000],
    ["PageDown", 300_000],
    ["Home", 0],
    ["End", END],
  ])("moves the replay with %s", (key, target) => {
    const clock = renderBar();
    fireEvent.keyDown(timeline(), { key });
    expect(clock.seek).toHaveBeenCalledWith(target);
  });

  /** Given the timeline, when it is read out, then it says the match minute, not a number of milliseconds. */
  it("reads the timeline as a match minute and shows minutes and seconds", () => {
    renderBar();
    expect(timeline()).toHaveAttribute("aria-valuetext", "10'");
    expect(screen.getByTestId("replay-time")).toHaveTextContent("10:00 / 90:00");
  });

  /** Given a moment before this one and none after, when the jumps are used, then the first moves there and the second is off. */
  it("jumps to the previous moment and offers no next one when there is none", () => {
    const clock = renderBar();
    fireEvent.click(screen.getByRole("button", { name: "match.replayPreviousMoment" }));
    expect(clock.seek).toHaveBeenCalledWith(295_000);
    expect(screen.getByRole("button", { name: "match.replayNextMoment" })).toHaveAttribute(
      "aria-disabled",
      "true",
    );
    fireEvent.click(screen.getByRole("button", { name: "match.replayNextMoment" }));
    expect(clock.seek).toHaveBeenCalledTimes(1);
  });

  /** Given the end of the match, when the bar is shown, then the button offers to play it again. */
  it("offers to play again at the end", () => {
    const clock = renderBar({ time: END, playing: false });
    fireEvent.click(screen.getByRole("button", { name: "match.replayAgain" }));
    expect(clock.toggle).toHaveBeenCalledOnce();
  });
});
