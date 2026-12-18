import { beforeEach, describe, expect, it, vi } from "vitest";

const invokeMock = vi.fn();
const listenMock = vi.fn();
vi.mock("@tauri-apps/api/core", () => ({ invoke: (...a: unknown[]) => invokeMock(...a) }));
vi.mock("@tauri-apps/api/event", () => ({ listen: (...a: unknown[]) => listenMock(...a) }));

import { CLOSE_DECISION_EVENT, closeSession, onCloseDecisionNeeded } from "./sessionService";

describe("the close wire contract with the backend", () => {
  beforeEach(() => {
    invokeMock.mockReset();
    listenMock.mockReset();
  });

  /** The Rust side listens for these exact words (`CloseRequest`, serde camelCase). */
  it("sends the request under the command and field name the backend reads", async () => {
    invokeMock.mockResolvedValue("closed");
    await closeSession("ifSaved");
    await closeSession("save");
    await closeSession("discard");
    expect(invokeMock.mock.calls).toEqual([
      ["close_session", { request: "ifSaved" }],
      ["close_session", { request: "save" }],
      ["close_session", { request: "discard" }],
    ]);
  });

  /** The backend emits this event name (`close_guard::DECISION_NEEDED_EVENT`); a mismatch means the dialog never opens. */
  it("listens for the event the backend emits", async () => {
    listenMock.mockResolvedValue(() => undefined);
    const handler = vi.fn();
    await onCloseDecisionNeeded(handler);
    expect(CLOSE_DECISION_EVENT).toBe("close-needs-decision");
    expect(listenMock).toHaveBeenCalledWith("close-needs-decision", handler);
  });
});
