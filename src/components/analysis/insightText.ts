import type { Insight } from "../../services/analysisService";

type TranslateFn = (key: string, options?: Record<string, string | number>) => string;

/** One statement in the reader's language, with the sample it rests on when there is one. */
export function insightText(insight: Insight, prefix: string, t: TranslateFn): string {
  const text = t(`${prefix}.${insight.key}`, insight.params);
  return insight.sample === null
    ? text
    : `${text} ${t("analysis.sample", { count: insight.sample })}`;
}
