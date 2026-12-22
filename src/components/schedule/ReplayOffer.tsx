import { useCallback } from "react";
import { useTranslation } from "react-i18next";

import { Button } from "../ui";
import type { StoredReplays } from "./useStoredReplays";

/** A played match's 2D replay: the button that opens it, or why there is none to open. */
export function ReplayOffer({
  replays,
  competitionId,
  fixtureId,
  className = "",
}: {
  replays: StoredReplays;
  competitionId: string;
  fixtureId: string;
  className?: string;
}) {
  const { t } = useTranslation();
  const returning = replays.openedFixture === fixtureId;
  // Runs when the button appears: with the calendar back after a replay, the match watched is where
  // the keyboard was, and focusing it brings it back into view.
  const takeFocus = useCallback(
    (button: HTMLButtonElement | null) => {
      if (returning) button?.focus();
    },
    [returning],
  );
  const offer = replays.offerFor(competitionId, fixtureId);
  if (offer === null) return null;
  if (offer !== "available") {
    return (
      <span className={`text-caption text-fg-muted ${className}`}>
        {t(offer === "expired" ? "schedule.replay.expired" : "schedule.replay.none")}
      </span>
    );
  }
  const loading = replays.loadingFixture === fixtureId;
  return (
    <button
      ref={takeFocus}
      type="button"
      onClick={() => void replays.open(competitionId, fixtureId)}
      disabled={replays.loadingFixture !== null}
      aria-busy={loading}
      className={`rounded-md px-2 py-1 text-caption font-semibold text-fg hover:bg-hover focus:outline-none focus-visible:ring-2 focus-visible:ring-focus disabled:cursor-wait disabled:opacity-50 ${className}`}
    >
      {loading ? t("dashboard.loading") : t("match.reviewMatch")}
    </button>
  );
}

/** What a career keeps, said once above the matches; or that it could not be read, with a retry. */
export function ReplayRetentionNote({ replays }: { replays: StoredReplays }) {
  const { t } = useTranslation();
  if (replays.listFailed) {
    return (
      <div role="alert" className="mb-4 flex flex-wrap items-center gap-3 text-body text-fg">
        <span>{t("schedule.replay.unknown")}</span>
        <Button size="sm" variant="outline" onClick={replays.retryList}>
          {t("common.retry")}
        </Button>
      </div>
    );
  }
  if (replays.limit === null) return null;
  return (
    <p className="mb-4 text-caption text-fg-muted">
      {t("schedule.replay.kept", { count: replays.limit })}
    </p>
  );
}
