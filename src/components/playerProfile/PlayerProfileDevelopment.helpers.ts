import type { ChartTheme } from "../ui/charts/chartTheme";
import type { PlayerAttributeKey } from "./PlayerProfile.attributes";
import type { DevelopmentSample } from "../../services/playerDevelopmentService";

/**
 * The order the backend writes a sample's attributes in. Saved samples are positional, so it is
 * never reordered: `developmentAttributeOrder.contract.json` is the order, tested against the
 * backend's by name, and the type check below keeps it complete.
 */
export const DEVELOPMENT_ATTRIBUTE_ORDER = [
  "pace",
  "stamina",
  "strength",
  "agility",
  "aerial",
  "passing",
  "shooting",
  "tackling",
  "dribbling",
  "defending",
  "positioning",
  "vision",
  "decisions",
  "composure",
  "aggression",
  "teamwork",
  "leadership",
  "handling",
  "reflexes",
] as const satisfies readonly PlayerAttributeKey[];

// Fails to compile if the domain gains an attribute this order does not have.
type MissingAttribute = Exclude<PlayerAttributeKey, (typeof DEVELOPMENT_ATTRIBUTE_ORDER)[number]>;
void (true satisfies [MissingAttribute] extends [never] ? true : never);

export type GroupSeries = "ovr" | "technical" | "mental" | "physical";
export type SeriesKey = GroupSeries | `attr:${(typeof DEVELOPMENT_ATTRIBUTE_ORDER)[number]}`;
export const GROUP_SERIES: GroupSeries[] = ["ovr", "technical", "mental", "physical"];
export type DevelopmentWindow = "year" | "all";

/** At most this many lines at once: more is clutter, not insight. */
export const MAX_SERIES = 4;
/** The colour of each line, in order: the chart draws them and the legend swatches repeat them. */
export function seriesColours(theme: ChartTheme): string[] {
  return [theme.primary, theme.secondary, theme.textColor, theme.axisColor];
}
/** A gap longer than this between two readings breaks the line rather than joining them. */
export const GAP_DAYS = 45;
const DAY_MS = 86_400_000;

export function timeOf(date: string): number {
  return Date.parse(`${date}T00:00:00Z`);
}

export function readingOf(sample: DevelopmentSample, key: SeriesKey): number {
  if (key.startsWith("attr:")) {
    const index = DEVELOPMENT_ATTRIBUTE_ORDER.indexOf(
      key.slice(5) as (typeof DEVELOPMENT_ATTRIBUTE_ORDER)[number],
    );
    return sample.attributes[index] ?? 0;
  }
  return sample[key as GroupSeries];
}

/** The readings in the window, oldest first. "Year" is twelve months back from the latest reading. */
export function samplesInWindow(
  samples: DevelopmentSample[],
  window: DevelopmentWindow,
): DevelopmentSample[] {
  const ordered = [...samples].sort((a, b) => a.date.localeCompare(b.date));
  if (window === "all" || ordered.length === 0) return ordered;
  const latest = timeOf(ordered[ordered.length - 1].date);
  return ordered.filter((sample) => latest - timeOf(sample.date) <= 365 * DAY_MS);
}

export interface ChartRow {
  time: number;
  [series: string]: number | null;
}

/**
 * One row per reading, and a row of blanks inside any gap longer than [`GAP_DAYS`] and before any
 * arrival reading, so a stretch with no readings is drawn as a break and never as a measured line.
 */
export function chartRows(samples: DevelopmentSample[], keys: SeriesKey[]): ChartRow[] {
  const rows: ChartRow[] = [];
  samples.forEach((sample, index) => {
    const time = timeOf(sample.date);
    const previous = index > 0 ? timeOf(samples[index - 1].date) : null;
    // A long silence is a gap; so is an arrival, which is a new stint of ownership whatever the
    // days between: the weeks in which he was not the club's are never joined by a measured line.
    const beginsNewStint = sample.kind === "arrival";
    if (previous !== null && (beginsNewStint || time - previous > GAP_DAYS * DAY_MS)) {
      const blank: ChartRow = { time: Math.round((time + previous) / 2) };
      for (const key of keys) blank[key] = null;
      rows.push(blank);
    }
    const row: ChartRow = { time };
    for (const key of keys) row[key] = readingOf(sample, key);
    rows.push(row);
  });
  return rows;
}

export interface Change {
  first: number;
  latest: number;
  delta: number;
  firstDate: string;
  latestDate: string;
}

/** First and latest reading in the window; `null` with fewer than two, where there is no trend. */
export function changeOf(samples: DevelopmentSample[], key: SeriesKey): Change | null {
  if (samples.length < 2) return null;
  const first = samples[0];
  const latest = samples[samples.length - 1];
  return {
    first: readingOf(first, key),
    latest: readingOf(latest, key),
    delta: readingOf(latest, key) - readingOf(first, key),
    firstDate: first.date,
    latestDate: latest.date,
  };
}

export function trendOf(delta: number): "up" | "down" | "flat" {
  if (delta > 0) return "up";
  if (delta < 0) return "down";
  return "flat";
}

/** `+7`, `−3` (a true minus sign), `0`. */
export function signed(delta: number): string {
  if (delta > 0) return `+${delta}`;
  if (delta < 0) return `−${Math.abs(delta)}`;
  return "0";
}

/** The y-axis range: the data's own span with room, never forced to start at zero or end at 100. */
export function yDomain(rows: ChartRow[], keys: SeriesKey[]): [number, number] {
  const values = rows.flatMap((row) =>
    keys.map((key) => row[key]).filter((v): v is number => typeof v === "number"),
  );
  if (values.length === 0) return [0, 100];
  let high = Math.min(100, Math.max(...values) + 3);
  let low = Math.max(0, Math.min(...values) - 3);
  // A flat series still gets a readable span, kept inside the scale at either end.
  if (high - low < 6) {
    if (high >= 100) low = Math.max(0, high - 6);
    else high = Math.min(100, low + 6);
  }
  return [Math.floor(low), Math.ceil(high)];
}
