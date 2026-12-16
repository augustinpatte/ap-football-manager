import { useCallback, useEffect, useId, useState } from "react";
import { useTranslation } from "react-i18next";

import {
  getInteractionOffer,
  type InteractionOffer,
  type InteractionTarget,
} from "../../services/interactionService";
import type { GameStateData } from "../../store/gameStore";
import { Button } from "../ui";
import InteractionDialog from "./InteractionDialog";

interface InteractionLauncherProps {
  target: InteractionTarget;
  onGameUpdate?: (game: GameStateData) => void;
  /** Called once an occasion has been held or declined, for a screen that must then re-read. */
  onHeld?: () => void;
  /** Layout only. */
  className?: string;
}

/**
 * The way into an occasion: a button that says what it is, and under it, when it cannot be used,
 * why not (a cooldown, a match not due) in words, so a disabled button is never a mystery.
 */
export default function InteractionLauncher({
  target,
  onGameUpdate,
  onHeld,
  className = "",
}: InteractionLauncherProps) {
  const { t } = useTranslation();
  const noteId = useId();
  const [offer, setOffer] = useState<InteractionOffer | null>(null);
  const [open, setOpen] = useState(false);
  const { kind, competitionId, fixtureId } = target;

  const refresh = useCallback(() => {
    getInteractionOffer({ kind, competitionId, fixtureId })
      .then(setOffer)
      .catch(() => setOffer(null));
  }, [kind, competitionId, fixtureId]);

  useEffect(refresh, [refresh]);

  const held = offer?.held ?? null;
  const unavailable = !offer?.available && !held ? offer?.unavailable : null;
  const note = held
    ? t(held.skipped ? "interaction.launcher.skipped" : `interaction.launcher.held.${held.mood}`)
    : unavailable
      ? t(`be.error.interaction.${unavailable.key}`, { days: unavailable.days ?? 0 })
      : null;

  return (
    <div className={`flex flex-col gap-1 ${className}`}>
      <Button
        variant="outline"
        size="sm"
        onClick={() => setOpen(true)}
        disabled={Boolean(unavailable)}
        aria-describedby={note ? noteId : undefined}
      >
        {t(held ? "interaction.launcher.review" : `interaction.open.${kind}`)}
      </Button>
      {note ? (
        <p id={noteId} className="text-caption text-fg-muted">
          {note}
        </p>
      ) : null}
      {open ? (
        <InteractionDialog
          target={target}
          onGameUpdate={onGameUpdate}
          onDone={() => {
            refresh();
            onHeld?.();
          }}
          onClose={() => {
            setOpen(false);
            refresh();
          }}
        />
      ) : null}
    </div>
  );
}
