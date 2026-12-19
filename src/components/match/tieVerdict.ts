import type { LeagueData } from "../../store/types";

/**
 * Who goes through a knockout tie, as the career settled it. A leg's score is not the tie's
 * verdict: the club that won the return leg 2–0 can be out on aggregate or on penalties, so the
 * post-match page reads the tie's own resolution and never infers it from one leg.
 */
export interface TieVerdict {
  /** The final is one match; every other round is two legs. */
  isFinal: boolean;
  /** A single match decided on its own: no aggregate to report. */
  singleLeg: boolean;
  winnerId: string;
  /** Goals over the tie in this match's home / away order, extra time included. */
  homeAggregate: number;
  awayAggregate: number;
  /** The shootout as the winner's and the loser's kicks scored, when one decided the tie. */
  penalties: { won: number; lost: number } | null;
}

/** The verdict of the tie `fixtureId` belongs to, or null while it has none (or is no tie). */
export function tieVerdictOf(
  competitions: readonly (LeagueData | null | undefined)[],
  fixtureRef: { competitionId?: string | null; fixtureId: string },
  homeTeamId: string,
): TieVerdict | null {
  // A reference that names its competition is searched there only; one that does not is searched
  // in all of them, so a fixture of a later competition still finds its tie.
  const tie = competitions
    .filter(
      (candidate) =>
        candidate != null &&
        (fixtureRef.competitionId == null || candidate.id === fixtureRef.competitionId),
    )
    .flatMap((candidate) => candidate?.league_phase?.ties ?? [])
    .find((candidate) => candidate.fixture_ids.includes(fixtureRef.fixtureId));
  const resolution = tie?.resolution;
  if (!tie || !resolution) return null;
  const homeIsSeeded = homeTeamId === tie.seeded_team_id;
  const winnerWasSeeded = resolution.winner_id === tie.seeded_team_id;
  return {
    isFinal: tie.stage === "Final",
    singleLeg: tie.fixture_ids.length === 1,
    winnerId: resolution.winner_id,
    homeAggregate: homeIsSeeded ? resolution.seeded_goals : resolution.unseeded_goals,
    awayAggregate: homeIsSeeded ? resolution.unseeded_goals : resolution.seeded_goals,
    penalties: resolution.penalties
      ? {
          won: winnerWasSeeded ? resolution.penalties[0] : resolution.penalties[1],
          lost: winnerWasSeeded ? resolution.penalties[1] : resolution.penalties[0],
        }
      : null,
  };
}
