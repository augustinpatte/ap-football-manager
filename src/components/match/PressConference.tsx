import { useTranslation } from "react-i18next";

import type { GameStateData } from "../../store/gameStore";
import InteractionDialog from "../interactions/InteractionDialog";
import type { MatchSnapshot } from "./types";

interface PressConferenceProps {
  snapshot: MatchSnapshot;
  gameState: GameStateData;
  userSide: "Home" | "Away";
  /** The match this conference is about. */
  fixture: { competitionId?: string | null; fixtureId: string };
  onFinish: () => void;
  onGameUpdate?: (game: GameStateData) => void;
}

/**
 * The press conference after a match. The questions, the answers and the match they are about
 * are the backend's; this screen shows them and sends back which answer was picked. Closing it
 * without answering holds nothing and costs nothing.
 */
export default function PressConference({
  snapshot,
  userSide,
  fixture,
  onFinish,
  onGameUpdate,
}: PressConferenceProps) {
  const { t } = useTranslation();
  const teamName = userSide === "Home" ? snapshot.home_team.name : snapshot.away_team.name;
  return (
    <main className="min-h-screen bg-page text-fg">
      <p className="px-6 pt-6 text-body text-fg-muted">
        {t("match.pressSubtitle", { team: teamName })}
      </p>
      <InteractionDialog
        target={{
          kind: "postMatchPress",
          competitionId: fixture.competitionId,
          fixtureId: fixture.fixtureId,
        }}
        onGameUpdate={onGameUpdate}
        onClose={onFinish}
      />
    </main>
  );
}
