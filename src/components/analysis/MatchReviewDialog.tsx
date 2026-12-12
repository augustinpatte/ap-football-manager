import { useId } from "react";
import { useTranslation } from "react-i18next";

import { Button, Dialog } from "../ui";
import MatchReviewPanel from "./MatchReviewPanel";
import type { AnalysisNames } from "./shared";

export default function MatchReviewDialog({
  fixtureId,
  names,
  onClose,
  onSelectTeam,
  onSelectPlayer,
  onOpenTactics,
}: {
  fixtureId: string;
  names: AnalysisNames;
  onClose: () => void;
  onSelectTeam?: (clubId: string) => void;
  onSelectPlayer?: (playerId: string) => void;
  onOpenTactics?: () => void;
}) {
  const { t } = useTranslation();
  const titleId = useId();
  // Going to a profile leaves the dialog: the profile would open behind it.
  const leaving = (go?: (id: string) => void) =>
    go
      ? (id: string) => {
          onClose();
          go(id);
        }
      : undefined;
  return (
    <Dialog
      labelledBy={titleId}
      onClose={onClose}
      dismissOnBackdrop
      className="max-h-full w-full max-w-3xl overflow-auto rounded-xl p-6"
    >
      <div className="flex flex-col gap-4">
        <h3 id={titleId} className="font-heading text-heading font-bold text-fg">
          {t("analysis.match.title")}
        </h3>
        <MatchReviewPanel
          fixtureId={fixtureId}
          names={names}
          onSelectTeam={leaving(onSelectTeam)}
          onSelectPlayer={leaving(onSelectPlayer)}
        />
        <div className="flex justify-end gap-2">
          {onOpenTactics && (
            <Button
              size="sm"
              variant="outline"
              onClick={() => {
                onClose();
                onOpenTactics();
              }}
            >
              {t("analysis.match.openTactics")}
            </Button>
          )}
          <Button size="sm" variant="outline" onClick={onClose}>
            {t("common.close")}
          </Button>
        </div>
      </div>
    </Dialog>
  );
}
