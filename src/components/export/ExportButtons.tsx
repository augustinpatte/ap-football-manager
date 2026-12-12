import { useState } from "react";
import { useTranslation } from "react-i18next";

import type { ExportDocument } from "../../lib/exports/exportTable";
import { exportFileName } from "../../lib/exports/fileName";
import { toCsv } from "../../lib/exports/toCsv";
import { toMarkdown } from "../../lib/exports/toMarkdown";
import { saveExport } from "../../services/exportService";
import { Button } from "../ui";

type Outcome = "copied" | "saved" | "copyFailed" | "saveFailed";

const FAILED: Outcome[] = ["copyFailed", "saveFailed"];

/**
 * Copy or save what the screen shows. `build` is called at the click, so the export is of the
 * values on screen then. A cancelled save says nothing.
 */
export default function ExportButtons({
  build,
}: {
  build: () => ExportDocument | Promise<ExportDocument>;
}) {
  const { t } = useTranslation();
  const [outcome, setOutcome] = useState<Outcome | null>(null);

  const copy = async () => {
    setOutcome(null);
    try {
      await navigator.clipboard.writeText(toMarkdown(await build()));
      setOutcome("copied");
    } catch {
      setOutcome("copyFailed");
    }
  };

  const save = async (extension: "csv" | "md") => {
    setOutcome(null);
    try {
      const document = await build();
      const contents = extension === "csv" ? toCsv(document) : toMarkdown(document);
      if (await saveExport(exportFileName(document.title, extension), contents)) {
        setOutcome("saved");
      }
    } catch {
      setOutcome("saveFailed");
    }
  };

  return (
    <div className="flex flex-wrap items-center gap-2">
      <Button size="sm" variant="outline" onClick={() => void copy()}>
        {t("export.copy")}
      </Button>
      <Button size="sm" variant="outline" onClick={() => void save("csv")}>
        {t("export.saveCsv")}
      </Button>
      <Button size="sm" variant="outline" onClick={() => void save("md")}>
        {t("export.saveMarkdown")}
      </Button>
      <span
        role="status"
        className={`text-caption ${outcome && FAILED.includes(outcome) ? "text-danger" : "text-fg-muted"}`}
      >
        {outcome ? t(`export.${outcome}`) : ""}
      </span>
    </div>
  );
}
