import { fireEvent, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { i18nReady } from "../../i18n";
import { backend, drawn, reset, stubCanvas } from "./interactiveMatchTestBackend";
import { opened, tr, wall } from "./interactiveMatchTestScreen";

vi.mock(
  "../../services/sessionService",
  async () => (await import("./interactiveMatchTestBackend")).sessionMock,
);
vi.mock(
  "@tauri-apps/api/window",
  async () => (await import("./interactiveMatchTestBackend")).windowMock,
);
vi.mock(
  "../../services/interactiveMatchService",
  async () => (await import("./interactiveMatchTestBackend")).serviceMock,
);
// A half-time talk is an engine command: the backend's revision has moved by the time it is held.
vi.mock("../interactions/InteractionLauncher", () => ({
  default: ({ onHeld }: { onHeld?: () => void }) => (
    <button
      type="button"
      onClick={() => {
        backend.state.revision += 1;
        onHeld?.();
      }}
    >
      half-time talk
    </button>
  ),
}));

describe("InteractiveMatchScreen after a half-time talk", () => {
  beforeEach(async () => {
    await i18nReady;
    reset();
    drawn.arcs = 0;
    drawn.labels = [];
    stubCanvas();
    vi.useFakeTimers({ toFake: ["requestAnimationFrame", "cancelAnimationFrame", "performance"] });
  });
  afterEach(() => {
    vi.useRealTimers();
  });

  /**
   * Given a managed match at half time
   * When the manager talks to his side and then gives an order
   * Then the match is read again and the order quotes the revision the talk left it at
   */
  it("orders against the revision the talk left the match at", async () => {
    await opened();
    fireEvent.click(screen.getByRole("button", { name: tr("match.liveView.skip") }));
    await wall(200);
    fireEvent.click(screen.getByRole("button", { name: "half-time talk" }));
    await wall(100);
    const revision = backend.state.revision;

    fireEvent.click(screen.getByRole("combobox", { name: tr("match.selectPlayerOff") }));
    fireEvent.click(screen.getByRole("option", { name: "H Back" }));
    fireEvent.click(screen.getByRole("combobox", { name: tr("match.selectReplacement") }));
    fireEvent.click(screen.getByRole("option", { name: "H Spare" }));
    fireEvent.click(screen.getByRole("button", { name: tr("match.confirmSubstitution") }));
    await wall(100);

    expect(backend.state.calls).toContain("state");
    expect(backend.state.calls).toContain(`order:${revision}`);
  });
});
