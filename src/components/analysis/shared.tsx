import { type ReactNode, useId } from "react";
import { useTranslation } from "react-i18next";

import { competitionDisplayName } from "../../lib/competitionName";
import { formatDate } from "../../lib/dateFormatting";
import type { GameStateData } from "../../store/gameStore";
import { Select } from "../ui";

export const FOCUS =
  "focus:outline-none focus-visible:ring-2 focus-visible:ring-focus focus-visible:ring-offset-2 focus-visible:ring-offset-page";

export const TH = "pb-2 pr-4 text-left font-bold";
export const TD = "py-1 pr-4 tabular-nums text-fg";
export const ROW_HEAD = "py-1 pr-4 text-left font-normal text-fg-muted";

/** The names the analysis screens print, from the game on screen. */
export function useAnalysisNames(gameState: GameStateData) {
  const { t, i18n } = useTranslation();
  return {
    club: (id: string) => gameState.teams.find((team) => team.id === id)?.name ?? id,
    competition: (id: string | null | undefined) => {
      const found = gameState.competitions?.find((competition) => competition.id === id);
      return found ? competitionDisplayName(found, t) : t("analysis.competition.past");
    },
    date: (date: string) => formatDate(date, i18n.language),
  };
}

export type AnalysisNames = ReturnType<typeof useAnalysisNames>;

export function DataTable({
  caption,
  className = "",
  children,
}: {
  caption: string;
  /** For a table that pins a column: room for what scrolls into view beside it. */
  className?: string;
  children: ReactNode;
}) {
  return (
    <section
      aria-label={caption}
      // Focusable so a keyboard user can scroll a table wider than the card.
      // biome-ignore lint/a11y/noNoninteractiveTabindex: a scrollable region must take focus
      tabIndex={0}
      // The padding keeps a focus ring inside the scrolling box. `relative` keeps the absolutely
      // placed screen-reader text inside it too: outside, it widens the whole page.
      className={`relative overflow-x-auto rounded-sm p-1 ${FOCUS} ${className}`}
    >
      <table className="w-full text-caption">
        <caption className="sr-only">{caption}</caption>
        {children}
      </table>
    </section>
  );
}

export function HeadRow({ labels }: { labels: string[] }) {
  return (
    <thead>
      <tr className="border-b border-line text-fg-muted">
        {labels.map((label) => (
          <th key={label} scope="col" className={TH}>
            {label}
          </th>
        ))}
      </tr>
    </thead>
  );
}

export function Filter({
  label,
  value,
  onChange,
  children,
}: {
  label: string;
  value: string;
  onChange: (value: string) => void;
  children: ReactNode;
}) {
  const id = useId();
  return (
    <div className="flex items-center gap-2">
      <label htmlFor={id} className="text-body text-fg-muted">
        {label}
      </label>
      <Select id={id} selectSize="sm" value={value} onChange={(e) => onChange(e.target.value)}>
        {children}
      </Select>
    </div>
  );
}

/** A name that goes somewhere when the screen can take the reader there, plain text otherwise. */
export function LinkName({ onClick, children }: { onClick?: () => void; children: ReactNode }) {
  if (!onClick) return <>{children}</>;
  return (
    <button
      type="button"
      onClick={onClick}
      className={`rounded-sm text-left underline decoration-fg-subtle underline-offset-2 hover:decoration-current ${FOCUS}`}
    >
      {children}
    </button>
  );
}

export function StatusNotes({ status }: { status: "loading" | "ready" | "failed" }) {
  const { t } = useTranslation();
  if (status === "loading") {
    return (
      <p role="status" className="text-caption text-fg-muted">
        {t("analysis.loading")}
      </p>
    );
  }
  if (status === "failed") {
    return (
      <p role="alert" className="text-caption text-danger">
        {t("analysis.failed")}
      </p>
    );
  }
  return null;
}
