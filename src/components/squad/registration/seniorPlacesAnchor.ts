/** The button that opens the senior registration places, for the notices that point at them. */
export const SENIOR_PLACES_ID = "senior-registration";

/** Opens the senior registration places and puts the keyboard on their button. */
export function showSeniorPlaces(): void {
  const toggle = document.getElementById(SENIOR_PLACES_ID);
  if (!toggle) return;
  if (toggle.getAttribute("aria-expanded") === "false") toggle.click();
  toggle.scrollIntoView?.({ block: "start" });
  toggle.focus();
}
