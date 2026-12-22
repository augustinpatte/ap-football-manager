import { ClipboardList } from "lucide-react";
import { useId, useState } from "react";
import { useTranslation } from "react-i18next";

import { formatDate } from "../../../lib/dateFormatting";
import type { SigningPlace } from "../../../services/squadManagementService";
import { useGameStore } from "../../../store/gameStore";
import { Button } from "../../ui";
import SeniorRegistrationCard from "./SeniorRegistrationCard";
import { isPlaceBlocked, type SigningPlaceReading } from "./useSigningPlace";

interface SigningPlaceNoticeProps {
  reading: SigningPlaceReading;
  /** What the lack of a place stops: the whole offer, or only the contract after an agreed fee. */
  stops: "offer" | "contract";
  /** The id the disabled submit button is described by. */
  id: string;
}

/** The sentences for this list, most important first. */
function sentences(place: SigningPlace, stops: "offer" | "contract") {
  const blocked = place.places_to_free > 0;
  return {
    blocked,
    lead: blocked
      ? "registration.deal.blocked"
      : place.own_place_held
        ? "registration.deal.ownPlace"
        : place.usable === 1
          ? "registration.deal.lastPlace"
          : null,
    stops: blocked ? `registration.deal.stops.${stops}` : null,
  };
}

/**
 * The senior list as it stands for this one signing, said before the offer is made: what is
 * registered, promised and usable, whether a place must be freed and when one is known to come
 * free. The held places can be managed here, so the offer under way is not lost.
 */
export default function SigningPlaceNotice({ reading, stops, id }: SigningPlaceNoticeProps) {
  const { t } = useTranslation();
  const { gameState, setGameState } = useGameStore();
  const [managing, setManaging] = useState(false);
  const panelId = useId();
  const { place, failed } = reading;

  // The places can still be managed while a new reading is missing: closing them would take away
  // what the manager is doing there, and any error it is showing.
  if (failed && !managing) {
    return (
      <p role="status" className="mb-4 text-caption text-fg-muted">
        {t("registration.deal.unread")}
      </p>
    );
  }
  if (!managing && (!place || place.already_at_club)) return null;

  const canManage = managing || (place !== null && place.held > 0);

  return (
    <section
      aria-label={t("registration.title")}
      className={`mb-4 rounded-lg border border-line px-3 py-2 text-fg ${isPlaceBlocked(reading) ? "bg-warning-tint" : "bg-sunken"}`}
    >
      {place ? (
        <PlaceSentences place={place} stops={stops} id={id} canManage={canManage} />
      ) : (
        <p role="status" className="text-caption text-fg-muted">
          {t("registration.deal.unread")}
        </p>
      )}
      {canManage ? (
        <Button
          size="sm"
          variant="outline"
          className="mt-2"
          aria-expanded={managing}
          aria-controls={panelId}
          onClick={() => setManaging((open) => !open)}
        >
          {t(managing ? "registration.hide" : "registration.deal.manage")}
        </Button>
      ) : null}
      <div id={panelId} hidden={!managing}>
        {managing ? (
          <SeniorRegistrationCard
            className="mt-2"
            gameState={gameState}
            onGameUpdate={setGameState}
            toggleId={`${panelId}-toggle`}
            startOpen
          />
        ) : null}
      </div>
    </section>
  );
}

interface PlaceSentencesProps {
  place: SigningPlace;
  stops: "offer" | "contract";
  id: string;
  /** Whether a held place can be given up here; otherwise what else frees one is said. */
  canManage: boolean;
}

function PlaceSentences({ place, stops, id, canManage }: PlaceSentencesProps) {
  const { t, i18n } = useTranslation();
  const today = useGameStore((store) => store.gameState?.clock.current_date.slice(0, 10) ?? "");
  const said = sentences(place, stops);
  const day = (iso: string) => formatDate(iso, i18n.language);
  return (
    <div className="flex gap-2">
      <ClipboardList className="mt-0.5 h-4 w-4 shrink-0" aria-hidden="true" />
      <div id={id} className="flex flex-col gap-1 text-caption">
        <p>
          <span className="font-bold">{t("registration.title")}: </span>
          {t("registration.summary", {
            registered: place.registered,
            limit: place.limit,
            held: place.held,
            usable: place.usable,
          })}
        </p>
        {place.held > 0 ? (
          <p className="text-fg-muted">
            {t("registration.deal.heldFor", {
              loans: place.loan_returns,
              signings: place.pending_transfers + place.pending_loans,
            })}
          </p>
        ) : null}
        {/* The one sentence read out when it changes; the figures around it are there to be read. */}
        <p role="status" className="font-bold empty:hidden">
          {said.lead ? t(said.lead, { count: place.places_to_free }) : null}
        </p>
        {said.stops ? <p>{t(said.stops)}</p> : null}
        {said.blocked ? (
          <p>
            {place.place_known_on
              ? t("registration.deal.knownOn", { date: day(place.place_known_on) })
              : t("registration.deal.noneKnown")}
          </p>
        ) : null}
        {said.blocked && !canManage ? <p>{t("registration.noPlace")}</p> : null}
        {place.registers_on && place.registers_on > today ? (
          <p className="text-fg-muted">
            {t("registration.deal.registersOn", { date: day(place.registers_on) })}
          </p>
        ) : null}
      </div>
    </div>
  );
}
