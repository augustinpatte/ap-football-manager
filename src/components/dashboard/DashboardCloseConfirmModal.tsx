import { type JSX, useEffect, useId, useRef } from "react";
import { useTranslation } from "react-i18next";

import { Button, Dialog } from "../ui";

interface DashboardCloseConfirmModalProps {
  /** Why the last attempt did not close the application; the career is still open. */
  error?: string | null;
  /** An attempt is being made: the choices wait for it. */
  busy?: boolean;
  onCancel: () => void;
  onQuitWithoutSave: () => void;
  onSaveAndQuit: () => void;
}

/**
 * Asked when the window is closed over unsaved changes. It is the shared dialog shell: it has a
 * role and a name, takes focus when it opens, closes on Escape (which is Cancel, never a quit) and
 * keeps Tab inside it, so a keyboard or screen-reader user meets it the way a pointer user does.
 */
export default function DashboardCloseConfirmModal({
  error = null,
  busy = false,
  onCancel,
  onQuitWithoutSave,
  onSaveAndQuit,
}: DashboardCloseConfirmModalProps): JSX.Element {
  const { t } = useTranslation();
  const titleId = useId();
  const messageId = useId();
  const workingRef = useRef<HTMLParagraphElement>(null);
  const saveRef = useRef<HTMLButtonElement>(null);
  const wasBusy = useRef(false);

  // The pressed button is disabled while an attempt runs, which would drop focus out of the dialog
  // (and let Tab reach the page behind it). Focus moves to the status line, and back to the first
  // choice when the attempt ends without closing the window.
  useEffect(() => {
    if (busy) workingRef.current?.focus();
    else if (wasBusy.current) saveRef.current?.focus();
    wasBusy.current = busy;
  }, [busy]);

  return (
    <Dialog
      labelledBy={titleId}
      describedBy={messageId}
      busy={busy}
      // Escape is Cancel, but not while an attempt is running: the attempt would carry on unseen.
      onClose={busy ? () => undefined : onCancel}
      className="mx-auto w-full max-w-sm rounded-2xl p-6"
    >
      <h3 id={titleId} className="font-heading text-heading font-bold uppercase text-fg">
        {t("closeConfirm.title")}
      </h3>
      <p id={messageId} className="mt-2 text-body text-fg-muted">
        {t("closeConfirm.message")}
      </p>
      {busy && (
        <p
          ref={workingRef}
          tabIndex={-1}
          role="status"
          className="mt-3 text-body text-fg-muted focus:outline-none"
        >
          {t("closeConfirm.working")}
        </p>
      )}
      {error && (
        <p role="alert" className="mt-3 rounded-lg bg-danger-tint px-3 py-2 text-body text-danger">
          {error}
        </p>
      )}
      <div className="mt-6 flex flex-col gap-2">
        <Button ref={saveRef} className="w-full" disabled={busy} onClick={onSaveAndQuit}>
          {t("closeConfirm.saveQuit")}
        </Button>
        <Button
          variant="outline"
          className="w-full text-danger"
          disabled={busy}
          onClick={onQuitWithoutSave}
        >
          {t("closeConfirm.quitNoSave")}
        </Button>
        <Button variant="ghost" className="w-full" disabled={busy} onClick={onCancel}>
          {t("common.cancel")}
        </Button>
      </div>
    </Dialog>
  );
}
