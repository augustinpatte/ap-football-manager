import { Loader2 } from "lucide-react";
import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";

import { Card, CardBody } from "../components/ui";

/**
 * What the player is told while the backend builds a career. Creating one is a single backend call
 * that reports no stages, and on a large world it takes from several seconds to about two minutes
 * depending on the club, so this says only what is true: what the game is doing, that it can take a
 * minute or two, and the time that has really passed. It claims no percentage and no step.
 */
export function CareerCreationStatus() {
  const { t } = useTranslation();
  const [seconds, setSeconds] = useState(0);
  useEffect(() => {
    const started = Date.now();
    const timer = window.setInterval(
      () => setSeconds(Math.floor((Date.now() - started) / 1000)),
      1000,
    );
    return () => window.clearInterval(timer);
  }, []);
  return (
    <Card accent="accent">
      <CardBody className="flex items-start gap-3 py-3">
        <Loader2
          aria-hidden="true"
          className="mt-0.5 h-4 w-4 shrink-0 animate-spin motion-reduce:animate-none text-fg-muted"
        />
        <div className="min-w-0">
          {/* Only the explanation is a live region: a counter inside it would be read out every second. */}
          <div role="status">
            <p className="font-heading text-body font-bold">{t("teamSelect.preparingTitle")}</p>
            <p className="text-body text-fg-muted">{t("teamSelect.preparingBody")}</p>
          </div>
          <p className="text-caption text-fg-subtle">
            {t("teamSelect.preparingElapsed", { seconds })}
          </p>
        </div>
      </CardBody>
    </Card>
  );
}
