import type { JSX, ReactNode } from "react";

import { Dialog } from "../ui/Dialog";

interface DashboardModalFrameProps {
  children: ReactNode;
  maxWidthClassName: string;
  /** Id of the heading inside `children` that names the dialog. */
  titleId: string;
  /**
   * What Escape does. Omit it for a dialog that must not be dismissed (a save or a simulation in
   * flight): Escape then does nothing, and the dialog says it is busy instead of looking closable.
   */
  onEscape?: () => void;
  /** The dialog is showing work in progress that cannot be interrupted. */
  busy?: boolean;
}

/** Escape on a dialog that cannot be dismissed: handled, and nothing happens. */
function ignoreEscape(): void {
  // Deliberately nothing: the dialog is not dismissible.
}

/**
 * The dashboard's modal shell: a real dialog (role, name, `aria-modal`, focus in, Tab kept inside,
 * focus back to the opener) from the shared `Dialog`, so match-day confirmation, save/discard and
 * progress overlays behave the same for a keyboard and a screen reader as every other dialog.
 * Dismissal is the caller's decision, never the frame's.
 */
export default function DashboardModalFrame({
  children,
  maxWidthClassName,
  titleId,
  onEscape,
  busy,
}: DashboardModalFrameProps): JSX.Element {
  return (
    <Dialog
      labelledBy={titleId}
      onClose={onEscape ?? ignoreEscape}
      busy={busy}
      overlayClassName="bg-black/50 p-4 backdrop-blur-sm"
      surfaceClassName="bg-white dark:bg-navy-800"
      className={`mx-4 w-full rounded-2xl p-6 ${maxWidthClassName}`}
    >
      {children}
    </Dialog>
  );
}
