import { useCallback, useEffect, useId, useRef, useState } from "react";
import { useTranslation } from "react-i18next";

import { useRefreshFailure } from "../../../hooks/useRefreshFailure";
import { formatDate } from "../../../lib/dateFormatting";
import {
  getSeniorPlaces,
  type PlaceCommitment,
  type SeniorPlaces,
  setLoanReturnPlace,
} from "../../../services/squadManagementService";
import { setPlayerSquadRole } from "../../../services/squadService";
import type { GameStateData, PlayerSelectionOptions } from "../../../store/gameStore";
import { userErrorText } from "../../../utils/errorMessage";
import { Button, Card, CardBody, RefreshFailedNotice } from "../../ui";
import { GiveUpPlace, PlaceRow } from "./RegistrationRows";
import { SENIOR_PLACES_ID } from "./seniorPlacesAnchor";

interface SeniorRegistrationCardProps {
  /** The game on screen; a new one reads the places again. */
  gameState: GameStateData | null;
  onGameUpdate?: (game: GameStateData) => void;
  onSelectPlayer?: (id: string, options?: PlayerSelectionOptions) => void;
  className?: string;
  /** Inside a screen that already says the figures and opens the places: only the lists are shown. */
  embedded?: boolean;
}

const LINK =
  "rounded text-left font-bold text-fg hover:text-positive focus:outline-none focus-visible:ring-2 focus-visible:ring-focus focus-visible:ring-offset-2 focus-visible:ring-offset-page";

/** The places as the backend last gave them; a failed read keeps them and says so. */
function useSeniorPlaces(gameState: GameStateData | null) {
  const [places, setPlaces] = useState<SeniorPlaces | null>(null);
  const refresh = useRefreshFailure();
  const { reportFailure, reportSuccess, attempt } = refresh;
  // Only the newest read may be shown: an action and the new game it brings both ask.
  const latest = useRef(0);

  const read = useCallback(async () => {
    const asked = ++latest.current;
    try {
      const answer = await getSeniorPlaces();
      if (asked !== latest.current) return;
      setPlaces(answer);
      reportSuccess("places");
    } catch (error) {
      if (asked === latest.current) reportFailure("places", error);
    }
  }, [reportFailure, reportSuccess]);

  useEffect(() => {
    void read();
  }, [read, gameState, attempt]);

  return { places, read, refresh };
}

/**
 * The senior list place by place: how many are registered, who holds each promised place and until
 * when, and what the manager may do about it. The figures are the backend's, the ones its
 * registration gate refuses on.
 */
export default function SeniorRegistrationCard({
  gameState,
  onGameUpdate,
  onSelectPlayer,
  className = "",
  embedded = false,
}: SeniorRegistrationCardProps) {
  const { t } = useTranslation();
  const detailId = useId();
  const toggleRef = useRef<HTMLButtonElement>(null);
  const listsRef = useRef<HTMLDivElement>(null);
  const { places, read, refresh } = useSeniorPlaces(gameState);
  const [expanded, setExpanded] = useState(embedded);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");

  if (!places) {
    return refresh.failed ? (
      <RefreshFailedNotice
        className={className}
        onRetry={refresh.retry}
        reference={refresh.reference}
      />
    ) : null;
  }

  const act = async (run: () => Promise<GameStateData>) => {
    setBusy(true);
    setError("");
    try {
      const updated = await run();
      onGameUpdate?.(updated);
      await read();
      // The row that was acted on has moved or gone: the keyboard goes to the summary's button, or
      // to the lists themselves where there is none.
      (toggleRef.current ?? listsRef.current)?.focus();
    } catch (err) {
      setError(userErrorText(err, t));
    } finally {
      setBusy(false);
    }
  };

  return (
    <Card className={className}>
      <CardBody className="flex flex-col gap-3">
        {embedded ? null : (
          <div className="flex flex-wrap items-center gap-3">
            <h3 className="font-heading text-lead uppercase tracking-label text-fg">
              {t("registration.title")}
            </h3>
            <p role="status" className="text-body text-fg">
              {t("registration.summary", {
                registered: places.registered,
                limit: places.limit,
                held: places.held.length,
                usable: places.usable,
              })}
            </p>
            <Button
              ref={toggleRef}
              id={SENIOR_PLACES_ID}
              size="sm"
              variant="outline"
              aria-expanded={expanded}
              aria-controls={detailId}
              onClick={() => setExpanded((open) => !open)}
            >
              {t(expanded ? "registration.hide" : "registration.show")}
            </Button>
          </div>
        )}
        {refresh.failed ? (
          <RefreshFailedNotice onRetry={refresh.retry} reference={refresh.reference} />
        ) : null}
        {error ? (
          <p role="alert" className="text-body font-bold text-danger">
            {error}
          </p>
        ) : null}
        <div
          id={detailId}
          ref={listsRef}
          tabIndex={-1}
          hidden={!expanded}
          className="rounded focus:outline-none focus-visible:ring-2 focus-visible:ring-focus"
        >
          {expanded ? (
            <PlaceLists places={places} busy={busy} onSelectPlayer={onSelectPlayer} onAct={act} />
          ) : null}
        </div>
      </CardBody>
    </Card>
  );
}

