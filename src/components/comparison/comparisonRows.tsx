import type { ReactNode } from "react";

import { formatVal } from "../../lib/helpers";
import type { ComparedPlayer } from "../../services/analysisService";
import { RATE_MINUTES, ratingRun } from "../analysis/analysis.helpers";
import type { AnalysisNames } from "../analysis/shared";
import ReadableRating from "../players/ReadableRating";
import { translatePositionAbbreviation } from "../squad/SquadTab.helpers";

type TranslateFn = (key: string, options?: Record<string, string | number>) => string;

/** Attribute points apart before the higher one is pointed out. */
const ATTRIBUTE_GAP = 5;

export interface CompareRow {
  key: string;
  label: string;
  section: "profile" | "scouting" | "season" | "attributes" | "club";
  /** What is shown, `null` when nobody has earned or recorded it. */
  text: (player: ComparedPlayer) => string | null;
  /** A node shown in place of the text on screen; the export uses the text. */
  node?: (player: ComparedPlayer) => ReactNode;
  /** A figure worth pointing out the highest of, when every player has one that is comparable. */
  figure?: (player: ComparedPlayer) => number | null;
  /** How far apart the highest must be from the next to be pointed out. */
  gap?: number;
}

/** The player whose figure stands out on the row, when all have one; never a winner overall. */
export function standsOut(row: CompareRow, players: ComparedPlayer[]): string | null {
  if (!row.figure || players.length < 2) return null;
  const figures = players.map((p) => ({ id: p.playerId, value: row.figure?.(p) ?? null }));
  if (figures.some((f) => f.value === null)) return null;
  const [first, second] = figures
    .map((f) => ({ id: f.id, value: f.value as number }))
    .sort((a, b) => b.value - a.value);
  return first.value - second.value >= (row.gap ?? 0.01) ? first.id : null;
}

const range = (value: { low: number; high: number } | null | undefined) =>
  value ? (value.low === value.high ? String(value.low) : `${value.low}–${value.high}`) : null;

function ratingText(player: ComparedPlayer, t: TranslateFn): string | null {
  const rating = player.rating;
  if (!rating) return null;
  if (rating.kind === "exact") return String(rating.ovr);
  if (rating.kind === "estimate") return `${rating.low}–${rating.high}`;
  return t(`playerRating.standing.${rating.standing}`);
}

function profileRows(t: TranslateFn, names: AnalysisNames): CompareRow[] {
  return [
    {
      key: "club",
      label: t("scouting.team"),
      section: "profile",
      text: (p) =>
        p.retired
          ? t("analysis.compare.retired")
          : p.teamId
            ? names.club(p.teamId)
            : t("common.freeAgent"),
    },
    {
      key: "position",
      label: t("scouting.pos"),
      section: "profile",
      text: (p) =>
        [p.position, ...p.alternatePositions]
          .map((position) => translatePositionAbbreviation(t, position))
          .join(" / "),
    },
    {
      key: "age",
      label: t("scouting.age"),
      section: "profile",
      text: (p) => (p.age === null ? null : String(p.age)),
    },
    {
      key: "familiarity",
      label: t("analysis.compare.familiarity"),
      section: "scouting",
      text: (p) => t(`analysis.compare.known.${p.familiarity}`),
    },
    {
      key: "rating",
      label: t("scouting.dossier.colRating"),
      section: "scouting",
      text: (p) => ratingText(p, t),
      node: (p) => (p.rating ? <ReadableRating rating={p.rating} /> : null),
    },
    {
      key: "ability",
      label: t("scouting.dossier.colAbility"),
      section: "scouting",
      text: (p) => range(p.report?.ability),
    },
    {
      key: "potential",
      label: t("scouting.dossier.colPotential"),
      section: "scouting",
      text: (p) =>
        range(p.report?.potential) ?? (p.report ? t("scouting.dossier.notJudged") : null),
    },
    {
      key: "confidence",
      label: t("scouting.confidence"),
      section: "scouting",
      text: (p) =>
        p.report
          ? `${t(`common.scoutConfidence.${p.report.confidence}`)} (${names.date(p.report.scoutedOn)})`
          : null,
    },
    {
      key: "ceiling",
      label: t("analysis.compare.ceiling"),
      section: "scouting",
      text: (p) => (p.assessedCeiling ? `${p.assessedCeiling[0]}–${p.assessedCeiling[1]}` : null),
    },
    {
      key: "development",
      label: t("analysis.compare.development"),
      section: "scouting",
      text: (p) => {
        const first = p.readings[0];
        const last = p.readings[p.readings.length - 1];
        return first && last && first !== last
          ? `${first.ovr} → ${last.ovr} (${names.date(first.date)} – ${names.date(last.date)})`
          : null;
      },
    },
  ];
}

