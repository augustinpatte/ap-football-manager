import { type JSX, useId } from "react";
import { useTranslation } from "react-i18next";

import { Button, Dialog } from "../ui";

interface DashboardCloseConfirmModalProps {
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
  onCancel,
  onQuitWithoutSave,
  onSaveAndQuit,
}: DashboardCloseConfirmModalProps): JSX.Element {
  const { t } = useTranslation();
  const titleId = useId();
  const messageId = useId();

  return (
    <Dialog
      labelledBy={titleId}
      describedBy={messageId}
      onClose={onCancel}
      className="mx-auto w-full max-w-sm rounded-2xl p-6"
    >
      <h3 id={titleId} className="font-heading text-heading font-bold uppercase text-fg">
        {t("closeConfirm.title")}
      </h3>
      <p id={messageId} className="mt-2 text-body text-fg-muted">
        {t("closeConfirm.message")}
      </p>
      <div className="mt-6 flex flex-col gap-2">
        <Button className="w-full" onClick={onSaveAndQuit}>
          {t("closeConfirm.saveQuit")}
        </Button>
        <Button variant="outline" className="w-full text-danger" onClick={onQuitWithoutSave}>
          {t("closeConfirm.quitNoSave")}
        </Button>
        <Button variant="ghost" className="w-full" onClick={onCancel}>
          {t("common.cancel")}
        </Button>
      </div>
    </Dialog>
  );
}
