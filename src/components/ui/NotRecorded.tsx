import { useTranslation } from "react-i18next";

/**
 * A figure nobody recorded: a dash for the eye and the words for everyone else. A dash alone is
 * read as "en dash" or skipped by a screen reader, and a `title` never reaches a keyboard or a
 * touch screen, so the text is in the page.
 */
export function NotRecorded() {
  const { t } = useTranslation();
  return (
    <>
      <span aria-hidden="true">–</span>
      <span className="sr-only">{t("match.statNotRecorded")}</span>
    </>
  );
}
