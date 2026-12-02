import { useTranslation } from "react-i18next";

import { Button } from "./Button";

interface RefreshFailedNoticeProps {
  /** Asks again for what failed to refresh. */
  onRetry: () => void;
  /** The code of an unrecognised failure, quoted so the player can report it. */
  reference?: string | null;
  className?: string;
}

/**
 * A screen that kept the last information it loaded because a refresh failed says so, above that
 * information: it may be out of date, nothing was changed, and the player can ask again. The last
 * valid data stays on screen; this notice replaces nothing.
 */
export function RefreshFailedNotice({
  onRetry,
  reference,
  className = "",
}: RefreshFailedNoticeProps) {
  const { t } = useTranslation();
  return (
    <div
      role="alert"
      className={`flex flex-wrap items-center justify-between gap-3 rounded-lg border border-warning-solid bg-warning-tint px-4 py-3 text-body text-warning ${className}`}
    >
      <div className="min-w-0">
        <p className="font-heading font-bold">{t("errors.refreshFailedTitle")}</p>
        <p>{t("errors.refreshFailedBody")}</p>
        {reference ? (
          <p className="text-caption">{t("errors.refreshFailedReference", { reference })}</p>
        ) : null}
      </div>
      <Button variant="outline" size="sm" onClick={onRetry}>
        {t("errors.refreshFailedRetry")}
      </Button>
    </div>
  );
}
