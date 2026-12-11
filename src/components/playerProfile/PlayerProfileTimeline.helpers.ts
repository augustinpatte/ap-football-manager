import type { TimelineEntry } from "../../services/playerTimelineService";

export type TimelineFilter = "all" | "matches" | "squad" | "injuries" | "honours" | "club";

export const TIMELINE_FILTERS: TimelineFilter[] = [
  "all",
  "matches",
  "squad",
  "injuries",
  "honours",
  "club",
];

/** Which filter a kind belongs to. One place, so a kind cannot be in two groups. */
const CATEGORY_OF_KIND: Record<string, Exclude<TimelineFilter, "all">> = {
  firstAppearance: "matches",
  firstGoal: "matches",
  appearanceLandmark: "matches",
  goalLandmark: "matches",
  hatTrick: "matches",
  exceptionalRating: "matches",
  academyArrival: "squad",
  firstTeamPromotion: "squad",
  majorInjury: "injuries",
  returnFromInjury: "injuries",
  trophyWon: "honours",
  awardWon: "honours",
  retirement: "squad",
  transfer: "club",
  loan: "club",
  loanEnd: "club",
  returnToClub: "club",
};

export function categoryOf(kind: string): Exclude<TimelineFilter, "all"> {
  return CATEGORY_OF_KIND[kind] ?? "club";
}

export function filterEntries(entries: TimelineEntry[], filter: TimelineFilter): TimelineEntry[] {
  return filter === "all" ? entries : entries.filter((entry) => categoryOf(entry.kind) === filter);
}

/** Newest first, then by key, so equal dates always list in the same order. */
export function newestFirst(entries: TimelineEntry[]): TimelineEntry[] {
  return [...entries].sort((a, b) => b.date.localeCompare(a.date) || a.key.localeCompare(b.key));
}

/** The kinds the screen can word; an unknown one from a newer backend is left out, not guessed. */
export function isKnownKind(kind: string): boolean {
  return kind in CATEGORY_OF_KIND;
}

export const TIMELINE_PAGE = 12;
