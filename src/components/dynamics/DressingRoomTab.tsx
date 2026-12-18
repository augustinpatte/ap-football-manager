import { useEffect, useId, useState } from "react";
import { useTranslation } from "react-i18next";

import { useKeyedQuery } from "../../hooks/useKeyedQuery";
import { formatDate } from "../../lib/dateFormatting";
import {
  type Band,
  type Concern,
  type ConcernResponse,
  type DressingRoom,
  type DynamicsEvent,
  getDressingRoom,
  type RoomMember,
  type Tier,
  respondToConcern,
  welcomeNewcomer,
} from "../../services/dynamicsService";
import type { GameStateData } from "../../store/gameStore";
import { resolveTranslatedErrorMessage } from "../../utils/errorMessage";
import { formatList } from "../../utils/formatList";
import InteractionLauncher from "../interactions/InteractionLauncher";
import { Badge, Button, Card, CardBody, CardHeader } from "../ui";

const TIERS: Tier[] = ["leader", "influential", "established", "newcomer"];

/** A player's name, underlined at rest so it reads as the way into his profile. */
const LINK =
  "rounded-sm text-left font-bold text-fg underline decoration-line-strong underline-offset-2 hover:decoration-current focus:outline-none focus-visible:ring-2 focus-visible:ring-focus focus-visible:ring-offset-2";

/** A band's mark, so it is never told by colour alone. */
const BAND_MARK: Record<Band, string> = { low: "▼", middle: "●", high: "▲" };

interface DressingRoomTabProps {
  gameState: GameStateData;
  onSelectPlayer: (id: string) => void;
  onGameUpdate?: (game: GameStateData) => void;
}

/**
 * The manager's own dressing room: how it feels and hangs together, who carries weight in it, and
 * what needs a manager. Every line is a recorded fact read by the backend; nothing here is another
 * club's, and nothing is a hidden score to chase.
 */
export default function DressingRoomTab({
  gameState,
  onSelectPlayer,
  onGameUpdate,
}: DressingRoomTabProps) {
  const { t } = useTranslation();
  const [changes, setChanges] = useState(0);
  const club = gameState.manager.team_id;
  const { data: room, status } = useKeyedQuery(
    club ? `dressingRoom|${club}` : null,
    `${gameState.clock.current_date}|${changes}`,
    getDressingRoom,
    "dressingRoom",
  );

  return (
    <div className="@container mx-auto flex max-w-page flex-col gap-4">
      <div className="flex flex-wrap items-start justify-between gap-3">
        <p className="max-w-2xl text-body text-fg-muted">{t("dynamics.subtitle")}</p>
        {club ? (
          <InteractionLauncher
            target={{ kind: "teamMeeting" }}
            onGameUpdate={onGameUpdate}
            onHeld={() => setChanges((n) => n + 1)}
          />
        ) : null}
      </div>
      {!club ? (
        <p className="text-body text-fg-muted">{t("dynamics.noClub")}</p>
      ) : status === "failed" ? (
        <p role="alert" className="text-body text-danger">
          {t("dynamics.failed")}
        </p>
      ) : !room ? (
        <p role="status" className="text-body text-fg-muted">
          {t("common.loading")}
        </p>
      ) : (
        <Room
          room={room}
          onSelectPlayer={onSelectPlayer}
          onWelcomed={(game) => {
            onGameUpdate?.(game);
            setChanges((n) => n + 1);
          }}
        />
      )}
    </div>
  );
}

function Room({
  room,
  onSelectPlayer,
  onWelcomed,
}: {
  room: DressingRoom;
  onSelectPlayer: (id: string) => void;
  onWelcomed: (game: GameStateData) => void;
}) {
  const { t } = useTranslation();
  return (
    <>
      <div className="grid grid-cols-1 gap-4 @split:grid-cols-2">
        <Summary
          title={t("dynamics.mood")}
          band={room.mood}
          text={t(`dynamics.moodBand.${room.mood}`)}
          note={t("dynamics.moodNote")}
        />
        <Summary
          title={t("dynamics.cohesion")}
          band={room.cohesion}
          text={t(`dynamics.cohesionBand.${room.cohesion}`)}
          note={t("dynamics.eleven", {
            settled: room.settledStarters,
            unsettled: room.unsettledStarters,
          })}
        />
      </div>
      <p className="text-caption text-fg-muted">
        {t("dynamics.evidence", { count: room.matchesRecorded })}
        {room.partialEvidence ? ` ${t("dynamics.partialEvidence")}` : ""}
      </p>
      <Hierarchy members={room.members} onSelectPlayer={onSelectPlayer} />
      <div className="grid grid-cols-1 gap-4 @split:grid-cols-2">
        <Newcomers room={room} onSelectPlayer={onSelectPlayer} onWelcomed={onWelcomed} />
        <Concerns room={room} onSelectPlayer={onSelectPlayer} onAnswered={onWelcomed} />
        <Partnerships room={room} onSelectPlayer={onSelectPlayer} />
        <Lately events={room.events} />
      </div>
      <details className="rounded-xl border border-line bg-panel p-4 text-body text-fg-muted">
        <summary className="cursor-pointer rounded-sm font-bold text-fg focus:outline-none focus-visible:ring-2 focus-visible:ring-focus focus-visible:ring-offset-2 focus-visible:ring-offset-panel">
          {t("dynamics.help.title")}
        </summary>
        <p className="mt-2 max-w-3xl">{t("dynamics.help.terms")}</p>
        <p className="mt-2 max-w-3xl">{t("dynamics.help.match")}</p>
      </details>
    </>
  );
}

