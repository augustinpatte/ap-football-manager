import type { ScoutingTargetView } from "../../../services/scoutingService";
import type { ExtraRow } from "../../comparison/PlayerCompareDialog";

type TranslateFn = (key: string, options?: Record<string, string | number>) => string;

/** What the scouting dossier knows about its targets beyond what every comparison shows. */
export function compareExtras(targets: ScoutingTargetView[], t: TranslateFn): ExtraRow[] {
  const byId = new Map(targets.map((target) => [target.player_id, target]));
  const row = (label: string, text: (v: ScoutingTargetView) => string | null): ExtraRow => ({
    label,
    text: (playerId) => {
      const target = byId.get(playerId);
      return target ? text(target) : null;
    },
  });
  return [
    row(t("scouting.dossier.outlookTitle"), (v) => t(`scouting.dossier.outlook.${v.outlook}`)),
    row(t("scouting.dossier.colImpact"), (v) =>
      v.squad_impact ? t(`scouting.dossier.impact.${v.squad_impact}`) : null,
    ),
    row(
      t("scouting.dossier.financeTitle"),
      (v) =>
        [
          v.fee_affordable === false ? t("scouting.risk.feeOverBudget") : null,
          v.wage_permitted ? null : t("scouting.risk.wageOverPolicy"),
        ]
          .filter(Boolean)
          .join(", ") || t("scouting.dossier.fitsBudget"),
    ),
    row(
      t("scouting.dossier.strengths"),
      (v) => v.report?.strengths.map((s) => t(`common.attributes.${s}`)).join(", ") || null,
    ),
    row(
      t("scouting.dossier.risksTitle"),
      (v) =>
        v.risks.map((r) => t(`scouting.risk.${r}`)).join("; ") || t("scouting.dossier.noRisks"),
    ),
  ];
}
