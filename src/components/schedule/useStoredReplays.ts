import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { useTranslation } from "react-i18next";

import {
  listMatchReplays,
  loadMatchReplay,
  type ReplayAvailability,
} from "../../services/matchReplayService";

/** What the calendar can say about one match's 2D replay; `null` while it is not known. */
export type ReplayOffer = "available" | "expired" | "none" | null;

export interface StoredReplays {
  offerFor: (competitionId: string, fixtureId: string) => ReplayOffer;
  /** How many recordings a career keeps; `null` until it has been read. */
  limit: number | null;
  /** The list could not be read: no match claims a replay or its absence until it is. */
  listFailed: boolean;
  retryList: () => void;
  open: (competitionId: string, fixtureId: string) => Promise<void>;
  close: () => void;
  /** The match whose recording is being read, if one is. */
  loadingFixture: string | null;
  /** The recording to show, once read. */
  replayJson: string | null;
  error: string | null;
  /** The match whose replay was watched last: the keyboard returns to it when the viewer closes. */
  openedFixture: string | null;
}

const keyOf = (competitionId: string, fixtureId: string) => `${competitionId}\n${fixtureId}`;

/**
 * The stored 2D replays of the career on screen: which matches have one, read once for the whole
 * calendar and again when `revision` changes (a match played, a day passed), and the one opened.
 * `null` stands for a career with no matches: nothing is read.
 */
export function useStoredReplays(revision: unknown): StoredReplays {
  const { t } = useTranslation();
  const [availability, setAvailability] = useState<ReplayAvailability | null>(null);
  const [listFailed, setListFailed] = useState(false);
  const [attempt, setAttempt] = useState(0);
  const [replayJson, setReplayJson] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [loadingFixture, setLoadingFixture] = useState<string | null>(null);
  const [opened, setOpened] = useState<string | null>(null);
  const inFlight = useRef(false);

  useEffect(() => {
    if (revision === null) return;
    let cancelled = false;
    listMatchReplays()
      .then((listed) => {
        if (cancelled) return;
        setAvailability(listed ?? null);
        setListFailed(false);
      })
      .catch(() => {
        if (cancelled) return;
        setAvailability(null);
        setListFailed(true);
      });
    return () => {
      cancelled = true;
    };
  }, [revision, attempt]);

  const kept = useMemo(
    () =>
      new Map(
        (availability?.replays ?? []).map((replay) => [
          keyOf(replay.competition_id, replay.fixture_id),
          replay.kept,
        ]),
      ),
    [availability],
  );
  const offerFor = useCallback(
    (competitionId: string, fixtureId: string): ReplayOffer => {
      if (!availability) return null;
      const known = kept.get(keyOf(competitionId, fixtureId));
      return known === undefined ? "none" : known ? "available" : "expired";
    },
    [availability, kept],
  );

  const open = useCallback(
    async (competitionId: string, fixtureId: string) => {
      if (inFlight.current) return;
      inFlight.current = true;
      setLoadingFixture(fixtureId);
      setError(null);
      try {
        const replay = await loadMatchReplay(competitionId, fixtureId);
        if (replay) {
          setReplayJson(replay.replay_json);
          setOpened(fixtureId);
        } else {
          // It was there when the list was read: a match recorded meanwhile dropped it, so the
          // list is read again and the match stops offering it.
          setError(t("schedule.replay.expired"));
          setAttempt((count) => count + 1);
        }
      } catch {
        setError(t("match.replayUnavailable"));
      } finally {
        inFlight.current = false;
        setLoadingFixture(null);
      }
    },
    [t],
  );

  return {
    offerFor,
    limit: availability?.limit ?? null,
    listFailed,
    retryList: () => setAttempt((count) => count + 1),
    open,
    close: () => setReplayJson(null),
    loadingFixture,
    replayJson,
    error,
    openedFixture: opened,
  };
}
