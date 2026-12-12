import { useId, useState } from "react";
import { useTranslation } from "react-i18next";

import type { GameStateData } from "../../store/gameStore";
import { TabPanel, Tabs } from "../ui";
import MatchReviewDialog from "./MatchReviewDialog";
import OpponentBriefing from "./OpponentBriefing";
import PlayersSection from "./PlayersSection";
import { Filter, useAnalysisNames } from "./shared";
import TeamSection from "./TeamSection";

type Section = "team" | "players" | "opponent";

const SECTIONS: Section[] = ["team", "players", "opponent"];

interface AnalysisTabProps {
  gameState: GameStateData;
  onSelectTeam?: (clubId: string) => void;
  onSelectPlayer?: (playerId: string) => void;
}

/** Which club the opponent section is about: the next one unless another is picked. */
function OpponentSection({
  gameState,
  onOpenMatch,
  onSelectTeam,
  onSelectPlayer,
}: AnalysisTabProps & { onOpenMatch: (fixtureId: string) => void }) {
  const { t } = useTranslation();
  const names = useAnalysisNames(gameState);
  const [club, setClub] = useState("");
  const own = gameState.manager.team_id;
  // The clubs of the manager's competitions: those whose matches he can meet or follow.
  const rivals = new Set(
    (gameState.competitions ?? [])
      .filter((c) => own !== null && c.participant_ids?.includes(own ?? ""))
      .flatMap((c) => c.participant_ids ?? []),
  );
  const options = gameState.teams
    .filter((team) => rivals.has(team.id) && team.id !== own)
    .sort((a, b) => a.name.localeCompare(b.name));
  return (
    <div className="flex flex-col gap-4">
      <Filter label={t("analysis.opponent.club")} value={club} onChange={setClub}>
        <option value="">{t("analysis.opponent.next")}</option>
        {options.map((team) => (
          <option key={team.id} value={team.id}>
            {team.name}
          </option>
        ))}
      </Filter>
      <OpponentBriefing
        teamId={club || undefined}
        date={gameState.clock.current_date}
        names={names}
        onSelectTeam={onSelectTeam}
        onSelectPlayer={onSelectPlayer}
        onOpenMatch={onOpenMatch}
      />
    </div>
  );
}

/** The manager's analysis desk: his club, its players, and the opponent. */
export default function AnalysisTab(props: AnalysisTabProps) {
  const { gameState, onSelectTeam, onSelectPlayer } = props;
  const { t } = useTranslation();
  const names = useAnalysisNames(gameState);
  const tabsId = useId();
  const [section, setSection] = useState<Section>("team");
  const [match, setMatch] = useState<string | null>(null);
  const teamId = gameState.manager.team_id ?? "";

  return (
    <div className="mx-auto flex max-w-page flex-col gap-4 p-4">
      <div>
        <h1 className="text-title font-heading font-bold text-fg">{t("analysis.title")}</h1>
        <p className="text-body text-fg-muted">{t("analysis.subtitle")}</p>
      </div>
      {teamId === "" ? (
        <p className="text-body text-fg-muted">{t("analysis.noClub")}</p>
      ) : (
        <>
          <Tabs
            idPrefix={tabsId}
            label={t("analysis.title")}
            tabs={SECTIONS.map((id) => ({ id, label: t(`analysis.section.${id}`) }))}
            selectedId={section}
            onSelect={(id) => setSection(id as Section)}
          />
          <TabPanel idPrefix={tabsId} tabId={section} hidden={false}>
            {section === "team" && (
              <TeamSection
                gameState={gameState}
                teamId={teamId}
                names={names}
                onSelectTeam={onSelectTeam}
                onOpenMatch={setMatch}
              />
            )}
            {section === "players" && (
              <PlayersSection
                gameState={gameState}
                teamId={teamId}
                names={names}
                onSelectPlayer={onSelectPlayer}
              />
            )}
            {section === "opponent" && <OpponentSection {...props} onOpenMatch={setMatch} />}
          </TabPanel>
        </>
      )}
      {match && (
        <MatchReviewDialog
          fixtureId={match}
          names={names}
          onClose={() => setMatch(null)}
          onSelectTeam={onSelectTeam}
          onSelectPlayer={onSelectPlayer}
        />
      )}
    </div>
  );
}