function Summary({
  title,
  band,
  text,
  note,
}: {
  title: string;
  band: Band;
  text: string;
  note: string;
}) {
  return (
    <Card>
      <CardBody className="flex flex-col gap-1">
        <h3 className="text-caption font-bold text-fg-muted">{title}</h3>
        <p className="text-lead font-bold text-fg">
          <span aria-hidden="true">{BAND_MARK[band]} </span>
          {text}
        </p>
        <p className="text-caption text-fg-muted">{note}</p>
      </CardBody>
    </Card>
  );
}

function PlayerLink({
  id,
  name,
  onSelectPlayer,
  offset = "focus-visible:ring-offset-panel",
}: {
  id: string;
  name: string;
  onSelectPlayer: (id: string) => void;
  /** The ring's offset colour, that of the surface the name sits on. */
  offset?: string;
}) {
  return (
    <button
      type="button"
      className={`${LINK} min-w-0 wrap-anywhere ${offset}`}
      onClick={() => onSelectPlayer(id)}
    >
      {name}
    </button>
  );
}

function Hierarchy({
  members,
  onSelectPlayer,
}: {
  members: RoomMember[];
  onSelectPlayer: (id: string) => void;
}) {
  const { t, i18n } = useTranslation();
  const titleId = useId();
  return (
    <Card>
      <CardHeader>{t("dynamics.hierarchy")}</CardHeader>
      <CardBody className="flex flex-col gap-4">
        {TIERS.map((tier) => {
          const inTier = members.filter((m) => m.tier === tier);
          if (inTier.length === 0) return null;
          return (
            <section key={tier} aria-labelledby={`${titleId}-${tier}`}>
              <h4 id={`${titleId}-${tier}`} className="mb-2 text-body font-bold text-fg">
                {t(`dynamics.tier.${tier}`)}
              </h4>
              <ul className="grid grid-cols-1 gap-2 lg:grid-cols-2">
                {inTier.map((member) => (
                  <li key={member.playerId} className="rounded-lg bg-sunken px-3 py-2">
                    <div className="flex flex-wrap items-center justify-between gap-2">
                      <PlayerLink
                        id={member.playerId}
                        name={member.name}
                        onSelectPlayer={onSelectPlayer}
                        offset="focus-visible:ring-offset-sunken"
                      />
                      <Badge>
                        {t("dynamics.outlookLabel", {
                          outlook: t(`dynamics.outlook.${member.outlook}`),
                        })}
                      </Badge>
                    </div>
                    <p className="text-caption text-fg-muted">
                      <span aria-hidden="true">{BAND_MARK[member.morale]} </span>
                      {t(`dynamics.moraleBand.${member.morale}`)}
                      {member.factors.length > 0
                        ? ` · ${formatList(
                            member.factors.map((f) => t(`dynamics.factor.${f}`)),
                            i18n.language,
                            { style: "short", type: "unit" },
                          )}`
                        : ""}
                    </p>
                  </li>
                ))}
              </ul>
            </section>
          );
        })}
      </CardBody>
    </Card>
  );
}

