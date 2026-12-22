import { useEffect, useState } from "react";

import { getSigningPlace, type SigningPlace } from "../../../services/squadManagementService";
import { useGameStore } from "../../../store/gameStore";

export interface SigningPlaceReading {
  place: SigningPlace | null;
  /** The backend could not be asked: nothing is known, so nothing is claimed or blocked. */
  failed: boolean;
}

const UNKNOWN: SigningPlaceReading = { place: null, failed: false };

/**
 * Whether signing this player would have a senior place, read again whenever the game changes: a
 * place given up from the notice, a day played, another deal agreed.
 */
export function useSigningPlace(playerId: string): SigningPlaceReading {
  const game = useGameStore((store) => store.gameState);
  const [answer, setAnswer] = useState<{ playerId: string; reading: SigningPlaceReading } | null>(
    null,
  );

  useEffect(() => {
    if (!game) return;
    let cancelled = false;
    const settle = (reading: SigningPlaceReading) => {
      if (!cancelled) setAnswer({ playerId, reading });
    };
    getSigningPlace(playerId)
      .then((place) => settle({ place, failed: false }))
      .catch(() => settle({ place: null, failed: true }));
    return () => {
      cancelled = true;
    };
  }, [playerId, game]);

  // The answer about the previous player says nothing about this one.
  return answer?.playerId === playerId ? answer.reading : UNKNOWN;
}

/** Whether the registration gate would refuse this signing today. */
export function isPlaceBlocked({ place }: SigningPlaceReading): boolean {
  return place !== null && place.places_to_free > 0;
}
