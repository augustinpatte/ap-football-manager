import { invoke } from "@tauri-apps/api/core";

export type SampleKind = "baseline" | "arrival" | "monthly";

/** One monthly reading of a player the club owns, as its own staff could read him that day. */
export interface DevelopmentSample {
  date: string;
  kind: SampleKind;
  /** Where he played that day (the borrower, when on loan). */
  clubId: string;
  onLoan: boolean;
  youth: boolean;
  ovr: number;
  technical: number;
  mental: number;
  physical: number;
  /** Every attribute, in `DEVELOPMENT_ATTRIBUTE_ORDER`. */
  attributes: number[];
  /** What the season had recorded for him by then; restarts with the season. */
  seasonMinutes: number;
  seasonAppearances: number;
  seasonInjuredDays: number;
  marketValue: number;
  /** The staff's assessed band for his ceiling, an estimate. `null` where they give none. */
  assessedCeiling: [number, number] | null;
}

export interface PlayerDevelopment {
  playerId: string;
  trackingSince: string;
  ownedNow: boolean;
  retired: boolean;
  samples: DevelopmentSample[];
}

/** An answer that is not the shape the backend sends is no answer, rather than a crash. */
function isDevelopment(value: unknown): value is PlayerDevelopment {
  return (
    typeof value === "object" &&
    value !== null &&
    Array.isArray((value as PlayerDevelopment).samples)
  );
}

export async function getPlayerDevelopment(playerId: string): Promise<PlayerDevelopment | null> {
  const answer = await invoke<unknown>("get_player_development", { playerId });
  return isDevelopment(answer) ? answer : null;
}
