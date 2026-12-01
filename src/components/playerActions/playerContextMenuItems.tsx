import {
  ArrowDown,
  ArrowUp,
  Building2,
  Gavel,
  GraduationCap,
  Repeat,
  ScanSearch,
  ShieldCheck,
  ShoppingCart,
  User,
  UserPlus,
} from "lucide-react";

import type { ContextMenuItem } from "../ContextMenu";

type MenuTranslateFn = (key: string, options?: Record<string, string | number>) => string;

export type ScoutMenuState = "ready" | "busy" | "already-assigned" | "unavailable";

export function buildDividerMenuItem(): ContextMenuItem {
  return {
    label: "",
    icon: undefined,
    onClick: () => {},
    divider: true,
  };
}

export function buildViewProfileMenuItem(t: MenuTranslateFn, onClick: () => void): ContextMenuItem {
  return {
    label: t("squad.viewProfile"),
    icon: <User className="w-4 h-4" />,
    onClick,
  };
}

export function buildViewTeamMenuItem(t: MenuTranslateFn, onClick: () => void): ContextMenuItem {
  return {
    label: t("common.viewTeam"),
    icon: <Building2 className="w-4 h-4" />,
    onClick,
  };
}

export function buildToggleTransferListMenuItem(
  t: MenuTranslateFn,
  transferListed: boolean,
  onClick: () => void,
): ContextMenuItem {
  return {
    label: transferListed ? t("squad.removeFromTransferList") : t("squad.addToTransferList"),
    icon: <ShoppingCart className="w-4 h-4" />,
    onClick,
  };
}

/** Tells the assistant a player is not to be sold, or that he may be again. */
export function buildToggleSaleProtectionMenuItem(
  t: MenuTranslateFn,
  protectedFromSale: boolean,
  onClick: () => void,
): ContextMenuItem {
  return {
    label: protectedFromSale ? t("squad.removeSaleProtection") : t("squad.protectFromSale"),
    icon: <ShieldCheck className="w-4 h-4" />,
    onClick,
  };
}

export function buildToggleLoanListMenuItem(
  t: MenuTranslateFn,
  loanListed: boolean,
  onClick: () => void,
): ContextMenuItem {
  return {
    label: loanListed ? t("squad.removeFromLoanList") : t("squad.addToLoanList"),
    icon: <Repeat className="w-4 h-4" />,
    onClick,
  };
}

export function buildScoutPlayerMenuItem(
  t: MenuTranslateFn,
  state: ScoutMenuState,
  onClick: () => void,
): ContextMenuItem {
  return {
    label:
      state === "already-assigned"
        ? t("scouting.scoutingInProgress")
        : state === "unavailable"
          ? t("scouting.noScoutsFree")
          : t("scouting.scoutBtn"),
    icon: <ScanSearch className="w-4 h-4" />,
    disabled: state !== "ready",
    onClick,
  };
}

export function buildMakeTransferBidMenuItem(
  t: MenuTranslateFn,
  onClick: () => void,
): ContextMenuItem {
  return {
    label: t("transfers.makeBid"),
    icon: <Gavel className="w-4 h-4" />,
    onClick,
  };
}

export function buildOfferFreeAgentContractMenuItem(
  t: MenuTranslateFn,
  onClick: () => void,
): ContextMenuItem {
  return {
    label: t("transfers.offerContract"),
    icon: <UserPlus className="w-4 h-4" />,
    onClick,
  };
}

export function buildDelegateToYouthAcademyMenuItem(
  t: MenuTranslateFn,
  onClick: () => void,
): ContextMenuItem {
  return {
    label: t("youthAcademy.delegateToYouthAcademy"),
    icon: <GraduationCap className="w-4 h-4" />,
    onClick,
  };
}

export function buildRegisterOnSeniorListMenuItem(
  t: MenuTranslateFn,
  onClick: () => void,
): ContextMenuItem {
  return {
    label: t("squad.registerOnSeniorList"),
    icon: <ArrowUp className="w-4 h-4" />,
    onClick,
  };
}

export function buildLeaveOffSeniorListMenuItem(
  t: MenuTranslateFn,
  onClick: () => void,
): ContextMenuItem {
  return {
    label: t("squad.leaveOffSeniorList"),
    icon: <ArrowDown className="w-4 h-4" />,
    onClick,
  };
}

export function buildPromoteToSeniorSquadMenuItem(
  t: MenuTranslateFn,
  onClick: () => void,
): ContextMenuItem {
  return {
    label: t("youthAcademy.promoteToSeniorSquad"),
    icon: <ArrowUp className="w-4 h-4" />,
    onClick,
  };
}