function Newcomers({
  room,
  onSelectPlayer,
  onWelcomed,
}: {
  room: DressingRoom;
  onSelectPlayer: (id: string) => void;
  onWelcomed: (game: GameStateData) => void;
}) {
  const { t } = useTranslation();
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  // Who was welcomed here, remembered until the room read again says so.
  const [greeted, setGreeted] = useState<string[]>([]);
  const [announced, setAnnounced] = useState("");
  const welcome = async (id: string, name: string) => {
    if (busy) return;
    setBusy(true);
    setError(null);
    try {
      const game = await welcomeNewcomer(id);
      setGreeted((held) => [...held, id]);
      setAnnounced(t("dynamics.event.welcomed", { player: name }));
      onWelcomed(game);
    } catch (failure) {
      setError(resolveTranslatedErrorMessage(failure, t));
    } finally {
      setBusy(false);
    }
  };
  return (
    <Card>
      <CardHeader>{t("dynamics.newcomers")}</CardHeader>
      <CardBody className="flex flex-col gap-2">
        {room.newcomers.length === 0 ? (
          <p className="text-body text-fg-muted">{t("dynamics.noNewcomers")}</p>
        ) : (
          <>
            <p className="text-caption text-fg-muted">{t("dynamics.welcomeHelp")}</p>
            <ul className="flex flex-col gap-2">
              {room.newcomers.map((n) => {
                const done = n.welcomed || greeted.includes(n.playerId);
                return (
                  <li
                    key={n.playerId}
                    className="flex flex-wrap items-center justify-between gap-2"
                  >
                    <span className="flex min-w-0 flex-col">
                      <PlayerLink id={n.playerId} name={n.name} onSelectPlayer={onSelectPlayer} />
                      <span className="text-caption text-fg-muted">
                        {t("dynamics.newcomerMatches", { count: n.appearances })}
                      </span>
                    </span>
                    {/* `aria-disabled`, so the button pressed keeps the focus and then says
                        what was done. */}
                    <Button
                      variant="outline"
                      size="sm"
                      aria-disabled={busy || done}
                      onClick={() => {
                        if (!done) void welcome(n.playerId, n.name);
                      }}
                    >
                      {done ? t("dynamics.welcomed") : t("dynamics.welcome", { player: n.name })}
                    </Button>
                  </li>
                );
              })}
            </ul>
          </>
        )}
        <p role="status" className="sr-only">
          {announced}
        </p>
        {error ? (
          <p role="alert" className="text-body text-danger">
            {error}
          </p>
        ) : null}
      </CardBody>
    </Card>
  );
}

function Concerns({
  room,
  onSelectPlayer,
  onAnswered,
}: {
  room: DressingRoom;
  onSelectPlayer: (id: string) => void;
  onAnswered: (game: GameStateData) => void;
}) {
  const { t, i18n } = useTranslation();
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [announced, setAnnounced] = useState("");
  // The player just answered: once his buttons are gone, focus moves to his row, not to the page.
  const [answeredId, setAnsweredId] = useState<string | null>(null);
  const headingId = useId();
  useEffect(() => {
    if (!answeredId) return;
    const concern = room.concerns.find((c) => c.playerId === answeredId);
    if (concern && concern.options.length > 0) return;
    document.getElementById(`concern-${answeredId}`)?.focus();
    setAnsweredId(null);
  }, [answeredId, room.concerns]);
  const answer = async (concern: Concern, response: ConcernResponse) => {
    if (busy) return;
    setBusy(true);
    setError(null);
    // Cleared first, so answering the same player again announces again.
    setAnnounced("");
    try {
      const game = await respondToConcern(concern.playerId, response, {
        careerToken: room.careerToken,
        clubId: room.clubId,
        category: concern.category,
      });
      setAnnounced(t("dynamics.event.concernAnswered", { player: concern.name }));
      setAnsweredId(concern.playerId);
      onAnswered(game);
    } catch (failure) {
      setError(`${concern.name}: ${resolveTranslatedErrorMessage(failure, t)}`);
    } finally {
      setBusy(false);
    }
  };
  return (
    <Card>
      <CardHeader>{t("dynamics.concerns")}</CardHeader>
      <CardBody className="flex flex-col gap-2">
        {room.concerns.length === 0 ? (
          <p className="text-body text-fg-muted">{t("dynamics.noConcerns")}</p>
        ) : (
          <>
            <p className="text-caption text-fg-muted">{t("dynamics.concernHelp")}</p>
            <ul className="flex flex-col gap-3">
              {room.concerns.map((c) => (
                <li
                  key={c.playerId}
                  id={`concern-${c.playerId}`}
                  tabIndex={-1}
                  className="flex flex-col gap-1 focus:outline-none focus-visible:ring-2 focus-visible:ring-focus focus-visible:ring-offset-2 focus-visible:ring-offset-panel"
                >
                  <div className="flex flex-wrap items-center justify-between gap-2">
                    <PlayerLink id={c.playerId} name={c.name} onSelectPlayer={onSelectPlayer} />
                    <span className="flex items-center gap-2 text-caption text-fg-muted">
                      {t(`dynamics.concern.${c.category}`)}
                      {c.serious ? <Badge variant="danger">{t("dynamics.serious")}</Badge> : null}
                      {c.influential ? (
                        <Badge variant="accent">{t("dynamics.influential")}</Badge>
                      ) : null}
                    </span>
                  </div>
                  {c.options.length > 0 ? (
                    <fieldset className="flex min-w-0 flex-wrap gap-2 border-0 p-0">
                      <legend className="sr-only">
                        {t("dynamics.replyTo", { player: c.name })}
                      </legend>
                      {c.options.map((option) => (
                        <Button
                          key={option}
                          size="sm"
                          variant="outline"
                          aria-disabled={busy}
                          onClick={() => void answer(c, option)}
                        >
                          {t(`dynamics.reply.${option}`)}
                        </Button>
                      ))}
                    </fieldset>
                  ) : c.answeredOn ? (
                    <>
                      <p className="text-caption text-fg-muted">
                        {t("dynamics.answeredOn", {
                          date: formatDate(c.answeredOn, i18n.language),
                        })}
                      </p>
                      <p className="text-caption text-fg-muted">{t("dynamics.answeredNoMore")}</p>
                    </>
                  ) : null}
                </li>
              ))}
            </ul>
            {room.concerns.some((c) => c.options.length > 0) ? (
              <p className="text-caption text-fg-muted">{t("dynamics.replyHelp")}</p>
            ) : null}
          </>
        )}
        <p aria-live="polite" className="sr-only">
          {announced}
        </p>
        {error ? (
          <p role="alert" className="text-caption text-danger">
            {error}
          </p>
        ) : null}
        {room.replies.length > 0 ? (
          <section aria-labelledby={headingId} className="mt-2 flex flex-col gap-1">
            <h4 id={headingId} className="text-caption font-bold text-fg">
              {t("dynamics.yourAnswers")}
            </h4>
            <ul className="flex flex-col gap-1 text-caption text-fg-muted">
              {room.replies.slice(0, 5).map((reply) => (
                <li key={`${reply.date}|${reply.playerId}|${reply.response}`}>
                  {formatDate(reply.date, i18n.language)} <span aria-hidden="true">·</span>{" "}
                  {t("dynamics.replyLine", {
                    player: reply.playerName,
                    response: t(`dynamics.reply.${reply.response}`),
                    before: reply.trustBefore,
                    after: reply.trustAfter,
                  })}
                </li>
              ))}
            </ul>
          </section>
        ) : null}
      </CardBody>
    </Card>
  );
}

