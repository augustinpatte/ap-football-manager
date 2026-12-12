import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { saveExport } from "../../services/exportService";
import ExportButtons from "./ExportButtons";

vi.mock("../../services/exportService", () => ({ saveExport: vi.fn() }));
// Keys read as themselves, except the one refusal the game has a sentence for.
vi.mock("react-i18next", () => ({
  useTranslation: () => ({
    t: (key: string) => (key === "be.error.export.alreadyExists" ? "That file exists" : key),
  }),
}));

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
  /** Given the save refused by the backend with a reason, then that reason is shown. */
  it("says why a save was refused", async () => {
    vi.mocked(saveExport).mockRejectedValue("be.error.export.alreadyExists");
    render(<ExportButtons build={build} />);
    click("export.saveCsv");
    await screen.findByText("That file exists");
  });

  /** Given the screen still loading, then nothing can be exported. */
  it("exports nothing while disabled", () => {
    render(<ExportButtons build={build} disabled />);
    for (const name of ["export.copy", "export.saveCsv", "export.saveMarkdown"]) {
      expect(screen.getByRole("button", { name })).toBeDisabled();
    }
  });

  /** Given a platform that takes a promised clipboard item, then the copy is asked for within the
   *  click, before the text has been built. */
  it("hands the clipboard a promise within the click", async () => {
    const written: Record<string, Promise<Blob>>[] = [];
    const write = vi.fn().mockResolvedValue(undefined);
    vi.stubGlobal(
      "ClipboardItem",
      class {
        constructor(items: Record<string, Promise<Blob>>) {
          written.push(items);
        }
      },
    );
    Object.assign(navigator, { clipboard: { write, writeText } });
    let finish = () => {};
    const later = () =>
      new Promise<ReturnType<typeof build>>((resolve) => {
        finish = () => resolve(build());
      });
    render(<ExportButtons build={later} />);
    click("export.copy");
    expect(write).toHaveBeenCalledTimes(1);
    finish();
    const blob = await written[0]["text/plain"];
    expect(await blob.text()).toContain("Squad 2026");
    await screen.findByText("export.copied");
    expect(writeText).not.toHaveBeenCalled();
    vi.unstubAllGlobals();
  });
});
