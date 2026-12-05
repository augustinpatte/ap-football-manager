/** Where the senior registration summary sits on a screen, for the notices that point at it. */
export const SENIOR_PLACES_ID = "senior-registration";

/** Brings the senior registration summary into view and puts the keyboard on it. */
export function showSeniorPlaces(): void {
  const summary = document.getElementById(SENIOR_PLACES_ID);
  summary?.scrollIntoView?.({ block: "start" });
  summary?.focus();
}
