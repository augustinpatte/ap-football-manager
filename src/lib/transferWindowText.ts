import type { TFunction } from "i18next";

import type { TransferWindowContextData, TransferWindowKind } from "../store/types";
import { formatDate } from "./dateFormatting";

const KINDS: readonly TransferWindowKind[] = ["Summer", "Winter"];

function isKind(kind: string | null | undefined): kind is TransferWindowKind {
  return KINDS.includes(kind as TransferWindowKind);
}

/** "Summer window" / "Winter window", or null for a context that does not say which. */
export function windowKindLabel(
  t: TFunction,
  kind: TransferWindowKind | null | undefined,
): string | null {
  return isKind(kind) ? t(`season.windowKind.${kind}`) : null;
}

/** The status badge: which window is open, or that none is. A context without a kind (an old
 *  save read before its first refresh) keeps the plain status wording. */
export function transferWindowBadgeText(t: TFunction, window: TransferWindowContextData): string {
  const label = windowKindLabel(t, window.kind);
  if (label && window.status !== "Closed") {
    return t(`season.transferWindowKindStatus.${window.status}`, { window: label });
  }
  return t(`season.transferWindowStatus.${window.status}`);
}

/** When the next window opens: the one after the open window, or the one the closed market is
 *  waiting for. Null when the schedule does not know. */
export function nextWindowLine(
  t: TFunction,
  window: TransferWindowContextData,
  language: string,
): string | null {
  const open = window.status !== "Closed";
  const kind = open ? window.following_kind : window.kind;
  const opensOn = open ? window.following_opens_on : window.opens_on;
  const label = windowKindLabel(t, kind);
  if (!label || !opensOn) {
    return null;
  }
  return t("season.windowNext", { window: label, date: formatDate(opensOn, language) });
}

/** Whether a deal agreed today completes now or later, as the market's rules have it: during a
 *  window it is registered within days and always before the close; between windows it waits for
 *  the next opening. */
export function agreedDealsLine(
  t: TFunction,
  window: TransferWindowContextData,
  language: string,
): string | null {
  if (window.status !== "Closed") {
    return window.closes_on
      ? t("season.windowDealsRegisterBy", { date: formatDate(window.closes_on, language) })
      : null;
  }
  const label = windowKindLabel(t, window.kind);
  return label && window.opens_on
    ? t("season.windowDealsRegisterOn", {
        date: formatDate(window.opens_on, language),
        window: label,
      })
    : null;
}

/** The badge colour of the market: danger on the deadline day, success while open, neutral shut. */
export function transferWindowVariant(
  window: TransferWindowContextData,
): "danger" | "success" | "neutral" {
  if (window.status === "DeadlineDay") {
    return "danger";
  }
  return window.status === "Open" ? "success" : "neutral";
}

/** The one-line state of the market: how long it is open, or how long until it opens. */
export function transferWindowSummaryText(t: TFunction, window: TransferWindowContextData): string {
  if (window.status === "DeadlineDay") {
    return t("season.windowClosesToday");
  }
  if (window.status === "Open" && window.days_remaining !== null) {
    return t("season.windowClosesInDays", { count: window.days_remaining });
  }
  if (window.status === "Closed" && window.days_until_opens !== null) {
    return t("season.windowOpensInDays", { count: window.days_until_opens });
  }
  return t("season.windowClosed");
}
