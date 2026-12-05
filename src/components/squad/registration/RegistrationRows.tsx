import { useEffect, useId, useRef, type KeyboardEvent, type ReactNode } from "react";
import { useTranslation } from "react-i18next";

import type { PlaceCommitment } from "../../../services/squadManagementService";
import { Button } from "../../ui";

/** One player of a list of places: his name, what is said of him, and what may be done. */
export function PlaceRow({
  name,
  label,
  note,
  children,
}: {
  name: ReactNode;
  label: string;
  note?: string;
  children?: ReactNode;
}) {
  return (
    <li aria-label={label} className="flex flex-wrap items-center gap-2 text-body">
      {name}
      {note ? <span className="text-fg-muted">{note}</span> : null}
      {children}
    </li>
  );
}

interface GiveUpPlaceProps {
  place: PlaceCommitment;
  /** The day the loan ends, as the player reads dates. */
  returns: string;
  confirming: boolean;
  busy: boolean;
  onAsk: () => void;
  onCancel: () => void;
  onConfirm: () => void;
}

/**
 * Giving up a return place: a button, then the consequence and a choice. The safe choice takes the
 * keyboard when the question opens, and the button gets it back if the answer is no.
 */
export function GiveUpPlace({
  place,
  returns,
  confirming,
  busy,
  onAsk,
  onCancel,
  onConfirm,
}: GiveUpPlaceProps) {
  const { t } = useTranslation();
  const consequenceId = useId();
  const triggerRef = useRef<HTMLButtonElement>(null);
  const cancelRef = useRef<HTMLButtonElement>(null);
  const wasConfirming = useRef(false);

  useEffect(() => {
    if (confirming) cancelRef.current?.focus();
    else if (wasConfirming.current) triggerRef.current?.focus();
    wasConfirming.current = confirming;
  }, [confirming]);

  const onKeyDown = (event: KeyboardEvent) => {
    if (event.key !== "Escape") return;
    event.stopPropagation();
    onCancel();
  };

  if (!confirming) {
    return (
      <Button
        ref={triggerRef}
        size="sm"
        variant="ghost"
        disabled={busy}
        aria-label={t("registration.giveUpFor", { player: place.player_name })}
        onClick={onAsk}
      >
        {t("registration.giveUp")}
      </Button>
    );
  }
  return (
    <div
      role="group"
      aria-labelledby={consequenceId}
      onKeyDown={onKeyDown}
      className="w-full rounded-lg border border-warning bg-warning-tint p-3"
    >
      <p id={consequenceId} className="text-caption text-fg">
        {t("registration.consequence", {
          player: place.player_name,
          club: place.other_club,
          date: returns,
        })}
      </p>
      <div className="mt-2 flex gap-2">
        <Button size="sm" disabled={busy} onClick={onConfirm}>
          {t("registration.confirmGiveUp")}
        </Button>
        <Button ref={cancelRef} size="sm" variant="ghost" onClick={onCancel}>
          {t("common.cancel")}
        </Button>
      </div>
    </div>
  );
}