/** The definitions of a pass across everyone compared: figures of different definitions are
 * shown, each with its own, but never set against each other. */
function passAccuracyRow(t: TranslateFn, players: ComparedPlayer[], base: CompareRow): CompareRow {
  const families = new Set(players.flatMap((p) => p.season?.passSplit.map((s) => s.family) ?? []));
  if (families.size <= 1) return base;
  return {
    ...base,
    text: (p) => {
      const text = base.text(p);
      const family = p.season?.passFamily;
      return text && family
        ? `${text} (${t(`analysis.players.passDefinitionValue.${family}`)})`
        : null;
    },
    figure: () => null,
  };
}

function seasonRows(t: TranslateFn, players: ComparedPlayer[]): CompareRow[] {
  const row = (
    key: string,
    read: (p: ComparedPlayer) => number | null | undefined,
    comparable: (p: ComparedPlayer) => boolean,
  ): CompareRow => ({
    key,
    label: t(`analysis.players.column.${key}`),
    section: "season",
    text: (p) => {
      const value = read(p);
      return value === null || value === undefined ? null : String(value);
    },
    figure: (p) => (comparable(p) ? (read(p) ?? null) : null),
  });
  const any = () => true;
  const regular = (p: ComparedPlayer) => (p.season?.minutes ?? 0) >= RATE_MINUTES;
  const measured = (p: ComparedPlayer) => (p.season?.detailMinutes ?? 0) >= RATE_MINUTES;
  return [
    row("appearances", (p) => p.season?.appearances, any),
    row("minutes", (p) => p.season?.minutes, any),
    row("goals", (p) => p.season?.goals, any),
    row("assists", (p) => p.season?.assists, any),
    {
      key: "form",
      label: t("analysis.players.recentRatings"),
      section: "season",
      text: (p) =>
        p.season && p.season.recentRatings.length > 0 ? ratingRun(p.season.recentRatings) : null,
    },
    row("rating", (p) => p.season?.averageRating, regular),
    row("goalsPer90", (p) => p.season?.goalsPer90, regular),
    row("assistsPer90", (p) => p.season?.assistsPer90, regular),
    row("detailMinutes", (p) => p.season?.detailMinutes, any),
    row("shotsPer90", (p) => p.season?.shotsPer90, measured),
    passAccuracyRow(
      t,
      players,
      row("passAccuracy", (p) => p.season?.passAccuracy, measured),
    ),
    row("tacklesPer90", (p) => p.season?.tacklesPer90, measured),
    row("interceptionsPer90", (p) => p.season?.interceptionsPer90, measured),
  ];
}

function attributeRows(t: TranslateFn, players: ComparedPlayer[]): CompareRow[] {
  const names = Object.keys(players.find((p) => p.attributes)?.attributes?.values ?? {});
  return names.map((name) => ({
    key: `attribute-${name}`,
    label: t(`common.attributes.${name}`),
    section: "attributes",
    text: (p) => (p.attributes ? String(p.attributes.values[name]) : null),
    figure: (p) => p.attributes?.values[name] ?? null,
    gap: ATTRIBUTE_GAP,
  }));
}

function clubRows(t: TranslateFn, names: AnalysisNames): CompareRow[] {
  return [
    {
      key: "value",
      label: t("scouting.value"),
      section: "club",
      text: (p) => (p.marketValue === null ? null : formatVal(p.marketValue)),
    },
    {
      key: "wage",
      label: t("scouting.dossier.colWage"),
      section: "club",
      text: (p) => (p.weeklyWage === null ? null : formatVal(p.weeklyWage)),
    },
    {
      key: "contract",
      label: t("scouting.dossier.colContract"),
      section: "club",
      text: (p) => (p.contractEnd ? names.date(p.contractEnd) : null),
    },
    {
      key: "injured",
      label: t("analysis.compare.fitness"),
      section: "club",
      text: (p) =>
        p.retired ? null : t(p.injured ? "analysis.compare.injured" : "analysis.compare.available"),
    },
  ];
}

export function compareRows(
  t: TranslateFn,
  names: AnalysisNames,
  players: ComparedPlayer[],
): CompareRow[] {
  return [
    ...profileRows(t, names),
    ...seasonRows(t, players),
    ...attributeRows(t, players),
    ...clubRows(t, names),
  ];
}
