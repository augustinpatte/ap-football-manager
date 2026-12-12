import { useState } from "react";
import { useTranslation } from "react-i18next";

import type { GameStateData } from "../../store/gameStore";
import { Button } from "../ui";
import PlayerCompareDialog from "./PlayerCompareDialog";

/** Starts a comparison with this player already chosen. */
export default function CompareButton({
  gameState,
  playerId,
}: {
  gameState: GameStateData;
  playerId: string;
}) {
  const { t } = useTranslation();
  const [open, setOpen] = useState(false);
  return (
    <>
      <Button size="sm" variant="outline" onClick={() => setOpen(true)}>
        {t("analysis.compare.open")}
      </Button>
      {open && (
        <PlayerCompareDialog
          gameState={gameState}
          initialPlayerIds={[playerId]}
          onClose={() => setOpen(false)}
        />
      )}
    </>
  );
}
