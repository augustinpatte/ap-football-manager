import { useTranslation } from "react-i18next";

import { formatDate } from "../../lib/dateFormatting";
import { formatExactMoney } from "../../lib/helpers";

/** The params the backend sends as a bare number of money. */
const MONEY = new Set(["fee", "wage", "offered", "asked", "fair", "value", "bill", "paid"]);

/**
 * Backend params carry raw enum names, numbers and saved dates; they are translated and formatted
 * here, for the history and the proposals alike.
 */
export function useDelegationParams() {
  const { t, i18n } = useTranslation();
  const readable = (key: string, value: string): string => {
    const named = (namespace: string, suffix = "") =>
      t(`${namespace}.${value}${suffix}`, { defaultValue: value });
    switch (key) {
      case "post":
        return named("staff.posts");
      case "position":
      case "role":
        return named("common.positions");
      case "focus":
      case "currentFocus":
        return named("training.focuses", ".label");
      case "intensity":
      case "currentIntensity":
        return named("training.intensities", ".label");
      case "schedule":
        return named("training.schedules", ".label");
      case "style":
        return named("common.playStyles");
      case "date":
        return /^\d{4}-\d{2}-\d{2}$/.test(value) ? formatDate(value, i18n?.language) : value;
      default:
        return MONEY.has(key) && value !== "" && Number.isFinite(Number(value))
          ? formatExactMoney(Number(value))
          : value;
    }
  };
  return (params: [string, string][]): Record<string, string> =>
    Object.fromEntries(params.map(([key, value]) => [key, readable(key, value)]));
}
