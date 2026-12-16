import { SUPPORTED_LANGUAGES, type SupportedLanguageCode } from "../../i18n";

/** `?lang=de` renders the page in that language (German has the longest labels); English otherwise. */
export function readHarnessLanguage(search: string): SupportedLanguageCode {
  const lang = new URLSearchParams(search).get("lang");
  return SUPPORTED_LANGUAGES.find((language) => language.code === lang)?.code ?? "en";
}

/** The pages the harness can mount, by the Dashboard tab each opens on. */
export const HARNESS_PAGES = {
  home: "Home",
  inbox: "Inbox",
  squad: "Squad",
  tactics: "Tactics",
  training: "Training",
  staff: "Staff",
  scouting: "Scouting",
  youth: "Youth",
  finances: "Finances",
  transfers: "Transfers",
  globalMarket: "GlobalMarket",
  schedule: "Schedule",
  tournaments: "Tournaments",
  news: "News",
  manager: "Manager",
  // With real volumes through `answersSrc`; the fixture career has played no match.
  analysis: "Analysis",
  dressingRoom: "DressingRoom",
} as const;
/** Pages that are routes of their own (no dashboard around them), mounted at their own path. */
export const ROUTE_PAGES = {
  settings: "/settings",
  mainMenu: "/",
  liveMatch: "/live-match",
  matchPrep: "/match",
  teamSelection: "/team-selection",
  // The six occasions on which the manager speaks, each through its real launcher and dialog.
  interactions: "/interactions",
} as const;
export type HarnessPage = keyof typeof HARNESS_PAGES | keyof typeof ROUTE_PAGES;

/** `?page=<name>` for any key of {@link HARNESS_PAGES}; anything else is the style guide itself. */
export function readHarnessPage(search: string): HarnessPage | null {
  const page = new URLSearchParams(search).get("page");
  return page !== null && (page in HARNESS_PAGES || page in ROUTE_PAGES)
    ? (page as HarnessPage)
    : null;
}
