import { type RefObject, useEffect, useLayoutEffect, useRef, useState } from "react";

/**
 * The dialogs that are open, oldest first. Only the newest answers the keyboard: with two open
 * (an exit confirmation under the window's close guard) each would otherwise take Tab to its own
 * first control and Escape would close both.
 */
const openDialogs: RefObject<HTMLElement | null>[] = [];

/**
 * What the open dialogs made inert, so closing one gives back exactly that and never an element
 * that was inert for its own reasons.
 */
const madeInert = new Set<Element>();

/**
 * `aria-modal` is a promise to assistive technology; the browser does not enforce it, so a
 * keyboard, a screen reader's browse mode or a pointer can still reach the page behind the
 * overlay. Everything that is not the newest dialog (or one of its ancestors) is made `inert`:
 * not focusable, not clickable, not read. The layer is the dialog panel's parent, so a backdrop
 * that dismisses on click stays live.
 */
function isolateTopDialog(): void {
  for (const element of madeInert) element.removeAttribute("inert");
  madeInert.clear();
  const top = openDialogs[openDialogs.length - 1]?.current?.parentElement;
  if (!top) return;
  for (
    let node: Element = top;
    node !== document.body && node.parentElement;
    node = node.parentElement
  ) {
    for (const sibling of Array.from(node.parentElement.children)) {
      if (sibling === node || sibling.hasAttribute("inert")) continue;
      sibling.setAttribute("inert", "");
      madeInert.add(sibling);
    }
  }
}

const FOCUSABLE =
  'a[href], button:not([disabled]), textarea:not([disabled]), input:not([disabled]), select:not([disabled]), [tabindex]:not([tabindex="-1"])';

/**
 * Escape asks to close, Tab stays inside, focus returns where it was. Shared so the dialogs cannot
 * drift apart.
 *
 * A control inside the dialog that uses Escape for itself (a menu, a select list, a tooltip) must
 * call `preventDefault()` on it, or the dialog closes too.
 */
export function useDialogKeyboard(
  dialogRef: RefObject<HTMLElement | null>,
  onEscape: () => void,
): void {
  // The newest callback, read when Escape is pressed. The registration below must not depend on
  // it: a caller that passes a new function on every render (a busy-dependent cancel) would
  // otherwise be removed and pushed again, moving it above a dialog that is still on top.
  const onEscapeRef = useRef(onEscape);
  useLayoutEffect(() => {
    onEscapeRef.current = onEscape;
  });

  useEffect(() => {
    openDialogs.push(dialogRef);
    isolateTopDialog();
    const onKeyDown = (event: KeyboardEvent) => {
      if (openDialogs[openDialogs.length - 1] !== dialogRef) return;
      if (event.key === "Escape") {
        // A control inside the dialog (an open menu, a select list) that already used this Escape
        // to close itself has handled it; the dialog stays.
        if (!event.defaultPrevented) onEscapeRef.current();
        return;
      }
      if (event.key !== "Tab") return;
      const dialog = dialogRef.current;
      if (dialog === null) return;

      // `aria-modal` is a promise to assistive technology, not something the browser enforces: the
      // page behind the overlay stays fully tabbable. Without this, Tab walks out of the dialog
      // into controls the player cannot see.
      const focusable = dialog.querySelectorAll<HTMLElement>(FOCUSABLE);
      if (focusable.length === 0) {
        // A dialog with nothing to press (a save or a simulation in flight) still keeps Tab: focus
        // stays on the panel instead of walking into the page behind it.
        event.preventDefault();
        dialog.focus();
        return;
      }
      const first = focusable[0];
      const last = focusable[focusable.length - 1];
      const active = document.activeElement;
      const outside = !dialog.contains(active);
      // The panel itself and a heading take focus on open but are not Tab stops, so from either
      // one Shift+Tab has no "first" to be on and the browser would leave for the page behind.
      const onNonStop = !Array.from(focusable).includes(active as HTMLElement);

      if (!event.shiftKey && (active === last || outside)) {
        event.preventDefault();
        first.focus();
      } else if (event.shiftKey && (active === first || outside || onNonStop)) {
        event.preventDefault();
        last.focus();
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => {
      window.removeEventListener("keydown", onKeyDown);
      const at = openDialogs.indexOf(dialogRef);
      if (at !== -1) openDialogs.splice(at, 1);
      isolateTopDialog();
    };
  }, [dialogRef]);

  // A dialog that never takes focus is one a keyboard user cannot reach: `aria-modal` alone leaves
  // focus on the button behind the overlay. Whatever had focus when the dialog opened gets it back
  // when it closes.
  // Read during the first render, not in an effect: a child that focuses itself on mount has
  // already moved focus by the time any effect runs, and would be recorded as the opener.
  const [opener] = useState(() => document.activeElement as HTMLElement | null);
  useEffect(() => () => opener?.focus?.(), [opener]);
}
