import { useState } from "react";
import { useTranslation } from "react-i18next";

import type { ExportDocument } from "../../lib/exports/exportTable";
import { exportFileName } from "../../lib/exports/fileName";
import { toCsv } from "../../lib/exports/toCsv";
import { toMarkdown } from "../../lib/exports/toMarkdown";
import { saveExport } from "../../services/exportService";
import { getErrorMessage, resolveTranslatedErrorMessage } from "../../utils/errorMessage";
import { Button } from "../ui";

type Outcome = "copied" | "saved" | "copyFailed" | "saveFailed";

const FAILED: Outcome[] = ["copyFailed", "saveFailed"];

/**
 * Puts the text on the clipboard. WebKit only allows a copy asked for in the click itself, so a
 * text that takes a moment to build is handed over as a promise where the platform accepts one.
 */
async function copyText(text: () => Promise<string>): Promise<void> {
  if (typeof ClipboardItem === "undefined" || !navigator.clipboard.write) {
    await navigator.clipboard.writeText(await text());
    return;
  }
  const blob = text().then((value) => new Blob([value], { type: "text/plain" }));
  await navigator.clipboard.write([new ClipboardItem({ "text/plain": blob })]);
}

/**
 * Copy or save what the screen shows. `build` is called at the click, so the export is of the
 * values on screen then. A cancelled save says nothing; a refused one says why.
 */
export default function ExportButtons({
  build,
  disabled = false,
}: {
  build: () => ExportDocument | Promise<ExportDocument>;
  /** While the screen is loading the next answer there is nothing consistent to export. */
  disabled?: boolean;
}) {
  const { t } = useTranslation();
  const [outcome, setOutcome] = useState<Outcome | null>(null);
  const [reason, setReason] = useState<string | null>(null);

  const copy = async () => {
    setOutcome(null);
    setReason(null);
    try {
      await copyText(async () => toMarkdown(await build()));
      setOutcome("copied");
    } catch {
      setOutcome("copyFailed");
    }
  };

  const save = async (extension: "csv" | "md") => {
    setOutcome(null);
    setReason(null);
    try {
      const document = await build();
      const contents = extension === "csv" ? toCsv(document) : toMarkdown(document);
      if (await saveExport(exportFileName(document.title, extension), contents)) {
        setOutcome("saved");
      }
    } catch (error) {
      const message = getErrorMessage(error);
      setReason(message.startsWith("be.") ? resolveTranslatedErrorMessage(message, t) : null);
      setOutcome("saveFailed");
    }
  };

  return (
    <div className="flex flex-wrap items-center gap-2">
      <Button size="sm" variant="outline" disabled={disabled} onClick={() => void copy()}>
        {t("export.copy")}
      </Button>
      <Button size="sm" variant="outline" disabled={disabled} onClick={() => void save("csv")}>
        {t("export.saveCsv")}
      </Button>
      <Button size="sm" variant="outline" disabled={disabled} onClick={() => void save("md")}>
        {t("export.saveMarkdown")}
      </Button>
      <span
        role="status"
        className={`text-caption ${outcome && FAILED.includes(outcome) ? "text-danger" : "text-fg-muted"}`}
      >
        {outcome ? (reason ?? t(`export.${outcome}`)) : ""}
      </span>
    </div>
  );
}
