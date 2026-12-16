import { type RefObject, useEffect, useId, useRef, useState } from "react";
import { useTranslation } from "react-i18next";

import {
  commitInteraction,
  getInteractionOffer,
  type Choice,
  type InteractionKind,
  type InteractionOffer,
  type InteractionOutcome,
  type InteractionTarget,
  type ReactionBand,
  type TopicOffer,
} from "../../services/interactionService";
import type { GameStateData } from "../../store/gameStore";
import { resolveTranslatedErrorMessage } from "../../utils/errorMessage";
import { Button, Dialog, DialogCloseButton, DialogFooter } from "../ui";
import { answerKey, isPress, optionKey, questionKey, topicKey } from "./interactionKeys";

interface InteractionDialogProps {
  target: InteractionTarget;
  /** Called whenever the dialog closes, whatever happened in it. */
  onClose: () => void;
  /** The game as it stands after the occasion was held, so the screens behind show it. */
  onGameUpdate?: (game: GameStateData) => void;
  /** Called once with the outcome, when the occasion was held or declined. */
  onDone?: (outcome: InteractionOutcome) => void;
}

const BAND_MARK: Record<ReactionBand, string> = { positive: "▲", neutral: "●", negative: "▼" };

/**
 * The manager speaks: the squad, before, during or after a match, or the press. Everything shown
 * comes from the backend's offer (topics justified by the career, the authored options of each);
 * what the dialog sends back is identifiers, never an effect. Backing out changes nothing.
 */
export default function InteractionDialog({
  target,
  onClose,
  onGameUpdate,
  onDone,
}: InteractionDialogProps) {
  const { t } = useTranslation();
  const titleId = useId();
  const needId = useId();
  const [offer, setOffer] = useState<InteractionOffer | null>(null);
  const [loadError, setLoadError] = useState<string | null>(null);
  const [topicId, setTopicId] = useState<string | null>(null);
  const [picked, setPicked] = useState<Record<string, string>>({});
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [outcome, setOutcome] = useState<InteractionOutcome | null>(null);
  const errorRef = useRef<HTMLParagraphElement>(null);
  const resultsRef = useRef<HTMLDivElement>(null);
  const kind: InteractionKind = target.kind;
  const press = isPress(kind);

  useEffect(() => {
    let current = true;
    getInteractionOffer(target)
      .then((answer) => {
        if (!current) return;
        setOffer(answer);
        if (answer.held) setOutcome(answer.held);
        // A single topic is the one to talk about; several are for the manager to pick from.
        if (!press && answer.topics.length === 1) setTopicId(answer.topics[0].id);
      })
      .catch((err: unknown) => {
        if (current) setLoadError(resolveTranslatedErrorMessage(err, t));
      });
    return () => {
      current = false;
    };
    // The target of one dialog never changes; a new occasion is a new dialog.
  }, []);

  useEffect(() => {
    if (error) errorRef.current?.focus();
  }, [error]);

  // The button that was pressed is gone once the result shows, so focus would fall to the page.
  useEffect(() => {
    if (outcome) resultsRef.current?.focus();
  }, [outcome]);

  const topic: TopicOffer | undefined = offer?.topics.find((candidate) => candidate.id === topicId);
  const choices: Choice[] = press
    ? Object.entries(picked).map(([question, option]) => ({ topic: question, option }))
    : topic && picked[topic.id]
      ? [{ topic: topic.id, option: picked[topic.id] }]
      : [];

  const finish = (committed: { outcome: InteractionOutcome; game: GameStateData }) => {
    setOutcome(committed.outcome);
    onGameUpdate?.(committed.game);
    onDone?.(committed.outcome);
  };

  const submit = async (skip: boolean) => {
    if (busy) return;
    setBusy(true);
    setError(null);
    try {
      finish(await commitInteraction(target, skip ? [] : choices, skip));
    } catch (err) {
      // Refused or failed: nothing was held, and the manager can try again or leave.
      setError(resolveTranslatedErrorMessage(err, t));
    } finally {
      setBusy(false);
    }
  };

  const reasonText = (): string => {
    const reason = offer?.unavailable;
    if (!reason) return t("be.error.interaction.nothingToSay");
    return t(`be.error.interaction.${reason.key}`, { days: reason.days ?? 0 });
  };

  const opponent = offer?.opponentName ?? "";

  return (
    <Dialog
      labelledBy={titleId}
      onClose={() => {
        // The shell asks to close on Escape whatever the dialog is doing; a commit in flight
        // finishes first, so its result is seen and the screen behind is not left early.
        if (!busy) onClose();
      }}
      busy={busy}
      className="w-full max-w-2xl p-6"
    >
      <div className="flex items-start justify-between gap-4">
        <div>
          <h2 id={titleId} className="font-heading text-title uppercase tracking-label text-fg">
            {t(`interaction.title.${kind}`)}
          </h2>
          {opponent ? (
            <p className="text-body text-fg-muted">{t("interaction.about", { opponent })}</p>
          ) : null}
        </div>
        <DialogCloseButton onClose={onClose} disabled={busy} />
      </div>

      {loadError ? (
        <p role="alert" className="mt-4 text-body text-danger">
          {loadError}
        </p>
      ) : !offer ? (
        <p role="status" className="mt-4 text-body text-fg-muted">
          {t("common.loading")}
        </p>
      ) : outcome ? (
        <Results outcome={outcome} resultsRef={resultsRef} />
      ) : !offer.available ? (
        <p role="status" className="mt-4 text-body text-fg">
          {reasonText()}
        </p>
      ) : (
        <WordsForm
          offer={offer}
          kind={kind}
          topicId={topicId}
          onTopic={setTopicId}
          picked={picked}
          onPick={(question, option) => setPicked((before) => ({ ...before, [question]: option }))}
          error={error}
          errorRef={errorRef}
        />
      )}

      <DialogFooter className="justify-end">
        {offer?.available && !outcome ? (
          <>
            {choices.length === 0 && !press ? (
              <p id={needId} className="mr-auto self-center text-caption text-fg-muted">
                {t("interaction.chooseWords")}
              </p>
            ) : null}
            {kind !== "teamMeeting" ? (
              <Button variant="ghost" onClick={() => void submit(true)} disabled={busy}>
                {t("interaction.skip")}
              </Button>
            ) : null}
            <Button
              onClick={() => void submit(false)}
              disabled={busy || choices.length === 0}
              aria-describedby={choices.length === 0 && !press ? needId : undefined}
            >
              {t(press ? "interaction.giveAnswers" : "interaction.say")}
            </Button>
          </>
        ) : (
          <Button variant="outline" onClick={onClose}>
            {t("common.close")}
          </Button>
        )}
      </DialogFooter>
    </Dialog>
  );
}

