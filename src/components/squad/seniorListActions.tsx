import type { ContextMenuItem } from "../ContextMenu";
import {
  buildLeaveOffSeniorListMenuItem,
  buildPromoteToSeniorSquadMenuItem,
  buildRegisterOnSeniorListMenuItem,
} from "../playerActions/playerContextMenuItems";
import {
  isSeniorSquadPlayer,
  isUnregisteredPlayer,
  isYouthAcademyPlayer,
} from "../../lib/playerSquad";
import type { PlayerData } from "../../store/gameStore";
import type { PlayerSquadRole } from "../../store/types";

type Translate = (key: string) => string;

/**
 * The menu entry that moves a player on or off the club's 30-place senior list: a registered senior
 * can be left off it, an unregistered one registered, an academy player promoted whatever the staff
 * make of his readiness. The backend decides whether a place is free and the squad floor allows it;
 * this only offers the move.
 */
export function seniorListMenuItems(
  t: Translate,
  player: Pick<PlayerData, "squad_role">,
  move: (role: PlayerSquadRole) => void,
): ContextMenuItem[] {
  if (isYouthAcademyPlayer(player)) {
    return [buildPromoteToSeniorSquadMenuItem(t, () => move("Senior"))];
  }
  if (isUnregisteredPlayer(player)) {
    return [buildRegisterOnSeniorListMenuItem(t, () => move("Senior"))];
  }
  if (isSeniorSquadPlayer(player)) {
    return [buildLeaveOffSeniorListMenuItem(t, () => move("Unregistered"))];
  }
  return [];
}