interface PlaceListsProps {
  places: SeniorPlaces;
  busy: boolean;
  onSelectPlayer?: (id: string, options?: PlayerSelectionOptions) => void;
  onAct: (run: () => Promise<GameStateData>) => Promise<void>;
}

/** The promised places, the loanees without one, and the players off the list. */
function PlaceLists({ places, busy, onSelectPlayer, onAct }: PlaceListsProps) {
  const { t, i18n } = useTranslation();
  const fullId = useId();
  const [confirming, setConfirming] = useState<string | null>(null);
  const full = places.usable === 0;

  const day = (iso: string | null) => (iso ? formatDate(iso, i18n.language) : "—");
  const name = (id: string, label: string) =>
    onSelectPlayer ? (
      <button type="button" className={LINK} onClick={() => onSelectPlayer(id)}>
        {label}
      </button>
    ) : (
      <span className="font-bold text-fg">{label}</span>
    );
  const describe = (place: PlaceCommitment) =>
    t(`registration.reason.${place.reason}`, { club: place.other_club, date: day(place.date) });

  return (
    <div className="flex flex-col gap-4">
      {full ? (
        <p id={fullId} className="text-caption text-fg-muted">
          {t("registration.noPlace")}
        </p>
      ) : null}
      <section>
        <h4 className="text-body font-bold text-fg">{t("registration.held")}</h4>
        {places.held.length === 0 ? (
          <p className="text-caption text-fg-muted">{t("registration.noneHeld")}</p>
        ) : (
          <ul className="mt-1 grid gap-2">
            {places.held.map((place) => (
              <PlaceRow
                key={`${place.reason}-${place.player_id}`}
                label={place.player_name}
                name={name(place.player_id, place.player_name)}
                note={describe(place)}
              >
                {place.reason === "loanReturn" ? (
                  <GiveUpPlace
                    place={place}
                    returns={day(place.date)}
                    confirming={confirming === place.player_id}
                    busy={busy}
                    onAsk={() => setConfirming(place.player_id)}
                    onCancel={() => setConfirming(null)}
                    onConfirm={() => void onAct(() => setLoanReturnPlace(place.player_id, false))}
                  />
                ) : null}
              </PlaceRow>
            ))}
          </ul>
        )}
      </section>
      {places.given_up.length > 0 ? (
        <section>
          <h4 className="text-body font-bold text-fg">{t("registration.givenUp")}</h4>
          <ul className="mt-1 grid gap-2">
            {places.given_up.map((place) => (
              <PlaceRow
                key={place.player_id}
                label={place.player_name}
                name={name(place.player_id, place.player_name)}
                note={t("registration.backOn", {
                  club: place.other_club,
                  date: day(place.date),
                })}
              >
                <Button
                  size="sm"
                  variant="ghost"
                  disabled={busy || full}
                  aria-describedby={full ? fullId : undefined}
                  aria-label={t("registration.holdFor", { player: place.player_name })}
                  onClick={() => void onAct(() => setLoanReturnPlace(place.player_id, true))}
                >
                  {t("registration.hold")}
                </Button>
              </PlaceRow>
            ))}
          </ul>
        </section>
      ) : null}
      {places.unregistered.length > 0 ? (
        <section>
          <h4 className="text-body font-bold text-fg">{t("registration.unregistered")}</h4>
          <ul className="mt-1 grid gap-2">
            {places.unregistered.map((player) => (
              <PlaceRow
                key={player.player_id}
                label={player.player_name}
                name={name(player.player_id, player.player_name)}
              >
                <Button
                  size="sm"
                  variant="ghost"
                  disabled={busy || full}
                  aria-describedby={full ? fullId : undefined}
                  aria-label={t("registration.registerFor", { player: player.player_name })}
                  onClick={() => void onAct(() => setPlayerSquadRole(player.player_id, "Senior"))}
                >
                  {t("registration.register")}
                </Button>
              </PlaceRow>
            ))}
          </ul>
        </section>
      ) : null}
    </div>
  );
}