function Results({
  outcome,
  resultsRef,
}: {
  outcome: InteractionOutcome;
  resultsRef: RefObject<HTMLDivElement | null>;
}) {
  const { t } = useTranslation();
  // The block takes focus when the result appears; only the verdict is a live region, so a
  // screen reader hears the mood and the summary, not twenty players.
  if (outcome.skipped) {
    return (
      <div ref={resultsRef} tabIndex={-1} className="mt-4 focus:outline-none">
        <p role="status" className="text-body text-fg">
          {t("interaction.results.skipped")}
        </p>
      </div>
    );
  }
  return (
    <div
      ref={resultsRef}
      tabIndex={-1}
      className="@container mt-4 flex flex-col gap-3 focus:outline-none"
    >
      <div role="status" className="flex flex-col gap-1">
        <p className="text-body font-bold text-fg">
          {t(`interaction.results.mood.${outcome.mood}`)}
        </p>
        <EffectLine outcome={outcome} />
        {outcome.alreadyHeld ? (
          <p className="text-caption text-fg-muted">{t("interaction.results.alreadyHeld")}</p>
        ) : null}
        <p className="text-body text-fg">
          {t("interaction.results.summary", {
            positive: outcome.positive,
            neutral: outcome.neutral,
            negative: outcome.negative,
          })}
        </p>
      </div>
      <ul className="grid grid-cols-1 gap-1 @md:grid-cols-2">
        {outcome.reactions.map((reaction) => (
          <li
            key={reaction.player_id}
            className="flex items-start justify-between gap-2 rounded-md bg-sunken px-3 py-1.5 text-body text-fg"
          >
            {/* A name is wrapped, never cut: a clipped surname is a different player to the reader. */}
            <span className="min-w-0 break-words">{reaction.player_name}</span>
            <span className="shrink-0 text-right text-fg-muted">
              <span aria-hidden="true">{BAND_MARK[reaction.band]} </span>
              {t(`interaction.results.band.${reaction.band}`)}
            </span>
          </li>
        ))}
      </ul>
    </div>
  );
}

