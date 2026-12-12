import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { saveExport } from "../../services/exportService";
import ExportButtons from "./ExportButtons";

vi.mock("../../services/exportService", () => ({ saveExport: vi.fn() }));
vi.mock("react-i18next", () => ({ useTranslation: () => ({ t: (key: string) => key }) }));

const build = () => ({
  title: "Squad 2026",
  notes: [],
  sections: [{ columns: ["Name"], rows: [["=A"]] }],
});

const click = (name: string) => fireEvent.click(screen.getByRole("button", { name }));

describe("ExportButtons", () => {
  const writeText = vi.fn();

  beforeEach(() => {
    vi.mocked(saveExport).mockReset();
    writeText.mockReset();
    Object.assign(navigator, { clipboard: { writeText } });
  });

  /** Given a save that succeeds, then the CSV built from the screen is sent under a plain name. */
  it("saves the CSV under a name from the title", async () => {
    vi.mocked(saveExport).mockResolvedValue(true);
    render(<ExportButtons build={build} />);
    click("export.saveCsv");
    await screen.findByText("export.saved");
    const [name, contents] = vi.mocked(saveExport).mock.calls[0];
    expect(name).toBe("Squad-2026.csv");
    expect(contents).toContain("'=A");
  });

  /** Given the player cancelling the dialog, then nothing is claimed. */
  it("says nothing when the save is cancelled", async () => {
    vi.mocked(saveExport).mockResolvedValue(false);
    render(<ExportButtons build={build} />);
    click("export.saveMarkdown");
    await waitFor(() => expect(saveExport).toHaveBeenCalled());
    expect(screen.getByRole("status")).toBeEmptyDOMElement();
  });

  /** Given a failing disk and a refusing clipboard, then each failure is said. */
  it("reports a failed save and a failed copy", async () => {
    vi.mocked(saveExport).mockRejectedValue(new Error("disk"));
    writeText.mockRejectedValue(new Error("denied"));
    render(<ExportButtons build={build} />);
    click("export.saveCsv");
    await screen.findByText("export.saveFailed");
    click("export.copy");
    await screen.findByText("export.copyFailed");
  });
});
