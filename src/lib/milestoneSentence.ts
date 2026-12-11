type TranslateFn = (key: string, options?: Record<string, string | number>) => string;

/** The labels the awards screens already carry, so an honour reads the same everywhere. */
const AWARD_LABEL_KEYS: Record<string, string> = {
  goldenBoot: "awardsCeremony.goldenBoot",
  playerOfYear: "awardsCeremony.playerOfYear",
  assistKing: "tournaments.awards.assistKingTitle",
  cleanSheetKing: "tournaments.awards.goldenGloveTitle",
  youngPlayer: "tournaments.awards.youngPlayerTitle",
};

/** A match mark is stored in tenths (92 is a 9.2). */
function ratingOf(value: number): string {
  return (value / 10).toFixed(1);
}

export interface MilestoneFacts {
  kind: string;
  value: number;
  detail: string;
}

/**
 * A milestone in words, from its kind and figures. Kinds of the manager and of a club are worded
 * under `seasonReview.milestone`, a player's under `playerProfile.timeline.kind`; the same sentence
 * reads the same on a profile and in a season review.
 */
export function milestoneSentence(
  facts: MilestoneFacts,
  names: { club: string; competition: string },
  t: TranslateFn,
): string {
  const club = ["clubTitle", "promotion", "relegation"].includes(facts.kind);
  const manager = [
    "managerFirstMatch",
    "managerFirstWin",
    "managerMatchLandmark",
    "managerWinLandmark",
    "clubChange",
  ].includes(facts.kind);
  const key =
    club || manager
      ? `seasonReview.milestone.${facts.kind}`
      : `playerProfile.timeline.kind.${facts.kind}`;
  const award = AWARD_LABEL_KEYS[facts.detail];
  return t(key, {
    club: names.club,
    competition: names.competition,
    value: facts.value,
    injury: t(facts.detail, { defaultValue: facts.detail }),
    rating: ratingOf(facts.value),
    award: award ? t(award) : facts.detail,
    from: facts.detail,
  });
}