/** What the words reach on the pitch: said for a talk before a match or at half time. */
function EffectLine({ outcome }: { outcome: InteractionOutcome }) {
  const { t } = useTranslation();
  if (outcome.matchEffect) {
    return (
      <p className="text-body text-fg">{t(`interaction.results.effect.${outcome.matchEffect}`)}</p>
    );
  }
  if (outcome.kind !== "halfTimeTalk") return null;
  return <p className="text-body text-fg">{t("interaction.results.effect.none")}</p>;
}

/** The topics (or questions) on offer and the authored words to pick for each. */
function WordsForm({
  offer,
  kind,
  topicId,
  onTopic,
  picked,
  onPick,
  error,
  errorRef,
}: {
  offer: InteractionOffer;
  kind: InteractionKind;
  topicId: string | null;
  onTopic: (id: string) => void;
  picked: Record<string, string>;
  onPick: (question: string, option: string) => void;
  error: string | null;
  errorRef: RefObject<HTMLParagraphElement | null>;
}) {
  const { t } = useTranslation();
  const press = isPress(kind);
  const topic: TopicOffer | undefined = offer.topics.find((candidate) => candidate.id === topicId);
  const effectId = useId();
  const reachesThePitch = kind === "preMatchTalk" || kind === "halfTimeTalk";
  return (
    <div className="mt-4 flex flex-col gap-4">
      {!press && offer.topics.length > 1 ? (
        <fieldset className="flex flex-col gap-2">
          <legend className="text-body font-bold text-fg">{t("interaction.chooseTopic")}</legend>
          {offer.topics.map((candidate) => (
            <label
              key={candidate.id}
              className="flex cursor-pointer items-start gap-2 rounded-lg border border-line bg-sunken p-3 text-body text-fg has-[:checked]:border-primary-500 has-[:focus-visible]:ring-2 has-[:focus-visible]:ring-focus has-[:focus-visible]:ring-offset-2 has-[:focus-visible]:ring-offset-sunken"
            >
              <input
                type="radio"
                name="topic"
                className="mt-1"
                checked={topicId === candidate.id}
                onChange={() => onTopic(candidate.id)}
              />
              <span>{t(topicKey(kind, candidate.id), candidate.params)}</span>
            </label>
          ))}
        </fieldset>
      ) : null}

      {reachesThePitch ? (
        <p id={effectId} className="text-caption text-fg-muted">
          {t(`interaction.effectNote.${kind}`)}
        </p>
      ) : null}

      {(press ? offer.topics : topic ? [topic] : []).map((shown) => (
        <fieldset
          key={shown.id}
          aria-describedby={reachesThePitch ? effectId : undefined}
          className="flex flex-col gap-2"
        >
          <legend className="text-body font-bold text-fg">
            {press
              ? t(questionKey(kind, shown), shown.params)
              : t(topicKey(kind, shown.id), shown.params)}
          </legend>
          {!press ? (
            <p className="text-caption text-fg-muted">{t("interaction.chooseWords")}</p>
          ) : null}
          {shown.options.map((option) => (
            <label
              key={option}
              className="flex cursor-pointer items-start gap-2 rounded-lg border border-line bg-sunken p-3 text-body text-fg has-[:checked]:border-primary-500 has-[:focus-visible]:ring-2 has-[:focus-visible]:ring-focus has-[:focus-visible]:ring-offset-2 has-[:focus-visible]:ring-offset-sunken"
            >
              <input
                type="radio"
                name={`words-${shown.id}`}
                className="mt-1"
                checked={picked[shown.id] === option}
                onChange={() => onPick(shown.id, option)}
              />
              <span>
                {press
                  ? t(answerKey(kind, shown, option), shown.params)
                  : t(optionKey(kind, shown.id, option), shown.params)}
              </span>
            </label>
          ))}
        </fieldset>
      ))}

      {error ? (
        <p ref={errorRef} tabIndex={-1} role="alert" className="text-body text-danger">
          {error}
        </p>
      ) : null}
    </div>
  );
}
