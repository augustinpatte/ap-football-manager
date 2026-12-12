import type { PositionGroup } from "../../services/analysisService";

/** The broad lines under the names the rest of the game already words them by. */
const NAMES: Record<PositionGroup, string> = {
  goalkeeper: "Goalkeeper",
  defender: "Defender",
  midfielder: "Midfielder",
  forward: "Forward",
};

export const positionGroupKey = (group: PositionGroup) => `common.positionGroups.${NAMES[group]}`;
export const positionShortKey = (group: PositionGroup) => `common.posAbbr.${NAMES[group]}`;
