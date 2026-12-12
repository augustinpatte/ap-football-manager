import { useId, useState } from "react";
import { useTranslation } from "react-i18next";

import type { GameStateData } from "../../store/gameStore";
import { Button, Dialog } from "../ui";
import OpponentBriefing from "./OpponentBriefing";
import { useAnalysisNames } from "./shared";

/** Opens the report on a club before playing it. */
export default function OpponentReportButton({
  gameState,
  teamId,
}: {
  gameState: GameStateData;
  teamId: string;
}) {
  const { t } = useTranslation();
  const titleId = useId();
  const names = useAnalysisNames(gameState);
  const [open, setOpen] = useState(false);
  return (
    <>
      <Button size="sm" variant="outline" onClick={() => setOpen(true)}>
        {t("analysis.opponent.title")}
      </Button>
      {open && (
        <Dialog
          labelledBy={titleId}
          onClose={() => setOpen(false)}
          dismissOnBackdrop
          className="max-h-full w-full max-w-3xl overflow-auto rounded-xl p-6"
        >
          <div className="flex flex-col gap-4">
            <h2 id={titleId} className="font-heading text-heading font-bold text-fg">
              {t("analysis.opponent.title")}
            </h2>
            <OpponentBriefing teamId={teamId} date={gameState.clock.current_date} names={names} />
            <div className="flex justify-end">
              <Button size="sm" variant="outline" onClick={() => setOpen(false)}>
                {t("common.close")}
              </Button>
            </div>
          </div>
        </Dialog>
      )}
    </>
  );
}
