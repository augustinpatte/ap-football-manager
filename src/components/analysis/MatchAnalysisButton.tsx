import { useState } from "react";
import { useTranslation } from "react-i18next";

import type { GameStateData } from "../../store/gameStore";
import { Button } from "../ui";
import MatchReviewDialog from "./MatchReviewDialog";
import { useAnalysisNames } from "./shared";

/** Opens the analysis of a match whose result the career has stored. */
export default function MatchAnalysisButton({
  gameState,
  fixtureId,
}: {
  gameState: GameStateData;
  fixtureId: string;
}) {
  const { t } = useTranslation();
  const names = useAnalysisNames(gameState);
  const [open, setOpen] = useState(false);
  return (
    <>
      <Button size="sm" variant="outline" onClick={() => setOpen(true)}>
        {t("analysis.match.title")}
      </Button>
      {open && (
        <MatchReviewDialog fixtureId={fixtureId} names={names} onClose={() => setOpen(false)} />
      )}
    </>
  );
}
