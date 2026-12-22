import { beforeEach, describe, expect, it, vi } from "vitest";

const listenMock = vi.fn();
vi.mock("@tauri-apps/api/event", () => ({ listen: (...a: unknown[]) => listenMock(...a) }));

import {
  AUTOSAVE_FAILED_EVENT,
  AUTOSAVE_SAVED_EVENT,
  onAutoSaveFailed,
  onAutoSaved,
} from "./sessionService";

/** Subscribes and returns what the page would receive when the backend emits `payload`. */
async function deliver(payload: unknown) {
  let emitted: ((event: { payload: unknown }) => void) | undefined;
  listenMock.mockImplementation(async (_name: string, handler: typeof emitted) => {
    emitted = handler;
    return () => undefined;
  });
  const handler = vi.fn();
  await onAutoSaved(handler);
  emitted?.({ payload });
  return handler;
}

describe("the Auto-Save wire contract with the backend", () => {
  beforeEach(() => listenMock.mockReset());

  /** The Rust side emits these exact names (`commands::autosave`); a mismatch means no "Saved" ever shows. */
  it("listens for the event names the backend emits", async () => {
    listenMock.mockResolvedValue(() => undefined);
    await onAutoSaved(vi.fn());
    await onAutoSaveFailed(vi.fn());
    expect(AUTOSAVE_SAVED_EVENT).toBe("autosave-saved");
    expect(AUTOSAVE_FAILED_EVENT).toBe("autosave-failed");
    expect(listenMock.mock.calls.map((call) => call[0])).toEqual([
      "autosave-saved",
      "autosave-failed",
    ]);
  });

  /** The stamp's keys are the serde field names of `SavedStamp` (snake_case), pinned by a Rust test. */
  it("hands a well-formed stamp to the handler unchanged", async () => {
    const handler = await deliver({ career_token: 7, state_revision: 42 });
    expect(handler).toHaveBeenCalledExactlyOnceWith({ career_token: 7, state_revision: 42 });
  });

  /** Given a payload that is not a stamp, then it is dropped: the screen is never told of a save it cannot place. */
  it.each([
    ["nothing", undefined],
    ["null", null],
    ["a bare string", "saved"],
    ["a stamp without its revision", { career_token: 7 }],
    ["a stamp without its career", { state_revision: 42 }],
    ["a stamp with text for numbers", { career_token: "7", state_revision: "42" }],
  ])("drops a payload that is %s", async (_label, payload) => {
    const handler = await deliver(payload);
    expect(handler).not.toHaveBeenCalled();
  });
});
