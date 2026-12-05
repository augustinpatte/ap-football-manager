import { useCallback, useEffect, useId, useState } from "react";
import { useTranslation } from "react-i18next";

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
import { Button, Card, CardBody } from "../../ui";
import { SENIOR_PLACES_ID } from "./seniorPlacesAnchor";

interface SeniorRegistrationCardProps {
  /** The game on screen; a new one reads the places again. */
  gameState: GameStateData | null;
  onGameUpdate?: (game: GameStateData) => void;
  onSelectPlayer?: (id: string, options?: PlayerSelectionOptions) => void;
}

const LINK =
  "rounded text-left font-bold text-fg hover:text-positive focus:outline-none focus-visible:ring-2 focus-visible:ring-focus focus-visible:ring-offset-2 focus-visible:ring-offset-page";

/**
 * The senior list place by place: how many are registered, who holds each promised place and until
 * when, and what the manager may do about it. The figures are the backend's, the ones its
 * registration gate refuses on.
 */
export default function SeniorRegistrationCard({
  gameState,
  onGameUpdate,
  onSelectPlayer,
}: SeniorRegistrationCardProps) {
  const { t, i18n } = useTranslation();
  const detailId = useId();
  const [places, setPlaces] = useState<SeniorPlaces | null>(null);
  const [expanded, setExpanded] = useState(false);
  const [confirming, setConfirming] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");

  // A summary that cannot be read is left off the screen: the screen it sits on still works, and
  // every action here reports its own refusal.
  const read = useCallback(async () => {
    try {
      setPlaces(await getSeniorPlaces());
    } catch (err) {
      console.error("Failed to read the senior places:", err);
      setPlaces(null);
    }
  }, []);

  useEffect(() => {
    void read();
  }, [read, gameState]);

  if (!places) return null;

  const act = async (run: () => Promise<GameStateData>) => {
    setBusy(true);
    setError("");
    try {
      const updated = await run();
      setConfirming(null);
      onGameUpdate?.(updated);
      await read();
    } catch (err) {
      setError(userErrorText(err, t));
    } finally {
      setBusy(false);
    }
  };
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
    t(`registration.reason.${place.reason}`, {
      club: place.other_club,
      date: day(place.date),
    });

  return (
    <Card className="mb-4">
      <CardBody className="flex flex-col gap-3">
        <div id={SENIOR_PLACES_ID} tabIndex={-1} className="flex flex-wrap items-center gap-3">
          <h3 className="font-heading text-lead uppercase tracking-label text-fg">
            {t("registration.title")}
          </h3>
          <p className="text-body text-fg">
            {t("registration.summary", {
              registered: places.registered,
              limit: places.limit,
              held: places.held.length,
              usable: places.usable,
            })}
          </p>
          <Button
            size="sm"
            variant="outline"
            aria-expanded={expanded}
            aria-controls={detailId}
            onClick={() => setExpanded((open) => !open)}
          >
            {t(expanded ? "registration.hide" : "registration.show")}
          </Button>
        </div>
        {error ? (
          <p role="alert" className="text-body font-bold text-danger">
            {error}
          </p>
        ) : null}
        {expanded ? (
          <div id={detailId} className="flex flex-col gap-4">
            <section>
              <h4 className="text-body font-bold text-fg">{t("registration.held")}</h4>
              {places.held.length === 0 ? (
                <p className="text-caption text-fg-muted">{t("registration.noneHeld")}</p>
              ) : (
                <ul className="mt-1 grid gap-2">
                  {places.held.map((place) => (
                    <li
                      key={`${place.reason}-${place.player_id}`}
                      aria-label={place.player_name}
                      className="flex flex-wrap items-center gap-2 text-body"
                    >
                      {name(place.player_id, place.player_name)}
                      <span className="text-fg-muted">{describe(place)}</span>
                      {place.reason === "loanReturn" && confirming !== place.player_id ? (
                        <Button
                          size="sm"
                          variant="ghost"
                          disabled={busy}
                          aria-label={t("registration.giveUpFor", { player: place.player_name })}
                          onClick={() => setConfirming(place.player_id)}
                        >
                          {t("registration.giveUp")}
                        </Button>
                      ) : null}
                      {confirming === place.player_id ? (
                        <div className="w-full rounded-lg border border-warning bg-warning-tint p-3">
                          <p className="text-caption text-fg">
                            {t("registration.consequence", {
                              player: place.player_name,
                              club: place.other_club,
                              date: day(place.date),
                            })}
                          </p>
                          <div className="mt-2 flex gap-2">
                            <Button
                              size="sm"
                              disabled={busy}
                              onClick={() =>
                                void act(() => setLoanReturnPlace(place.player_id, false))
                              }
                            >
                              {t("registration.confirmGiveUp")}
                            </Button>
                            <Button size="sm" variant="ghost" onClick={() => setConfirming(null)}>
                              {t("common.cancel")}
                            </Button>
                          </div>
                        </div>
                      ) : null}
                    </li>
                  ))}
                </ul>
              )}
            </section>
            {places.given_up.length > 0 ? (
              <section>
                <h4 className="text-body font-bold text-fg">{t("registration.givenUp")}</h4>
                <ul className="mt-1 grid gap-2">
                  {places.given_up.map((place) => (
                    <li
                      key={place.player_id}
                      aria-label={place.player_name}
                      className="flex flex-wrap items-center gap-2 text-body"
                    >
                      {name(place.player_id, place.player_name)}
                      <span className="text-fg-muted">{describe(place)}</span>
                      <Button
                        size="sm"
                        variant="ghost"
                        disabled={busy || places.usable === 0}
                        aria-label={t("registration.holdFor", { player: place.player_name })}
                        onClick={() => void act(() => setLoanReturnPlace(place.player_id, true))}
                      >
                        {t("registration.hold")}
                      </Button>
                    </li>
                  ))}
                </ul>
              </section>
            ) : null}
            {places.unregistered.length > 0 ? (
              <section>
                <h4 className="text-body font-bold text-fg">{t("registration.unregistered")}</h4>
                <ul className="mt-1 grid gap-2">
                  {places.unregistered.map((player) => (
                    <li
                      key={player.player_id}
                      aria-label={player.player_name}
                      className="flex flex-wrap items-center gap-2 text-body"
                    >
                      {name(player.player_id, player.player_name)}
                      <Button
                        size="sm"
                        variant="ghost"
                        disabled={busy || places.usable === 0}
                        aria-label={t("registration.registerFor", { player: player.player_name })}
                        onClick={() =>
                          void act(() => setPlayerSquadRole(player.player_id, "Senior"))
                        }
                      >
                        {t("registration.register")}
                      </Button>
                    </li>
                  ))}
                </ul>
              </section>
            ) : null}
            {places.usable === 0 ? (
              <p className="text-caption text-fg-muted">{t("registration.noPlace")}</p>
            ) : null}
          </div>
        ) : null}
      </CardBody>
    </Card>
  );
}