function Partnerships({
  room,
  onSelectPlayer,
}: {
  room: DressingRoom;
  onSelectPlayer: (id: string) => void;
}) {
  const { t, i18n } = useTranslation();
  return (
    <Card>
      <CardHeader>{t("dynamics.partnerships")}</CardHeader>
      <CardBody>
        {room.partnerships.length === 0 ? (
          <p className="text-body text-fg-muted">{t("dynamics.noPartnerships")}</p>
        ) : (
          <ul className="flex flex-col gap-2">
            {room.partnerships.map((p) => (
              <li
                key={`${p.firstId}|${p.secondId}`}
                className="flex flex-wrap items-baseline justify-between gap-2"
              >
                <span className="flex flex-wrap gap-2">
                  <PlayerLink id={p.firstId} name={p.firstName} onSelectPlayer={onSelectPlayer} />
                  <span aria-hidden="true">·</span>
                  <PlayerLink id={p.secondId} name={p.secondName} onSelectPlayer={onSelectPlayer} />
                </span>
                <span className="flex flex-col text-caption text-fg-muted">
                  <span>
                    {t("dynamics.startsTogether", { count: p.starts })}
                    {p.since ? (
                      <>
                        {" "}
                        <span aria-hidden="true">·</span>{" "}
                        {t("dynamics.partnershipSince", {
                          date: formatDate(p.since, i18n.language),
                        })}
                      </>
                    ) : null}
                  </span>
                  <span>{t(`dynamics.lineup.${p.lineup}`)}</span>
                </span>
              </li>
            ))}
          </ul>
        )}
      </CardBody>
    </Card>
  );
}

function Lately({ events }: { events: DynamicsEvent[] }) {
  const { t, i18n } = useTranslation();
  const line = (event: DynamicsEvent) => {
    if (event.kind === "moodChanged" && event.band) {
      return t("dynamics.event.moodChanged", { mood: t(`dynamics.moodBand.${event.band}`) });
    }
    if (event.kind === "cohesionChanged" && event.band) {
      return t("dynamics.event.cohesionChanged", {
        cohesion: t(`dynamics.cohesionBand.${event.band}`),
      });
    }
    return t(`dynamics.event.${event.kind}`, { player: event.playerName ?? "" });
  };
  return (
    <Card>
      <CardHeader>{t("dynamics.lately")}</CardHeader>
      <CardBody>
        {events.length === 0 ? (
          <p className="text-body text-fg-muted">{t("dynamics.nothingLately")}</p>
        ) : (
          <ul className="flex flex-col gap-1">
            {events.map((event, index) => (
              <li
                key={`${event.date}|${event.kind}|${event.playerId ?? index}`}
                className="flex gap-3 text-body text-fg"
              >
                <span className="shrink-0 text-caption text-fg-muted">
                  {formatDate(event.date, i18n.language)}
                </span>
                <span>{line(event)}</span>
              </li>
            ))}
          </ul>
        )}
      </CardBody>
    </Card>
  );
}
